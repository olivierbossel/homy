## Why
A babysitter or grandparents need the Family calendar and shopping lists, not the household's bills,
documents or assistant, and only for a while. Children upload freely, but what they put in the Family
space is seen by everyone, so parents want to check it first.

## What Changes
- A third member profile, **guest**: Calendar and Shopping only (never more, whatever the apps
  settings), no Inbox, no storage, AI off, chat channels off by default, member role only.
- A guest's **last day** (`access_until`). After it, the household answers 403 and the app shows
  "Your guest access has ended" with a sign-out button. The owner can move or clear the date.
- Invites carry a profile and a last day, so the owner can invite a child or a guest directly.
- **Upload approval** for children (`uploads_need_approval`, on by default for children): a document or
  photo a child puts in Family, by upload, Inbox filing or moving, stays in their space marked
  "Waiting for approval" until the owner or an admin shares it (or keeps it private).
- Guardians get a "Waiting for your OK" card on Today with Share / Keep private.

## Non-goals
- No approval for events or shopping lists (they are not uploads).
- No notifications in chat channels for approvals.
- Guests cannot be admins; no per-guest app picker beyond Calendar and Shopping.

## Impact
- server: migration `0019_guests_approval.sql`; `members.rs`, `households.rs` (invites), `spaces.rs`
  (`place`, `set_awaiting`), new `approvals.rs`; documents, photos and inbox filing; `NoGuests` route marker.
- client: member sheet, invite form, Today approvals card, awaiting marks, access-ended screen, guest
  navigation.
