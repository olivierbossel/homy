import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // The components and the theme are the Homy app's. This app's own files use relative imports.
  resolve: {
    alias: { "@": path.resolve(__dirname, "../homy/src") },
    dedupe: ["react", "react-dom", "react-i18next", "i18next", "sonner"],
  },
  clearScreen: false,
  server: { port: 7430, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
});
