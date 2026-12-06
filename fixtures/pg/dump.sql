--
-- PostgreSQL database dump
--



SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET transaction_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Data for Name: categories; Type: TABLE DATA; Schema: public; Owner: -
--

COPY public.categories (id, name, slug, seeded, created_at) FROM stdin;
1	AI & ML	ai-ml	t	2025-11-01 18:00:00.123456+09
2	Technology	technology	t	2025-11-01 18:01:00.123457+09
3	Africa	africa	t	2025-11-01 18:02:00.123458+09
4	Geopolitics & Politics	geopolitics	t	2025-11-01 18:03:00.123459+09
5	Business & Finance	business	t	2025-11-01 18:04:00.12346+09
6	Science	science	t	2025-11-01 18:05:00.123461+09
7	Philosophy & Culture	philosophy	t	2025-11-01 18:06:00.123462+09
8	Japan	japan	t	2025-11-01 18:07:00.123463+09
9	Design & UX	design	t	2025-11-01 18:08:00.123464+09
10	Tools & Products	tools	t	2025-11-01 18:09:00.123465+09
11	Books & Writing	books	t	2025-11-01 18:10:00.123466+09
12	Other	other	t	2025-11-01 18:11:00.123467+09
13	Cooking & Food	cooking	f	2025-11-02 18:12:00.123468+09
14	日本語 & Café	nihongo	f	2025-11-02 18:13:00.123469+09
\.


--
-- Data for Name: resources; Type: TABLE DATA; Schema: public; Owner: -
--

COPY public.resources (id, url, title, description, category_id, created_at, type, tags, slug) FROM stdin;
1	https://tenki.jp/forecast/3/16/	東京の天気予報 — 週間	今日は晴れ。明日は雨。東京都の天気	8	2026-03-01 19:20:30.123456+09	Link	{japan}	link-6c162bc
2	https://example.fr/cafe	Café Crème: L'Été à Paris	Une journée à Montréal — ÉTÉ	7	2026-03-02 17:00:00.999999+09	Link	{philosophy}	cafe-creme-l-ete-a-paris-7929524
3	https://developers.cloudflare.com/d1/	Cloudflare D1 docs	\N	2	2026-03-03 09:00:00+09	Link	{technology}	cloudflare-d1-docs-c76520f
4	https://doc.rust-lang.org/book/	Rust — The Book	Tabs\there, a new\nline, a backslash C:\\path and a 'quote' "double"	2	2026-02-28 23:59:59.5+09	Link	{technology,"rust lang","with \\"quote\\"","comma, here","{braces}"}	rust-the-book-f4441b1
5	mailto:someone@example.com	Email me	A row the newer core rules reject (non-http URL)	12	2026-01-15 21:00:00.000001+09	Link	{other}	email-me-2b922b8
6	https://launch.example.com/notes?utm=1#top	🚀 Launch notes	Ünïcödé ＦＵＬＬＷＩＤＴＨ text	10	2026-03-04 15:07:08.090807+09	Link	{tools}	launch-notes-2011252
7	https://de.example.org/strasse	ÜBER Große Straße	Groß und klein	12	2026-03-06 08:59:59.999+09	Link	{other}	uber-gro-e-stra-e-2e0ba82
8	https://www.youtube.com/watch?v=dQw4w9WgXcQ	A renamed video	YouTube video by Someone	12	2026-03-06 04:32:03.4+09	Link	{other}	a-video-0424974
9	https://cooking.example.com/ramen	Ramen at home (ラーメン)	Broth, tare, noodles: 100% homemade_style	13	2026-03-07 16:07:07.070707+09	Link	{cooking}	ramen-at-home-34a764c
10	https://news.example.com/africa	Africa tech roundup		3	2026-01-01 08:59:59.999999+09	Link	{africa}	africa-tech-roundup-a496914
\.


--
-- Name: categories_id_seq; Type: SEQUENCE SET; Schema: public; Owner: -
--

SELECT pg_catalog.setval('public.categories_id_seq', 14, true);


--
-- Name: resources_id_seq; Type: SEQUENCE SET; Schema: public; Owner: -
--

SELECT pg_catalog.setval('public.resources_id_seq', 11, true);


--
-- PostgreSQL database dump complete
--


