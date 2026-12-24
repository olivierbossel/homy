// Money: accounts with three months of bank statements, budget, invoices, subscriptions, goals,
// shared expenses and Fanny's pocket money. Olivier pays the family's bills.
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { type Booking, camt053 } from "../lib/camt.ts";
import { day, daysUntil, inMonth, next } from "../lib/dates.ts";

/** A Swiss IBAN with valid check digits, from a bank clearing number and an account number. */
export function iban(bank: string, account: string): string {
  const bban = bank.padStart(5, "0") + account.padStart(12, "0");
  const digits = `${bban}121700`; // "CH" → 12 17, then 00
  let rem = 0;
  for (const c of digits) rem = (rem * 10 + Number(c)) % 97;
  const check = String(98 - rem).padStart(2, "0");
  return `CH${check}${bban}`;
}

/** Small deterministic noise so amounts vary but each run gives the same data. */
function prng(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1_103_515_245 + 12_345) % 2_147_483_648;
    return s / 2_147_483_648;
  };
}

/** The family account's last three months, as the bank books them. */
function familyBookings(): Booking[] {
  const rnd = prng(42);
  const out: Booking[] = [];
  const add = (date: string, amount_minor: number, party: string, info?: string) => {
    if (daysUntil(date) < 0) out.push({ date, amount_minor, party, info });
  };
  for (let m = -3; m <= 0; m++) {
    add(inMonth(m, 1), -238_000, "Régie Galland & Cie SA", "Loyer Chemin des Vignes 12");
    add(inMonth(m, 2), -134_480, "Groupe Mutuel", "Primes LAMal famille");
    add(inMonth(m, 3), -22_490, "Swisscom (Suisse) SA", "Facture blue");
    add(inMonth(m, 5), -1_890, "Netflix International", "Abonnement");
    add(inMonth(m, 6), -2_295, "Spotify AB", "Premium Family");
    add(inMonth(m, 8), -50_000, "Olivier Bossel", "Épargne mensuelle");
    add(inMonth(m, 10), -11_870, "Vaudoise Assurances", "Assurance ménage et RC");
    add(inMonth(m, 25), 785_000, "Buzzbrothers SA", "Salaire");
    add(inMonth(m, 25), 420_000, "Commune de Pully", "Salaire Gisèle Bossel");
    add(inMonth(m, 27), -4_000, "Sébastien Bossel", "Abonnement de bus");
    for (const d of [4, 11, 18, 26]) {
      add(inMonth(m, d), -Math.round(9_000 + rnd() * 9_000), d % 2 ? "Migros Pully" : "Coop Pully");
      if (rnd() > 0.4)
        add(inMonth(m, d + 1), -Math.round(1_500 + rnd() * 2_500), "Boulangerie Durussel");
    }
    add(inMonth(m, 14), -Math.round(7_000 + rnd() * 3_000), "Shell Lutry", "Carburant");
    add(inMonth(m, 15), -Math.round(6_000 + rnd() * 8_000), "Restaurant Le Lacustre");
    add(inMonth(m, 19), -Math.round(2_000 + rnd() * 4_000), "Pharmacie Principale Pully");
    add(inMonth(m, 21), -5_600, "CFF / SBB", "Billets Lausanne-Genève");
    add(inMonth(m, 22), -Math.round(3_000 + rnd() * 6_000), "Manor Lausanne");
  }
  add(day(-5), -15_480, "Digitec Galaxus AG", "Commande 71928344");
  add(day(-9), -48_700, "Garage du Lac SA", "Service Skoda Octavia");
  return out.sort((a, b) => a.date.localeCompare(b.date));
}

export default async function money(seed: Seed) {
  const { olivier, gisele, sebastien, fanny } = seed.users;
  const o = olivier.api;

  // Accounts: the family's, and each adult's own.
  const family = await o.post<Row>("/api/accounts", {
    name: "Compte ménage",
    institution: "UBS",
    kind: "checking",
    iban: iban("243", "243123456"),
    currency: "CHF",
    space: "family",
  });
  const card = await o.post<Row>("/api/accounts", {
    name: "Visa famille",
    institution: "Cornèr Card",
    kind: "credit_card",
    currency: "CHF",
    balance_minor: -84_350,
    balance_as_of: day(-1),
    space: "family",
  });
  const savings = await o.post<Row>("/api/accounts", {
    name: "Épargne",
    institution: "Raiffeisen",
    kind: "savings",
    iban: iban("80808", "7712004"),
    currency: "CHF",
    balance_minor: 1_845_000,
    balance_as_of: day(-1),
    space: "mine",
  });
  await o.post("/api/accounts", {
    name: "Pilier 3a",
    institution: "VIAC",
    kind: "investment",
    currency: "CHF",
    balance_minor: 4_112_380,
    balance_as_of: day(-30),
    space: "mine",
  });
  const gis = await gisele.api.post<Row>("/api/accounts", {
    name: "Compte privé",
    institution: "PostFinance",
    kind: "checking",
    iban: iban("9000", "17345628"),
    currency: "CHF",
    balance_minor: 562_040,
    balance_as_of: day(-20),
    space: "mine",
  });
  const seb = await sebastien.api.post<Row>("/api/accounts", {
    name: "Compte jeune",
    institution: "BCV",
    kind: "checking",
    currency: "CHF",
    balance_minor: 31_250,
    balance_as_of: day(-10),
    space: "mine",
  });
  seed.ids.set("account:family", family.id);
  seed.ids.set("account:savings", savings.id);

  // Three months of the family account, imported from the bank's camt.053 like a member does.
  const bookings = familyBookings();
  const statement = camt053({
    iban: String(family.iban ?? iban("243", "243123456")),
    closing_minor: 1_238_455,
    closing_date: day(-1),
    bookings,
  });
  await o.upload(`/api/accounts/${family.id}/import`, {
    name: "UBS-Compte-menage-camt053.xml",
    type: "application/xml",
    bytes: statement,
  });
  seed.log(`Compte ménage: ${bookings.length} transactions from a camt.053 statement`);

  // A few by hand on the others.
  const tx = (
    api: typeof o,
    account: Row,
    booked_on: string,
    amount_minor: number,
    payee: string,
  ) => api.post("/api/transactions", { account_id: account.id, booked_on, amount_minor, payee });
  await tx(o, card, day(-12), -12_900, "Ikea Aubonne");
  await tx(o, card, day(-6), -8_450, "Zalando");
  await tx(o, card, day(-3), -24_000, "Hotel Les Sources, Les Diablerets");
  await tx(gisele.api, gis, day(-18), -6_500, "Yoga Studio Lutry");
  await tx(gisele.api, gis, day(-11), -3_480, "Payot Lausanne");
  await tx(gisele.api, gis, day(-4), -9_200, "Coiffure Élégance");
  await tx(sebastien.api, seb, day(-7), -1_800, "McDonald's Lausanne");
  await tx(sebastien.api, seb, day(-2), -6_990, "Decathlon");

  // Budget for this month on the main categories.
  const categories = await o.get<{ id: string; key: string | null }[]>("/api/categories");
  const byKey = new Map(categories.map((c) => [c.key, c.id]));
  const budget: [string, number][] = [
    ["groceries", 160_000],
    ["dining", 40_000],
    ["transport", 25_000],
    ["car", 30_000],
    ["leisure", 35_000],
    ["shopping", 50_000],
    ["health", 20_000],
    ["children", 30_000],
  ];
  for (const [key, amount_minor] of budget) {
    const cat = byKey.get(key);
    if (!cat) {
      seed.warn(`no ${key} category`);
      continue;
    }
    await o.put(`/api/budget/${cat}?space=family`, { amount_minor, rollover: key === "leisure" });
  }
  const children = byKey.get("children");
  if (children)
    await o.post("/api/budget/items?space=family", {
      name: "Camp de ski de Fanny",
      category_id: children,
      amount_minor: 18_000,
      month: inMonth(1, 1),
    });

  // Invoices waiting to be paid (more come from the fake mailbox).
  const invoice = (body: Record<string, unknown>) =>
    o.post<Row>("/api/invoices", { currency: "CHF", space: "family", ...body });
  await invoice({
    payee: "Commune de Pully",
    amount_minor: 120_000,
    issue_date: day(-20),
    due_date: day(10),
    iban: iban("767", "4501200"),
    reference: "Acompte impôts 9/12",
    notes: "Acompte mensuel ICC",
  });
  await invoice({
    payee: "Conservatoire de Lausanne",
    amount_minor: 64_000,
    issue_date: day(-30),
    due_date: day(-2),
    iban: iban("767", "9902211"),
    notes: "Écolage piano de Fanny, semestre",
  });
  const dentist = await invoice({
    payee: "Cabinet dentaire Dr Muller",
    amount_minor: 18_540,
    issue_date: day(-40),
    due_date: day(-10),
    iban: iban("767", "1188302"),
  });
  await o.post(`/api/invoices/${dentist.id}/pay`, { paid_on: day(-12) });
  await invoice({
    payee: "Garage du Lac SA",
    amount_minor: 48_700,
    issue_date: day(-9),
    due_date: day(21),
    iban: iban("767", "5520118"),
    notes: "Service 60'000 km",
  });

  // Subscriptions.
  const sub = (api: typeof o, body: Record<string, unknown>) =>
    api.post("/api/subscriptions", { currency: "CHF", interval: "month", ...body });
  await sub(o, {
    name: "Netflix",
    amount_minor: 1_890,
    anchor_date: inMonth(0, 5),
    url: "https://netflix.com",
    space: "family",
  });
  await sub(o, {
    name: "Spotify Premium Family",
    amount_minor: 2_295,
    anchor_date: inMonth(0, 6),
    space: "family",
  });
  await sub(o, {
    name: "Swisscom blue Internet & TV",
    amount_minor: 9_490,
    anchor_date: inMonth(0, 3),
    notice_days: 60,
    space: "family",
  });
  await sub(o, {
    name: "Groupe Mutuel LAMal",
    amount_minor: 134_480,
    anchor_date: inMonth(0, 2),
    space: "family",
  });
  await sub(o, {
    name: "Serafe",
    amount_minor: 33_500,
    interval: "year",
    anchor_date: day(50),
    space: "family",
  });
  await sub(o, {
    name: "Mobility Carsharing",
    amount_minor: 12_900,
    interval: "year",
    anchor_date: day(85),
    space: "family",
  });
  await sub(o, {
    name: "iCloud+ 200 Go",
    amount_minor: 300,
    anchor_date: inMonth(0, 14),
    space: "mine",
  });
  await sub(o, {
    name: "Le Temps numérique",
    amount_minor: 2_400,
    anchor_date: inMonth(0, 20),
    space: "mine",
  });
  await sub(o, {
    name: "Disney+",
    amount_minor: 1_190,
    anchor_date: inMonth(-4, 9),
    status: "cancelled",
    ends_on: inMonth(-1, 9),
    space: "family",
  });
  await sub(sebastien.api, {
    name: "Fitness Let's Go",
    amount_minor: 6_900,
    anchor_date: inMonth(0, 1),
    notice_days: 30,
    space: "mine",
  });
  await sub(gisele.api, {
    name: "Yoga Studio Lutry (10 cours)",
    amount_minor: 19_000,
    interval: "quarter",
    anchor_date: day(20),
    space: "mine",
  });

  // Goals.
  await o.post("/api/money/goals", {
    name: "Vacances d'été en Sardaigne",
    target_minor: 600_000,
    saved_minor: 245_000,
    target_date: day(185),
    space: "family",
  });
  await o.post("/api/money/goals", {
    name: "Fonds d'urgence",
    target_minor: 2_000_000,
    account_id: savings.id,
    space: "mine",
  });

  // A shared expense between the adults: Sébastien paid the ski weekend's chalet.
  await sebastien.api
    .post("/api/money/shared", {
      description: "Chalet week-end ski",
      amount_minor: 36_000,
      booked_on: day(-14),
      paid_by: sebastien.id,
      members: [olivier.id, gisele.id, sebastien.id],
    })
    .catch((e: Error) => seed.warn(`shared expense: ${e.message}`));

  // Fanny's pocket money.
  await o.put(`/api/pocket/${fanny.id}/allowance`, {
    amount_minor: 1_000,
    every: "week",
    next_on: day(next(6)),
  });
  for (const [kind, amount_minor, note, on] of [
    ["gift", 2_000, "Anniversaire de Mamie", -20],
    ["spend", 650, "Stickers et bonbons", -8],
    ["spend", 1_200, "Livre: Le Journal de Gurty", -3],
  ] as const)
    await o
      .post(`/api/pocket/${fanny.id}/entries`, { kind, amount_minor, note, on_date: day(on) })
      .catch((e: Error) => seed.warn(`pocket entry: ${e.message}`));
  seed.log("6 accounts, budget, 4 invoices, 11 subscriptions, 2 goals, pocket money");
}
