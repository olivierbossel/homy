import { describe, expect, it } from "vitest";
import { isEmailAddress, splitAddresses } from "./share";

describe("splitAddresses", () => {
  it("takes addresses however they are separated, each once", () => {
    expect(
      splitAddresses("ana@example.com, leo@example.com;ANA@example.com\nmia@example.org "),
    ).toEqual({ valid: ["ana@example.com", "leo@example.com", "mia@example.org"], rest: "" });
  });
  it("takes the address of a name pasted from a mail app", () => {
    expect(splitAddresses("Ana Bell <ana@example.com>, leo@example.com")).toEqual({
      valid: ["ana@example.com", "leo@example.com"],
      rest: "",
    });
  });
  it("leaves what isn't an address", () => {
    expect(splitAddresses("ana@example.com leo@")).toEqual({
      valid: ["ana@example.com"],
      rest: "leo@",
    });
    expect(splitAddresses("  ")).toEqual({ valid: [], rest: "" });
  });
});

describe("isEmailAddress", () => {
  it("wants a name, an @ and a domain", () => {
    expect(isEmailAddress("ana@example.com")).toBe(true);
    for (const no of ["ana", "ana@", "ana@example", "a b@example.com", "<ana@example.com>"])
      expect(isEmailAddress(no)).toBe(false);
  });
});
