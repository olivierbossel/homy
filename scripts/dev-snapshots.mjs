// Snapshots of the development data: a copy of the dev database and of `data-dev/`, saved and
// restored from the app's Dev button. `pnpm dev:seed` saves one named "seeded".
import {
  constants,
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, join } from "node:path";
import pg from "pg";

const NAME = /^[a-z0-9][a-z0-9_]{0,29}$/;
const META = "snapshot.json";

const fail = (status, message) => Object.assign(new Error(message), { status });

/** The database holding snapshot `name` of `db`; refuses anything that isn't a plain name. */
export function snapshotDatabase(db, name) {
  if (typeof name !== "string" || !NAME.test(name))
    throw fail(400, "A snapshot's name has only a-z, 0-9 and _ (30 characters at most)");
  return `${db}_snap_${name}`;
}

/**
 * `url` is the dev database's, `dir` where the files go. `api` stops and starts the server
 * around each copy (`start` resolves once it answers); `flush` writes the fakes' state to
 * `dataDir`, `reload` reads it back.
 */
export function createSnapshots({ url, dataDir, dir, api, flush, reload }) {
  const db = url.pathname.slice(1);
  if (!/^homy_dev(_[a-z0-9_]+)?$/.test(db)) throw new Error(`refusing to snapshot ${db}`);
  let busy = false;

  /** Runs SQL next to the dev database. Names in it come from `snapshotDatabase`. */
  async function sql(...statements) {
    const admin = new URL(url);
    admin.pathname = "/postgres";
    const client = new pg.Client({ connectionString: admin.toString() });
    await client.connect();
    try {
      for (const s of statements) await client.query(s);
    } finally {
      await client.end();
    }
  }
  /** Copies database `from` as `to`, replacing it. Postgres needs `from` to have no connections. */
  const copyDatabase = (from, to) =>
    sql(
      `SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${from}'`,
      `DROP DATABASE IF EXISTS "${to}" WITH (FORCE)`,
      `CREATE DATABASE "${to}" TEMPLATE "${from}"`,
    );
  const copyFiles = (from, to) => {
    rmSync(to, { recursive: true, force: true });
    cpSync(from, to, {
      recursive: true,
      // A clone where the file system can: instant, and no space until a file changes.
      mode: constants.COPYFILE_FICLONE,
      preserveTimestamps: true,
      filter: (f) => ![META, "server.pid"].includes(basename(f)),
    });
  };
  const exists = (name) => existsSync(join(dir, name, META));

  async function exclusive(work) {
    if (busy) throw fail(409, "Another snapshot is being saved or restored");
    busy = true;
    try {
      return await work();
    } finally {
      busy = false;
    }
  }

  return {
    get busy() {
      return busy;
    },
    list() {
      if (!existsSync(dir)) return [];
      return readdirSync(dir)
        .filter(exists)
        .map((name) => ({ name, at: JSON.parse(readFileSync(join(dir, name, META), "utf8")).at }))
        .sort((a, b) => b.at.localeCompare(a.at));
    },
    save: (name, { replace = false } = {}) =>
      exclusive(async () => {
        const copy = snapshotDatabase(db, name);
        if (exists(name) && !replace) throw fail(409, `There is already a snapshot named ${name}`);
        await api.stop();
        try {
          flush();
          // Listed only once complete: the last file written is what `list` looks for.
          rmSync(join(dir, name, META), { force: true });
          await copyDatabase(db, copy);
          mkdirSync(dir, { recursive: true });
          copyFiles(dataDir, join(dir, name));
          writeFileSync(join(dir, name, META), JSON.stringify({ at: new Date().toISOString() }));
        } finally {
          await api.start();
        }
      }),
    restore: (name) =>
      exclusive(async () => {
        const copy = snapshotDatabase(db, name);
        if (!exists(name)) throw fail(404, `No snapshot named ${name}`);
        // Both copies first: until they are complete, the current data stays as it is.
        const files = `${dataDir}.restoring`;
        await copyDatabase(copy, `${db}_restoring`);
        copyFiles(join(dir, name), files);
        await api.stop();
        try {
          await sql(
            `DROP DATABASE IF EXISTS "${db}" WITH (FORCE)`,
            `ALTER DATABASE "${db}_restoring" RENAME TO "${db}"`,
          );
          rmSync(dataDir, { recursive: true, force: true });
          renameSync(files, dataDir);
          await reload();
        } finally {
          await api.start();
        }
      }),
    remove: (name) =>
      exclusive(async () => {
        const copy = snapshotDatabase(db, name);
        if (!exists(name)) throw fail(404, `No snapshot named ${name}`);
        await sql(`DROP DATABASE IF EXISTS "${copy}" WITH (FORCE)`);
        rmSync(join(dir, name), { recursive: true, force: true });
      }),
  };
}
