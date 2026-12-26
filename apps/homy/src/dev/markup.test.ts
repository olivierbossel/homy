import { describe, expect, it } from "vitest";
import { pieces, plain } from "./markup";

describe("Telegram markup", () => {
  it("reads marks, links and entities", () => {
    expect(
      pieces({ format: "html", text: 'Due <b>today</b> &amp; <a href="https://x.ch">here</a>' }),
    ).toEqual([
      { text: "Due ", marks: [] },
      { text: "today", marks: ["bold"] },
      { text: " & ", marks: [] },
      { text: "here", marks: [], href: "https://x.ch" },
    ]);
  });
  it("keeps unknown tags as text and refuses script links", () => {
    expect(plain({ format: "html", text: "<img src=x>" })).toBe("<img src=x>");
    expect(pieces({ format: "html", text: '<a href="javascript:alert(1)">x</a>' })).toEqual([
      { text: "x", marks: [] },
    ]);
  });
});

describe("WhatsApp markup", () => {
  it("reads bold and italic, not a lone star or snake_case", () => {
    expect(pieces({ format: "whatsapp", text: "*Milk* is _here_" })).toEqual([
      { text: "Milk", marks: ["bold"] },
      { text: " is ", marks: [] },
      { text: "here", marks: ["italic"] },
    ]);
    expect(pieces({ format: "whatsapp", text: "2 * 3 and a_b_c" })).toEqual([
      { text: "2 * 3 and a_b_c", marks: [] },
    ]);
  });
});
