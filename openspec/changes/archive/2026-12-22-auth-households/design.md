# Design

## Context

There is a single self-hosted server, and clients are the Tauri app and agents. There is no
third-party identity provider.

## Goals / Non-Goals

**Goals:** simple, revocable credentials, and strict household scoping.
**Non-Goals:** stateless JWT, SSO.

## Decisions

- **Opaque bearer tokens, not JWT.** Tokens are 32 random bytes, base64url, prefixed `hs_`
  (session) or `hk_` (API key). Only the SHA-256 hash is stored. Each request costs one indexed
  lookup, which is negligible for a household server, and in exchange revocation is immediate
  and no signing key has to be managed. This replaces the access/refresh pair from the initial
  plan.
- **Sessions** last 30 days and slide: `expires_at` is extended when a session is used and less
  than 15 days remain.
- **Active household.** Session requests pick their household with the `X-Household-Id` header.
  Without it, the user's oldest membership is used. API tokens are bound to one household, and
  the header is ignored for them.
- **Signup policy.** Open registration is allowed while the server has no users (the first user
  becomes owner of a new household). After that, registration needs an invite code unless
  `HOMY_ALLOW_SIGNUP=true`.
- **Roles.** `owner` > `admin` > `member`. Members can use every module. Admins can also invite
  people and manage members. Owners can also delete the household and change roles.
- **Code placement.** The domain plus SQL lives in `homy-core::{auth, households}`, and the HTTP
  layer lives in `homy-api::routes`. `Auth` is an axum `FromRequestParts` extractor.

## Risks / Trade-offs

- [A leaked token is valid until it is revoked or expires] → API tokens can be listed and revoked
  from the app, and `last_used_at` is shown.
