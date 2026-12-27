---
name: Homy
description: A calm, self-hosted home for a family's paperwork and logistics; bare navigation, solid cards on a calm ground, one warm accent for what needs you.
colors:
  ground: "oklch(0.935 0.005 255)"
  glow-warm: "oklch(0.86 0.09 45 / 16%)"
  glow-cool: "oklch(0.85 0.06 290 / 14%)"
  card: "oklch(1 0 0 / 96%)"
  card-edge: "oklch(0.2 0.01 260 / 9%)"
  floating-frost: "oklch(1 0 0 / 78%)"
  soft-fill: "oklch(0.2 0.01 260 / 6%)"
  nav-fill: "oklch(0.2 0.01 260 / 8%)"
  ink: "oklch(0.2 0.01 260)"
  ink-pill: "oklch(0.19 0.01 260)"
  ink-soft: "oklch(0.48 0.012 260)"
  paper: "oklch(0.99 0 0)"
  hush: "oklch(0.2 0.01 260 / 6%)"
  hairline: "oklch(0.2 0.01 260 / 9%)"
  ember: "oklch(0.64 0.2 35)"
  ember-wash: "oklch(0.64 0.2 35 / 12%)"
  sage: "oklch(0.6 0.12 155)"
  honey: "oklch(0.72 0.15 70)"
  brick: "oklch(0.58 0.22 27)"
  tile-ink: "oklch(0.22 0.02 40)"
typography:
  display:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "3rem"
    fontWeight: 300
    lineHeight: 1
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 300
    lineHeight: 1.11
    letterSpacing: "-0.025em"
  title:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 500
    lineHeight: 1.4
  title-sm:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "1rem"
    fontWeight: 500
    lineHeight: 1.5
  nav:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 400
    lineHeight: 1.5
  body:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.43
    fontFeature: "\"tnum\" 1, \"cv11\" 1"
  label:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.33
  numeral:
    fontFamily: "Geist Variable, sans-serif"
    fontWeight: 300
    letterSpacing: "-0.03em"
    fontFeature: "\"tnum\" 1"
rounded:
  sm: "0.6rem"
  md: "0.8rem"
  lg: "1rem"
  tile: "0.875rem"
  panel: "1.5rem"
  nav: "0.75rem"
  pill: "9999px"
spacing:
  gutter: "16px"
  panel-pad: "24px"
  panel-pad-lead: "32px"
  stack: "16px"
  nav-item: "40px"
  control: "44px"
  dock-target: "48px"
components:
  panel:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
    padding: "24px"
  panel-lead:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
    padding: "32px"
  button-ink-pill:
    backgroundColor: "{colors.ink-pill}"
    textColor: "{colors.paper}"
    typography: "{typography.body}"
    rounded: "{rounded.pill}"
    padding: "0 20px"
    height: "44px"
  button-ghost-icon:
    textColor: "{colors.ink-soft}"
    rounded: "{rounded.pill}"
    size: "36px"
  button-ghost-icon-hover:
    backgroundColor: "{colors.hush}"
    textColor: "{colors.ink}"
  nav-item:
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav}"
    rounded: "{rounded.nav}"
    padding: "0 14px"
    height: "40px"
  nav-item-active:
    backgroundColor: "{colors.nav-fill}"
    textColor: "{colors.ink}"
  tabs-trigger-active:
    backgroundColor: "{colors.ink-pill}"
    textColor: "{colors.paper}"
    rounded: "{rounded.pill}"
  module-tile:
    textColor: "{colors.tile-ink}"
    rounded: "{rounded.tile}"
    size: "36px"
  module-tile-lead:
    textColor: "{colors.tile-ink}"
    rounded: "{rounded.tile}"
    size: "48px"
  ask-bar:
    backgroundColor: "{colors.floating-frost}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.body}"
    rounded: "{rounded.pill}"
    padding: "0 20px"
    height: "48px"
  dock:
    backgroundColor: "{colors.floating-frost}"
    rounded: "{rounded.pill}"
    padding: "6px"
  household-switcher:
    textColor: "{colors.ink}"
    rounded: "{rounded.nav}"
    padding: "0 14px 0 9px"
    height: "48px"
---

# Design System: Homy

## Overview

**Creative North Star: "The Quiet Kitchen Table"**

Homy is where a family sits down with the pile of mail and gets it under control in ten minutes. The interface is a pale, airy room: a cool grey ground, nearly flat, with bare navigation beside a few solid cards that carry the content. Everything is quiet by default (ink on white, soft grey secondary text), the navigation most of all, so that the one warm ember colour can mean exactly one thing: this needs you.

The world is pinned by the user's own references (Dribbble: CRM journey dashboards, Payrix finance, Objectra, Sense meditation, a crypto mobile app, DroneShield, chat sketches): large light numerals and greetings, black pill selection, soft painted gradient chips, generous air. It deliberately refuses four looks the family named: banking software, a toy, anything dense, and the generic grey-card SaaS dashboard. Light is the default; the dark theme swaps the ground for graphite and keeps the same ember.

Every module (Inbox, Invoices, Subscriptions, Budget, Accounts, Documents, Calendar, Contacts, Shopping, and later ones) inherits this system unchanged: solid `.panel` cards, ink-pill selection, one ember accent for attention, a painted `--tile-<module>` wash as the module's identity, large light numerals via `.numeral`, Geist throughout, and shadcn/ui components themed only through tokens.

**Key Characteristics:**
- Bare navigation: no surface of its own, its current page on a soft neutral fill.
- Solid cards (near-white, 1px hairline edge, small shadow, 24px corners) on a calm ground: the contrast is in the content.
- Ink pill = the current selection inside a page (tabs, sections, folders) and the primary buttons.
- One warm ember accent, reserved for what needs attention.
- Each module owns one painted two-tone wash, shown only in its small tile.
- Big type is light (300), never bold; money and dates use tabular figures.
- Calm density: few panels per view, wide gaps, short sentences.

## Colors

A near-monochrome room of cool greys and white, punctuated by a single ember.

### Primary
- **Ink Pill** (oklch(0.19 0.01 260)): the selection colour inside a page. Active tab, active section or folder, primary buttons ("Scan a bill", "Sign in"). Never in the navigation. In dark theme it inverts to near-white (oklch(0.96 0.003 260)) with ink text.
- **Ember** (oklch(0.64 0.2 35); dark oklch(0.68 0.19 38)): the only accent. Bills due, items to review, the "token created, copy it now" notice, the keyboard focus outline, and text selection (as Ember Wash). Two identity marks also carry it: the dot in the Homy logo and the Ask spark (the agent's mark).
- **Ember Wash** (oklch(0.64 0.2 35 / 12%)): the tinted background behind ember content and the `::selection` colour.

### Neutral
- **Ground** (oklch(0.935 0.005 255); dark oklch(0.17 0.008 260)): the page. Two barely visible radial glows keep it from being dead flat: **Warm Glow** (oklch(0.86 0.09 45 / 16%)) top-right and **Cool Glow** (oklch(0.85 0.06 290 / 14%)) bottom-left, fixed to the viewport.
- **Card** (oklch(1 0 0 / 96%); dark oklch(0.222 0.009 260 / 96%)): every content surface (`.panel`). Also mapped to shadcn `--card`.
- **Card Edge** (oklch(0.2 0.01 260 / 9%); dark oklch(1 0 0 / 11%)): the 1px line around every card.
- **Floating Frost** (oklch(1 0 0 / 78%); dark oklch(0.24 0.008 260 / 62%)): the blurred bars that float over the content (`.panel-floating`): the Ask bar and the dock. Solid when the user prefers reduced transparency.
- **Soft Fill** (oklch(0.2 0.01 260 / 6%); dark oklch(1 0 0 / 8%)): shadcn `--secondary`; the fill of controls inside a card, such as chips, icon discs and the tabs track.
- **Nav Fill** (oklch(0.2 0.01 260 / 8%); dark oklch(1 0 0 / 9%)): `--sidebar-accent`; the current page in the sidebar and the dock, the monogram and the avatar. At 60% on hover.
- **Ink** (oklch(0.2 0.01 260)): primary text.
- **Ink Soft** (oklch(0.48 0.012 260); dark oklch(0.7 0.01 260)): secondary text, idle nav labels, empty-state copy, dates.
- **Paper** (oklch(0.99 0 0)): text on ink pills; popover background.
- **Hush** (oklch(0.2 0.01 260 / 6%)): hover fill for ghost controls and menu rows.
- **Hairline** (oklch(0.2 0.01 260 / 9%)): borders and rings, never darker.

### Status
- **Sage** (oklch(0.6 0.12 155)): paid, done, on track.
- **Honey** (oklch(0.72 0.15 70)): due soon, warning.
- **Brick** (oklch(0.58 0.22 27)): destructive actions and errors, always on a 10% wash of itself rather than a solid fill.

### Module washes
Each module has a painted radial wash `radial-gradient(120% 120% at 20% 10%, <light>, <deeper>)` in `--tile-<id>`: today (sun-apricot), inbox (sky-periwinkle), invoices (peach-coral), subscriptions (lilac-orchid), budget (mint-teal), accounts (mist-steel), documents (parchment-sand), calendar (lavender-violet), contacts (pistachio-leaf), shopping (lemon-marigold). Icons on tiles use **Tile Ink** (oklch(0.22 0.02 40)).

### Named Rules
**The One Ember Rule.** Ember appears only on what needs the user (due, overdue, to review, copy-this-now), on focus, and in the two identity marks (logo dot, Ask spark). If removing the ember from an element would not hide something the user must act on, it should not be ember.

**The Content First Rule.** The accent belongs to the content, never to the navigation. The sidebar has no background, border, shadow or dividing line; its current page is a Nav Fill with Ink text. If the eye lands on the navigation before the page, the navigation is too loud.

**The Ink Pill Rule.** Inside a page, selection is an ink pill, never an ember fill or an underline. Tabs, page sections, folder trees and the primary button share it. The navigation doesn't use it (Content First Rule).

**The Wash Stays in the Tile Rule.** Module washes paint only the module tile (icon chip, More-sheet tile, empty-state tile). They never become panel backgrounds, headers or charts.

**The Space Badge Rule.** A space's color shows only in its badge (`SpaceBadge`: a small disc with the space's icon) and in the pickers that choose it. Never a panel, a row, a text or a button in a space's color, and never the color without the icon: the badge says which space, its accessible name says who sees it. Mine is the normal space, so a row or a card in Mine wears no badge (its accessible name still says it); only items in Family or another space are marked. An item's own detail view always names its space, Mine included. Pickers list Mine first. On pictures and inside filled chips, where a colored disc would fight with the content, the mark is the space's icon alone (`SpaceGlyph`), in white on a light corner shade or in the text color; hover or focus adds the space's name. A calendar's or address book's own color stays a dot beside it.

## Typography

**Font:** Geist Variable (sans-serif fallback), one family for everything. Tabular figures (`tnum`) and Geist's `cv11` alternates are on globally, so amounts and dates align in any list.

Large type is light and slightly tight; small type is regular or medium. Nothing in the product is bold except the household monogram initials.

### Hierarchy
- **Display** (300, 3rem / 2.25rem under 640px, line-height 1, -0.025em, `text-balance`): the Today greeting ("Good afternoon, Claire"). One per screen.
- **Headline** (300, 2.25rem, -0.025em): module page titles.
- **Title** (500, 1.25rem): the lead panel's heading on a screen.
- **Title Small** (500, 1rem): other panel headings.
- **Nav** (400, 0.9375rem): side-nav labels.
- **Body** (400, 0.875rem, max-width 65ch): panel copy, empty states, menu items.
- **Label** (500, 0.75rem): roles, emails under names, badges, kbd hints.
- **Numeral** (300, -0.03em, tabular): any large amount, count or day number, via the `.numeral` class at the size of the role it sits in.

**The Light Numbers Rule.** A big number is light (300) and tight, never bold and never ember-coloured by default; attention is carried by the ember marker beside it, not by the number's weight.

## Layout

- **Shell:** max width 1600px, centred, 16px outer padding and 16px gap. Desktop (≥1024px): a 256px sidebar, bare on the ground, sticky, full height minus 32px; the main column fills the rest. Below 1024px the sidebar is replaced by a compact header (logo + avatar) and a floating bottom dock.
- **Main column:** 112px bottom padding so the Ask bar and dock never cover content.
- **Today grid:** a greeting block (16px top on mobile, 40px on desktop, 24px below), then panels in a 16px-gap grid; at ≥1280px two columns at 1.4fr / 1fr, the lead panel spanning two rows on the left.
- **Panel padding:** 20px on mobile, 24px from 640px; the lead panel 32px.
- **Toolbars:** above a grid of pictures (Photos), the filters are a slim toolbar on the page itself, not a panel: views, search and icon buttons (36px, named by a tooltip) on one row, albums on a second row that scrolls sideways. The content starts as high as it can.
- **Adding files:** in Photos and Documents, always from the add window (`useAddFiles`): choose, drop or paste, then pick the space and confirm. Never send a file before its space is shown.
- **Rhythm:** 4px base. Nav items 40px tall with 2px gaps; controls 44px; dock targets 48px.
- **Breakpoints:** Tailwind defaults (sm 640, lg 1024, xl 1280). The shell switches at lg.

## Elevation & Depth

Three levels: the ground (with the navigation on it), solid cards for the content, and frosted bars that float over it. There is no second tier for regular content. Popovers, dialogs and sheets use the opaque popover surface with shadcn's own shadow. My settings opened from an app are a right drawer with a clear overlay (no dim, no blur): the app stays in view and shows what each setting changes.

**Shadow Vocabulary**
- **Card lift** (`0 1px 2px oklch(0.3 0.02 260 / 5%)`; dark `0 1px 2px oklch(0 0 0 / 30%)`): every `.panel`; the edge does most of the work.
- **Float** (`0 1px 1px oklch(0.3 0.02 260 / 4%), 0 12px 32px -12px oklch(0.3 0.03 260 / 18%)`; dark `0 1px 1px oklch(0 0 0 / 30%), 0 16px 40px -16px oklch(0 0 0 / 60%)`): `.panel-floating` only, the Ask bar and the dock.
- **Tile lift** (`inset 0 1px 0 oklch(1 0 0 / 55%), 0 4px 12px -6px oklch(0.4 0.05 40 / 30%)`): module tiles only; the inner highlight gives the painted chip its soft, glazed edge.

**Frost:** `backdrop-filter: blur(24px) saturate(1.4)` on `.panel-floating` only; under `prefers-reduced-transparency: reduce` it turns solid with no blur. Cards never blur.

**The One Layer Rule.** Panels do not nest inside panels. Inside a panel, group with spacing, hairlines or Hush fills, never another card.

## Shapes

- **Panels:** 24px corners.
- **Pills:** fully round for every selection and action inside a page, and for the dock and Ask bar: primary buttons, tabs and the tab list, icon buttons, badges.
- **Module tiles:** 14px corners (soft squares, not circles), 36px in a panel header, 48px for a lead panel or the More sheet, 56px in an empty state.
- **Sidebar rows:** 12px corners (pages, household, spaces, settings, account), all from `navRow`.
- **Bottom sheet:** 35px top corners.
- **Inputs:** shadcn's base corner (0.8rem); text fields are not pills.
- **Borders:** 1px, Hairline or Card Edge only.

## Components

**Panel** — the card every module puts its content on. Card fill, Card Edge 1px, Card lift shadow, 24px radius, 24px padding (32px for the lead). Header row: module tile, title, and a ghost round "open" link (ArrowUpRight) at the far end.

**Module tile** — a painted chip that tells you which module you are in. `--tile-<id>` wash, Tile Ink icon (lucide, 1.75 stroke), Tile lift shadow, 14px radius.

**Primary button (ink pill)** — the one action per panel. Ink Pill fill, Paper text, 44px tall (40px inside panels), 20px horizontal padding, body size at 500, optional 16px leading icon. Hover: 90% opacity (or primary/80 on the shadcn Button). Focus: the Focus outline (below). Disabled: 50% opacity. Use shadcn `Button` with `rounded-full h-11`.

**Ghost icon button** — round, 36px, Ink Soft icon; hover fills Hush and darkens to Ink.

**Destructive button** — round ghost with Brick text; hover keeps Brick text on a Brick wash.

**Side navigation** — bare on the ground: logo, household switcher, space lens, module list, household settings, user menu. One plain list, without headings. Rows are 40px with 12px corners, an 18px icon (1.75 stroke) and Nav text in Ink Soft; hover darkens to Ink on a faint Nav Fill. The active item sits on a single Nav Fill that glides between rows (320ms, cubic-bezier(0.16, 1, 0.3, 1)); its label turns Ink at 500. Every row takes `navRow` (`components/shell/nav-row.ts`), so icons and labels keep to two vertical lines.

**Mobile dock** — a frosted pill fixed 12px from the bottom with 48px round targets: Today, Inbox, Invoices, Calendar, Ask (ember spark), More. The active target is a round Nav Fill with an Ink icon. More opens a bottom sheet with the household switcher and a 3-column grid of painted module tiles.

**Ask bar** — the always-present way to talk to Homy. A 48px frosted pill, bottom-centre over the main column, max 32rem wide: ember spark, "Ask Homy anything…", and a ⌘K kbd hint on a Hush chip. Opens the shadcn Command palette; ⌘K/Ctrl+K toggles it anywhere.

**Tabs** — shadcn Tabs on a 44px pill track (Soft Fill, Hairline ring, 4px padding); the active trigger is the ink pill.

**Household switcher** — a bare 48px sidebar row: 28px monogram on Nav Fill, household name and role, chevrons; opens a dropdown of households.

**Import and export icons** — the arrow says which way the data goes, as seen from Homy. Import (data comes in) uses the down arrow: `Download`, or `FileDown` when picking a file. Export (data goes out) uses the up arrow: `Upload`, or `FileUp`. Plain file transfers keep their meaning: uploading files to Documents or Photos uses `Upload`, and saving a file (including a finished export) uses `Download`.

**Badges** — shadcn Badge, fully round, secondary (Soft Fill) by default.

**Empty state** — Body text in Ink Soft, plus at most one ink-pill action. In a module placeholder, a centred 56px tile above the sentence.

## Keyboard

Everything works with the keyboard alone, and keyboard focus is always visible. Mouse and touch
users never see it.

**Focus outline**: a 2px solid Ember outline (`--focus`), 2px outside the element, following its
corners. It comes from one global `:focus-visible` rule in `src/index.css`, so components add no
focus styles of their own: no `focus-visible:ring-*`, no `outline-none` to hide it.
- A row inside a panel or a clipped grid adds `.focus-inset`, which draws the outline 2px inside.
- Menu items and options show focus with their Hush highlight, not an outline.
- An input group draws the outline around the whole group.
- Shape the focusable element itself: a round icon button is `rounded-full`, not a square
  button around a round icon. A control with no radius of its own gets 12px corners while focused.

**Navigation**
- "Skip to content" is the first Tab stop on every screen. It moves focus to `main`.
- Opening another module moves focus to its page, so Tab continues there, not back in the sidebar.
- `g` then a letter opens a module (`key` in its manifest: `g t` Today, `g i` Inbox, `g f` Files,
  `g m` Money, `g d` Documents, `g c` Calendar, `g o` Contacts, `g s` Shopping, `g p` Photos,
  `g r` Chores), `g ,` Settings and `g h` Household settings. ⌘K/Ctrl+K opens the palette.
- `?` lists the shortcuts. A page with shortcuts of its own (Files) marks its root
  `data-page-shortcuts` and shows its own list instead.
- Shift+F10 or the Menu key opens the context menu of what has focus, with its first action focused.
- Shortcuts never fire while typing in a field or while a dialog, menu or popover is open.

**Every control**
- Is a real `button`, `a` or form field, or a shadcn/Radix component. Never a `div` with `onClick`.
- Is reached with Tab in reading order, opened with Enter or Space, and closed with Esc. Focus goes
  back to what opened it.
- Shows the pointer cursor when it can be clicked: buttons, links, tabs, rows, menu items, options,
  checkboxes and their labels. One global rule in `src/index.css` does it, so components need no
  cursor of their own (only a label apart from its checkbox adds `cursor-pointer`). A disabled control keeps the normal cursor, a
  text field the text cursor, and a handle to drag `cursor-grab`.
- Has a name: visible text, or `aria-label` on an icon button.
- Is visible when focused. A control that shows on hover also shows on `focus-visible` or
  `focus-within`.
- In a long collection, arrow keys move between items, and Home and End go to the first and last
  item. Mark a grid `data-arrow-nav` with `data-arrow-item` on each item (↑/↓ follow the columns),
  or a list `data-arrow-nav="rows"` (each `li` is a row, its first control the item). Files has its
  own selection model.

## Do's and Don'ts

### Do:
- **Do** build every module surface from `.panel` (Card, 24px corners, Card lift shadow) on the Ground.
- **Do** keep the navigation bare and quieter than the page beside it.
- **Do** mark the current selection inside a page with the ink pill (oklch(0.19 0.01 260)), and use it for the single primary action of a panel.
- **Do** keep Ember (oklch(0.64 0.2 35)) for what needs attention: due and overdue bills, items to review, copy-now notices, focus rings.
- **Do** give each new module one `--tile-<id>` radial wash and register it in `src/lib/modules.ts`; show it only in that module's tiles.
- **Do** set large amounts, counts and dates with `.numeral` (300 weight, -0.03em, tabular figures).
- **Do** use Geist Variable only, with light (300) for Display and Headline and medium (500) for panel titles.
- **Do** use shadcn/ui components, themed through the tokens in `src/index.css`; add pill shapes at the call site (`rounded-full`).
- **Do** keep the Ask bar and dock on every authenticated screen, with 112px bottom clearance in the main column.
- **Do** make everything work with the keyboard, with the Ember focus outline on what has focus (see Keyboard).
- **Do** honour `prefers-reduced-transparency` (solid floating bars) and `prefers-reduced-motion` (no nav glide).

### Don't:
- **Don't** make Homy look like banking software: no dense tables of grey rows, no navy-and-gold, no bold red/green ledgers.
- **Don't** make it look like a toy: no mascots, no saturated full-panel gradients, no bouncy motion.
- **Don't** build a generic SaaS dashboard: no grids of identical KPI cards, no chart-first home screen.
- **Don't** pack it dense: never more than a few panels per view and never under a 16px gap.
- **Don't** use Ember for decoration, headings or selection. (It is `--chart-1`, so in charts it marks the series that needs attention, not just the first one.)
- **Don't** paint a module wash on a panel, header or chart; it lives in the tile.
- **Don't** nest a panel inside a panel.
- **Don't** give the navigation a background, a border or the ink pill.
- **Don't** set large numbers or greetings in bold.
- **Don't** introduce a second accent hue or a second typeface.
