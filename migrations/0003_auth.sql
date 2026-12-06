-- Owner sign-in (ticket 05). Only SHA-256 hashes of secrets are stored:
-- a copy of this database cannot sign anyone in.
--   * auth_tokens: single-use, short-lived secrets. kind 'email' is a magic
--     link (15 min); kind 'google' is the state of a Google sign-in (10 min),
--     whose data holds the PKCE verifier, the nonce and the next path.
--     used_at is set once, by the one UPDATE that consumes the row.
--   * sessions: one row per signed-in browser, 14 days, revoked on sign-out.
-- Times are milliseconds since 1970 (the Worker clock), so comparisons are
-- plain integer comparisons. Expired rows are deleted when new rows are made.

CREATE TABLE auth_tokens (
  token_hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('email', 'google')),
  data TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);

CREATE INDEX auth_tokens_expires_idx ON auth_tokens (expires_at);

CREATE TABLE sessions (
  session_hash TEXT PRIMARY KEY,
  method TEXT NOT NULL CHECK (method IN ('email', 'google', 'password')),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  revoked_at INTEGER
);

CREATE INDEX sessions_expires_idx ON sessions (expires_at);
