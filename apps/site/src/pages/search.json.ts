// The search's index, written once at build time and loaded when the search first opens.
import { getCollection } from "astro:content";
import type { APIRoute } from "astro";
import * as lucide from "lucide-static";
import { pages as docPages } from "../data/docs";
import { features } from "../data/features";
import { TILES } from "../data/tiles";
import { features as apiFeatures, readDocument } from "../lib/openapi";
import { buildIndex, type DocPage, type Index, KINDS, type Page } from "../lib/search";

export const GET: APIRoute = async () => {
  const pages: Page[] = [
    { title: "Home", url: "/", context: "What Homy is", icon: "House" },
    {
      title: "Get Homy",
      url: "/download/",
      context: "Install it, or see what is coming",
      icon: "Download",
      keywords: "download|install|app",
    },
    {
      title: "Everything Homy does",
      url: "/features/",
      context: "Every feature on one page",
      icon: "LayoutGrid",
      keywords: "features",
    },
    ...features.map((f) => ({
      title: f.name,
      url: `/features/${f.id}/`,
      context: f.blurb,
      icon: TILES[f.id].icon,
      keywords: [...f.sections.map((s) => s.title), ...f.also].join("|"),
    })),
    {
      title: "Donate",
      url: "/donate/",
      context: "Support Homy",
      icon: "Heart",
      keywords: "sponsor|support",
    },
    {
      title: "Privacy",
      url: "/privacy/",
      context: "What this website keeps: nothing",
      icon: "Shield",
    },
    { title: "Legal notice", url: "/legal/", context: "Who makes Homy", icon: "Scale" },
    {
      title: "Credits",
      url: "/credits/",
      context: "The projects Homy is built on",
      icon: "HeartHandshake",
      keywords: "open source|licences|photos",
    },
  ];
  const entries = await getCollection("docs");
  const docs: DocPage[] = [
    { title: "Documentation", url: "/docs/", context: "Every guide", headings: [] },
    ...docPages.map((p) => ({
      title: p.title,
      url: `/docs/${p.id}/`,
      context: p.group,
      keywords: p.description,
      headings: (entries.find((e) => e.id === p.id)?.rendered?.metadata?.headings ??
        []) as DocPage["headings"],
    })),
    {
      title: "API reference",
      url: "/docs/api/",
      context: "Build on it",
      keywords: "endpoints|openapi|rest",
      headings: [],
    },
  ];
  const stored = buildIndex({ pages, docs, api: apiFeatures(readDocument()) });

  const names = new Set([...stored.flatMap((e) => e.i ?? []), ...KINDS.map((k) => k.icon), "Hash"]);
  const svg = lucide as unknown as Record<string, string>;
  const inner = (s = "") => s.slice(s.indexOf(">", s.indexOf("<svg")) + 1, s.lastIndexOf("</svg>"));
  const index: Index = {
    icons: Object.fromEntries([...names].map((n) => [n, inner(svg[n])])),
    entries: stored,
  };
  return new Response(JSON.stringify(index), { headers: { "content-type": "application/json" } });
};
