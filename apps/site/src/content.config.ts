import { defineCollection } from "astro:content";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { z } from "astro/zod";
import { pages } from "./data/docs.ts";
import { build } from "./lib/guides.ts";

// The site is built from apps/site; the guides are the repository's own.
const root = join(process.cwd(), "../..");

const docs = defineCollection({
  schema: z.object({ title: z.string(), description: z.string(), group: z.string() }),
  loader: {
    name: "guides",
    async load({ store, renderMarkdown, parseData, watcher, logger }) {
      const load = async () => {
        store.clear();
        const texts = build(pages, (file) => readFileSync(join(root, file), "utf8"));
        for (const { id, title, description, group } of pages) {
          const body = texts.get(id)!;
          const data = await parseData({ id, data: { title, description, group } });
          store.set({ id, data, body, rendered: await renderMarkdown(body) });
        }
      };
      await load();
      const files = new Set(pages.flatMap((p) => p.sources.map((s) => join(root, s.file))));
      for (const f of files) watcher?.add(f);
      watcher?.on("change", (path) => {
        if (files.has(path)) load().catch((e) => logger.error(String(e)));
      });
    },
  },
});

export const collections = { docs };
