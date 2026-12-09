CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE users (
    -- Identifiers
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username VARCHAR(20) NOT NULL UNIQUE, -- Reddit limits usernames to 20 chars
    email VARCHAR(255) NOT NULL UNIQUE,

    -- Authentication & Security
    password_hash VARCHAR(255), -- Nullable if user signs up solely via OAuth (Google/Apple)
    email_verified_at TIMESTAMPTZ,

    -- Profile Display
    display_name VARCHAR(30),
    bio TEXT,
    avatar_url TEXT,
    banner_url TEXT,

    -- Denormalized Karma (Read-optimized)
    post_karma INTEGER NOT NULL DEFAULT 0,
    comment_karma INTEGER NOT NULL DEFAULT 0,
    award_karma INTEGER NOT NULL DEFAULT 0,

    -- Account Status & Moderation
    role VARCHAR(20) NOT NULL DEFAULT 'user', -- 'user', 'admin', 'staff'
    is_suspended BOOLEAN NOT NULL DEFAULT FALSE,
    suspended_until TIMESTAMPTZ,
    is_shadowbanned BOOLEAN NOT NULL DEFAULT FALSE,

    -- Timestamps
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ -- Soft delete to preserve "[deleted]" posts/comments
);

-- Indexes for fast lookups
CREATE INDEX idx_users_username_lower ON users (LOWER(username));
CREATE INDEX idx_users_email_lower ON users (LOWER(email));
