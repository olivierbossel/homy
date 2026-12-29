import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { expect, it } from "vitest";

const APPS = join(import.meta.dirname, "../../../..");

/** Every component of Homy and of Homy Server. */
const files = ["homy/src", "server/src"].flatMap((dir) =>
  readdirSync(join(APPS, dir), { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".tsx"))
    .map((f) => join(APPS, dir, f)),
);

// DESIGN.md → Field labels. A name styled by hand stays behind when the style of labels changes.
it("fields and groups are named with Label and Legend", () => {
  const byHand = files
    .filter((f) => !f.endsWith("ui/label.tsx"))
    .flatMap((f) =>
      [
        ...readFileSync(f, "utf8").matchAll(
          /<(?:label|legend)\b[^>]*className="[^"]*\bfont-medium\b(?![^"]*text-muted-foreground)[^"]*"/g,
        ),
      ].map((m) => `${relative(APPS, f)}: ${m[0].replace(/\s+/g, " ")}`),
    );
  expect(files.length).toBeGreaterThan(100);
  expect(byHand).toEqual([]);
});
