## Context
The site speaks to families first, then to people who host or develop. It must stay true as Homy changes, with little work.

## Decisions
- **Static pages with Astro**, and one Cloudflare Pages Function for the supporters. It loads nothing from other sites, so it needs no cookie banner.
- **One source per fact.** `docs/*.md` stay where they are and are cut by heading. A heading without a page, or a link to nothing, stops the build. The API reference reads `openapi.json`.
- **Screenshots by script.** `apps/site/scripts/screenshots.mjs` retakes them all, light and dark, from the demo family.
- **The supporters come from lithium.stream**, which already keeps the list for Element-3-Labs: no second token to look after. Kept an hour; if it can't be had, the page links to GitHub.
- **"Support Homy" isn't in the phone apps**, whose stores restrict links to donations, nor shown to children and guests.
- **Deploying needs two secrets.** Without them the workflow only checks.

## Risks
- The demo family's data follows the app's API: a change that breaks it shows when screenshots are retaken, not before.
- Screenshots age. Retaking them is one command, and part of a release that changes the app's look.
