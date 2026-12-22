## 1. Server
- [x] 1.1 Migration: guest profile, `access_until`, `uploads_need_approval`, invite profile, `family_requested_at`
- [x] 1.2 Guest policy defaults, apps limited to Calendar and Shopping, expiry in the auth context
- [x] 1.3 Invites with a profile and last day; `NoGuests` on Inbox routes
- [x] 1.4 `spaces::place` / `set_awaiting` in document and photo uploads, Inbox filing and moves
- [x] 1.5 Approvals list and decision endpoints
- [x] 1.6 Integration tests (`tests/guests.rs`)

## 2. App
- [x] 2.1 Invite as adult, child or guest with a last day; guest badge in the member list
- [x] 2.2 Member sheet: guest profile and last day, child approval switch, guest apps only
- [x] 2.3 Today approvals card for guardians; waiting marks in Documents and Photos
- [x] 2.4 Guests: no Inbox, scan button or review card; access-ended screen
- [x] 2.5 EN/FR strings

## 3. Tests
- [x] 3.1 E2E (`e2e/tests/guests.spec.ts`): guest invite, guest view, expiry, approval flow, approval off, mobile dock
