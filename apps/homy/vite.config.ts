import { cpSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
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

/** What the PDF editor reads files with (fonts, scanned pages), served by the app at `/pdfjs`. */
const pdfAssets: Plugin = (() => {
  const from = path.join(
    path.dirname(createRequire(import.meta.url).resolve("pdfjs-dist/package.json")),
  );
  const folders = ["cmaps", "standard_fonts", "wasm", "iccs"];
  return {
    name: "homy-pdf-assets",
    configureServer(server) {
      server.middlewares.use("/pdfjs", (req, res, next) => {
        const [, folder, file] = (req.url ?? "").split("?")[0]?.split("/") ?? [];
        if (!folder || !file || !folders.includes(folder)) return next();
        try {
          const bytes = readFileSync(path.join(from, folder, path.basename(file)));
          if (file.endsWith(".wasm")) res.setHeader("content-type", "application/wasm");
          res.end(bytes);
        } catch {
          next();
        }
      });
    },
    writeBundle({ dir }) {
      if (!dir) return;
      for (const f of folders)
        cpSync(path.join(from, f), path.join(dir, "pdfjs", f), { recursive: true });
    },
  };
})();

const { version } = JSON.parse(readFileSync(path.resolve(__dirname, "package.json"), "utf8")) as {
  version: string;
};

export default defineConfig({
  plugins: [react(), tailwindcss(), noDevTools, mapsApart, pdfAssets],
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
