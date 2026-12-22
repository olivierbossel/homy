---
version: 1
slug: "src-app-tsx"
primary_target: "src/app.tsx"
related_targets: []
---

# Surface: Homy app shell + Today

Scope: the app shell (navigation, layout, theme) and the Today screen; every later module inherits it.
Mode: operate. Audience and job: see PRODUCT.md (family household; "what needs attention" first).
Constraints: shadcn/ui components themed through tokens; light default plus dark theme; EN/FR; not banking software, not a toy, not too dense, not a generic SaaS dashboard.

## Direction contract

THESIS: Household admin as a calm, airy workspace of frosted panels floating over a soft ground, where the single warm accent appears only on what needs you. Refuses the grey-card SaaS dashboard and the bank statement.

OWN-WORLD: Cool pale-grey ground (#e9ebee) with a faint warm glow; frosted white panels (white at ~70%, backdrop blur, 1px white inner border, soft long shadow, 24px radius); ink #16181d; one accent, warm orange-red (#f0532d), plus soft painted-gradient tiles per module. Black pill = active selection. Geist, light weights for large numerals. Dark theme: graphite ground, same accent.

STORY: Open Homy, see a greeting and the few things that need you today (bills due, scans to review, today's events), act on one in a click, and ask Homy anything from the always-present ask bar.

FIRST VIEWPORT: Left floating nav panel (logo, modules, household switcher, user); main area: greeting with large light type, a "Needs you" panel listing due bills with amounts and days left, an inbox-review panel, today's events panel, and a floating "Ask Homy" pill bar bottom-centre. Primary action: the top due bill's "Mark paid".

FORM: pinned by user-supplied references (Dribbble: CRM journeys, Payrix finance, Objectra, Sense meditation, crypto app, DroneShield, chat sketches). seed: none (pinned) "take these as inspiration".

FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
