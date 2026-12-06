-- Bookmarks on D1 (ticket 02). Same tables and constraints as the Postgres
-- schema (lib/schema.ts + db/migrations), with these D1 forms:
--   * id INTEGER PRIMARY KEY AUTOINCREMENT: explicit ids on import keep every
--     old id (D6), and a deleted id is never handed out again (like serial).
--   * seeded is 0/1; tags is a JSON array of strings as text.
--   * created_at is text in one canonical form, YYYY-MM-DDTHH:MM:SS.ffffffZ
--     (UTC, microseconds): exact for every Postgres timestamptz, and text
--     order is time order. The Worker always sets it.
--   * title_fold / description_fold: search copies, folded by
--     bookmarks_core::search_fold (NFKC + Unicode lower case). SQLite folds
--     only ASCII, so search uses instr() on these (crates/bookmarks-core README).
-- D1 enforces foreign keys.

CREATE TABLE categories (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  slug TEXT NOT NULL UNIQUE,
  seeded INTEGER NOT NULL DEFAULT 1 CHECK (seeded IN (0, 1)),
  created_at TEXT NOT NULL
);

CREATE TABLE resources (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  url TEXT NOT NULL UNIQUE,
  title TEXT NOT NULL,
  description TEXT,
  category_id INTEGER NOT NULL REFERENCES categories (id),
  type TEXT NOT NULL DEFAULT 'Link',
  tags TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(tags) AND json_type(tags) = 'array'),
  slug TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL,
  title_fold TEXT NOT NULL,
  description_fold TEXT
);

CREATE INDEX resources_created_at_idx ON resources (created_at DESC, id DESC);
CREATE INDEX resources_category_idx ON resources (category_id, created_at DESC);
