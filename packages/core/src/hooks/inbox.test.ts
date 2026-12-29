import { describe, expect, it } from "vitest";
import { type InboxItem, inboxDetails, inboxPlace } from "./inbox";

const on = { money: true, photos: true, documents: true };
const read = (kind: string, amount = 0): Pick<InboxItem, "extraction" | "edits"> => ({
  extraction: {
    kind,
    title: " Swisscom ",
    date: "2026-12-01",
    tags: ["telecom"],
    money: { payee: "Swisscom", amount, currency: "CHF" },
  } as InboxItem["extraction"],
  edits: null,
});

describe("inboxDetails", () => {
  it("shows what was read, and what the member changed over it", () => {
    const d = inboxDetails(read("invoice", 84.5));
    expect(d).toMatchObject({ title: "Swisscom", kind: "invoice", amountMinor: 8450 });
    const changed = inboxDetails({
      ...read("invoice", 84.5),
      edits: { title: "Phone", kind: "contract", tags: [], amount_minor: 100 },
    });
    expect(changed).toMatchObject({
      title: "Phone",
      kind: "contract",
      tags: [],
      amountMinor: 100,
      date: "2026-12-01",
    });
  });
  it("knows nothing of a file that wasn't recognized", () => {
    const d = inboxDetails({ extraction: null, edits: null });
    expect(d).toMatchObject({ title: "", kind: "other", amountMinor: null });
  });
  it("counts yen without decimals", () => {
    const item = read("invoice", 500);
    if (item.extraction?.money) item.extraction.money.currency = "JPY";
    expect(inboxDetails(item).amountMinor).toBe(500);
  });
});

describe("inboxPlace", () => {
  it("sends each file where it belongs", () => {
    expect(inboxPlace(inboxDetails(read("invoice", 5)), false, on)).toBe("invoice");
    expect(inboxPlace(inboxDetails(read("invoice")), false, on)).toBe("document");
    expect(inboxPlace(inboxDetails(read("receipt", 5)), true, on)).toBe("document");
    expect(inboxPlace(inboxDetails(read("photo")), true, on)).toBe("photo");
    expect(inboxPlace(inboxDetails(read("photo")), false, on)).toBe("document");
  });
  it("takes a picture that couldn't be read for a photo", () => {
    const unread = { extraction: null, edits: null };
    expect(inboxPlace(inboxDetails({ ...unread, mime: "image/png" }), true, on)).toBe("photo");
    expect(inboxPlace(inboxDetails({ ...unread, mime: "application/pdf" }), false, on)).toBe(
      "document",
    );
  });
  it("goes around the apps that are off", () => {
    const bill = inboxDetails(read("invoice", 5));
    expect(inboxPlace(bill, false, { ...on, money: false })).toBe("document");
    expect(inboxPlace(bill, false, { ...on, money: false, documents: false })).toBeNull();
  });
});
