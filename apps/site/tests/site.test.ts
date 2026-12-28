// Run after a build (`pnpm --filter @homy/site test`): the pages as visitors get them.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { pages as docs } from "../src/data/docs";
import { features } from "../src/data/features";
import { type Release, serverFiles } from "../src/data/releases";
import { checkout } from "../src/lib/donate";
import { build, slug, split } from "../src/lib/guides";
import { features as api, FEATURES, readDocument } from "../src/lib/openapi";
import { pickSponsor, thanksLine } from "../src/lib/thanks";

const pages = new Map(
  readdirSync("dist", { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".html"))
    .map((f) => [`/${f.replace(/index\.html$/, "")}`, readFileSync(join("dist", f), "utf8")]),
);
const ids = new Map(
  [...pages].map(([path, html]) => [
    path,
    new Set([...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])),
  ]),
);

describe("the built site", () => {
  it("has a page for every feature and every guide", () => {
    for (const f of features) expect(pages.has(`/features/${f.id}/`), f.id).toBe(true);
    for (const d of docs) expect(pages.has(`/docs/${d.id}/`), d.id).toBe(true);
  });

  it("has every internal link and anchor lead somewhere", () => {
    const broken: string[] = [];
    for (const [path, html] of pages)
      for (const [, href = ""] of html.matchAll(/<a\s[^>]*?href="([^"]*)"/g)) {
        if (!/^[/#]/.test(href)) continue;
        const [to = "", hash] = href.split("#");
        const page = to.split("?")[0] || path;
        if (!pages.has(page) && !existsSync(join("dist", page))) broken.push(`${path} → ${href}`);
        else if (hash && !ids.get(page)?.has(decodeURIComponent(hash)))
          broken.push(`${path} → ${href}`);
      }
    expect(broken).toEqual([]);
  });

  it("has every picture it names", () => {
    for (const [path, html] of pages)
      for (const [, src = ""] of html.matchAll(/<img\s[^>]*?src="(\/[^"]+)"/g))
        expect(existsSync(join("dist", src)), `${path} → ${src}`).toBe(true);
    expect(existsSync("dist/og.jpg")).toBe(true);
  });

  it("names each page, once, and describes it", () => {
    const titles = [...pages].map(([path, html]) => {
      expect(html.match(/<h1[\s>]/g), path).toHaveLength(1);
      expect(html, path).toMatch(/<meta name="description" content="[^"]{20,}"/);
      return html.match(/<title>([^<]+)<\/title>/)?.[1];
    });
    expect(new Set(titles).size).toBe(titles.length);
  });

  it("loads nothing from other sites", () => {
    for (const [path, html] of pages)
      expect(html, path).not.toMatch(
        /<(script|link|img|iframe)[^>]+(src|href)="https?:(?!\/\/homy\.space)/,
      );
  });
});

describe("the API reference", () => {
  const doc = readDocument();
  it("lists every endpoint once", () => {
    const count = Object.values(doc.paths).flatMap((p) => Object.keys(p)).length;
    expect(api(doc).reduce((n, f) => n + f.operations.length, 0)).toBe(count);
  });
  it("has a name for every tag", () => {
    const known = FEATURES.map((f) => f.tag);
    expect(
      api(doc)
        .map((f) => f.tag)
        .filter((t) => !known.includes(t)),
    ).toEqual([]);
  });
});

describe("guides", () => {
  const page = (id: string, sources: (typeof docs)[number]["sources"]) =>
    ({ ...docs[0]!, id, sources }) as (typeof docs)[number];
  const files: Record<string, string> = {
    "docs/a.md":
      "# A\nHello\n## One\nSee [two](#two) and [b](b.md#deep).\n```sh\n## not a heading\n```\n## Two\n### Under\nx",
    "docs/b.md": "# B\n## First\n### Deep\ny [code](../server/x.rs)",
  };
  const read = (f: string) => files[f]!;

  it("are cut by heading, not inside code", () => {
    expect(split(files["docs/a.md"]!).sections.map((s) => s.title)).toEqual(["One", "Two"]);
    expect(slug("HTTPS and `remote` access")).toBe("https-and-remote-access");
  });
  it("link to the page where a heading ended up, else to the source", () => {
    const out = build(
      [
        page("one", [{ file: "docs/a.md", sections: ["One"] }]),
        page("two", [{ file: "docs/a.md", sections: ["Two"] }]),
        page("b", [{ file: "docs/b.md" }]),
      ],
      read,
    );
    expect(out.get("one")).toContain("[two](/docs/two/) and [b](/docs/b/#deep)");
    expect(out.get("two")).toContain("## Under");
    expect(out.get("b")).toContain("/blob/main/server/x.rs)");
  });
  it("refuse a heading without a page", () =>
    expect(() => build([page("one", [{ file: "docs/a.md", sections: ["One"] }])], read)).toThrow(
      /"## Two" of docs\/a.md has no page/,
    ));
});

describe("donations", () => {
  const base = "https://github.com/sponsors/x/sponsorships";
  it("open GitHub's checkout with the amount", () => {
    expect(checkout(base, "recurring", " 25 ")).toBe(`${base}?frequency=recurring&amount=25`);
    expect(checkout(base, "one-time", "5")).toBe(`${base}?frequency=one-time&amount=5`);
    for (const bad of ["", "0", "-5", "2.5", "abc", "1000000"])
      expect(checkout(base, "one-time", bad), bad).toBeNull();
  });
  it("thank a supporter, or nobody", () => {
    const ana = { name: "Ana", avatar: "", url: "" };
    expect(pickSponsor({ supporters: [], private: 2 })).toBeNull();
    expect(pickSponsor({ supporters: [ana], private: 0 }, () => 1)).toBe(ana);
    expect(thanksLine({ supporters: [ana], private: 2 })).toContain("One of 3");
    expect(thanksLine({ supporters: [ana], private: 0 })).toContain("first supporter");
  });
});

it("a release gives a button only for the files it has", () => {
  const asset = (name: string) => ({ name, browser_download_url: "", size: 1 });
  const release = {
    tag_name: "v1",
    html_url: "",
    assets: [asset("homy-server-1.0.0-aarch64-apple-darwin.tar.gz"), asset("SHA256SUMS")],
  } satisfies Release;
  expect(serverFiles(release).map((s) => s.target)).toEqual(["aarch64-apple-darwin"]);
});
