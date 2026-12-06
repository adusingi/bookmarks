-- Screenshot data (ticket 03): the same rows for the "before" (Next.js on
-- Postgres) and "after" (Worker on D1, loaded through scripts/pg-to-d1)
-- screenshots. Postgres SQL; scripts/screenshots/pg.sh loads it after the
-- schema. 9 populated categories (so the "+N more" filter shows), a long
-- title, a Japanese title, a September date (en-GB "Sept").

INSERT INTO categories (id, name, slug, seeded, created_at) VALUES
  (1, 'AI & ML', 'ai-ml', true, '2025-11-01 09:00:00+00'),
  (2, 'Technology', 'technology', true, '2025-11-01 09:00:00+00'),
  (3, 'Africa', 'africa', true, '2025-11-01 09:00:00+00'),
  (4, 'Geopolitics & Politics', 'geopolitics', true, '2025-11-01 09:00:00+00'),
  (5, 'Business & Finance', 'business', true, '2025-11-01 09:00:00+00'),
  (6, 'Science', 'science', true, '2025-11-01 09:00:00+00'),
  (7, 'Philosophy & Culture', 'philosophy', true, '2025-11-01 09:00:00+00'),
  (8, 'Japan', 'japan', true, '2025-11-01 09:00:00+00'),
  (9, 'Design & UX', 'design', true, '2025-11-01 09:00:00+00'),
  (10, 'Tools & Products', 'tools', true, '2025-11-01 09:00:00+00'),
  (11, 'Books & Writing', 'books', true, '2025-11-01 09:00:00+00'),
  (12, 'Other', 'other', true, '2025-11-01 09:00:00+00'),
  (13, 'Cooking & Food', 'cooking', false, '2025-11-02 09:00:00+00');
SELECT setval('categories_id_seq', 13);

INSERT INTO resources (id, url, title, description, category_id, created_at, type, tags, slug) VALUES
  (1, 'https://developers.cloudflare.com/d1/', 'Cloudflare D1 documentation', 'Serverless SQLite at the edge.', 2, '2026-12-05 03:10:00+00', 'Link', '{technology}', 's-01'),
  (2, 'https://www.anthropic.com/research', 'Research notes on interpretability and model behaviour', NULL, 1, '2026-12-04 22:40:00+00', 'Link', '{ai-ml}', 's-02'),
  (3, 'https://tenki.jp/forecast/3/16/', '東京の天気予報 — 週間', '今日は晴れ。', 8, '2026-12-04 08:00:00+00', 'Link', '{japan}', 's-03'),
  (4, 'https://www.theafricareport.com/', 'The Africa Report: markets, politics and the people shaping the continent', NULL, 3, '2026-12-03 12:00:00+00', 'Link', '{africa}', 's-04'),
  (5, 'https://doc.rust-lang.org/book/', 'The Rust Programming Language', 'The book.', 2, '2026-12-02 12:00:00+00', 'Link', '{technology}', 's-05'),
  (6, 'https://www.economist.com/finance', 'Why central banks keep surprising the markets', NULL, 5, '2026-12-01 12:00:00+00', 'Link', '{business}', 's-06'),
  (7, 'https://www.nature.com/articles/example', 'A new map of the human brain, cell by cell', NULL, 6, '2026-11-29 12:00:00+00', 'Link', '{science}', 's-07'),
  (8, 'https://plato.stanford.edu/entries/stoicism/', 'Stoicism (Stanford Encyclopedia of Philosophy)', NULL, 7, '2026-11-27 12:00:00+00', 'Link', '{philosophy}', 's-08'),
  (9, 'https://www.figma.com/blog/', 'Designing calm interfaces: notes from a year of small tools', NULL, 9, '2026-11-25 12:00:00+00', 'Link', '{design}', 's-09'),
  (10, 'https://github.com/cloudflare/workers-rs', 'workers-rs: write Cloudflare Workers in 100% Rust via WebAssembly', NULL, 10, '2026-11-23 12:00:00+00', 'Link', '{tools}', 's-10'),
  (11, 'https://www.foreignaffairs.com/', 'The new geopolitics of critical minerals', NULL, 4, '2026-11-20 12:00:00+00', 'Link', '{geopolitics}', 's-11'),
  (12, 'https://openai.com/index/example', 'Small models, big context: what changed this year', NULL, 1, '2026-11-18 12:00:00+00', 'Link', '{ai-ml}', 's-12'),
  (13, 'https://www.nhk.or.jp/', 'NHK World: Japan news in English', NULL, 8, '2026-11-15 12:00:00+00', 'Link', '{japan}', 's-13'),
  (14, 'https://example.com/a-very-long-title', 'An unusually long title that keeps going to check how the board wraps very long link titles across two or even three lines on small screens', NULL, 12, '2026-11-12 12:00:00+00', 'Link', '{other}', 's-14'),
  (15, 'https://www.ft.com/companies', 'Inside the quiet boom of African fintech', NULL, 3, '2026-11-09 12:00:00+00', 'Link', '{africa}', 's-15'),
  (16, 'https://arxiv.org/abs/0000.00000', 'Scaling laws, revisited', NULL, 1, '2026-11-05 12:00:00+00', 'Link', '{ai-ml}', 's-16'),
  (17, 'https://sqlite.org/lang.html', 'SQL As Understood By SQLite', NULL, 2, '2026-10-30 12:00:00+00', 'Link', '{technology}', 's-17'),
  (18, 'https://www.japantimes.co.jp/', 'Kyoto in autumn: a short guide to quieter temples', NULL, 8, '2026-10-21 12:00:00+00', 'Link', '{japan}', 's-18'),
  (19, 'https://www.bloomberg.com/markets', 'Markets wrap: the week in five charts', NULL, 5, '2026-10-02 12:00:00+00', 'Link', '{business}', 's-19'),
  (20, 'https://www.quantamagazine.org/', 'The physics of falling cats', NULL, 6, '2026-09-14 12:00:00+00', 'Link', '{science}', 's-20');
SELECT setval('resources_id_seq', 20);
