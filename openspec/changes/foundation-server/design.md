# Design

## Context

Greenfield. The server must be easy to self-host (one binary plus Postgres) and serve both the
Tauri app and agents.

## Goals / Non-Goals

**Goals:** a layered workspace that later modules extend without touching each other, and an
OpenAPI document generated from code so the TS client never drifts.

**Non-Goals:** multi-tenant SaaS concerns, horizontal scaling.

## Decisions

- **Axum 0.8 + tokio.** The de facto async Rust web stack, built on tower middleware.
- **sqlx with runtime-checked queries** (`query_as` + `FromRow`), not compile-time macros, so
  building does not need a live database. Integration tests cover the SQL instead.
- **Migrations embedded** with `sqlx::migrate!` and run at startup. Self-hosters upgrade by
  replacing the binary.
- **utoipa 5** derives OpenAPI from handlers and types. Each module adds an `OpenApi` struct that
  is nested into the root document.
- **Error model.** `homy_core::Error` (NotFound, Validation, Unauthorized, Forbidden, Conflict,
  Internal) maps to HTTP status codes and to the body `{ "error": { "code", "message" } }`.
- **IDs are UUID v7** (time-ordered, good for B-tree indexes). Times are `timestamptz`, handled
  as `chrono::DateTime<Utc>`.
- **Postgres image `pgvector/pgvector:pg17`** on host port 5433, so it does not clash with a
  local Postgres.

## Risks / Trade-offs

- [Runtime-checked SQL can fail at runtime] → every repository function has an integration test
  against a real database (`#[sqlx::test]`).
