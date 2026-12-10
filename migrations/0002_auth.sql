-- Auth tables. The `users` table already holds credentials (password_hash,
-- email_verified_at, role); these tables add OAuth identities and short-lived
-- tokens for email verification and password reset.

-- External login providers (Google today, more later). One row per linked account.
CREATE TABLE user_identities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(20) NOT NULL,          -- 'google'
    provider_user_id VARCHAR(255) NOT NULL, -- Google's `sub`
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (provider, provider_user_id)
);

CREATE INDEX idx_user_identities_user ON user_identities (user_id);

-- Email verification / password reset tokens. Only the SHA-256 hash is stored.
CREATE TABLE auth_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind VARCHAR(30) NOT NULL, -- 'email_verification' | 'password_reset'
    token_hash VARCHAR(64) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auth_tokens_user_kind ON auth_tokens (user_id, kind);
