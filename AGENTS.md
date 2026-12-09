# AGENTS.md

Guide for the reddit-clone backend. Keep changes consistent with the structure below.

## Stack

- **axum** for the HTTP layer, **tokio** for the runtime.
- **sqlx** + **PostgreSQL** for persistence (runtime queries, not the compile-time macros).
- **garde** for request validation (derive-based, Zod-like rules).
- **serde** for (de)serialization, **uuid**/**chrono** for ids and timestamps.

## Layered architecture: controller -> service -> repository

Every feature is a module under `src/<feature>/` with the same four files:

| File | Responsibility | Allowed to talk to |
|------|----------------|--------------------|
| `controller.rs` | HTTP: routes, extractors, status codes. Thin. | service |
| `service.rs` | Business rules, orchestration, error mapping. | repository |
| `repository.rs` | SQL only. Maps rows to models. | database |
| `model.rs` | Request/response structs shared across the layers. | - |

Rules:

- A layer only calls the layer directly below it. Never skip a layer.
- `controller` never touches `sqlx::PgPool` directly; it builds a service from `state.db`.
- `repository` returns `Result<_, sqlx::Error>`. `service` converts to `AppError`. Only the controller returns HTTP responses.
- Add new endpoints/rules in `service` first, then wire them in `controller`.

## Feature module layout

```
src/
  main.rs        # bootstrap: env, tracing, db pool, migrations, serve
  app.rs         # AppState + top-level Router; merges each feature's routes()
  config.rs      # Config::from_env()
  db.rs          # pool creation
  error.rs       # AppError + IntoResponse
  response.rs    # ApiResponse envelope + Api<T> success wrapper
  users/
    mod.rs
    controller.rs
    service.rs
    repository.rs
    model.rs
```

Only the `users` feature exists today; add more by copying that shape.

To add a feature (e.g. `votes`):

1. `cargo new`-style: create `src/votes/` with the four files + `mod.rs` declaring them.
2. Add `mod votes;` in `main.rs`.
3. `.merge(crate::votes::controller::routes())` in `app.rs`.
4. Add the table in a new `migrations/000N_<name>.sql`.

## State and wiring

`AppState` (in `app.rs`) holds the shared `PgPool` and is cloned into every handler
via `State(state)`. Services are constructed per-request: `XService::new(state.db.clone())`
(the pool is an `Arc` internally, so cloning is cheap).

## Responses

Every response uses one envelope (`src/response.rs`), NestJS-style:

```json
{ "status_code": 200, "message": "OK", "data": { }, "errors": null }
```

- `data` is **always** present, `null` when there is none.
- `errors` is **only** present on `422` validation failures, as a non-empty array of
  `{ "field": "...", "message": "..." }`. It is omitted otherwise.
- `status_code` mirrors the HTTP status.

Controllers return **only the success value**, wrapped once via `Api`:
`Ok(Api::ok(value))` for reads, `Ok(Api::created(value))` for creates. The envelope and
HTTP status are added by `Api`'s `IntoResponse` (like a Nest interceptor). Handlers
still return `Result<_, AppError>` so `?` bubbles failures to the error handler.

## Errors

`AppError` (`src/error.rs`) is the single error type crossing layer boundaries, and the
catch-all exception filter: it maps to the envelope + HTTP status in one place. Add a
variant and its status in `parts()` when a new failure mode appears.

| Variant | HTTP | `errors` |
|---------|------|----------|
| `NotFound` | 404 | – |
| `Unauthorized` | 401 | – |
| `Forbidden` | 403 | – |
| `Validation(Vec<FieldError>)` | 422 | yes |
| `Database` | 500 | – |

Validation is declarative via **garde** on the request models (Zod-like schemas, not
`if` chains), e.g.:

```rust
#[derive(Deserialize, Validate)]
pub struct CreateUser {
    #[garde(length(min = 1))]
    pub username: String,
    #[garde(email)]
    pub email: String,
}
```

The service calls `input.validate()?`. garde's `Report` becomes `AppError::Validation`
through `impl From<garde::Report> for AppError` (in `error.rs`), which turns each
`(Path, Error)` into a `FieldError { field, message }`. To add rules, annotate the
model; to change wording, implement garde's `I18n` (per-rule `message = "..."` is not
available in garde 0.23). Never build a response in a controller or service.

Known gap: axum's own extractor rejections (malformed JSON body, wrong content-type,
unknown route) still emit axum's default plain-text body, not this envelope. Wrap
`Json`/add a `fallback` if you need those standardized too.

## Database

- Schema lives in `migrations/NNNN_<name>.sql`, applied automatically at startup by `sqlx::migrate!()`.
- Dummy/seed data lives in `seeds/seed.sql`, **not** in `migrations/`. Run it explicitly
  with `cargo run --bin seed` (or `psql "$DATABASE_URL" -f seeds/seed.sql`). It is
  idempotent (`ON CONFLICT (id) DO NOTHING`) and assumes the schema already exists.
- Use plain `sqlx::query_as::<_, Model>("...")` with `$1` placeholders and `.bind(...)`.
  Do not use the `query!` macros (they require a live/offline database at build time).
- Models derive `sqlx::FromRow`. Keep `SELECT` column lists explicit.

## Conventions

- `snake_case` for functions/vars, `PascalCase` for types, files as listed above.
- Handlers return `Result<Api<T>, AppError>` (or `Result<Api<Vec<T>>, AppError>`); use `Api::ok` for reads and `Api::created` for writes.
- The controller's `Json(input): Json<Create…>` payload is a garde-validated model.
- Keep the controller body to a few lines: build service, call it, wrap in `Json`.

## Run

```sh
createdb reddit_clone            # or create it however you like
cp .env.example .env             # set DATABASE_URL
cargo run                        # runs migrations on boot, no dummy data

cargo run --bin seed             # optional: insert dummy data (seeds/seed.sql)
```

Endpoints: `GET /users`, `POST /users`, `GET /users/{id}`.
