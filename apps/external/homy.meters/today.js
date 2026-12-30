import { onChange, ready, records } from "./homy.js";

/** What the card has room for. */
const METERS = 3;

const WORDS = {
  en: { none: "No reading yet.", failed: "The readings can't be shown." },
  fr: { none: "Aucun relevé.", failed: "Les relevés ne peuvent pas être affichés." },
};

const home = await ready;
const t = WORDS[home.language] ?? WORDS.en;
const number = new Intl.NumberFormat(home.language, { maximumFractionDigits: 3 });
const day = new Intl.DateTimeFormat(home.language, { dateStyle: "medium", timeZone: "UTC" });
const place = document.querySelector("#latest");

const make = (tag, text) => Object.assign(document.createElement(tag), { textContent: text });

/** The newest reading of each meter, the latest read first. */
async function show() {
  try {
    const { records: all } = await records.list("readings", { sort: "-read_on", limit: 200 });
    const latest = [...Map.groupBy(all, (r) => r.data.meter).values()].slice(0, METERS);
    if (latest.length === 0) return place.replaceChildren(make("p", t.none));
    const list = make("ul", "");
    for (const [{ data }] of latest) {
      const row = make("li", "");
      row.append(
        make("span", data.meter),
        make("strong", number.format(data.value)),
        make("span", day.format(new Date(data.read_on))),
      );
      list.append(row);
    }
    place.replaceChildren(list);
  } catch {
    place.replaceChildren(make("p", t.failed));
  }
}

onChange(show);
await show();
document.body.hidden = false;
