import { describe, expect, it } from "vitest";
import { seal } from "./sealed-page";

describe("the preview of a page", () => {
  it("has its policy before anything the file says", () => {
    expect(seal("<script>x</script>")).toMatch(/^<meta http-equiv="Content-Security-Policy"/);
    expect(seal("\n<!DOCTYPE html><html>")).toMatch(/^\n<!DOCTYPE html><meta .*><html>$/);
  });
});
