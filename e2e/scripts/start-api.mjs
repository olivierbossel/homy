// Starts a Homy API for end-to-end tests on its own database (`homy_e2e`), created if missing.
// Reads DATABASE_URL from the repository's .env, like `pnpm server`.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const env = { ...process.env };
const envFile = join(root, ".env");
if (existsSync(envFile)) {
  for (const line of readFileSync(envFile, "utf8").split("\n")) {
    const m = line.match(/^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.*)\s*$/);
    if (m && env[m[1]] === undefined) env[m[1]] = m[2].replace(/^["']|["']$/g, "");
  }
}
if (!env.DATABASE_URL && !process.env.E2E_DATABASE_URL)
  throw new Error("DATABASE_URL is not set (see .env.example)");
// CI passes its own database; locally we create `homy_e2e` in the compose Postgres.
const own = process.env.E2E_DATABASE_URL;
const url = new URL(own ?? env.DATABASE_URL);
const db = "homy_e2e";
if (!own) url.pathname = `/${db}`;

if (!own)
  try {
    execFileSync(
      "docker",
      [
        "compose",
        "exec",
        "-T",
        "db",
        "psql",
        "-U",
        url.username,
        "-d",
        "postgres",
        "-tc",
        `SELECT 1 FROM pg_database WHERE datname = '${db}'`,
      ],
      { cwd: root, stdio: ["ignore", "pipe", "inherit"] },
    )
      .toString()
      .trim() === "1" ||
      execFileSync(
        "docker",
        [
          "compose",
          "exec",
          "-T",
          "db",
          "psql",
          "-U",
          url.username,
          "-d",
          "postgres",
          "-c",
          `CREATE DATABASE ${db}`,
        ],
        { cwd: root, stdio: "inherit" },
      );
  } catch (e) {
    console.error("Could not create the e2e database. Is `docker compose up -d db` running?");
    throw e;
  }

const child = spawn(
  "cargo",
  ["run", "-q", "--manifest-path", join(root, "server", "Cargo.toml"), "-p", "homy-api"],
  {
    cwd: root,
    stdio: "inherit",
    env: {
      ...env,
      DATABASE_URL: url.toString(),
      HOMY_BIND: `127.0.0.1:${process.env.E2E_API_PORT ?? "8790"}`,
      HOMY_DATA_DIR: join(root, "e2e", ".data"),
      HOMY_ALLOWED_ORIGINS: process.env.E2E_APP_URL ?? "http://localhost:7420",
      HOMY_ALLOW_SIGNUP: "true",
      HOMY_AI_PROVIDER: "off",
      RUST_LOG: "warn",
    },
  },
);
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
child.on("exit", (code) => process.exit(code ?? 0));
