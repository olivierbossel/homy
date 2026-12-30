import { expect, it } from "vitest";
import { linkCan } from "./link-can";

it.each([
  ["active", ["copy", "change", "stop"]],
  ["pending", ["change", "stop", "decide"]],
  ["expired", ["change", "forget"]],
  ["revoked", ["forget"]],
  ["refused", ["forget"]],
  ["gone", ["forget"]],
])("what a link that is %s allows", (status, allowed) => {
  const can = linkCan({ status } as Parameters<typeof linkCan>[0]);
  expect(Object.keys(can).filter((k) => can[k as keyof typeof can])).toEqual(allowed);
});
