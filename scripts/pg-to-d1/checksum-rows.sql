-- The rows that checksum.sh hashes, from Postgres, as one JSON object:
--   {"categories": [[id, name, slug, created_at], …],
--    "resources":  [[id, url,  slug, created_at], …]}
-- in id order, created_at in the D1 canonical text YYYY-MM-DDTHH:MM:SS.ffffffZ.
-- Plain SQL, so it runs where only psql exists, for example in the Dokploy
-- Postgres container:
--   docker exec -i <container> psql -U <user> -d <db> -XAt < checksum-rows.sql > pg-rows.json
-- then `checksum.sh pg-json pg-rows.json` on a machine with jq.
SELECT json_build_object(
  'categories', (SELECT coalesce(json_agg(json_build_array(
      id, name, slug,
      to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"')
    ) ORDER BY id), '[]') FROM categories),
  'resources', (SELECT coalesce(json_agg(json_build_array(
      id, url, slug,
      to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"')
    ) ORDER BY id), '[]') FROM resources)
);
