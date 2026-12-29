import { describe, expect, it } from "vitest";
import {
  contactShareUrl,
  findSharedContacts,
  type SharedContact,
  sharedContactsUrl,
} from "./contacts-links";

const contact = (over: Partial<SharedContact>) =>
  ({
    id: "1",
    address_book_id: "a",
    name: "",
    nickname: "",
    organization: "",
    job_title: "",
    emails: [],
    phones: [],
    ...over,
  }) as SharedContact;

describe("links to address books", () => {
  it("open at the public address, else where the app is", () => {
    expect(contactShareUrl({ url: "https://h.ch/c/x", token: "x" }, "http://a")).toBe(
      "https://h.ch/c/x",
    );
    expect(contactShareUrl({ url: null, token: "x" }, "http://a/")).toBe("http://a/c/x");
  });

  it("carry the grant to the API", () => {
    expect(sharedContactsUrl("http://a/", "x", "contacts.vcf", { grant: "g", contact: "1" })).toBe(
      "http://a/api/c/x/contacts.vcf?grant=g&contact=1",
    );
    expect(sharedContactsUrl("", "x", "", { grant: null })).toBe("/api/c/x");
  });

  it("find contacts without accents, by phone and by book", () => {
    const list = [
      contact({ id: "1", name: "Léa Morel", phones: [{ label: "", value: "+41 79 000 11 22" }] }),
      contact({ id: "2", name: "Paul", organization: "Garage", address_book_id: "b" }),
    ];
    const ids = (q: string, book: string | null = null) =>
      findSharedContacts(list, q, book).map((c) => c.id);
    expect(ids("lea")).toEqual(["1"]);
    expect(ids("079 000")).toEqual([]);
    expect(ids("79 00011")).toEqual(["1"]);
    expect(ids("garage")).toEqual(["2"]);
    expect(ids("", "b")).toEqual(["2"]);
  });
});
