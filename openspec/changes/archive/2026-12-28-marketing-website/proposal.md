## Why
Homy has no public face: a family can't find out what it does, and someone who wants to host it or help build it has only a few files in the repository.

## What Changes
- A website at homy.space (`apps/site`): what Homy does for a family, with screenshots of the real app, in light and dark.
- Documentation there: hosting, the API with a reference made from `openapi.json`, and contributing. The guides stay in `docs/`; the site cuts them into pages.
- A donate page, through GitHub Sponsors for Element-3-Labs, with the public supporters. Adults find "Support Homy" in the app's account menu.
- An invented family (`dev/demo`), so that screenshots never show real data.
- Homy is under the Apache License 2.0.

## Non-goals
- French, analytics, cookies, a contact form, comparisons with other products, a blog.
- Taking payments in Homy.
- Downloads before the first release: the page says how to install from source until then.

## Impact
- Specs: `website` (new), `app-shell`, `dev-data`.
- Code: `apps/site`, `dev/demo`, `dev/seed/config.ts`, `scripts/dev-seed.mjs`, `scripts/e2e-related.mjs`, the account menu in `nav.tsx`, `.github/workflows/site.yml`.
- Two install scripts allowed in `pnpm-workspace.yaml`: esbuild and workerd, used by the site only.
