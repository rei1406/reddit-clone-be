-- Dummy users for local development. Not a migration; run it explicitly:
--   cargo run --bin seed        (uses DATABASE_URL)
--   psql "$DATABASE_URL" -f seeds/seed.sql
-- Fixed ids and ON CONFLICT make it safe to run repeatedly.

INSERT INTO users (id, username, email, password_hash, display_name, bio) VALUES
    ('11111111-1111-1111-1111-111111111111', 'alice', 'alice@example.com', 'x', 'Alice', 'First user.'),
    ('22222222-2222-2222-2222-222222222222', 'bob', 'bob@example.com', 'x', 'Bob', NULL)
ON CONFLICT (id) DO NOTHING;
