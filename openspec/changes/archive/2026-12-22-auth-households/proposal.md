# Proposal

## Why

Homy holds a household's most private data. Every request must be tied to a person and to a
household, and agents (OpenClaw) need their own revocable credentials.

## What Changes

- Accounts with email + password (Argon2id). Registration, login and logout.
- Households with members and roles (owner, admin, member). One user can belong to several
  households.
- Invitations: an owner or admin creates a single-use invite code. A new or existing user redeems
  it to join.
- Session tokens for the apps. Personal API tokens, bound to one household, for agents and scripts.
- An auth extractor that gives every handler `user_id`, `household_id` and `role`.

## Capabilities

### New Capabilities
- `auth`: accounts, sessions, API tokens and request authentication.
- `households`: households, membership, roles and invitations.

### Modified Capabilities
- None.

## Non-goals

- OAuth/OIDC login, 2FA and password reset by email (later changes).

## Impact

New tables (`users`, `households`, `household_members`, `sessions`, `api_tokens`, `invites`).
New endpoints under `/api/auth`, `/api/me`, `/api/households`, `/api/tokens`.
