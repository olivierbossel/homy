// The page inside an installed app (apps/homy/src-tauri/src/driver.rs), used by what a person sees:
// the names of its buttons and fields.
import { setTimeout as sleep } from "node:timers/promises";

/** Runs in the page. `do` finds an element by role and name, then acts on it. */
const inPage = (step) => `(() => { try {
  const step = ${JSON.stringify(step)};
  const seen = (e) => { const b = e.getBoundingClientRect(); return b.width > 1 && b.height > 1 && getComputedStyle(e).visibility !== "hidden" && !e.closest("[inert],[aria-hidden=true]"); };
  const name = (e) => (e.getAttribute("aria-label") || (e.labels && e.labels[0] ? e.labels[0].textContent : e.textContent) || "").replace(/\\s+/g, " ").trim();
  const kinds = { button: "button,[role=button],a[href]", field: "input,textarea", heading: "h1,h2,h3", text: "body *" };
  const found = [...document.querySelectorAll(kinds[step.kind])].filter((e) => seen(e) && (step.exact ? name(e) === step.name : name(e).startsWith(step.name)));
  const e = step.kind === "text" ? found.pop() : found[0];
  if (!e) return "missing";
  if (step.do === "click") { if (e.disabled) return "disabled"; e.scrollIntoView({ block: "center" }); e.click(); }
  if (step.do === "fill") {
    e.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, step.value);
    e.dispatchEvent(new Event("input", { bubbles: true }));
    e.dispatchEvent(new Event("change", { bubbles: true }));
  }
  return "done";
} catch (e) { return "error: " + e; } })()`;

export class Page {
  constructor(port) {
    this.url = `http://127.0.0.1:${port}/`;
  }

  async evaluate(script) {
    const r = await fetch(this.url, { method: "POST", body: script });
    if (!r.ok) throw new Error(`the page did not answer (${r.status})`);
    return r.json();
  }

  /** Tries until it can, as a person would wait. */
  async step(step, seconds = 30) {
    let last = "";
    for (const end = Date.now() + seconds * 1000; Date.now() < end; await sleep(300)) {
      last = await this.evaluate(inPage(step)).catch((e) => String(e));
      if (last === "done") return console.log(`  ${step.do} ${step.kind} "${step.name}"`);
    }
    const text = await this.evaluate("document.body.innerText").catch(String);
    throw new Error(`${step.do} ${step.kind} "${step.name}": ${last}\nThe page says:\n${text}`);
  }

  click = (name) => this.step({ do: "click", kind: "button", name });
  fill = (name, value) => this.step({ do: "fill", kind: "field", name, value });
  sees = (name, kind = "heading", seconds) => this.step({ do: "see", kind, name }, seconds);
}
