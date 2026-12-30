// Added apps: Meter readings, with the family's meters and one that Olivier keeps for himself.
import type { Seed } from "../context.ts";
import { client } from "../lib/api.ts";
import { day } from "../lib/dates.ts";

const APP = "/api/external-apps/homy.meters";
const PERMISSIONS = ["todo:read", "todo:write"];

/** Meter, space, and its readings: days ago and value. */
const METERS: [string, string | undefined, [number, number][]][] = [
  [
    "Électricité",
    "family",
    [
      [92, 48210],
      [61, 48655],
      [31, 49140],
      [1, 49702],
    ],
  ],
  [
    "Eau",
    "family",
    [
      [92, 1204.2],
      [31, 1231.7],
      [1, 1245.1],
    ],
  ],
  [
    "Borne de recharge",
    undefined,
    [
      [31, 812.4],
      [1, 903.8],
    ],
  ],
];

export default async function external(seed: Seed) {
  const { olivier } = seed.users;
  await olivier.api.put(APP, { permissions: PERMISSIONS });
  // The records are written the way the open app writes them, with its own token.
  const { token } = await olivier.api.post<{ id: string; token: string }>(`${APP}/open`);
  const app = client(token);
  for (const [meter, space, readings] of METERS)
    for (const [ago, value] of readings)
      await app.post("/api/ext/v1/records/readings", {
        data: { meter, value, read_on: day(-ago) },
        space,
      });
}
