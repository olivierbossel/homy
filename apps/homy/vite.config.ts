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

export default defineConfig({
  plugins: [react(), tailwindcss(), noDevTools],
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
