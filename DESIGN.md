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
    fontSize: "1.375rem"
    fontWeight: 500
    lineHeight: 1.4
  title-sm:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 500
    lineHeight: 1.5
  nav:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
  body:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "\"tnum\" 1, \"cv11\" 1"
  label:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 500
    lineHeight: 1.33
  numeral:
    fontFamily: "Geist Variable, sans-serif"
    fontWeight: 300
    letterSpacing: "-0.03em"
    fontFeature: "\"tnum\" 1"
rounded:
  sm: "0.375rem"
  md: "0.5rem"
  lg: "0.625rem"
  tile: "0.625rem"
  panel: "1rem"
  row: "0.5rem"
  nav: "0.625rem"
  pill: "9999px"
spacing:
  gutter: "16px"
  gutter-wide: "24px"
  panel-pad: "28px"
  panel-pad-phone: "20px"
  stack: "16px"
  nav-item: "44px"
  control: "44px"
  control-sm: "40px"
  control-xs: "32px"
  control-sm-touch: "44px"
  control-xs-touch: "40px"
components:
  panel:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
    padding: "28px"
  panel-lead:
    backgroundColor: "{colors.card}"
    rounded: "{rounded.panel}"
    padding: "28px"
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
    size: "40px"
  button-ghost-icon-hover:
    backgroundColor: "{colors.hush}"
    textColor: "{colors.ink}"
  nav-item:
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav}"
    rounded: "{rounded.nav}"
    padding: "0 14px"
    height: "44px"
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
    height: "56px"
---

# Design System: Homy

## Overview

**Creative North Star: "The Quiet Kitchen Table"**

Homy is where a family sits down with the pile of mail and gets it under control in ten minutes. The interface is a pale, airy room: a cool grey ground, nearly flat, with bare navigation beside a few solid cards that carry the content. Everything is quiet by default (ink on white, soft grey secondary text), the navigation most of all, so that the one warm ember colour can mean exactly one thing: this needs you.

The world is pinned by the user's own references (Dribbble: CRM journey dashboards, Payrix finance, Objectra, Sense meditation, a crypto mobile app, DroneShield, chat sketches): large light numerals and greetings, black pill selection, soft painted gradient chips, generous air. It deliberately refuses four looks the family named: banking software, a toy, anything dense, and the generic grey-card SaaS dashboard. Light is the default; the dark theme swaps the ground for graphite and keeps the same ember.

Every module (Inbox, Invoices, Subscriptions, Budget, Accounts, Documents, Calendar, Contacts, Shopping, Todo, and later ones) inherits this system unchanged: solid `.panel` cards, ink-pill selection, one ember accent for attention, a painted `--tile-<module>` wash as the module's identity, large light numerals via `.numeral`, Geist throughout, and shadcn/ui components themed only through tokens.

**Key Characteristics:**
- Bare navigation: no surface of its own, its current page on a soft neutral fill.
- Solid cards (near-white, 1px hairline edge, small shadow, 16px corners) on a calm ground: the contrast is in the content.
- Ink pill = the current selection inside a page (tabs, sections, folders) and the primary buttons.
- One warm ember accent, reserved for what needs attention.
- Each module owns one painted two-tone wash, shown only in its small tile.
- Big type is light (300), never bold; money and dates use tabular figures.
- Calm density: few panels per view, wide gaps, short sentences.

## Simple first

Homy is used by children from about 8 years old, by adults who aren't at ease with technology, and
by the person who runs the household, on the same screens. There is no simple mode. These rules hold
on every surface: pages, menus, windows, sheets, settings, sign-in and shared links.

1. **Easy to hit.** Every control is at least 40px with a mouse and 44px on touch. A control inside
   a chip or a field is at least 32px, 40px on touch; mark it `data-compact`. The hit area counts, so
   a small checkbox with a wide `::after` is fine. Use the tokens (`h-(--control)`,
   `size-(--control-sm)`, `size-(--control-xs)`), never a fixed `h-8`.
2. **One main action.** A page's header shows its main action, in words, as the ink pill, and at most
   one other frequent action. The rest goes in the page's "…" menu (`PageMenu`, named Options).
3. **Words, not riddles.** A main action has a visible word. An icon alone is only for signs everyone
   knows: close, back, next, search, "…".
4. **Power one step away.** Rarer actions stay in "…", in context menus and on the keyboard. Nothing
   is reachable only by right click, long press, double click or a shortcut. One click opens. In
   Documents and in Files, one click shows a file's information, with an Open file button; a double
   click or Enter opens it (`components/item-info.tsx`). A folder opens with one click.

In a menu, everyday actions come first, then settings, then sharing in a part of its own, and deleting
last. `shownActions` puts sharing and deleting there by itself, in every menu. `e2e/tests/comfort.ts`
measures the sizes on every page; a new page joins the list in `comfortable-ui.spec.ts`.

## Long pages

**The tools follow you.** Nobody scrolls back to the top to reach a tool. On every page:

1. The top of the page is a `PageHeader` (`components/page-bar.tsx`). Once it has scrolled out of
   view, a slim frosted bar takes over: back to top, where you are, search (if the page has it), the
   main action and "…" with everything else. It slides down from above the window and back up when
   the header returns (no movement with reduced motion). A page with a header of its own markup has no bar.
2. **One row, never two.** Tabs, chips and filters stay at the top of the page; the bar only names
   the place and the active filters. When a page has sections or lists, the place opens a menu of
   them (`PlaceMenu`), or the page's own picker (albums in Photos).
3. **Selection stays in reach.** While items are picked, the bar shows how to stop; what to do with
   them stays in the floating bar at the bottom (`SelectionBar`). Wherever several items can be picked, the gestures are the
   same (`lib/selecting.ts`, `selectItems` in `packages/core`): Cmd/Ctrl + click on an item starts selecting
   with it, a click then picks or drops one, Shift + click adds everything from the last one picked, another
   Shift + click moves the end of that range (what is past it is dropped), and Esc stops. Enter and Space take the same keys.
4. **No end you can't reach.** A long collection loads as it scrolls, without a silent limit. When it
   can pass a few hundred items, it also offers a jump (to a date, a letter…).
5. The bar never covers what has keyboard focus: `--page-top` is the free top of the window, which
   controls keep as a scroll margin and sticky side panels stop under.
6. **Side panels stay.** From 1024px, a panel beside the content (folders, address books, calendars, the
   preview of an Inbox entry, the settings sections) is sticky: it stops under the bar, and scrolls by itself when it is
   taller than the window. The class `side-panel` does it, with `moves-with-bar`.

What makes room for the bar (a sticky side panel) moves in step with it: `moves-with-bar`.

A page whose content scrolls inside panes of its own (Files on a computer) keeps its header in view.
`e2e/tests/long-pages.spec.ts` lists every page with a bar.

## Motion

**Nothing jumps.** Whatever appears, leaves, turns or changes place on the page moves there, so the
eye can follow it.

1. One timing for all, from `index.css`: 300 ms with a soft landing to come (`--move-in`), 200 ms to
   leave (`--move-out`). No bounce, no other duration without a reason.
2. What comes and goes (a floating bar) has the class `moves` and slides from the edge it belongs to.
   `useLeaving` (`lib/motion.ts`) keeps it on the page while it leaves, `inert`: out of use before
   out of sight.
3. What moves because something else does (a side panel under the page bar) moves with it, with the
   same timing: `moves-with-bar`. A drawer that makes its neighbour smaller opens with `makes-room`.
4. Chevrons and other turning icons have `transition-transform`. Menus, dialogs and sheets have
   their motion from shadcn/ui.
5. Going to the next or the previous one shows which way: the new one comes in from the side it was on,
   a short way (4rem), while the old one leaves by the other side and fades. Under a finger, it goes
   the whole way with it. See the photo viewer (`photo-layer`).
6. With `prefers-reduced-motion`, everything is in its place at once.
7. Never animate what a member is waiting for: lists filtered, sorted or loaded, pages opened and
   content scrolled past are there at once.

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
Each module has a painted radial wash `radial-gradient(120% 120% at 20% 10%, <light>, <deeper>)` in `--tile-<id>`: today (sun-apricot), inbox (sky-periwinkle), invoices (peach-coral), subscriptions (lilac-orchid), budget (mint-teal), accounts (mist-steel), documents (parchment-sand), calendar (lavender-violet), contacts (pistachio-leaf), shopping (lemon-marigold), todo (cornflower-iris). Icons on tiles use **Tile Ink** (oklch(0.22 0.02 40)).

### Named Rules
**The One Ember Rule.** Ember appears only on what needs the user (due, overdue, to review, copy-this-now), on focus, and in the two identity marks (logo dot, Ask spark). If removing the ember from an element would not hide something the user must act on, it should not be ember.

**The Red Means Gone Rule.** Every action that takes something away is Brick, wherever it stands: delete, remove, reject, decline, refuse, revoke, disconnect, leave, empty, stop. It is Brick at rest, not only under the pointer, and before the question that confirms it as well as inside. What only closes or puts off stays neutral: Cancel, Close, Not now, Dismiss, Sign out. Brick also means an error or the highest priority, never decoration. One scale uses red too: how sure Homy is of a document (`.confidence`), from red (30% and under) through amber to green (90% and over), always with its number.

**The Face First Rule.** Wherever a member picks a person (a select, a checkbox, a menu, the suggestions of a field), the person's picture stands at the left of their name, 24px and round, also once they are picked. It is the photo of the contact card that is theirs, or their initials. Never a name alone, never a generic icon.

**The Content First Rule.** The accent belongs to the content, never to the navigation. The sidebar has no background, border, shadow or dividing line; its current page is a Nav Fill with Ink text. If the eye lands on the navigation before the page, the navigation is too loud.

**The Ink Pill Rule.** Inside a page, selection is an ink pill, never an ember fill or an underline. Tabs, page sections, folder trees and the primary button share it. The navigation doesn't use it (Content First Rule).

**The Wash Stays in the Tile Rule.** Module washes paint only the module tile (icon chip, More-sheet tile, empty-state tile). They never become panel backgrounds, headers or charts.

**The Space Icon Rule.** The member's own items carry nothing: no icon, no dot, no color. An item from any other space (Family, Parents…) has that space's icon (`SpaceMark`: a gray line icon, 14px) right after its title, in every app, while several spaces are selected. With a single space selected there is nothing to tell apart, so no app shows any (`useIsMarked`). Always in that place, so it isn't read as one of the item's own icons. Hover or focus shows the space's name, the accessible name always has it (Mine included), and a click, or the item's menu, opens the card with who sees it. On a selected tab the icon takes the tab's text color (`text-current`); on a photo it is white on a dark shade. Where a space is named (sidebar, pickers, headings), the icon stands before the name and Mine is the word alone (the headings inside an app drop it too while one space is selected); a list keeps its names in line with an empty place (`SpaceIcon slot`). The icon on a soft disc (`SpaceBadge`) is for the space itself: settings and its card. **Spaces have no color.** Color says which calendar or address book: a small square (`ColorSquare`) in lists and in the month, as light as the events with a slightly darker outline, a soft fill for what lasts the whole day and for the blocks of Day and Week. Their panel lists them under each space's name (`BySpace`) and is the legend; an event's row and tooltip name its calendar. A new calendar or book starts on the least used color, a new space on the least used icon. Pickers list Mine first.

## Typography

**Font:** Geist Variable (sans-serif fallback), one family for everything. Tabular figures (`tnum`) and Geist's `cv11` alternates are on globally, so amounts and dates align in any list.

Large type is light and slightly tight; small type is regular or medium. Nothing in the product is bold except the household monogram initials.

### Hierarchy
- **Display** (300, 3rem / 2.25rem under 640px, line-height 1, -0.025em, `text-balance`): the Today greeting ("Good afternoon, Claire"). One per screen.
- **Headline** (300, 2.25rem, -0.025em): module page titles.
- **Title** (500, 1.375rem, `text-xl`): the lead panel's heading on a screen.
- **Title Small** (500, 1.125rem, `text-base`): other panel headings.
- **Nav** (400, 1rem): side-nav labels.
- **Body** (400, 1rem, `text-sm`, max-width 65ch): panel copy, empty states, menu items.
- **Label** (500, or 400 above a field, 0.875rem, `text-xs`): hints, roles, emails under names, badges, kbd hints.
- **Numeral** (300, -0.03em, tabular): any large amount, count or day number, via the `.numeral` class at the size of the role it sits in.

The scale is set once in `@theme`: `text-sm` is 16px and `text-xs` 14px, a step above Tailwind's.
Only text in a very small place (a calendar cell, a badge on a picture, a word in the dock) has an
explicit smaller size.

**The Light Numbers Rule.** A big number is light (300) and tight, never bold and never ember-coloured by default; attention is carried by the ember marker beside it, not by the number's weight.

## Layout

- **Shell:** max width 1600px, centred, `--gutter` around and between (16px, 24px from 1024px). Desktop (≥1024px): a 272px sidebar, bare on the ground, sticky, full height; the main column fills the rest. Below 1024px the sidebar is replaced by a compact header (logo + avatar) and a floating bottom dock.
- **Main column:** 128px bottom padding so the Ask bar and dock never cover content.
- **Today grid:** a greeting block (16px top on mobile, 40px on desktop, 24px below), then panels in a `--gutter` grid; at ≥1280px two columns at 1.4fr / 1fr, the lead panel spanning two rows on the left.
- **Panel padding:** `--panel-pad`: 20px on phones, 28px from 640px. List rows line up with it.
- **Toolbars:** above a grid of pictures (Photos), the filters are a slim toolbar on the page itself, not a panel: views, search and Select on one row. The album picker is beside the page title, level with the page's actions (`beside` of `PageHeader`). The content starts as high as it can.
- **Long lists to choose from** (albums): one button with the current choice, that opens a searchable list (`AlbumPicker`), never a row of chips that scrolls sideways. The page bar has the same button.
- **An open photo** (`PhotoViewer`): the photo alone, as large as the window lets it be, over the dimmed page: no panel, no margins of its own, no close button (a click beside it, Esc, a swipe down; a swipe aside for another photo). Its actions are round buttons on its top right corner; its details are in a drawer on the right that makes it smaller, and covers it only on a phone.
- **Calendar:** Day, Week and Month are tabs beside the title. The grid is one quiet surface: hairlines at 60% between weeks or hours, never around a day, and no grey days. Days outside the month only have softer text. Today's number is on an ink disc, the selected day on a Soft Fill, and now is a thin ink line. The hours scroll in their own pane, under the names of the days. A drag over free time draws the new event in ink, with its times. Where seven columns don't fit, the week is a list of its days.
- **A photo that is loading** is a blur of itself (`PhotoPicture`, `components/photo-picture.tsx`), never a gray box or a spinner: the same colors in the same place, and the photo fades in over it. Use it wherever a photo or a cover shows, with the `thumbhash` that comes with it. The skeleton is only for a photo still being processed.
- **Adding files:** in Photos and Documents, always from the add window (`useAddFiles`): choose, drop or paste, then pick the space and confirm. Never send a file before its space is shown.
- **Rhythm:** 4px base. Nav items and controls 44px tall; see Simple first for the smaller ones.
- **Breakpoints:** Tailwind defaults (sm 640, lg 1024, xl 1280). The shell switches at lg.

## Elevation & Depth

Three levels: the ground (with the navigation on it), solid cards for the content, and frosted bars that float over it. There is no second tier for regular content. Popovers, dialogs and sheets use the opaque popover surface with shadcn's own shadow. 

**The Modal Rule.** What a member opens to read or edit (an event, a contact, an invoice, a document, a form) is a modal over the content. A drawer is only for what is used alongside the page: the assistant, my settings opened from an app, the details of a photo, and on a phone More and the folders. `DialogContent` (`components/ui/dialog.tsx`) places it: centred in the window, both ways; on a phone, a sheet that floats 12px from the bottom, above the keyboard. Give it a `size` (sm to 3xl, `work` for an editor, `full` for a photo), never a width, a height or a position. What may be long goes in a `DialogBody`: it scrolls, and the title and the `DialogFooter` stay in view. An item's buttons are `DialogActions`: one row, Delete on the left (an icon on a phone) and Save last. `e2e/tests/modals.spec.ts` measures it.

**The One Share Rule.** Everything that can be shared has one **Share…** in its menus, with the `Share2` icon, at the same place (just above what deletes; `shareEntry` marks it), and it opens the same window (`openShare`, `components/share/`). The window has a tab for each way the item can be shared (In Homy, By link, By email, As a contact card) and none when there is only one. In Homy is always there for an item of a space; a member who can't change it sees who has it (`fixed`). An app never makes a share window, a second share entry or a link form of its own: a new way to share is a new tab for everyone. Every form of a link asks the same things in the same order: its name, how long it works, its password, then what visitors may do, each a switch with its consequence under it. A link lets visitors look until the member says otherwise. The Shared page (`routes/shared`) lists everything a member shares, of every kind: a link is always a `LinkRow`, and changing one opens the same window on its form (`edit`).

**The Floating Drawer Rule.** Every drawer floats, whatever side it comes from: 12px of the page around it (more where the device keeps an edge for itself), four round corners, never flush with the edge of the window. `SheetContent` (`components/ui/sheet.tsx`) does it: give it a `side` and a `size` (sm to 2xl), never a width, a position or corners of its own. A drawer that stands beside its content instead of over it (the details of a photo) has the same margins and corners. `e2e/tests/drawers.spec.ts` measures them. Its scrollbar stays clear of the round corners.

My settings opened from an app are a right drawer with a clear overlay (no dim, no blur): the app stays in view and shows what each setting changes.

**Shadow Vocabulary**
- **Card lift** (`0 1px 2px oklch(0.3 0.02 260 / 5%)`; dark `0 1px 2px oklch(0 0 0 / 30%)`): every `.panel`; the edge does most of the work.
- **Float** (`0 1px 1px oklch(0.3 0.02 260 / 4%), 0 12px 32px -12px oklch(0.3 0.03 260 / 18%)`; dark `0 1px 1px oklch(0 0 0 / 30%), 0 16px 40px -16px oklch(0 0 0 / 60%)`): `.panel-floating` only, the Ask bar and the dock.
- **Tile lift** (`inset 0 1px 0 oklch(1 0 0 / 55%), 0 4px 12px -6px oklch(0.4 0.05 40 / 30%)`): module tiles only; the inner highlight gives the painted chip its soft, glazed edge.

**Frost:** `backdrop-filter: blur(24px) saturate(1.4)` on `.panel-floating` only; under `prefers-reduced-transparency: reduce` it turns solid with no blur. Cards never blur.

**The One Layer Rule.** Panels do not nest inside panels. Inside a panel, group with spacing, hairlines or Hush fills, never another card.

**Scrollbars.** Whatever scrolls inside the page (a drawer, a dialog, a list, the calendar's hours) has a slim thumb in soft ink without a track. `index.css` gives it to everything, so components add nothing. The page itself keeps the browser's own scrollbar.

## Shapes

- **Panels:** 16px corners.
- **Rows inside a panel** (the fill on hover or selection): 8px corners, `rounded-row`: the panel's corners less the space around the row, never rounder than the panel that holds them.
- **Pills:** fully round for every selection and action inside a page, and for the dock and Ask bar: primary buttons, tabs and the tab list, icon buttons, badges.
- **Module tiles:** 10px corners (soft squares, not circles), 36px in a panel header, 48px for a lead panel or the More sheet, 56px in an empty state.
- **Sidebar rows:** 10px corners (pages, household, spaces, settings, account), all from `navRow`.
- **Modal, drawer:** 22px (`rounded-3xl`), all four corners.
- **Inputs:** shadcn's `rounded-lg` corner (0.625rem); text fields are not pills.
- **Field labels:** a caption above the field (`Label`): 14px, regular, Ink Soft, so that what the member typed stands out, not its name. The text beside a checkbox or a switch is content: 16px medium in Ink, `<Label variant="choice">`. A group of controls is named by `<Legend>`, the same caption. A hint goes under the field, 14px (`text-xs`). Never write the style of a label by hand: a form that does is left behind when the style changes (`labels.test.ts` finds them). Settings sheets use `settings-fields.tsx`.
- **Borders:** 1px, Hairline or Card Edge only.

## Components

**Panel** — the card every module puts its content on. Card fill, Card Edge 1px, Card lift shadow, 16px radius, `--panel-pad` inside. Header row: module tile, title, and a ghost round "open" link (ArrowUpRight) at the far end.

**Module tile** — a painted chip that tells you which module you are in. `--tile-<id>` wash, Tile Ink icon (lucide, 1.75 stroke), Tile lift shadow, 10px radius.

**Primary button (ink pill)** — the one action per panel. Ink Pill fill, Paper text, 44px tall (`size="sm"`, 40px, inside panels), 20px horizontal padding, body size at 500, optional 16px leading icon. Hover: 90% opacity (or primary/80 on the shadcn Button). Focus: the Focus outline (below). Disabled: 50% opacity. Use shadcn `Button` as is: it is a pill by default.

**Ghost icon button** — round, 40px (44px on touch), Ink Soft icon; hover fills Hush and darkens to Ink.

**Destructive button** — two variants of the shadcn Button, never classes of your own. `variant="destructive"` (Brick text on a Brick wash) where the neutral buttons beside it are filled or outlined, and to confirm in a dialog. `variant="destructive-ghost"` (Brick text; hover adds the wash) in rows, for icons, and for the quiet button at the start of a dialog's footer. In a menu, `destructive: true` on the `ItemAction`.

**Side navigation** — bare on the ground: logo, household switcher (from two households), space selector (the icons and names of the selected spaces; a click switches to a space, ⌘ or Ctrl + click or a long press adds or removes one, and the menu says so), module list, household settings, user menu. One plain list, without headings. Rows are 44px (56px with a mark: household, account) with 10px corners, a 20px icon (1.75 stroke) and Nav text in Ink Soft; hover darkens to Ink on a faint Nav Fill. The active item sits on a single Nav Fill that glides between rows (320ms, cubic-bezier(0.16, 1, 0.3, 1)); its label turns Ink at 500. Every row takes `navRow` (`components/shell/nav-row.ts`), so icons and labels keep to two vertical lines.

**Mobile dock** — a frosted pill fixed 12px from the bottom: Today, Inbox, the camera, one app (Calendar), Ask (ember spark), More, each with a short word under its icon. The active target has a Nav Fill with an Ink icon. More opens a bottom sheet with the household switcher (from two households), the space selector and a 3-column grid of painted module tiles.

**Ask bar** — the always-present way to talk to Homy. A 48px frosted pill, bottom-centre over the main column, max 32rem wide: ember spark, "Ask Homy anything…", and a ⌘K kbd hint on a Hush chip. Opens the command palette; ⌘K (Ctrl+K elsewhere) toggles it anywhere.

**Tabs** — shadcn Tabs on a 44px pill track (Soft Fill, Hairline ring, 4px padding); the active trigger is the ink pill.

**Household switcher** — a bare 56px sidebar row: 36px monogram on Nav Fill, household name and role, chevrons; opens a dropdown of households.

**Profile menu** — opens on the avatar, name and email of who is signed in, then Settings, Installation (its administrators) and, after a line, Sign out.

**Options menu** — `PageMenu`, an outlined round "…" beside the main action. It takes the same action list as item menus.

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
  button around a round icon. A control with no radius of its own gets 8px corners while focused.

**Navigation**
- "Skip to content" is the first Tab stop on every screen. It moves focus to `main`.
- Opening another module moves focus to its page, so Tab continues there, not back in the sidebar.
- `g` then a letter opens a module (`key` in its manifest: `g t` Today, `g i` Inbox, `g f` Files,
  `g m` Money, `g d` Documents, `g c` Calendar, `g o` Contacts, `g s` Shopping, `g k` Todo, `g p` Photos,
  `g r` Chores, `g w` Rewards), `g ,` Settings and `g h` Household settings. ⌘K (Ctrl+K elsewhere) opens the
  command palette.
- `?` lists the shortcuts. A page with shortcuts of its own (Files) marks its root
  `data-page-shortcuts` and shows its own list instead.
- Shift+F10 or the Menu key opens the context menu of what has focus, with its first action focused.
- Shortcuts never fire while typing in a field or while a dialog, menu or popover is open.

**Command palette** (`components/shell/palette/`)
- It finds what exists, without code of its own: the actions a page gives its `PageHeader`, the apps
  and their `sections`, the settings pages, and what an app lists under `create` in its manifest
  (the page opens its form on `?open=new`, see `useOpenParam`).
- A new app gives its `create`, and its other names in `palette.keywords` (EN and FR).
- One line per row: icon, name, and where it is in Ink Soft. Nothing in it deletes.
- Apps answer in a fixed order, five items each and "See all in…", whoever answers first. A row the
  member chose never moves. What an app finds is in `usePaletteSearch`
  (`packages/core/src/palette-search.ts`), and where it opens in `palette/found.tsx`.
- A page that shows one item at a time opens it from `?open=<id>` and calls `useRecentItem`, so the
  palette offers it again.
- What can be done to an item without opening it is in `palette/actions.tsx`: ⌘Enter lists it, right
  click and a long press too. It never deletes, and says what it did in a toast.
- A line that adds something ("add milk", "dentist Tuesday 14:00", see `quick-add.ts`) says in full
  what it will add before Enter, then offers Undo and Open. When it isn't sure, it offers nothing.

**File editor** (`components/editor/`)
- It is a large window over whatever opened it, with the page in view around it (`size="work"`); on a phone it
  fills the screen. `openEditor(file)`, and `showVersions(file)` for the earlier
  versions. ⌘S saves; Esc closes the search bar, then the editor, which asks first when something isn't saved.
- Tab leaves the text, as everywhere; ⌘[ and ⌘] indent. The text shows the outline when Tab brought the focus.
- In a table, Enter and ↑/↓ change row, Tab changes cell. The row and column names hold their actions.
- Save is `aria-disabled`, never `disabled`: it keeps the focus after a save.
- Pictures (`picture-editor.tsx`): the picture on black in the middle, its tools under it, one group at a time
  (Crop, Light). The frame and its corners move with the arrow keys, further with Shift. Sliders are the shadcn
  `Slider`, with their name and value above.
- PDFs (`pdf-editor.tsx`): the pages on gray, the tools under them. A tool is picked, then the page pressed; with
  the keyboard it puts its mark in the middle of the page on screen. What is selected replaces the tools with
  its own (words, color, size, remove). Esc lets go of the tool or the mark before it closes the editor.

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
- **Do** build every module surface from `.panel` (Card, 16px corners, Card lift shadow) on the Ground.
- **Do** keep the navigation bare and quieter than the page beside it.
- **Do** mark the current selection inside a page with the ink pill (oklch(0.19 0.01 260)), and use it for the single primary action of a panel.
- **Do** keep Ember (oklch(0.64 0.2 35)) for what needs attention: due and overdue bills, items to review, copy-now notices, focus rings.
- **Do** give each new module one `--tile-<id>` radial wash and register it in `src/lib/modules.ts`; show it only in that module's tiles.
- **Do** set large amounts, counts and dates with `.numeral` (300 weight, -0.03em, tabular figures).
- **Do** use Geist Variable only, with light (300) for Display and Headline and medium (500) for panel titles.
- **Do** use shadcn/ui components, themed through the tokens in `src/index.css`; buttons are pills already.
- **Do** keep the Ask bar and dock on every authenticated screen, with 128px bottom clearance in the main column.
- **Do** make everything work with the keyboard, with the Ember focus outline on what has focus (see Keyboard).
- **Do** honour `prefers-reduced-transparency` (solid floating bars) and `prefers-reduced-motion` (nothing moves: see Motion).

### Don't:
- **Don't** make Homy look like banking software: no dense tables of grey rows, no navy-and-gold, no bold red/green ledgers.
- **Don't** let anything jump: what appears, leaves or changes place has a transition (see Motion).
- **Don't** make it look like a toy: no mascots, no saturated full-panel gradients, no bouncy motion.
- **Don't** build a generic SaaS dashboard: no grids of identical KPI cards, no chart-first home screen.
- **Don't** pack it dense: never more than a few panels per view and never under a 16px gap.
- **Don't** make a control smaller than Simple first allows, or fill a header with icon buttons.
- **Don't** leave a destructive action grey, or red only on hover (The Red Means Gone Rule).
- **Don't** use Ember for decoration, headings or selection. (It is `--chart-1`, so in charts it marks the series that needs attention, not just the first one.)
- **Don't** paint a module wash on a panel, header or chart; it lives in the tile.
- **Don't** nest a panel inside a panel.
- **Don't** give the navigation a background, a border or the ink pill.
- **Don't** set large numbers or greetings in bold.
- **Don't** introduce a second accent hue or a second typeface.
