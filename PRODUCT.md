# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Tauri 2 webview on desktop and iOS/Android. Shared, platform-agnostic React logic lives in
`packages/core` so a React Native client can be added later.)

## Stack

Server: Rust + Axum + Postgres/pgvector. App: Tauri 2 + React 19 + Vite + Tailwind v4,
TanStack Router/Query, shadcn/ui as the component library (themed via tokens). Shared logic: `packages/core`.

## Users

A family household. One or two adults usually run the household admin (bills, insurance letters,
taxes, subscriptions, the budget), while partners and older kids share the calendar, contacts and
shopping lists. They use Homy in short bursts: at the kitchen table with a pile of mail, on the
phone at the supermarket, at a laptop at month end paying bills. Homy is for all of them:
children from about 8 years old and adults who aren't at ease with technology use the same screens
as the person who runs the household. The main things are plain to see; the powerful ones are one
step away in menus. The job is "keep our household
admin under control without it taking over our evenings".

## Product Purpose

One self-hosted place for the paperwork and logistics of a home: documents, invoices,
subscriptions, accounts and budget, calendar, contacts and shopping. Any document can be dropped
in from the app, the phone camera or a chat message (Telegram/WhatsApp via OpenClaw). AI reads it
and files it in the right place. Success means nothing is lost, no bill is paid late, and anyone in
the household can find any document in seconds.

## Positioning

Self-hosted and private: the family owns the server and the data. A single inbox where AI turns
photographed paper into structured, linked records (invoice → due date in the calendar → payment
in the budget → original scan in documents). It is reachable from the messaging apps the family
already uses.

## Operating Context

Paper mail, PDF invoices from email, Swiss QR-bills, bank CSV/camt.053 exports, phone photos of
receipts, shared shopping trips, recurring subscriptions. Usage mixes quick mobile captures and
longer desktop review sessions (month end, tax season).

## Capabilities and Constraints

- Modules: Inbox (scan and route), Documents, Invoices, Subscriptions, Accounts & transactions,
  Budget, Calendar, Contacts, Shopping lists, Assistant (chat). Later: Photos and others.
- Multi-user households with roles (owner, admin, member) and invites.
- Default currency CHF; amounts are stored in minor units.
- UI languages: English (default) and French.
- AI is pluggable: Claude by default, Ollama for fully local setups. AI suggestions are always
  reviewable; nothing is filed silently below the confidence threshold.

## Brand Commitments

- Name: Homy.
- Voice: calm and practical. Clear, trustworthy, quietly friendly; few exclamation marks; no hype.
  Copy names the action and the money involved precisely.

## Evidence on Hand

No real customer content, testimonials or metrics exist. Demo data must be labeled synthetic.

## Product Principles

1. Capture in seconds, organize later: getting something into Homy must never require deciding
   where it goes.
2. Everything is linked: an invoice knows its document, its payee contact, its due date and its
   payment.
3. The household owns its data: self-hosted, exportable, no lock-in.
4. AI proposes, people decide: suggestions are visible, explained and easy to correct.
5. Calm by default: surface what needs attention today; keep everything else quiet.
6. Mine first: what a member adds is theirs until they choose to share it. Mine is the normal
   space; Family and every other space are the exception, picked on purpose and shown as such.

## Accessibility & Inclusion

Target WCAG 2.2 AA. Must be usable one-handed on a phone and by less technical family members.
