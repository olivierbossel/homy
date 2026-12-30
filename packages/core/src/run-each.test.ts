import { expect, it } from "vitest";
import { runEach } from "./run-each";

it("runs the rows in turn and goes on after a failure", async () => {
  const log: string[] = [];
  const r = await runEach(["a", "b", "c"], async (row) => {
    log.push(`${row} starts`);
    await Promise.resolve();
    if (row === "b") throw new Error("no b");
    log.push(`${row} ends`);
    return row.toUpperCase();
  });
  expect(log).toEqual(["a starts", "a ends", "b starts", "c starts", "c ends"]);
  expect(r.done).toEqual([
    { row: "a", result: "A" },
    { row: "c", result: "C" },
  ]);
  expect(r.failed).toEqual([{ row: "b", error: new Error("no b") }]);
});
