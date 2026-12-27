import { cpSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const host = process.env.TAURI_DEV_HOST;

/** The development tools (src/dev) open any member's session: a build that holds them fails. */
const noDevTools: Plugin = {
  name: "homy-no-dev-tools",
  apply: "build",
  // Nothing uses them once `import.meta.env.DEV` is false: leave them out altogether.
  transform: (_, id) =>
    id.includes("/apps/homy/src/dev/") ? { moduleSideEffects: false } : undefined,
  generateBundle(_, bundle) {
    for (const [name, file] of Object.entries(bundle))
      if (file.type === "chunk" && file.code.includes("homy.dev-sim"))
        this.error(`${name} contains the development tools (src/dev)`);
  },
};

/**
 * Source maps leave the web app's folder, which servers serve whole: they go to `dist-maps`, kept
 * with each release to read the stack of a crash (scripts/symbolicate.mjs).
 */
const mapsApart: Plugin = {
  name: "homy-maps-apart",
  apply: "build",
  writeBundle({ dir }, bundle) {
    if (!dir) return;
    const to = path.resolve(__dirname, "dist-maps");
    rmSync(to, { recursive: true, force: true });
    for (const name of Object.keys(bundle).filter((n) => n.endsWith(".map"))) {
      mkdirSync(path.dirname(path.join(to, name)), { recursive: true });
      cpSync(path.join(dir, name), path.join(to, name));
      rmSync(path.join(dir, name));
    }
  },
};

const { version } = JSON.parse(readFileSync(path.resolve(__dirname, "package.json"), "utf8")) as {
  version: string;
};

export default defineConfig({
  plugins: [react(), tailwindcss(), noDevTools, mapsApart],
  define: { "import.meta.env.VITE_APP_VERSION": JSON.stringify(version) },
  // "hidden": the files don't point to their maps.
  build: { sourcemap: "hidden" },
  resolve: { alias: { "@": path.resolve(__dirname, "./src") } },
  clearScreen: false,
  server: {
    port: 7420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 7421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
