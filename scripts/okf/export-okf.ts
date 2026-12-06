import { mkdir, rm, writeFile, readFile } from "node:fs/promises";
import path from "node:path";
import { drizzle } from "drizzle-orm/postgres-js";
import postgres from "postgres";
import { bundleFiles, categoryFolders, loadLinks } from "./bundle";

/**
 * Project the OKF-native `resources` table into an OKF v0.1 bundle under
 * `knowledge/`: one markdown concept per link, grouped by category. The DB rows
 * already carry the OKF fields (type/tags/slug), so this is a pure projection
 * (`./bundle.ts`).
 *
 * Usage: pnpm okf:export
 */

const OUT_DIR = path.resolve(process.cwd(), "knowledge");

/** Remove previously generated category folders + root index, keep log.md. */
async function clean(slugs: string[]): Promise<void> {
  await rm(path.join(OUT_DIR, "index.md"), { force: true });
  await Promise.all(slugs.map((slug) => rm(path.join(OUT_DIR, slug), { recursive: true, force: true })));
}

async function main(): Promise<void> {
  const generatedAt = new Date().toISOString();
  const client = postgres(process.env.DATABASE_URL!, { max: 1 });
  const db = drizzle(client);

  try {
    console.log(`Exporting OKF bundle → ${OUT_DIR}`);
    const links = await loadLinks(db);
    await mkdir(OUT_DIR, { recursive: true });
    const existingLog = await readFile(path.join(OUT_DIR, "log.md"), "utf8").catch(() => "# Change Log\n");
    const folders = categoryFolders(links);
    await clean(folders);
    for (const file of bundleFiles(links, generatedAt, existingLog)) {
      const target = path.join(OUT_DIR, file.path);
      await mkdir(path.dirname(target), { recursive: true });
      await writeFile(target, file.content);
    }
    console.log(`Wrote ${links.length} links across ${folders.length} categories.`);
  } finally {
    await client.end();
  }
}

main().catch((err: unknown) => {
  console.error(err);
  process.exit(1);
});
