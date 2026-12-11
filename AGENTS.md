# AGENTS.md

Guide for the reddit-clone backend. Keep changes consistent with the structure below.

## Stack

- **axum** for the HTTP layer, **tokio** for the runtime.
- **sqlx** + **PostgreSQL** for persistence (runtime queries, not the compile-time macros).
- **garde** for request validation (derive-based, Zod-like rules).
- **serde** for (de)serialization, **uuid**/**chrono** for ids and timestamps.
- **argon2** for password hashing, **jsonwebtoken** for bearer tokens, **reqwest** for
  the Google OAuth token/userinfo calls.

## Layered architecture: controller -> service -> repository

Every feature is a module under `src/<feature>/` with the same four files (a feature
may add extra internal files, e.g. `auth/guard.rs` and `auth/google.rs`):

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
  auth/          # same four files, plus:
    guard.rs     # AuthUser extractor (bearer-token guard) + JWT encode/decode
    google.rs    # Google OAuth: consent URL + code→token→userinfo exchange
```

Both `users` and `auth` exist today; add more by copying that shape.

To add a feature (e.g. `votes`):

1. `cargo new`-style: create `src/votes/` with the four files + `mod.rs` declaring them.
2. Add `mod votes;` in `main.rs`.
3. `.merge(crate::votes::controller::routes())` in `app.rs`.
4. Add the table in a new `migrations/000N_<name>.sql`.

## State and wiring

`AppState` (in `app.rs`) holds the shared `PgPool` plus auth config
(`jwt_secret`, `jwt_ttl_secs`, `google_oauth`), and is cloned into every handler
via `State(state)`. Services are constructed per-request —
`XService::new(state.db.clone())` for feature services; `AuthService::new(...)` also
takes the auth config (the pool is an `Arc` internally, so cloning is cheap).

## Auth & guards

- The `auth` module owns `POST /auth/*` but writes to the same `users` table as the
  `users` module (credentials, `email_verified_at`, `role`). OAuth links live in
  `user_identities`; one-time email-verification / password-reset tokens in
  `auth_tokens` (stored as SHA-256 hashes, single-use, expiry-checked).
- Passwords are hashed with **Argon2id**; the policy (8+ chars, uppercase, number,
  special) is a garde `custom` rule in `auth/model.rs` and surfaces as a normal 422.
- Login and Google both end in a **JWT**. The `AuthUser` extractor
  (`auth/guard.rs`) validates `Authorization: Bearer <jwt>` and yields `user_id`,
  rejecting with `AppError::unauthorized(...)` (401) and an explanatory message.
- Google uses the server-side **authorization-code flow** (we never trust the
  frontend): `GET /auth/google` redirects to Google and sets a short-lived HttpOnly
  `oauth_state` cookie; `GET /auth/google/callback` checks `state` against that
  cookie, exchanges `code` for tokens using the client secret
  (`oauth2.googleapis.com/token`), fetches the profile from Google's `userinfo`,
  then links or creates the user. All of `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`,
  `GOOGLE_REDIRECT_URI` must be set; otherwise Google login is disabled.
- **To protect a route**, add `auth: AuthUser` as a handler argument; the router
  state already carries the secret, so no per-route setup is needed:

  ```rust
  async fn profile(State(state): State<AppState>, auth: AuthUser) -> Result<Api<User>, AppError> {
      let user = UserService::new(state.db).get(auth.user_id).await?;
      Ok(Api::ok("Your profile retrieved successfully", user))
  }
  ```

  `AuthUser` lives in `crate::auth::guard`; other modules depend on it the same way.
- Email delivery is **not wired yet** — `register`/`forgot-password` return the token
  in the response body. Remove that field once sending is added.

## Responses

Every response uses one envelope (`src/response.rs`), NestJS-style:

```json
{ "status_code": 200, "message": "All users retrieved successfully", "data": { }, "errors": null }
```

- `data` is **always** present, `null` when there is none.
- `errors` is **only** present on `422` validation failures, as a non-empty array of
  `{ "field": "...", "message": "..." }`. It is omitted otherwise.
- `status_code` mirrors the HTTP status.

Controllers return **only the success value**, wrapped once via `Api`:
`Ok(Api::ok("All users retrieved successfully", value))` for reads, `Ok(Api::created("User account created successfully", value))`
for creates — the first argument is an endpoint-specific, informative message (never a
generic "OK"). The envelope and HTTP status are added by `Api`'s `IntoResponse` (like a
Nest interceptor). Handlers still return `Result<_, AppError>` so `?` bubbles failures to
the error handler.

## Errors

`AppError` (`src/error.rs`) is the single error type crossing layer boundaries, and the
catch-all exception filter: it maps to the envelope + HTTP status in one place. Add a
variant and its status in `parts()` when a new failure mode appears.

| Variant | HTTP | `errors` |
|---------|------|----------|
| `NotFound(String)` | 404 | – |
| `Unauthorized(String)` | 401 | – |
| `Forbidden(String)` | 403 | – |
| `Validation(Vec<FieldError>)` | 422 | yes |
| `Internal(String)` | 500 | – |
| `Database` | 500 | – |

Each message-bearing variant carries a client-facing sentence explaining the concrete
failure (e.g. "The password is incorrect for this account", not "unauthorized"); build them with
the `AppError::not_found/unauthorized/forbidden/unavailable/internal` helpers. Add a
variant and its status in `parts()` when a new failure mode appears.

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
- **Env changes go in both `.env` and `.env.example`.** When you add or change a
  variable, update `.env` *and* `.env.example` with the same keys and comments
  (`.env` holds real values, `.env.example` leaves secrets blank). Never update only
  `.env.example`.
- Handlers return `Result<Api<T>, AppError>` (or `Result<Api<Vec<T>>, AppError>`); use `Api::ok(msg, value)` for reads and `Api::created(msg, value)` for writes, with a per-endpoint informative `message`.
- The controller's `Json(input): Json<Create…>` payload is a garde-validated model.
- Keep the controller body to a few lines: build service, call it, wrap in `Json`.

## Run

```sh
createdb reddit_clone            # or create it however you like
cp .env.example .env             # set DATABASE_URL
cargo run                        # runs migrations on boot, no dummy data

cargo run --bin seed             # optional: insert dummy data (seeds/seed.sql)
```

Endpoints: `GET /users`, `POST /users`, `GET /users/{id}`, `GET /users/profile` (Bearer),
`POST /users/profile/{avatar,banner}/presign` + `PUT /users/profile/{avatar,banner}` (Bearer uploads),
`POST /auth/{register,login,forgot-password,reset-password,verify-email}`, and
`GET /auth/google` + `GET /auth/google/callback` (OAuth code flow).

### API docs (OpenAPI)

The `docs` module assembles one OpenAPI 3 document and serves it over HTTP:
`GET /api/v1/openapi.json` (the spec, with the guide in `info.description`) and
`GET /api/v1/docs` (Swagger UI). The spec is **hand-written JSON** — there is no
code generation and controllers/models carry no documentation code. Each feature
contributes a `docs.rs` exposing `paths()` and `schemas()` (each a JSON object),
merged in `docs::openapi()`; schemas link by name across features, so `User` is
one `$ref`. `docs::openapi()` also owns the shared envelope schemas (`ApiError`,
`ApiValidationError`, `FieldError`) and the `envelope`/`response`/`error_response`
/`validation_response` helpers the feature files build with. The prose guide for
agents lives in `src/docs/guide.md`, embedded at compile time. Rules that garde
enforces but JSON Schema can't express are written into the guide and field
descriptions.

Auth env: `JWT_SECRET` (random per boot if unset), `JWT_TTL_SECS`, and
`GOOGLE_CLIENT_ID` + `GOOGLE_CLIENT_SECRET` + `GOOGLE_REDIRECT_URI` (all three for Google).

### Uploads (storage)

The `storage` module owns S3 access but has **no HTTP layer**: it exposes
`StorageService::presign_put(kind, owner_id, content_type)` and `public_url(key)`,
plus the key layout/allowlist in `keys.rs`. Uploads are disabled unless `S3_BUCKET`
and `CDN_BASE_URL` are set (`AppState::storage: Option<StorageService>`); handlers
return `AppError::Unavailable` (503) when off. The bucket is private and reads go
through CloudFront + OAC, so the app only ever **stores** the fixed public URL — it
never serves files or signs reads. Presigning is a write path: the client PUTs the
bytes to the presigned URL, then confirms. Confirm validates the key
(`keys::is_valid_key`) before saving, so a client cannot store another user's object
or an arbitrary path. Writes to `users.avatar_url`/`banner_url` live in the `users`
module (controller -> service -> repository); the users service calls the storage
service for presigning. Env: `S3_BUCKET`, `CDN_BASE_URL`, `AWS_REGION`,
`S3_PRESIGN_EXPIRY_SECS` (+ standard AWS credential env).
