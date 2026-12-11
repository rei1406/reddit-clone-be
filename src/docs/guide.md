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
{ "status_code": 200, "message": "All users retrieved successfully", "data": [ { "id": "..." } ] }
```

A validation failure (422) — the only shape that carries `errors`:

```json
{
  "status_code": 422,
  "message": "Request validation failed; see the errors array for each invalid field",
  "data": null,
  "errors": [{ "field": "email", "message": "email is not a valid email" }]
}
```

- `data` is **always** present; `null` when there is nothing to return.
- `errors` is **omitted** unless there is at least one validation error (HTTP 422),
  in which case it is a non-empty array of `{ "field": "...", "message": "..." }`.
- `message` is a specific, human-readable sentence describing what happened, not a
  generic "OK". Success examples: "All users retrieved successfully", "Logged in
  successfully; use the access token as a Bearer token on protected routes",
  "Avatar updated successfully". Error examples: "No account is registered with that
  email address" (login, unknown email), "The password is incorrect for this account"
  (login, wrong password), "No user exists with the given id", and "The password
  reset token is invalid, expired, or already used". Login keeps the two failures
  distinct on purpose so a normal user knows whether to sign up or retry the
  password, since the register endpoint already reveals whether an email is taken.
  An error always names the concrete cause, so a client is never left with only
  "unauthorized" or "something went wrong".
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
| 401  | authentication failed: missing/invalid/expired token, wrong credentials or a bad one-time token | – |
| 403  | the account is not allowed to do this (e.g. suspended) | – |
| 404  | the requested resource does not exist | – |
| 422  | request failed validation | yes, `[{ field, message }]` |
| 500  | unexpected server/database error; a specific message is returned and the cause is logged | – |
| 503  | uploads disabled (S3/CDN not configured) | – |

Every error's `message` states the concrete cause in plain language; it is never a
bare reason phrase.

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
