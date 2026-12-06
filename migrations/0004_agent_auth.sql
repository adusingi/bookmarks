-- Agent auth (ticket 06). Only SHA-256 hashes of secrets are stored: a copy
-- of this database cannot act as the owner.
--   * personal_tokens: personal access tokens (bkm_…) for REST, UTCP and the
--     CLI. scope 'read' or 'write'; optional expiry; revoked, never deleted,
--     so the admin list keeps their history.
--   * oauth_clients: MCP clients. kind 'dcr' is a Dynamic Client
--     Registration (RFC 7591); kind 'cimd' is the cached copy of a Client
--     ID Metadata Document (client_id = its https URL).
--   * oauth_codes: authorization codes (10 min, single use). grant_id is set
--     when the code is exchanged, so a second use can revoke that grant.
--   * oauth_grants: one row per consent; the refresh-token family. Revoking
--     the grant ends every token of it.
--   * oauth_tokens: access (1 h) and refresh (30 days, rotated) tokens.
--     used_at marks a rotated refresh token; presenting it again revokes the
--     grant (reuse detection).
-- Times are milliseconds since 1970 (the Worker clock).

CREATE TABLE personal_tokens (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  hint TEXT NOT NULL,
  scope TEXT NOT NULL CHECK (scope IN ('read', 'write')),
  created_at INTEGER NOT NULL,
  expires_at INTEGER,
  last_used_at INTEGER,
  revoked_at INTEGER
);

CREATE TABLE oauth_clients (
  client_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('dcr', 'cimd')),
  client_name TEXT NOT NULL,
  redirect_uris TEXT NOT NULL,
  secret_hash TEXT,
  created_at INTEGER NOT NULL,
  fetched_at INTEGER NOT NULL
);

CREATE TABLE oauth_grants (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  client_id TEXT NOT NULL,
  client_name TEXT NOT NULL,
  scope TEXT NOT NULL CHECK (scope IN ('read', 'write')),
  resource TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,
  revoked_at INTEGER
);

CREATE TABLE oauth_codes (
  code_hash TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  client_name TEXT NOT NULL,
  redirect_uri TEXT NOT NULL,
  code_challenge TEXT NOT NULL,
  scope TEXT NOT NULL CHECK (scope IN ('read', 'write')),
  resource TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER,
  grant_id INTEGER
);

CREATE INDEX oauth_codes_expires_idx ON oauth_codes (expires_at);

CREATE TABLE oauth_tokens (
  token_hash TEXT PRIMARY KEY,
  grant_id INTEGER NOT NULL REFERENCES oauth_grants (id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('access', 'refresh')),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);

CREATE INDEX oauth_tokens_grant_idx ON oauth_tokens (grant_id);
CREATE INDEX oauth_tokens_expires_idx ON oauth_tokens (expires_at);
