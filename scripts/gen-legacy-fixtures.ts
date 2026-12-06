/**
 * Legacy-API golden fixtures (ticket 02, decision D6): load known rows into
 * a scratch Postgres, call today's Next.js route handlers, and record what
 * they answer. The Rust Worker must answer the same requests byte for byte
 * (`crates/bookmarks-worker/tests/legacy.rs`). Also records the OKF bundle
 * of the same rows (`scripts/okf/bundle.ts`).
 *
 * Run: `pnpm fixtures:legacy` (= scripts/fixtures/legacy-pg.sh). It starts
 * a throwaway Postgres, runs this script with DATABASE_URL, then writes
 * `fixtures/pg/dump.sql` and `fixtures/pg/export.json` with pg_dump/psql.
 * Upstream services are a mocked `fetch`: no network.
 */

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { sql } from "drizzle-orm";
import { drizzle } from "drizzle-orm/postgres-js";
import { migrate } from "drizzle-orm/postgres-js/migrator";
import postgres from "postgres";
import { conceptSlug } from "../lib/okf/slug";
import { bundleFiles, loadLinks } from "./okf/bundle";
import { CASES, CUSTOM, DELETED_ROW, OKF_GENERATED_AT, ROWS, SEEDED, type Row, type Upstream } from "./fixtures/legacy-cases";

const ROOT = join(__dirname, "..");
const GENERATOR = "scripts/gen-legacy-fixtures.ts";

const client = postgres(process.env.DATABASE_URL!, { max: 1, onnotice: () => {} });
const db = drizzle(client);

async function load(): Promise<void> {
  await migrate(db, { migrationsFolder: join(ROOT, "db/migrations") });
  // What db/backfill-okf.ts does after the migrations on a fresh database.
  await db.execute(sql`ALTER TABLE "resources" ALTER COLUMN "slug" SET NOT NULL`);
  await db.execute(sql`ALTER TABLE "resources" ADD CONSTRAINT "resources_slug_unique" UNIQUE ("slug")`);

  let minute = 0;
  for (const [i, c] of [...SEEDED, ...CUSTOM].entries()) {
    const seeded = i < SEEDED.length;
    const at = `2025-11-0${seeded ? 1 : 2} 09:${String(minute++).padStart(2, "0")}:00.${String(123456 + i)}+00`;
    await db.execute(
      sql`INSERT INTO categories (name, slug, seeded, created_at) VALUES (${c.name}, ${c.slug}, ${seeded}, ${at})`,
    );
  }
  const insert = async (r: Row) => {
    const tags = r.tags ?? [r.category];
    const slug = conceptSlug(r.title, r.url);
    await db.execute(sql`
      INSERT INTO resources (url, title, description, category_id, type, tags, slug, created_at)
      SELECT ${r.url}, ${r.title}, ${r.description}, id, 'Link',
        ARRAY(SELECT jsonb_array_elements_text(${JSON.stringify(tags)}::jsonb)), ${slug}, ${r.createdAt}
      FROM categories WHERE slug = ${r.category}`);
    if (r.renameTo) {
      await db.execute(sql`UPDATE resources SET title = ${r.renameTo} WHERE url = ${r.url}`);
    }
  };
  for (const r of ROWS) await insert(r);
  await insert(DELETED_ROW);
  await db.execute(sql`DELETE FROM resources WHERE url = ${DELETED_ROW.url}`);
}

/** Replace `fetch` with canned answers; returns the URLs requested. */
function mockFetch(upstream: Upstream): string[] {
  const fetched: string[] = [];
  globalThis.fetch = (async (input: string | URL | Request) => {
    const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
    fetched.push(url);
    const answer = upstream[url];
    if (!answer || answer === "throw") throw new TypeError(`fetch failed: ${url}`);
    return new Response(answer.body, { status: answer.status });
  }) as typeof fetch;
  return fetched;
}

type Handler = (req: import("next/server").NextRequest) => Promise<Response>;

async function main(): Promise<void> {
  await load();
  // Import the routes after DATABASE_URL is set: lib/db reads it on import.
  const { NextRequest } = await import("next/server");
  const routes: Record<string, Handler> = {
    "/api/resources": (await import("../app/api/resources/route")).GET,
    "/api/categories": (await import("../app/api/categories/route")).GET as unknown as Handler,
    "/api/weather": (await import("../app/api/weather/route")).GET,
    "/api/location": (await import("../app/api/location/route")).GET,
  };

  const cases = [];
  for (const c of CASES) {
    const saved = { ...process.env };
    Object.assign(process.env, c.env ?? {});
    const fetched = mockFetch(c.upstream ?? {});
    const handler = routes[c.path.split("?")[0]];
    const res = await handler(new NextRequest(`http://localhost${c.path}`));
    process.env = saved;
    cases.push({
      ...c,
      fetched,
      response: {
        status: res.status,
        contentType: res.headers.get("content-type"),
        cacheControl: res.headers.get("cache-control"),
        body: await res.text(),
      },
    });
  }

  const files = bundleFiles(await loadLinks(db), OKF_GENERATED_AT, "# Change Log\n");
  writeFileSync(
    join(ROOT, "fixtures", "legacy-api.json"),
    `${JSON.stringify({ generator: GENERATOR, cases }, null, 2)}\n`,
  );
  writeFileSync(
    join(ROOT, "fixtures", "okf-bundle.json"),
    `${JSON.stringify({ generator: GENERATOR, generatedAt: OKF_GENERATED_AT, files }, null, 2)}\n`,
  );
  console.log(`wrote fixtures/legacy-api.json (${cases.length} cases) and fixtures/okf-bundle.json`);
}

main()
  .catch((err: unknown) => {
    console.error(err);
    process.exitCode = 1;
  })
  .finally(async () => {
    await client.end();
    // lib/db (imported by the routes) keeps its own pool open.
    process.exit(process.exitCode ?? 0);
  });
