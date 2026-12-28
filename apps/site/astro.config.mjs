import sitemap from "@astrojs/sitemap";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://homy.space",
  trailingSlash: "always",
  markdown: { shikiConfig: { themes: { light: "github-light", dark: "github-dark" } } },
  integrations: [sitemap()],
  vite: {
    plugins: [tailwindcss()],
    // In `astro dev`, /api goes to the Pages Function run by `pnpm preview`.
    server: { proxy: { "/api": "http://127.0.0.1:7431" } },
  },
});
