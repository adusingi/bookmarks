//! Round trip: the fixture database (`pnpm fixtures:legacy`) as pg_dump and
//! as JSON → D1 SQL → SQLite with the D1 migrations → every value back.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use bookmarks_core::{normalize_timestamp, parse_micros, search_fold};
use bookmarks_pg_to_d1::{Dataset, parse, parse_dump, parse_json, report, to_sql};
use rusqlite::Connection;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()
}

fn migrated() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for file in ["0001_schema.sql", "0002_seed_categories.sql"] {
        db.execute_batch(&read(&format!("migrations/{file}")))
            .unwrap();
    }
    db
}

fn dump() -> Dataset {
    parse_dump(&read("fixtures/pg/dump.sql")).unwrap()
}

#[test]
fn dump_and_json_agree() {
    let a = dump();
    let b = parse_json(&read("fixtures/pg/export.json")).unwrap();
    assert_eq!(a.categories.len(), 14);
    assert_eq!(a.resources.len(), 10);
    assert_eq!(a.categories_seq, Some(14));
    // The deleted row moved the sequence past the largest id.
    assert_eq!(a.resources_seq, Some(11));
    assert_eq!(
        (a.categories_seq, a.resources_seq),
        (b.categories_seq, b.resources_seq)
    );
    for (x, y) in a.categories.iter().zip(&b.categories) {
        assert_eq!(
            (x.id, &x.name, &x.slug, x.seeded),
            (y.id, &y.name, &y.slug, y.seeded)
        );
        assert_eq!(parse_micros(&x.created_at), parse_micros(&y.created_at));
    }
    for (x, y) in a.resources.iter().zip(&b.resources) {
        let (mut x, mut y) = (x.clone(), y.clone());
        assert_eq!(
            parse_micros(&x.created_at),
            parse_micros(&y.created_at),
            "row {}",
            x.id
        );
        x.created_at.clear();
        y.created_at.clear();
        assert_eq!(x, y);
    }
}

#[test]
fn import_keeps_every_value() {
    for source in ["fixtures/pg/dump.sql", "fixtures/pg/export.json"] {
        let data = parse(&read(source)).unwrap();
        let db = migrated();
        db.execute_batch(&to_sql(&data).unwrap()).unwrap();
        let mut stmt = db
            .prepare(
                "SELECT id, url, title, description, category_id, type, tags, slug, created_at, \
                 title_fold, description_fold FROM resources ORDER BY id",
            )
            .unwrap();
        let rows: Vec<_> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, Option<String>>(10)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(rows.len(), data.resources.len(), "{source}: no row dropped");
        for (row, want) in rows.iter().zip(&data.resources) {
            assert_eq!(row.0, want.id);
            assert_eq!(row.1, want.url);
            assert_eq!(row.2, want.title, "{source}: title kept byte for byte");
            assert_eq!(row.3, want.description);
            assert_eq!(row.4, want.category_id);
            assert_eq!(row.5, want.kind);
            assert_eq!(
                serde_json::from_str::<Vec<String>>(&row.6).unwrap(),
                want.tags
            );
            assert_eq!(row.7, want.slug, "{source}: slug kept, never rewritten");
            assert_eq!(
                parse_micros(&row.8).unwrap(),
                parse_micros(&want.created_at).unwrap()
            );
            assert_eq!(row.8, normalize_timestamp(&want.created_at).unwrap());
            assert_eq!(row.9, search_fold(&want.title));
            assert_eq!(row.10, want.description.as_deref().map(search_fold));
        }
        let cats: i64 = db
            .query_row("SELECT count(*) FROM categories", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cats, 14);
        // New rows continue after the old sequence, not after the max id.
        db.execute(
            "INSERT INTO categories (name, slug, created_at) VALUES ('New', 'new', 'x')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO resources (url, title, category_id, slug, created_at, title_fold) \
             VALUES ('https://n.example/', 'N', 1, 'n', 'x', 'n')",
            [],
        )
        .unwrap();
        let ids: (i64, i64) = db
            .query_row(
                "SELECT (SELECT max(id) FROM categories), (SELECT max(id) FROM resources)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(ids, (15, 12), "{source}");
    }
}

#[test]
fn microseconds_and_offsets_survive() {
    let data = dump();
    let db = migrated();
    db.execute_batch(&to_sql(&data).unwrap()).unwrap();
    let get = |id: i64| -> String {
        db.query_row(
            "SELECT created_at FROM resources WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(get(1), "2026-03-01T10:20:30.123456Z");
    assert_eq!(get(4), "2026-02-28T14:59:59.500000Z");
    assert_eq!(get(5), "2026-01-15T12:00:00.000001Z");
    assert_eq!(get(8), "2026-03-05T19:32:03.400000Z");
    assert_eq!(get(10), "2025-12-31T23:59:59.999999Z");
    let title: String = db
        .query_row("SELECT title FROM resources WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "東京の天気予報 — 週間");
}

#[test]
fn import_refuses_a_database_with_bookmarks() {
    let data = dump();
    let db = migrated();
    db.execute_batch(&to_sql(&data).unwrap()).unwrap();
    assert!(db.execute_batch(&to_sql(&data).unwrap()).is_err());
}

#[test]
fn report_lists_rows_that_break_new_rules() {
    let findings = report(&dump());
    let codes: Vec<(i64, &str)> = findings.iter().map(|f| (f.id, f.code.as_str())).collect();
    assert!(codes.contains(&(5, "unsupported_url_scheme")), "{codes:?}");
    assert!(codes.contains(&(8, "slug_differs")), "{codes:?}");
    assert_eq!(codes.len(), 2, "every other row passes: {codes:?}");
}

#[test]
fn bad_input_is_an_error_not_a_skip() {
    let text = read("fixtures/pg/dump.sql").replacen("\tLink\t{japan}", "\tLink\t{japan", 1);
    let err = parse_dump(&text).unwrap_err();
    assert!(err.0.contains("tags"), "{err}");
    assert!(parse_dump("SELECT 1;").is_err());
}
