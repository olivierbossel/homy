# Tasks

## 1. Server workspace

- [x] 1.1 Create the cargo workspace with `homy-core`, `homy-db` and `homy-api`; `cargo build` succeeds
- [x] 1.2 Config loading from env/.env with a clear error for missing values; unit test for parsing
- [x] 1.3 `homy_core::Error` with HTTP mapping and JSON body; unit test for status and body

## 2. Database

- [x] 2.1 `docker-compose.yml` with `pgvector/pgvector:pg17` on port 5433, plus `.env.example`
- [x] 2.2 Pool creation and embedded migrations (initial migration enables `vector` and `pgcrypto`); verified by the server starting on an empty database

## 3. HTTP

- [x] 3.1 Router with `/api/health`, `/api/openapi.json`, JSON 404 fallback, tracing, CORS, graceful shutdown
- [x] 3.2 Integration tests: health returns 200, unknown route returns the 404 error body, OpenAPI contains `/api/health`
