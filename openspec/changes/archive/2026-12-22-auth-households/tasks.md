# Tasks

## 1. Server

- [x] 1.1 Migration for users, households, household_members, sessions, api_tokens, invites; server starts and migrates
- [x] 1.2 `homy-core::auth`: password hashing, token generation/hashing, register/login/logout, session lookup; unit tests for hashing
- [x] 1.3 `homy-core::households`: me, update, invites, members; role checks
- [x] 1.4 `Auth` extractor (bearer + X-Household-Id) and routes under /api/auth, /api/me, /api/households, /api/tokens with OpenAPI annotations

## 2. Tests

- [x] 2.1 Integration tests: first-user registration, closed signup, duplicate email, wrong password, logout, X-Household-Id 403, API token use and revoke, invite join and reuse, member cannot rename, last owner protection
