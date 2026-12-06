# pg-to-d1

One-time move of a Bookmarks Postgres database to D1 (map decision D6: no
data loss). It reads `pg_dump --data-only` (plain format) or a JSON export,
writes D1 SQL, and writes an import report.

```sh
# 1. Export (either one)
pg_dump --data-only --table=categories --table=resources "$DATABASE_URL" > dump.sql
psql "$DATABASE_URL" -At -c "SELECT json_build_object(
  'categories', (SELECT coalesce(json_agg(c ORDER BY c.id), '[]') FROM categories c),
  'resources',  (SELECT coalesce(json_agg(r ORDER BY r.id), '[]') FROM resources r),
  'sequences',  json_build_object(
    'categories', (SELECT last_value FROM categories_id_seq),
    'resources',  (SELECT last_value FROM resources_id_seq)))" > export.json

# 2. Convert
cargo run -p bookmarks-pg-to-d1 -- dump.sql --out import.sql --report import-report.md

# 3. Load into a fresh D1 database that has the migrations applied (repo root)
pnpm exec wrangler d1 migrations apply bookmarks --remote
pnpm exec wrangler d1 execute bookmarks --remote --file import.sql

# 4. Prove nothing changed: both lines must be identical on both sides
scripts/pg-to-d1/checksum.sh pg "$DATABASE_URL"
scripts/pg-to-d1/checksum.sh d1 --remote
```

## Scripts

| File | Job |
|---|---|
| `checksum.sh` | row counts and sha256 of `categories` (id, name, slug, created_at) and `resources` (id, url, slug, created_at), on Postgres (`pg <url>`, or `pg-json <file>` from `checksum-rows.sql`) or D1 (`d1 --remote` / `--local`); the same rows give the same lines |
| `checksum-rows.sql` | the Postgres side as plain SQL, for a server that has only `psql` (for example `docker exec -i <container> psql … -XAt < checksum-rows.sql > pg-rows.json`) |
| `dry-run.sh [data.sql]` | the whole move on this machine: a throwaway Postgres with the data (default: the frozen fixtures), `pg_dump --data-only`, the importer, a fresh local D1, `checksum.sh` on both sides, then a `wrangler d1 export` restored into a second local D1 (the rollback backup); fails if anything differs |
| `postgres-schema.sql` | the final schema of the retired Postgres app (frozen in ticket 08), for throwaway databases |

The full cutover and the self-hoster path are in
[`docs/RUNBOOK.md`](../../docs/RUNBOOK.md).

## What it keeps

- Every row, with its id, url, title, description, category, type, tags
  and slug exactly as stored. Nothing is dropped, cut or rewritten.
- `created_at` as the same instant, written in the canonical D1 form
  `YYYY-MM-DDTHH:MM:SS.ffffffZ` (UTC, microseconds). Any offset in the dump
  (for example `+09` when the server time zone is Asia/Tokyo) is converted.
- The id sequences: `sqlite_sequence` is set to the Postgres sequence
  value, so ids deleted in Postgres are not handed out again.
- The search fold columns are computed with `bookmarks_core::search_fold`.

The SQL starts with `DELETE FROM categories;` (it replaces the 12 seeded
categories with the real ones). On a database that already has bookmarks
this statement fails on the foreign key, so the import cannot run twice.

## The report

Rows that break the newer `bookmarks-core` rules are imported unchanged and
listed: for example `unsupported_url_scheme` (a `mailto:` link: the API can
read and delete it, not edit it), `slug_differs` (the title changed after
saving; the old slug is kept so links keep working), `unknown_type`,
`tag_empty`, or `missing_category` (the import would fail). Input the tool
cannot read is an error with its line number, never a skipped row.

## Tests

`tests/roundtrip.rs` uses the fixture database made by
the retired `pnpm fixtures:legacy` (frozen since ticket 03; `fixtures/pg/dump.sql` and `export.json`: Japanese,
accented and emoji titles, tags with quotes and commas, a description with
tabs, newlines and backslashes, microsecond and `+05:30` timestamps, a
deleted row, a renamed row, a `mailto:` row). It proves that the dump and
the JSON give the same data, and that every value comes back from SQLite
running the D1 migrations.
