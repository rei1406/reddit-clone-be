# reddit-clone

A Reddit-style backend built with **axum**, **tokio**, **sqlx**, and **PostgreSQL**.

Layered architecture (`controller -> service -> repository`), organized module-by-feature.
See [AGENTS.md](AGENTS.md) for the conventions and patterns.

## Requirements

- Rust (stable) and Cargo
- A running PostgreSQL server
- `psql` / `createdb` (optional but handy)

## Setup

```sh
# 1. Create the database
createdb reddit_clone

# 2. Configure the connection
cp .env.example .env
# then edit .env if your Postgres credentials differ
```

Or run Postgres in a container instead of installing it (named `reddit_clone`,
credentials `postgres`/`postgres`, matching `.env.example`):

```sh
podman compose up -d      # or: docker compose up -d
podman compose down       # stop (data persists in the `pgdata` volume)
```

The compose file `docker-compose.yml` uses `docker.io/library/postgres:18.7-alpine`
with the database `reddit_clone`.

`.env` keys:

| Key            | Default                                                     | Purpose                |
|----------------|-------------------------------------------------------------|------------------------|
| `DATABASE_URL` | `postgres://postgres:postgres@localhost:5432/reddit_clone`  | Postgres connection    |
| `PORT`         | `3000`                                                      | HTTP port              |
| `RUST_LOG`     | `info`                                                      | Log level              |
| `JWT_SECRET`   | random per boot                                             | Access-token signing key |
| `JWT_TTL_SECS` | `604800`                                                    | Access-token lifetime  |
| `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET` / `GOOGLE_REDIRECT_URI` | *(unset)* | Enables Google login (all three required) |
| `S3_BUCKET` / `CDN_BASE_URL` | *(unset)* | Enables file uploads (both required) |
| `AWS_REGION` | `us-east-1` | S3 region (creds via `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`, or an IAM role) |
| `S3_PRESIGN_EXPIRY_SECS` | `900` | Presigned PUT lifetime |

## Run in dev

```sh
cargo run
```

This connects to the database, **runs pending migrations automatically**, and serves
on `http://localhost:3000` (or `$PORT`). It does **not** insert dummy data.

Optional hot reload (requires [`cargo-watch`](https://crates.io/crates/cargo-watch)):

```sh
cargo install cargo-watch
cargo watch -x run
```

## Migrations

Migrations live in `migrations/` and run **automatically on startup** (`cargo run`).
To apply them without starting the server, see the SQLx CLI below, or just boot the app.

```sh
# One-time: install the SQLx CLI
cargo install sqlx-cli --no-default-features --features postgres

# Apply migrations (also done automatically on `cargo run`)
sqlx migrate run

# Revert the most recent migration
sqlx migrate revert

# Create a new migration file
sqlx migrate add <name>
```

> Changing an already-applied migration causes a checksum mismatch. In dev, reset with
> `dropdb reddit_clone && createdb reddit_clone`.

## Seed (dummy data)

Seed data lives in `seeds/seed.sql` and is kept **separate from migrations**, so a plain
`cargo run` never inserts it. Run it explicitly when you want dummy users:

```sh
cargo run --bin seed
# or, without cargo:
psql "$DATABASE_URL" -f seeds/seed.sql
```

The seed is idempotent (`ON CONFLICT (id) DO NOTHING`), so it is safe to run more than
once. It requires the schema to exist — run `cargo run` (migrations) first.

## API

Base URL: `http://localhost:3000`

| Method | Path          | Description      |
|--------|---------------|------------------|
| GET    | `/users`      | List users       |
| POST   | `/users`      | Create a user    |
| GET    | `/users/{id}` | Get one user     |
| GET    | `/users/profile` | Current user (**requires** `Authorization: Bearer <jwt>`) |
| POST   | `/users/profile/avatar/presign` | Presign an avatar upload (**Bearer**) |
| PUT    | `/users/profile/avatar` | Confirm avatar upload (**Bearer**) |
| POST   | `/users/profile/banner/presign` | Presign a banner upload (**Bearer**) |
| PUT    | `/users/profile/banner` | Confirm banner upload (**Bearer**) |
| POST   | `/auth/register` | Register (username, display_name, email, password) |
| POST   | `/auth/login` | Login with email + password → access token |
| GET    | `/auth/google` | Redirect to Google consent (starts OAuth code flow) |
| GET    | `/auth/google/callback` | Google redirects here; exchanges code → our access token |
| POST   | `/auth/forgot-password` | Request a password-reset token |
| POST   | `/auth/reset-password` | Reset password with a token |
| POST   | `/auth/verify-email` | Verify email with a token |

Auth endpoints live under `/auth` but share the `users` table; the `auth` module
owns credentials, Google identities (`user_identities`) and one-time tokens
(`auth_tokens`). Passwords are hashed with Argon2id; the bearer guard verifies a
JWT. Google login uses the server-side **authorization-code flow** (client id +
secret + redirect URI, CSRF `state` cookie); `/auth/google/callback` returns the
same `AuthResponse` JSON. Email *delivery* is not wired yet, so the
verification/reset tokens are returned in the response body — remove that field
once email sending lands.

### Response envelope

Every response has the same shape:

```json
{ "status_code": 200, "message": "All users retrieved successfully", "data": { }, "errors": null }
```

- `data` is always present (`null` when empty).
- `message` is a specific, human-readable sentence describing the outcome; errors
  name the concrete cause (e.g. `The password is incorrect for this account`) rather than a bare
  status phrase.
- `errors` appears **only** on `422` validation failures:
  `[{ "field": "email", "message": "..." }]`.

Create a user:

```sh
curl -X POST http://localhost:3000/users \
  -H 'content-type: application/json' \
  -d '{"username": "carol", "email": "carol@example.com"}'
```

## File uploads (S3 + CloudFront)

One **private** bucket holds every object; the only public read path is a
**CloudFront distribution with OAC** in front of it. The app never serves files —
it mints presigned PUT URLs for writes and stores the fixed CloudFront URL.

Flow (avatar example):

```sh
# 1. Ask for a presigned PUT (server picks the key: avatars/{userId}/{uuid}.jpg)
curl -X POST "$BASE/users/profile/avatar/presign" -H "Authorization: Bearer $TOKEN" \
  -H 'content-type: application/json' -d '{"content_type":"image/jpeg"}'
# -> { key, upload_url, public_url, expires_in }

# 2. PUT the bytes straight to S3 (no auth header; the URL is the signature)
curl -X PUT "$UPLOAD_URL" -H 'content-type: image/jpeg' --data-binary @me.jpg

# 3. Confirm; the server validates the key and stores public_url
curl -X PUT "$BASE/users/profile/avatar" -H "Authorization: Bearer $TOKEN" \
  -H 'content-type: application/json' -d "{\"key\":\"$KEY\"}"
```

Key layout: `avatars/{userId}/{uuid}.jpg`, `banners/{userId}/{uuid}.jpg`,
`posts/{postId}/images/{uuid}.jpg`, `posts/{postId}/videos/{uuid}.mp4`. The UUID is
minted server-side, so a re-upload never overwrites the previous object. Accepted
types: `image/jpeg|png|webp|gif` and `video/mp4|webm|quicktime`.

Confirm is a trust boundary: the key must match `{prefix}/{userId}/{uuid}.{ext}`
with an allowed extension, so a client cannot store another user's object or an
arbitrary path.

Infra you must provision (outside this repo):

- Bucket policy that denies public access and allows the CloudFront OAC only.
- A CloudFront distribution with that OAC as origin access; `CDN_BASE_URL` is its domain.
- Bucket **CORS** allowing your web origin, method `PUT`, and the `Content-Type` header.
- There is **no upload size cap**: a presigned PUT cannot enforce `Content-Length`.
  If you need one, switch to an S3 POST policy with `content-length-range` (or a
  CloudFront/edge check).

## Project layout

```
src/
  main.rs        # bootstrap: env, tracing, db pool, migrations, serve
  app.rs         # AppState + top-level Router
  config.rs      # Config::from_env()
  db.rs          # connection pool
  error.rs       # AppError -> HTTP status + envelope
  response.rs    # ApiResponse envelope + Api<T> success wrapper
  users/         # feature module: controller, service, repository, model
    controller.rs
    service.rs
    repository.rs
    model.rs
  auth/          # auth module (same shape) + guard.rs (JWT extractor),
                 # google.rs (ID-token verification)
    controller.rs
    service.rs
    repository.rs
    model.rs
    guard.rs
    google.rs
  storage/       # S3 presigned uploads + key layout (no HTTP layer)
    keys.rs      # UploadKind, key builder, content-type allowlist
    service.rs   # presign_put + CloudFront public_url
migrations/      # schema, applied automatically
seeds/           # dummy data, run manually
```

## Tests

```sh
cargo test
```
