-- The final Postgres schema of the retired Next.js app (Drizzle migrations
-- 0000 + 0001, then the slug NOT NULL + UNIQUE step of db/backfill-okf.ts).
-- Frozen in ticket 08 when Drizzle and db/ were removed. Kept only to build
-- throwaway Postgres databases for the importer: the screenshot data
-- (scripts/screenshots/pg.sh) and the data-move dry run
-- (scripts/pg-to-d1/dry-run.sh). Production keeps its own schema.

CREATE TABLE "categories" (
	"id" serial PRIMARY KEY NOT NULL,
	"name" text NOT NULL,
	"slug" text NOT NULL,
	"seeded" boolean DEFAULT true NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "categories_name_unique" UNIQUE("name"),
	CONSTRAINT "categories_slug_unique" UNIQUE("slug")
);

CREATE TABLE "resources" (
	"id" serial PRIMARY KEY NOT NULL,
	"url" text NOT NULL,
	"title" text NOT NULL,
	"description" text,
	"category_id" integer NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"type" text DEFAULT 'Link' NOT NULL,
	"tags" text[] DEFAULT '{}' NOT NULL,
	"slug" text NOT NULL,
	CONSTRAINT "resources_url_unique" UNIQUE("url"),
	CONSTRAINT "resources_slug_unique" UNIQUE("slug")
);

ALTER TABLE "resources" ADD CONSTRAINT "resources_category_id_categories_id_fk"
	FOREIGN KEY ("category_id") REFERENCES "public"."categories"("id")
	ON DELETE no action ON UPDATE no action;
