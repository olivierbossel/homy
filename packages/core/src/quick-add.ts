/** One line that says what to add: "add milk", "dentist Tuesday 14:00", "ajoute du lait". */

export type QuickAdd =
  | { kind: "shopping"; text: string }
  | {
      kind: "event";
      title: string;
      start: Date;
      end: Date;
      allDay: boolean;
      /** Said with a time or a day near today, so hardly a search. A lone date may be one. */
      sure: boolean;
    };

/** Lower case, no accents, and the same length, so places in it are places in the text. */
const plain = (s: string) =>
  s
    .replace(/[\s\S]/g, (c) => (c.normalize("NFD")[0] ?? c).toLowerCase()[0] ?? c)
    .replace(/’/g, "'");

const WEEKDAYS: Record<string, number> = {
  sunday: 0,
  dimanche: 0,
  monday: 1,
  lundi: 1,
  tuesday: 2,
  mardi: 2,
  wednesday: 3,
  mercredi: 3,
  thursday: 4,
  jeudi: 4,
  friday: 5,
  vendredi: 5,
  saturday: 6,
  samedi: 6,
};
const MONTHS: Record<string, number> = Object.fromEntries(
  [
    "january jan janvier janv",
    "february feb fevrier fevr",
    "march mar mars",
    "april apr avril avr",
    "may mai",
    "june jun juin",
    "july jul juillet juil",
    "august aug aout",
    "september sept sep septembre",
    "october oct octobre",
    "november nov novembre",
    "december dec decembre",
  ].flatMap((names, i) => names.split(" ").map((n) => [n, i])),
);
const oneOf = (names: Record<string, number>) =>
  Object.keys(names)
    .sort((a, b) => b.length - a.length)
    .join("|");
const DAY_NAME = oneOf(WEEKDAYS);
const MONTH_NAME = oneOf(MONTHS);

/** The start and end of words, for letters without accents. */
const word = (body: string) => new RegExp(`(?<![\\p{L}\\p{N}])(?:${body})(?![\\p{L}\\p{N}])`, "u");

const ON = "(?:on |le |ce |this )?";
const AT = "(?:at |a |vers |around |@ ?)?";
/** A time of day: 14:00, 14h, 14h30, 2pm, 2:30 pm, noon. Groups: hour, minutes, am/pm, noon. */
const clock = (n: string) =>
  `(?:(?<h${n}>\\d{1,2})(?:(?::|h)(?<m${n}>[0-5]\\d)|h|(?= ?[ap]m))(?: ?(?<p${n}>[ap]m))?|(?<noon${n}>noon|midday|midi))`;
/** The same after "from … to" or "at", where a number alone is an hour. */
const loose = (n: string) => clock(n).replace("|h|(?= ?[ap]m))", "|h|)");

const RANGE = word(`(?:from |de )?${clock("1")} ?(?:-|–|to|until|till|a|jusqu'a) ?${loose("2")}`);
const FROM_TO = word(`(?:from|de) ${loose("1")} (?:to|until|a) ${loose("2")}`);
const TIME = word(`${AT}${clock("1")}`);
const AT_HOUR = word(`at ${loose("1")}`);
const LENGTH = word(
  "(?:for|pendant|pour|duree) (?:(?<hours>\\d{1,2}) ?(?:hours?|heures?|h|hrs?)(?: ?(?<extra>[0-5]\\d)(?: ?min)?)?|(?<minutes>\\d{1,3}) ?(?:minutes?|mins?|m)|(?<one>an hour|une heure))",
);

type Groups = Record<string, string | undefined>;

/** Minutes since midnight, or null for an hour that doesn't exist. */
function minutesOf(g: Groups, n: string): number | null {
  if (g[`noon${n}`]) return 12 * 60;
  let h = Number(g[`h${n}`]);
  const m = Number(g[`m${n}`] ?? 0);
  const half = g[`p${n}`];
  if (half) {
    if (h < 1 || h > 12) return null;
    h = (h % 12) + (half === "pm" ? 12 : 0);
  }
  return h > 23 ? null : h * 60 + m;
}

const dayAfter = (d: Date, days: number) =>
  new Date(d.getFullYear(), d.getMonth(), d.getDate() + days);

/** A calendar day, or null when there is none (31 February). */
function dayOf(year: number, month: number, day: number): Date | null {
  const d = new Date(year, month, day);
  return d.getMonth() === month && d.getDate() === day ? d : null;
}

/** The next time that day comes, this year or the next. */
function nextDay(today: Date, month: number, day: number): Date | null {
  const d = dayOf(today.getFullYear(), month, day);
  return d && d < today ? dayOf(today.getFullYear() + 1, month, day) : d;
}

const fullYear = (y: string) => (y.length === 2 ? 2000 + Number(y) : Number(y));

interface DayRule {
  find: RegExp;
  day: (g: Groups, today: Date) => Date | null;
  /** Near today: said about something to plan, not to find. */
  near?: boolean;
  /** The day may also be today, when its time is still to come. */
  week?: boolean;
}

const DAYS: DayRule[] = [
  {
    find: word("(?:the )?day after tomorrow|apres[- ]demain"),
    near: true,
    day: (_, today) => dayAfter(today, 2),
  },
  { find: word("tomorrow|demain"), near: true, day: (_, today) => dayAfter(today, 1) },
  {
    find: word("today|tonight|aujourd'hui|ce soir"),
    near: true,
    day: (_, today) => today,
  },
  {
    find: word("(?:in|dans) (?<n>\\d{1,3}) (?<unit>days?|jours?|weeks?|semaines?)"),
    near: true,
    day: (g, today) => dayAfter(today, Number(g.n) * (/^[ws]/.test(g.unit ?? "") ? 7 : 1)),
  },
  {
    find: word("(?:on )?(?<y>20\\d\\d)-(?<m>\\d\\d)-(?<d>\\d\\d)"),
    day: (g) => dayOf(Number(g.y), Number(g.m) - 1, Number(g.d)),
  },
  {
    find: word(
      `${ON}(?:(?:${DAY_NAME}),? )?(?:the )?(?<d>\\d{1,2})(?:st|nd|rd|th|er)? (?:of )?(?<month>${MONTH_NAME})\\.?(?:,? (?<y>20\\d\\d))?`,
    ),
    day: (g, today) => named(g, today),
  },
  {
    find: word(
      `${ON}(?:(?:${DAY_NAME}),? )?(?<month>${MONTH_NAME})\\.? (?<d>\\d{1,2})(?:st|nd|rd|th)?(?!:|h|\\d)(?:,? (?<y>20\\d\\d))?`,
    ),
    day: (g, today) => named(g, today),
  },
  {
    // Day first, as in Europe.
    find: word(`${ON}(?<d>\\d{1,2})(?:/|\\.)(?<m>\\d{1,2})(?:(?:/|\\.)(?<y>20\\d\\d|\\d\\d)|\\.)?`),
    day: (g, today) =>
      g.y
        ? dayOf(fullYear(g.y), Number(g.m) - 1, Number(g.d))
        : nextDay(today, Number(g.m) - 1, Number(g.d)),
  },
  {
    find: word(`${ON}(?<next>next )?(?<name>${DAY_NAME})(?<after> prochain)?`),
    near: true,
    week: true,
    day: (g, today) => {
      const ahead = ((WEEKDAYS[g.name ?? ""] ?? 0) - today.getDay() + 7) % 7;
      return dayAfter(today, ahead === 0 && (g.next || g.after) ? 7 : ahead);
    },
  },
];

function named(g: Groups, today: Date): Date | null {
  const month = MONTHS[g.month ?? ""] ?? 0;
  return g.y ? dayOf(Number(g.y), month, Number(g.d)) : nextDay(today, month, Number(g.d));
}

const ADD = /^(?:add|buy|ajoute[rz]?|achete[rz]?) +/;
const NEW_EVENT =
  /^(?:(?:add|new|create) (?:an? )?event|(?:ajouter|nouvel|creer) (?:un )?evenement) *:? */;
const TO_LIST =
  / +(?:to|on|a|sur|dans) (?:the |my |la |ma )?(?:shopping |grocery )?(?:list|liste)(?: (?:de|des) (?:courses|commissions))?$/;
const ARTICLE = /^(?:some |du |de la |de l'|des )/;

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/**
 * What a line asks to add, in English or French, or null when it isn't clear. A line with a day or
 * a time is an event; "add …" without one is for the shopping list.
 */
export function parseQuickAdd(line: string, now = new Date()): QuickAdd | null {
  let text = line.normalize("NFC").replace(/\s+/g, " ").trim();
  let low = plain(text);
  const drop = (find: RegExp): Groups | null => {
    const m = find.exec(low);
    if (!m) return null;
    const cut = (s: string) => `${s.slice(0, m.index)} ${s.slice(m.index + m[0].length)}`;
    text = cut(text);
    low = cut(low);
    return m.groups ?? {};
  };

  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const asEvent = !!drop(NEW_EVENT);
  const asked = !asEvent && ADD.test(low);

  let day: Date | null = null;
  let rule: DayRule | undefined;
  for (const r of DAYS) {
    const g = drop(r.find);
    if (!g) continue;
    day = r.day(g, today);
    if (!day) return null;
    rule = r;
    break;
  }

  let from: number | null = null;
  let to: number | null = null;
  const range = drop(RANGE) ?? drop(FROM_TO);
  if (range) {
    from = minutesOf(range, "1");
    to = minutesOf(range, "2");
    if (from === null || to === null) return null;
    // "2-3pm": both in the afternoon.
    if (to <= from) to += 24 * 60;
  } else {
    const length = drop(LENGTH);
    const time = drop(TIME) ?? (day ? drop(AT_HOUR) : null);
    if (time) {
      from = minutesOf(time, "1");
      if (from === null) return null;
    }
    if (from !== null && length)
      to =
        from +
        (length.one
          ? 60
          : length.minutes
            ? Number(length.minutes)
            : Number(length.hours) * 60 + Number(length.extra ?? 0));
  }

  if (!day && from === null) {
    if (!asked) return null;
    drop(ADD);
    text = text.trim();
    low = low.trim();
    drop(TO_LIST);
    text = text.trim();
    low = low.trim();
    drop(ARTICLE);
    text = text.trim();
    return text ? { kind: "shopping", text } : null;
  }

  if (asked) drop(ADD);
  const title = text
    .replace(/\s+/g, " ")
    .replace(/^[\s,;:–-]+|[\s,;:–-]+$/g, "")
    .trim();
  if (!title) return null;

  const at = (d: Date, minutes: number) =>
    new Date(d.getFullYear(), d.getMonth(), d.getDate(), 0, minutes);
  const allDay = from === null;
  if (from !== null) {
    if (!day) day = at(today, from) > now ? today : dayAfter(today, 1);
    // "Tuesday 9:00", said on a Tuesday at noon, is the next one.
    else if (rule?.week && day.getTime() === today.getTime() && at(day, from) <= now)
      day = dayAfter(day, 7);
  }
  const base = day ?? today;
  return {
    kind: "event",
    title: capital(title),
    start: from === null ? base : at(base, from),
    end: from === null ? dayAfter(base, 1) : at(base, to ?? from + 60),
    allDay,
    sure: asEvent || asked || from !== null || !!rule?.near,
  };
}
