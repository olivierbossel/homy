// `pnpm gen:api`: the TypeScript client, from the server's routes. The server is the build that every
// checkout shares (server-binary.mjs): with the same `server/`, nothing is compiled.
import { execFileSync } from "node:child_process";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { serverBinary } from "./server-binary.mjs";

const client = join(dirname(fileURLToPath(import.meta.url)), "..", "packages", "api-client");
const file = join(client, "openapi.json");

const spec = execFileSync(serverBinary(), ["openapi"], { cwd: client, maxBuffer: 1 << 28 });
JSON.parse(spec); // never half a file
if (!spec.equals(readFileSync(file))) {
  writeFileSync(`${file}.new`, spec);
  renameSync(`${file}.new`, file);
}
execFileSync("pnpm", ["exec", "openapi-typescript", "openapi.json", "-o", "src/schema.d.ts"], {
  cwd: client,
  stdio: "inherit",
  shell: process.platform === "win32",
});
