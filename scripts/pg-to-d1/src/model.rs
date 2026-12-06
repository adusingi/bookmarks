//! The rows read from Postgres, as Postgres had them.

/// One `categories` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryRow {
    /// `id`
    pub id: i64,
    /// `name`
    pub name: String,
    /// `slug`
    pub slug: String,
    /// `seeded`
    pub seeded: bool,
    /// `created_at`, the text Postgres wrote.
    pub created_at: String,
}

/// One `resources` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRow {
    /// `id`
    pub id: i64,
    /// `url`
    pub url: String,
    /// `title`
    pub title: String,
    /// `description`
    pub description: Option<String>,
    /// `category_id`
    pub category_id: i64,
    /// `type`
    pub kind: String,
    /// `tags`
    pub tags: Vec<String>,
    /// `slug`
    pub slug: String,
    /// `created_at`, the text Postgres wrote.
    pub created_at: String,
}

/// Both tables, plus the id sequences' last values when the dump has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dataset {
    /// Categories, in input order.
    pub categories: Vec<CategoryRow>,
    /// Resources, in input order.
    pub resources: Vec<ResourceRow>,
    /// `categories_id_seq` last value (`setval`), if present.
    pub categories_seq: Option<i64>,
    /// `resources_id_seq` last value (`setval`), if present.
    pub resources_seq: Option<i64>,
}
