// The Baker family, invented for the website's screenshots (apps/site/scripts/screenshots.mjs):
// English-speaking, in Switzerland, with companies that don't exist. Nobody here is real.
//   HOMY_DEV_DATASET=demo pnpm dev:seed

import { iban } from "../seed/apps/money.ts";
import library from "../seed/apps/photo-library.ts";
import { photo } from "../seed/apps/photos.ts";
import { todoList } from "../seed/apps/todo.ts";
import { type Client, client, type Row, setApiBase } from "../seed/lib/api.ts";
import { type Booking, camt053 } from "../seed/lib/camt.ts";
import { at, day, daysUntil, dmy, inMonth, next, setAnchor } from "../seed/lib/dates.ts";
import { chf, pdf } from "../seed/lib/pdf.ts";

type Key = "emma" | "tom" | "leo" | "mia";
/** On this computer only: the demo server listens on 127.0.0.1. */
export const PASSWORD = "demo-password";
export const PEOPLE: Record<Key, { name: string; email: string; child?: true }> = {
  emma: { name: "Emma Baker", email: "emma@example.com" },
  tom: { name: "Tom Baker", email: "tom@example.com" },
  leo: { name: "Leo Baker", email: "leo@example.com" },
  mia: { name: "Mia Baker", email: "mia@example.com", child: true },
};
interface Person {
  id: string;
  api: Client;
}
type People = Record<Key, Person>;

const TZ = "Europe/Zurich";
const ADDRESS = ["12 Orchard Lane", "1800 Vevey"];
const log = (m: string) => console.log(`    ${m}`);
const warn = (m: string) => console.warn(`    ! ${m}`);

async function household(): Promise<People> {
  const people = {} as People;
  const join = async (key: Key, invite_code?: string) => {
    const { name, email } = PEOPLE[key];
    const r = await client().post<{ token: string; user: { id: string } }>("/api/auth/register", {
      email,
      name,
      password: PASSWORD,
      ...(invite_code ? { invite_code } : { household_name: "The Bakers" }),
    });
    const api = client(r.token);
    await api.patch("/api/me/preferences", { language: "en", time_zone: TZ, theme: "light" });
    people[key] = { id: r.user.id, api };
  };
  await join("emma");
  const e = people.emma.api;
  const catalog = await e.get<{ id: string }[]>("/api/apps/catalog");
  await e.put("/api/households/current/apps", { enabled: catalog.map((a) => a.id) });
  for (const key of ["tom", "leo", "mia"] as const) {
    const invite = await e.post<{ code: string }>("/api/households/current/invites", {
      role: "member",
      profile: PEOPLE[key].child ? "child" : "adult",
    });
    await join(key, invite.code);
  }
  await e.post("/api/spaces", {
    name: "Parents",
    icon: "heart",
    members: [{ user_id: people.tom.id, role: "edit" }],
  });
  return people;
}

async function contacts({ emma, tom }: People) {
  const birthday = (offset: number, year: number) => `${year}-${day(offset).slice(5)}`;
  const phone = (value: string, label = "mobile") => [{ label, value }];
  const list = [
    {
      given_name: "Margaret",
      family_name: "Baker",
      nickname: "Grandma",
      // Numbers that Ofcom keeps for fiction: nobody has them.
      phones: phone("+44 20 7946 0110", "home"),
      emails: [{ label: "home", value: "margaret@example.com" }],
      birthday: birthday(9, 1951),
      tags: ["family"],
      favorite: true,
    },
    {
      given_name: "Peter",
      family_name: "Baker",
      nickname: "Grandpa",
      phones: phone("+44 7700 900111"),
      birthday: birthday(130, 1948),
      tags: ["family"],
      favorite: true,
    },
    {
      given_name: "Claire",
      family_name: "Whitfield",
      phones: phone("+44 7700 900112"),
      emails: [{ label: "home", value: "claire@example.com" }],
      notes: "Ella's mum (Mia's class).",
      birthday: birthday(2, 1984),
      tags: ["friends", "school"],
    },
    {
      prefix: "Dr",
      given_name: "Helen",
      family_name: "Marsh",
      organization: "Lakeside Dental",
      job_title: "Dentist",
      phones: phone("+44 20 7946 0113", "work"),
      emails: [{ label: "work", value: "hello@lakeside-dental.example" }],
      tags: ["health"],
    },
    {
      prefix: "Dr",
      given_name: "Mark",
      family_name: "Rivers",
      organization: "Family Health Centre",
      job_title: "Paediatrician",
      phones: phone("+44 20 7946 0114", "work"),
      tags: ["health", "children"],
    },
    {
      kind: "organization",
      name: "Orchard Primary School",
      organization: "Orchard Primary School",
      phones: phone("+44 20 7946 0115", "work"),
      emails: [{ label: "work", value: "office@orchard-school.example" }],
      tags: ["school"],
    },
    {
      given_name: "Nadia",
      family_name: "Costa",
      phones: phone("+44 7700 900116"),
      notes: "Babysitter. Free on Wednesdays and at weekends.",
      tags: ["children"],
    },
    {
      kind: "organization",
      name: "Quayside Plumbing",
      organization: "Quayside Plumbing",
      phones: phone("+44 20 7946 0117", "work"),
      notes: "Replaced the boiler in 2024.",
      tags: ["home"],
    },
    {
      given_name: "Thomas",
      family_name: "Reed",
      phones: phone("+44 7700 900118"),
      notes: "Neighbour at number 14. Has our spare key.",
      tags: ["neighbours"],
    },
    {
      kind: "organization",
      name: "Harbour Garage",
      organization: "Harbour Garage",
      phones: phone("+44 20 7946 0119", "work"),
      tags: ["car"],
    },
  ];
  for (const c of list) await emma.api.post("/api/contacts", { ...c, space: "family" });
  await tom.api.post("/api/contacts", {
    given_name: "Julian",
    family_name: "Park",
    emails: [{ label: "work", value: "julian@example.com" }],
    space: "mine",
  });
}

async function calendar({ emma, tom }: People) {
  const work = await emma.api.post<Row>("/api/calendars", {
    name: "Work",
    color: "amber",
    space: "mine",
  });
  const football = await emma.api.post<Row>("/api/calendars", {
    name: "Football",
    color: "green",
    space: "family",
  });
  type Extra = Record<string, unknown>;
  const timed = (d: number, from: string, to: string, title: string, extra: Extra = {}) =>
    emma.api.post("/api/events", {
      tz: TZ,
      ...(extra.calendar_id ? {} : { space: "family" }),
      title,
      starts_at: at(d, from),
      ends_at: at(d, to),
      ...extra,
    });
  const allDay = (d: number, title: string, extra: Extra = {}, days = 0) =>
    emma.api.post("/api/events", {
      tz: TZ,
      space: "family",
      title,
      all_day: true,
      starts_at: at(d, "00:00"),
      ...(days ? { ends_at: at(d + days, "00:00") } : {}),
      ...extra,
    });
  const weekly = (by: string) => ({ rrule: `FREQ=WEEKLY;BYDAY=${by}` });
  const [sun, mon, tue, wed, thu, fri, sat] = [0, 1, 2, 3, 4, 5, 6].map(next) as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  await timed(wed - 28, "16:00", "17:00", "Mia's piano lesson", {
    ...weekly("WE"),
    location: "Music school",
    reminders: [30],
  });
  await allDay(mon - 28, "Bins and paper", weekly("MO"));
  await timed(sat - 28, "09:30", "10:30", "Weekly shop", weekly("SA"));
  await timed(tue - 28, "18:30", "20:00", "Football practice", {
    ...weekly("TU"),
    calendar_id: football.id,
  }).catch((e: Error) => warn(e.message));
  await timed(thu - 28, "12:15", "13:15", "Swimming", weekly("TH"));
  await timed(0, "16:30", "17:15", "Dentist, Leo", {
    location: "Lakeside Dental",
    reminders: [60],
  });
  await timed(0, "19:00", "20:30", "Dinner with Claire");
  await timed(1, "14:00", "15:00", "Meet the plumber");
  await timed(6, "14:30", "15:15", "Dentist, Emma", { location: "Lakeside Dental" });
  await timed(sat, "14:00", "18:00", "Ella's birthday party", {
    notes: "Bring a present.",
    location: "The Whitfields'",
  });
  await timed(sun, "12:00", "15:00", "Lunch at Grandma's");
  await timed(13, "19:30", "21:00", "Parents' evening", { location: "Orchard Primary School" });
  await timed(-9, "08:00", "09:00", "Car service", { location: "Harbour Garage" });
  await timed(-16, "18:30", "20:00", "School play");
  await allDay(17, "Mia's ski camp", {}, 5);
  await allDay(-12, "Grandparents visiting", {}, 3);
  await timed(fri - 28, "10:00", "11:00", "Team review", {
    ...weekly("FR"),
    calendar_id: work.id,
  });
  await timed(2, "12:15", "13:30", "Lunch with Julian", { calendar_id: work.id });
  await tom.api.post("/api/events", {
    title: "Book club",
    starts_at: at(8, "20:00"),
    ends_at: at(8, "22:00"),
    space: "mine",
    tz: TZ,
  });
}

/** Three months of the household account, as its bank books them. */
function bookings(): Booking[] {
  let s = 42;
  const rnd = () => {
    s = (s * 1_103_515_245 + 12_345) % 2_147_483_648;
    return s / 2_147_483_648;
  };
  const out: Booking[] = [];
  const add = (date: string, amount_minor: number, party: string, info?: string) => {
    if (daysUntil(date) < 0) out.push({ date, amount_minor, party, info });
  };
  for (let m = -3; m <= 0; m++) {
    add(inMonth(m, 1), -218_000, "Orchard Lane Homes", "Rent");
    add(inMonth(m, 2), -98_400, "Alpine Health Insurance", "Family premium");
    add(inMonth(m, 3), -8_900, "Fjord Telecom", "Internet and phones");
    add(inMonth(m, 5), -1_790, "Streamly", "Films subscription");
    add(inMonth(m, 6), -2_190, "Tunebox", "Family music subscription");
    add(inMonth(m, 8), -60_000, "Emma Baker", "Monthly savings");
    add(inMonth(m, 25), 685_000, "Northlight Studio", "Salary Emma");
    add(inMonth(m, 25), 492_000, "Town of Vevey", "Salary Tom");
    for (const d of [4, 11, 18, 26]) {
      add(inMonth(m, d), -Math.round(9_000 + rnd() * 9_000), "Greenway Supermarket", "Groceries");
      if (rnd() > 0.4) add(inMonth(m, d + 1), -Math.round(1_500 + rnd() * 2_500), "Corner Bakery");
    }
    add(inMonth(m, 14), -Math.round(7_000 + rnd() * 3_000), "Harbour Petrol Station", "Fuel");
    add(inMonth(m, 15), -Math.round(6_000 + rnd() * 6_000), "Restaurant The Old Mill");
    add(inMonth(m, 19), -Math.round(2_000 + rnd() * 4_000), "Park Pharmacy");
    add(inMonth(m, 21), -5_600, "Lakeline Rail", "Train tickets");
    add(inMonth(m, 22), -Math.round(3_000 + rnd() * 6_000), "Little Acorn Clothing");
  }
  add(day(-9), -48_700, "Harbour Garage", "Car service");
  return out.sort((a, b) => a.date.localeCompare(b.date));
}

/** What each payee is, for the budget (the demo runs without AI). */
const CATEGORY: Record<string, string> = {
  "Orchard Lane Homes": "housing",
  "Alpine Health Insurance": "insurance",
  "Fjord Telecom": "telecom",
  Streamly: "subscriptions",
  Tunebox: "subscriptions",
  "Greenway Supermarket": "groceries",
  "Corner Bakery": "groceries",
  "Harbour Petrol Station": "car",
  "Harbour Garage": "car",
  "Restaurant The Old Mill": "dining",
  "Park Pharmacy": "health",
  "Lakeline Rail": "transport",
  "Little Acorn Clothing": "children",
  "Northlight Studio": "salary",
  "Town of Vevey": "salary",
  "Emma Baker": "transfer",
};

async function money({ emma, tom, leo, mia }: People) {
  const e = emma.api;
  const account = (api: Client, body: Record<string, unknown>) =>
    api.post<Row>("/api/accounts", { currency: "CHF", ...body });
  const number = iban("99", "100200300");
  const home = await account(e, {
    name: "Household",
    institution: "Lakeside Bank",
    kind: "checking",
    iban: number,
    space: "family",
  });
  await account(e, {
    name: "Family card",
    institution: "Lakeside Bank",
    kind: "credit_card",
    balance_minor: -64_350,
    balance_as_of: day(-1),
    space: "family",
  });
  const savings = await account(e, {
    name: "Savings",
    institution: "Meadow Savings",
    kind: "savings",
    balance_minor: 1_845_000,
    balance_as_of: day(-1),
    space: "mine",
  });
  await account(tom.api, {
    name: "Tom's account",
    institution: "Lakeside Bank",
    kind: "checking",
    balance_minor: 212_040,
    balance_as_of: day(-2),
    space: "mine",
  });
  await e.upload(`/api/accounts/${home.id}/import`, {
    name: "statement.xml",
    type: "application/xml",
    bytes: camt053({
      iban: number,
      closing_minor: 1_038_455,
      closing_date: day(-1),
      bookings: bookings(),
    }),
  });

  const categories = await e.get<{ id: string; key: string | null }[]>("/api/categories");
  const byKey = new Map(categories.map((c) => [c.key, c.id]));
  const rows = await e.get<{ items?: Row[] } | Row[]>(
    `/api/transactions?account_id=${home.id}&limit=500`,
  );
  const list = Array.isArray(rows) ? rows : (rows.items ?? []);
  let missed = 0;
  for (const t of list) {
    const category_id = byKey.get(CATEGORY[String(t.payee)] ?? "");
    if (!category_id) missed++;
    else if (t.category_id !== category_id)
      await e.patch(`/api/transactions/${t.id}`, { category_id });
  }
  if (missed)
    warn(`${missed} of ${list.length} transactions have no category (${[...byKey.keys()]})`);

  for (const [key, amount_minor] of [
    ["housing", 220_000],
    ["insurance", 100_000],
    ["telecom", 9_000],
    ["subscriptions", 5_000],
    ["groceries", 90_000],
    ["dining", 20_000],
    ["transport", 12_000],
    ["car", 60_000],
    ["leisure", 25_000],
    ["health", 15_000],
    ["children", 18_000],
  ] as const) {
    const id = byKey.get(key);
    if (id) await e.put(`/api/budget/${id}?space=family`, { amount_minor, rollover: false });
  }

  const invoice = (body: Record<string, unknown>) =>
    e.post<Row>("/api/invoices", { currency: "CHF", space: "family", ...body });
  await invoice({
    payee: "Bright Spark Energy",
    amount_minor: 18_640,
    issue_date: day(-26),
    due_date: day(3),
    iban: iban("99", "4501200"),
    notes: "Electricity, last quarter",
  });
  await invoice({
    payee: "Lakeside Music School",
    amount_minor: 42_000,
    issue_date: day(-20),
    due_date: day(10),
    iban: iban("99", "9902211"),
    notes: "Mia's piano lessons, this term",
  });
  await invoice({
    payee: "Harbour Garage",
    amount_minor: 48_700,
    issue_date: day(-9),
    due_date: day(21),
    iban: iban("99", "5520118"),
    notes: "Yearly service",
  });
  for (const [payee, amount_minor, issued, paid] of [
    ["Lakeside Dental", 18_540, -40, -12],
    ["Quayside Plumbing", 26_300, -55, -30],
  ] as const) {
    const i = await invoice({
      payee,
      amount_minor,
      issue_date: day(issued),
      due_date: day(issued + 30),
    });
    await e.post(`/api/invoices/${i.id}/pay`, { paid_on: day(paid) });
  }

  for (const s of [
    { name: "Streamly", amount_minor: 1_790, anchor_date: inMonth(0, 5) },
    { name: "Tunebox Family", amount_minor: 2_190, anchor_date: inMonth(0, 6) },
    { name: "Fjord Telecom", amount_minor: 8_900, anchor_date: inMonth(0, 3), notice_days: 60 },
    { name: "Alpine Health Insurance", amount_minor: 98_400, anchor_date: inMonth(0, 2) },
    { name: "Swim club", amount_minor: 24_000, interval: "year", anchor_date: day(50) },
    {
      name: "Car sharing",
      amount_minor: 12_900,
      interval: "year",
      anchor_date: day(85),
      notice_days: 30,
    },
    { name: "Daily Lake (newspaper)", amount_minor: 2_400, anchor_date: inMonth(0, 20) },
  ])
    await e.post("/api/subscriptions", {
      currency: "CHF",
      interval: "month",
      space: "family",
      ...s,
    });

  await e.post("/api/money/goals", {
    name: "Summer in Sardinia",
    target_minor: 600_000,
    saved_minor: 345_000,
    target_date: day(185),
    space: "family",
  });
  await e.post("/api/money/goals", {
    name: "Rainy day fund",
    target_minor: 2_500_000,
    account_id: savings.id,
    space: "mine",
  });
  await tom.api
    .post("/api/money/shared", {
      description: "Ski weekend chalet",
      amount_minor: 36_000,
      booked_on: day(-14),
      paid_by: tom.id,
      members: [emma.id, tom.id, leo.id],
    })
    .catch((x: Error) => warn(`shared expense: ${x.message}`));
  await e.put(`/api/pocket/${mia.id}/allowance`, {
    amount_minor: 1_000,
    every: "week",
    next_on: day(next(6)),
  });
  for (const [kind, amount_minor, note, on] of [
    ["gift", 2_000, "From Grandma", -20],
    ["spend", 650, "Stickers", -8],
    ["spend", 1_200, "Comic book", -3],
  ] as const)
    await e.post(`/api/pocket/${mia.id}/entries`, { kind, amount_minor, note, on_date: day(on) });
}

/** A letter to the family, on one page. */
const letter = (from: string, title: string, body: string[]) =>
  pdf([
    { text: from, size: 16, bold: true },
    { text: "The Baker family", gap: 2 },
    ...ADDRESS,
    { text: title, size: 13, bold: true, gap: 2 },
    ...body.map((text, i) => ({ text, size: 11, gap: i ? 0.3 : 1 })),
  ]);

async function documents({ emma, tom, mia }: People) {
  const folder = async (name: string, parent_id?: string) =>
    (await emma.api.post<Row>("/api/folders", { name, space: "family", parent_id })).id;
  const put = (p: Person, title: string, tags: string[], bytes: Buffer, folder_id?: string) =>
    p.api.upload(
      "/api/documents",
      { name: `${title.replace(/\W+/g, "-")}.pdf`, type: "application/pdf", bytes },
      {
        space: folder_id ? "family" : "mine",
        title,
        tags: tags.join(","),
        ...(folder_id ? { folder_id } : {}),
      },
    );
  const home = await folder("Home");
  const insurance = await folder("Insurance");
  const taxes = await folder("Taxes");
  const school = await folder("School");
  const health = await folder("Health");
  const car = await folder("Car");
  await put(
    emma,
    "Rental agreement",
    ["contract"],
    letter("Orchard Lane Homes", "Rental agreement", [
      "Property: 12 Orchard Lane, 1800 Vevey, 5 rooms, second floor",
      "Tenants: Emma and Tom Baker",
      `Monthly rent: ${chf(218_000)}`,
      `Deposit: ${chf(436_000)}`,
      "Notice period: three months, to the end of a quarter",
    ]),
    home,
  );
  await put(
    emma,
    "Washing machine warranty",
    ["warranty"],
    letter("Whitewater Appliances", "Warranty certificate", [
      "Model: WW 800, serial number 5520-1184",
      `Bought on: ${dmy(-410)}`,
      "Warranty: five years, parts and labour",
      "Keep this certificate with your receipt.",
    ]),
    home,
  );
  await put(
    emma,
    "Boiler service report",
    ["maintenance"],
    letter("Quayside Plumbing", "Boiler service report", [
      `Visit on ${dmy(-55)}`,
      "Pressure and safety valve checked, filter replaced.",
      "Next service in twelve months.",
    ]),
    home,
  );
  await put(
    emma,
    "Home insurance policy",
    ["contract", "insurance"],
    letter("Lakeside Insurance", "Home and liability insurance", [
      "Policy number: 5.881.204",
      "Contents insured up to CHF 120'000",
      "Family liability up to CHF 5'000'000",
      "Renews on 31 December. Cancel three months before.",
    ]),
    insurance,
  );
  await put(
    tom,
    "Car insurance certificate",
    ["insurance"],
    letter("Lakeside Insurance", "Car insurance", [
      "Vehicle: family estate car",
      "Cover: liability and partial comprehensive",
      "Excess: CHF 500",
    ]),
    car,
  );
  await put(
    emma,
    `Tax return ${Number(day(0).slice(0, 4)) - 1}`,
    ["tax"],
    letter("Cantonal tax office", "Tax return", [
      "Taxpayers: Emma and Tom Baker",
      "Status: received",
      "You will receive the final assessment by post.",
    ]),
    taxes,
  );
  await put(
    emma,
    "Childcare certificate",
    ["tax"],
    letter("Orchard Primary School", "Childcare costs", [
      "Child: Mia Baker",
      `Total paid for after-school care: ${chf(184_000)}`,
      "For your tax return.",
    ]),
    taxes,
  );
  await put(
    emma,
    "School term dates",
    ["school"],
    letter("Orchard Primary School", "Term dates", [
      `Parents' evening: ${dmy(13)}, 19:30`,
      `Ski camp: ${dmy(17)} to ${dmy(22)}`,
      "Lessons end at noon on the last day of term.",
    ]),
    school,
  );
  await put(
    emma,
    "Mia's vaccination record",
    ["health"],
    letter("Family Health Centre", "Vaccination record", [
      "Patient: Mia Baker",
      "All vaccinations for her age are up to date.",
    ]),
    health,
  );
  await put(
    emma,
    "Glasses prescription",
    ["health"],
    letter("Clearview Opticians", "Prescription", ["Patient: Emma Baker", "Valid for two years."]),
    health,
  );
  await put(
    emma,
    "Work contract",
    ["contract"],
    letter("Northlight Studio", "Employment contract", [
      "Employee: Emma Baker",
      "Position: designer, 80%",
      "Notice period: three months",
    ]),
  );
  await put(
    mia,
    "My talk about bees",
    [],
    pdf([
      { text: "Bees", bold: true, size: 18 },
      "by Mia Baker",
      { text: "A hive can hold 50,000 bees.", gap: 1 },
    ]),
  );
}

async function photos(people: People) {
  const { emma, tom, leo } = people;
  const ZERMATT: [number, number] = [46.0207, 7.7491];
  const VEVEY: [number, number] = [46.4628, 6.8419];
  type Shot = Parameters<typeof photo>[0];
  const upload = async (p: Person, shots: Shot[]) => {
    const ids: string[] = [];
    for (const s of shots)
      ids.push((await p.api.upload<Row>("/api/photos", photo(s), { space: "family" })).id);
    return ids;
  };
  const shot = (file: string, d: number, time: string, gps = VEVEY): Shot => ({
    file,
    day: d,
    time,
    gps,
  });
  const summer = await upload(tom, [
    shot("summer-lake-view", -160, "10:12", ZERMATT),
    shot("summer-ridge", -160, "11:47", ZERMATT),
    shot("summer-waterfall", -159, "14:05", ZERMATT),
    shot("summer-forest", -159, "16:30", ZERMATT),
    shot("summer-hike", -158, "09:20", ZERMATT),
    shot("campfire", -158, "21:40", ZERMATT),
  ]);
  const album = await tom.api.post<Row>("/api/albums", { name: "Zermatt", space: "family" });
  await tom.api.post(`/api/albums/${album.id}/photos`, { photo_ids: summer });
  await upload(emma, [
    shot("dog-blanket", -1, "08:10"),
    shot("dog-floor", -1, "18:20"),
    shot("brunch-strawberries", -6, "10:30"),
    shot("brunch-raspberries", -6, "10:31"),
    shot("brunch-yogurt", -6, "10:34"),
    shot("brunch-coffee", -6, "10:52"),
    shot("ski-camp", -14, "11:02", [46.3509, 7.1594]),
    shot("ski-village", -13, "16:45", [46.3509, 7.1594]),
    shot("lake-bench", -40, "17:15"),
    shot("lake-canal", -40, "15:02"),
  ]);
  const english: Record<string, string> = {
    Grèce: "Greece",
    Californie: "California",
    Islande: "Iceland",
    Italie: "Italy",
    Norvège: "Norway",
  };
  const past = await library(
    { users: { olivier: tom, gisele: emma, sebastien: leo }, warn },
    (name) => english[name] ?? name,
  );
  log(`${past.photos} photos of the last years, ${past.albums + 1} albums`);
}

async function everydayLists({ emma, tom, leo, mia }: People) {
  await todoList(emma, "Kitchen renovation", "family", {
    "": [
      {
        title: "Choose the dates of the works",
        who: tom,
        due: 2,
        priority: "high",
        comments: [
          [emma, "During the school holidays?"],
          [tom, "Yes, I'll ask the carpenter."],
        ],
      },
    ],
    Quotes: [
      {
        title: "Call the carpenter back",
        who: tom,
        due: 0,
        time: "14:00",
        file: ["kitchen-sizes.txt", "Door A: 60 × 72 cm\nDoor B: 45 × 72 cm\n"],
      },
      { title: "Compare the worktops", who: emma, due: 5, priority: "medium" },
      { title: "Ask for an electrician's quote", who: emma, due: -3, doneBy: emma },
    ],
    Works: [
      {
        title: "Empty the cupboards",
        who: emma,
        due: 12,
        subtasks: [
          { title: "Dishes", who: leo, doneBy: leo },
          { title: "Pantry", who: emma },
        ],
      },
      { title: "Book the skip", due: 14, priority: "low" },
    ],
  });
  await todoList(emma, "Personal", "mine", {
    "": [
      { title: "Renew the passport", due: 1, priority: "high" },
      { title: "Water the plants", due: 0, repeat: { every: 3, unit: "day", from: "done" } },
      { title: "Book the dentist", due: 3 },
      { title: "Take the books back to the library", due: 4 },
    ],
  });
  const list = async (p: Person, name: string, space: string, items: string[], done = 0) => {
    const l = await p.api.post<Row>("/api/shopping/lists", { name, space });
    for (const text of items) await p.api.post(`/api/shopping/lists/${l.id}/items`, { text });
    const all = await p.api.get<{ id: string }[]>(`/api/shopping/lists/${l.id}/items`);
    for (const i of all.slice(0, done))
      await p.api.patch(`/api/shopping/items/${i.id}`, { checked: true });
  };
  await list(
    emma,
    "Groceries",
    "family",
    [
      "Butter",
      "Coffee beans",
      "2 l milk",
      "Wholemeal bread",
      "6 eggs",
      "Apples",
      "Bananas",
      "Carrots",
      "Pasta",
      "Tomatoes",
      "Yoghurt",
      "Cheese",
      "Washing powder",
      "Dog food",
    ],
    3,
  );
  await list(tom, "Hardware shop", "family", ["LED bulbs", "Wall plugs 6 mm", "AA batteries"]);
  await list(emma, "Pharmacy", "family", ["Plasters", "Sun cream"]);
  await list(emma, "Gift ideas", "mine", ["Cookbook for Tom", "Scarf for Grandma"]);

  const chore = (title: string, repeats: string, p: Person | null, reward_minor = 0) =>
    emma.api.post<Row>("/api/chores", { title, repeats, assignee_id: p?.id ?? null, reward_minor });
  const table = await chore("Set the table", "daily", mia, 50);
  const plants = await chore("Water the plants", "weekly", mia, 200);
  await chore("Tidy your room", "weekly", mia, 300);
  await chore("Walk the dog", "daily", null);
  await chore("Take the bins out", "weekly", leo, 200);
  await chore("Vacuum the living room", "weekly", leo, 300);
  await chore("Change the sheets", "weekly", tom);
  await chore("Wash the car", "once", emma);
  for (const c of [table, plants]) await mia.api.post(`/api/chores/${c.id}/done`);
  const board = await emma.api.get<{ pending: { completion_id: string }[] }>("/api/chores");
  const first = board.pending[0];
  if (first)
    await emma.api.post(`/api/chores/completions/${first.completion_id}`, { approve: true });

  const offer = (body: object) => emma.api.post<Row>("/api/rewards", { user_id: mia.id, ...body });
  const did = (r: Row, count = 1) => mia.api.post(`/api/rewards/${r.id}/progress`, { count });
  await did(
    await offer({
      kind: "challenge",
      title: "Help Grandma in the garden",
      reward: { prize: "Ice cream in town" },
    }),
  );
  const { to_approve } = await emma.api.get<{ to_approve: Row[] }>("/api/rewards");
  for (const w of to_approve) await emma.api.post(`/api/rewards/wins/${w.id}`, { approve: true });
  const books = await offer({
    kind: "challenge",
    title: "Read 5 books",
    target: 5,
    ends_on: day(45),
    reward: { amount_minor: 1_500 },
  });
  await did(books, 3);
  await offer({
    kind: "streak",
    chore_id: table.id,
    target: 7,
    reward: { prize: "2 cinema tickets" },
  });
  await offer({
    kind: "family",
    user_id: null,
    title: "20 chores done together",
    target: 20,
    reward: { prize: "A day at the water park" },
  });
}

async function files({ emma }: People) {
  const folder = (parent: string, name: string) =>
    emma.api.post("/api/files/folders", { parent, name });
  const put = (path: string, name: string, type: string, bytes: Uint8Array | string) =>
    emma.api.upload("/api/files/upload", { name, type, bytes }, { path, relative: name });
  await folder("shared/Files", "Kitchen renovation");
  await folder("shared/Files", "Holidays");
  await folder("shared/Files", "Recipes");
  await put(
    "shared/Files/Kitchen renovation",
    "measurements.csv",
    "text/csv",
    "Wall;Width (cm)\nNorth;420\nEast;310",
  );
  await put(
    "shared/Files/Kitchen renovation",
    "quote.pdf",
    "application/pdf",
    letter("Oak & Co Kitchens", "Quote", [`Kitchen, fitted: ${chf(1_485_000)}`]),
  );
  await put(
    "shared/Files/Holidays",
    "packing-list.md",
    "text/markdown",
    "# Packing\n- Passports\n- Chargers\n",
  );
  await put("shared/Files/Recipes", "sunday-pancakes.md", "text/markdown", "# Sunday pancakes\n");
  await emma.api.post("/api/files/favorites", { path: "shared/Files/Kitchen renovation" });
}

export async function seed(opts: { apiUrl: string; seededAt: Date }) {
  setApiBase(opts.apiUrl);
  setAnchor(opts.seededAt);
  console.log("▸ The Bakers");
  const people = await household();
  for (const step of [contacts, calendar, money, documents, photos, everydayLists, files]) {
    console.log(`▸ ${step.name}`);
    await step(people);
  }
  console.log("▸ Waiting for background jobs…");
  const end = Date.now() + 15 * 60_000;
  for (;;) {
    let busy = 0;
    for (const p of Object.values(people)) {
      const jobs = await p.api.get<{ status: string }[]>("/api/activity/jobs").catch(() => []);
      busy += jobs.filter((j) => j.status === "queued" || j.status === "running").length;
    }
    if (!busy || Date.now() > end) {
      if (busy) warn(`${busy} jobs still running`);
      break;
    }
    await new Promise((r) => setTimeout(r, 2000));
  }
  console.log(`\nDemo accounts, password "${PASSWORD}":`);
  for (const p of Object.values(PEOPLE)) console.log(`  ${p.email}`);
}
