-- The 12 categories a new install starts with (db/seed.ts), in the same
-- order, so a fresh install gets the same ids as a fresh Postgres install.
-- An import from Postgres (scripts/pg-to-d1) replaces them with the real rows.

INSERT OR IGNORE INTO categories (name, slug, seeded, created_at) VALUES
  ('AI & ML', 'ai-ml', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Technology', 'technology', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Africa', 'africa', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Geopolitics & Politics', 'geopolitics', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Business & Finance', 'business', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Science', 'science', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Philosophy & Culture', 'philosophy', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Japan', 'japan', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Design & UX', 'design', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Tools & Products', 'tools', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Books & Writing', 'books', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
  ('Other', 'other', 1, strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'));
