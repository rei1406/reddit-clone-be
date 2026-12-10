# reddit-clone API

Backend for a Reddit-style app. All business endpoints live under `/api/v1`.
This document is embedded in the OpenAPI spec, so a single `GET /api/v1/openapi.json`
gives you the full context: this guide, every path, the request/response schemas
(`$ref`-linked in `components/schemas`) and per-operation examples.

## Response envelope

Every successful response (and every error) uses one envelope. `errors` is
**only** present on HTTP 422; every other status omits it entirely.

A success (200/201) — note there is no `errors` key:

```json
{ "status_code": 200, "message": "Users retrieved", "data": [ { "id": "..." } ] }
```

A validation failure (422) — the only shape that carries `errors`:

```json
{
  "status_code": 422,
  "message": "validation failed",
  "data": null,
  "errors": [{ "field": "email", "message": "email is not a valid email" }]
}
```

- `data` is **always** present; `null` when there is nothing to return.
- `errors` is **omitted** unless there is at least one validation error (HTTP 422),
  in which case it is a non-empty array of `{ "field": "...", "message": "..." }`.
- `message` is an endpoint-specific, human-readable summary (e.g. "Users retrieved",
  "Logged in", "Avatar updated") — not a generic "OK".
- `status_code` mirrors the HTTP status.

Read endpoints wrap the value in `data`; create endpoints use HTTP 201.

## Authentication

Login and Google sign-in return a JWT. Send it on protected routes as:

```
Authorization: Bearer <token>
```

The scheme is declared as `bearer` in `components/securitySchemes`; protected
operations carry `security: [{ bearer: [] }]`. A missing/invalid token is `401`.

## Errors

| HTTP | Meaning | `errors` |
|------|---------|----------|
| 400  | malformed JSON / wrong content-type (axum default body, not the envelope) | – |
| 401  | missing or invalid bearer token | – |
| 403  | forbidden | – |
| 404  | not found | – |
| 422  | request failed validation | yes, `[{ field, message }]` |
| 500  | internal error | – |
| 503  | uploads disabled (S3/CDN not configured) | – |

## Validation rules (garde)

Rules are enforced server-side and surface as 422 field errors; the schema
constraints below mirror them.

- `username`: 1–20 chars (`CreateUser`), 3–20 chars (`Register`).
- `display_name`: 1–30 chars.
- `email`: must be a valid email, max 255 chars.
- `password`: at least 8 chars with an uppercase letter, a number and a special
  character (custom rule; not expressible as a plain JSON Schema constraint).
- `content_type` (presign): one of `image/jpeg`, `image/png`, `image/webp`, `image/gif`.
- `key` (confirm upload): non-empty, and must be a key this server minted for the
  caller — foreign or malformed keys are rejected.

## Upload flow (avatar / banner)

Uploads are disabled (503) unless `S3_BUCKET` and `CDN_BASE_URL` are configured.

1. `POST /api/v1/users/profile/{avatar|banner}/presign` with `{ "content_type": "image/png" }`.
   → returns `{ key, upload_url, public_url, expires_in }`.
2. `PUT` the raw bytes to `upload_url` (presigned S3 URL, no `Authorization` header).
3. `PUT /api/v1/users/profile/{avatar|banner}` with `{ "key": "<key>" }` to store
   `public_url` on the user.

## Google OAuth (server-side code flow)

`GET /api/v1/auth/google` redirects to Google and sets a short-lived `oauth_state`
cookie. Google calls back to `GET /api/v1/auth/google/callback`, which validates
`state` against the cookie, exchanges the code, and links or creates the user.
Google login is disabled unless all three of `GOOGLE_CLIENT_ID`,
`GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI` are set.
