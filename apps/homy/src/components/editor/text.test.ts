import { describe, expect, it } from "vitest";
import { decodeText, encodeText } from "./text";

const bytes = (s: string) => new TextEncoder().encode(s).buffer as ArrayBuffer;

describe("text files", () => {
  it("are written back the way they were", async () => {
    for (const raw of ["a\nb\n", "a\r\nb\r\n", "\uFEFFé;ü\r\n", "", "no end"]) {
      const f = decodeText(bytes(raw));
      expect(f).not.toBeNull();
      if (f) expect(await encodeText(f, "text/plain").arrayBuffer()).toEqual(bytes(raw));
    }
  });

  it("aren't edited when they aren't UTF-8", () => {
    expect(decodeText(new Uint8Array([0x63, 0x61, 0x66, 0xe9]).buffer)).toBeNull();
    expect(decodeText(new Uint8Array([1, 0, 2]).buffer)).toBeNull();
  });
});
