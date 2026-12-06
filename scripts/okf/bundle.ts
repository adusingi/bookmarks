import { desc, eq } from "drizzle-orm";
import type { PostgresJsDatabase } from "drizzle-orm/postgres-js";
import { categories, resources } from "../../lib/schema";
import {
  linkFileName,
  renderCategoryIndex,
  renderLinkConcept,
  renderRootIndex,
} from "../../lib/okf/render";
import type { RenderCategory, RenderLink } from "../../lib/okf/render";

/**
 * The pure part of `pnpm okf:export`: the OKF-native `resources` rows →
 * bundle files. `scripts/okf/export-okf.ts` writes them to `knowledge/`;
 * `scripts/gen-legacy-fixtures.ts` snapshots them for the Rust Worker's
 * `GET /api/v1/export/okf` (ticket 02).
 */

export const SOURCE_LABEL = "the Bookmarks database";

export type BundleFile = { path: string; content: string };

// eslint-disable-next-line @typescript-eslint/no-explicit-any -- any drizzle schema
export async function loadLinks(db: PostgresJsDatabase<any>): Promise<RenderLink[]> {
  const rows = await db
    .select({
      url: resources.url,
      title: resources.title,
      description: resources.description,
      type: resources.type,
      tags: resources.tags,
      slug: resources.slug,
      createdAt: resources.createdAt,
      category: { name: categories.name, slug: categories.slug },
    })
    .from(resources)
    .innerJoin(categories, eq(resources.categoryId, categories.id))
    .orderBy(desc(resources.createdAt));

  return rows.map((r) => ({ ...r, createdAt: r.createdAt.toISOString() }));
}

/** The dated change-log line for one export. */
export function logEntry(linkCount: number, categoryCount: number, generatedAt: string): string {
  return `- ${generatedAt} — Exported ${linkCount} link${linkCount === 1 ? "" : "s"} across ${categoryCount} categor${categoryCount === 1 ? "y" : "ies"} from ${SOURCE_LABEL}.`;
}

/**
 * Every file of the bundle (paths relative to `knowledge/`), given the
 * links newest first and the existing `log.md` text ("# Change Log\n" when new).
 */
export function bundleFiles(links: RenderLink[], generatedAt: string, existingLog: string): BundleFile[] {
  const byCategory = new Map<string, { category: RenderCategory; links: RenderLink[] }>();
  for (const link of links) {
    const entry = byCategory.get(link.category.slug) ?? { category: link.category, links: [] };
    entry.links.push(link);
    byCategory.set(link.category.slug, entry);
  }

  const files: BundleFile[] = [];
  const populated: { category: RenderCategory; count: number }[] = [];
  for (const { category, links: catLinks } of byCategory.values()) {
    populated.push({ category, count: catLinks.length });
    for (const link of catLinks) {
      files.push({ path: `${category.slug}/${linkFileName(link)}`, content: renderLinkConcept(link) });
    }
    files.push({ path: `${category.slug}/index.md`, content: renderCategoryIndex(category, catLinks) });
  }
  files.unshift({ path: "index.md", content: renderRootIndex(SOURCE_LABEL, generatedAt, populated, links.length) });
  const entry = logEntry(links.length, populated.length, generatedAt);
  files.push({ path: "log.md", content: `${existingLog.trimEnd()}\n${entry}\n` });
  return files;
}

/** The category folders a bundle writes (cleaned before each export). */
export function categoryFolders(links: RenderLink[]): string[] {
  return [...new Set(links.map((l) => l.category.slug))];
}
