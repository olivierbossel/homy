# homy.space

The public website and documentation of Homy: static pages made with Astro and Tailwind, and one Cloudflare
Pages Function (`functions/api/board.ts`, the supporters list), behind a password while the site is closed
(`functions/_middleware.ts`, see [Closing the site](#closing-the-site)).

```sh
pnpm --filter @homy/site dev        # http://localhost:7430
pnpm --filter @homy/site build      # dist/
pnpm --filter @homy/site preview    # dist/ with the Function, on http://127.0.0.1:7431
pnpm --filter @homy/site typecheck
pnpm --filter @homy/site test       # builds, then checks every link, anchor and docs page
pnpm --filter @homy/site e2e        # every page in a browser, from dist/
```

## Where things are

| | |
|---|---|
| `src/data/features.ts` | The words of each feature's page. Check a claim against `openspec/specs` first |
| `src/data/docs.ts` | The documentation's pages, and which headings of `docs/*.md` each one shows |
| `src/content/docs/` | Documentation that only lives here (API guide, contributing) |
| `src/lib/openapi.ts` | The API reference, made from `packages/api-client/openapi.json` |
| `src/styles/site.css` | Colors and components, light and dark, after `DESIGN.md` |

A new `##` heading in `docs/*.md` needs its page in `src/data/docs.ts`, and a new API tag its entry in
`src/lib/openapi.ts`: the build or the tests say so.

## Screenshots

They show the app with the invented family of `dev/demo`, never real data. From the repository's root, with
the database running:

```sh
HOMY_DEV_DATASET=demo HOMY_ALLOWED_ORIGINS=http://localhost:7520 pnpm dev:seed
VITE_HOMY_SERVER=http://127.0.0.1:8887 VITE_HOMY_DEV_TOOLS=off pnpm --filter @homy/app dev --port 7520
pnpm --filter @homy/site screenshots            # all of them, light and dark
pnpm --filter @homy/site screenshots today money
node apps/site/scripts/og.mjs                   # the picture of shared links
```

The Inbox and the assistant show real answers: choose a language model in Household settings, AI, first.

## Publishing

`.github/workflows/site.yml` checks and deploys the site when it, the docs or the API change on `main`, and
after a release. It needs the repository secrets `CLOUDFLARE_API_TOKEN` (permission: Cloudflare Pages, Edit)
and `CLOUDFLARE_ACCOUNT_ID`; without them it only checks. By hand: `pnpm --filter @homy/site run deploy`.

## Closing the site

While the Cloudflare secret `SITE_LOGIN` (`name:password`) is set, the whole site asks for it and search
engines get nothing. A change of the secret counts from the next deployment. From `apps/site`:

```sh
pnpm exec wrangler pages secret put SITE_LOGIN --project-name homy-site      # close, or change the password
pnpm exec wrangler pages secret delete SITE_LOGIN --project-name homy-site   # open
pnpm run deploy
```
