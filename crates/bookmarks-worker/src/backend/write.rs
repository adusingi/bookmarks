//! The bookmark write tools. Every write builds and validates the OKF
//! concept before anything is stored (ADR 0004), like the old API.

use bookmarks_core::js::utf16_prefix;
use bookmarks_core::limits::MAX_TITLE_LEN;
use bookmarks_core::{
    Bookmark, BuildConceptInput, Category, ConceptKind, FALLBACK_CATEGORY, NewBookmark, OkfConcept,
    build_okf_concept,
};
use bookmarks_tools::{
    Deleted, Enrichment, ErrorKind, IdInput, SaveResult, ToolError, UpdateBookmarkInput,
};

use super::read::category_not_found;
use crate::enrich;
use crate::host::Host;
use crate::store::bookmarks::{self, Fields};
use crate::store::{categories, now_text};

async fn category(host: &dyn Host, slug: &str) -> Result<Category, ToolError> {
    categories::by_slug(host, slug)
        .await?
        .ok_or_else(|| category_not_found(slug))
}

async fn reload(host: &dyn Host, id: i64) -> Result<Bookmark, ToolError> {
    bookmarks::by_id(host, id)
        .await?
        .ok_or_else(ToolError::internal)
}

/// `save_bookmark`: insert, or update the sent fields of an existing URL.
pub async fn save(host: &dyn Host, input: NewBookmark) -> Result<SaveResult, ToolError> {
    input.validate()?;
    if let Some(existing) = bookmarks::by_url(host, &input.url).await? {
        return save_existing(host, existing, input).await;
    }
    // Check a sent category before any outbound request.
    let given = match &input.category_slug {
        Some(slug) => Some(category(host, slug).await?),
        None => None,
    };
    let mut notes = Vec::new();
    let (title, description, title_source) = match input.title.clone() {
        Some(title) => (title, input.description.clone(), "input"),
        None => {
            let found = enrich::lookup(host, &input.url, &mut notes).await;
            let description = input.description.clone().or(found.description);
            let title = utf16_prefix(&found.title, MAX_TITLE_LEN).to_owned();
            (title, description, found.source)
        }
    };
    let (category, category_source) = match given {
        Some(given) => (given, "input"),
        None => {
            let slugs: Vec<String> = categories::list(host)
                .await?
                .into_iter()
                .map(|c| c.slug)
                .collect();
            let pick =
                enrich::pick_category(host, &input.url, &title, description.as_deref(), &slugs)
                    .await;
            notes.extend(pick.note);
            let found = categories::by_slug(host, &pick.slug).await?;
            let found = match found {
                Some(c) => c,
                None => categories::by_slug(host, FALLBACK_CATEGORY)
                    .await?
                    .ok_or_else(|| {
                        ToolError::new(
                            ErrorKind::InvalidInput,
                            "category_required",
                            "There is no `other` category to fall back to; send categorySlug",
                        )
                    })?,
            };
            (found, pick.source)
        }
    };
    let concept = build_okf_concept(&BuildConceptInput {
        url: input.url.clone(),
        title,
        description,
        category_slug: category.slug.clone(),
        tags: None,
    })?;
    let fields = Fields {
        title: &concept.title,
        description: concept.description.as_deref(),
        category_id: category.id,
        tags: &concept.tags,
    };
    let created_at = now_text(host.now_ms());
    let id =
        bookmarks::insert(host, &concept.resource, &concept.slug, &created_at, &fields).await?;
    Ok(SaveResult {
        bookmark: reload(host, id).await?,
        created: true,
        enrichment: Enrichment {
            title_source: title_source.to_owned(),
            category_source: category_source.to_owned(),
            notes,
        },
    })
}

async fn save_existing(
    host: &dyn Host,
    existing: Bookmark,
    input: NewBookmark,
) -> Result<SaveResult, ToolError> {
    let source = |sent: bool| if sent { "input" } else { "stored" };
    let enrichment = Enrichment {
        title_source: source(input.title.is_some()).to_owned(),
        category_source: source(input.category_slug.is_some()).to_owned(),
        notes: Vec::new(),
    };
    let patch = UpdateBookmarkInput {
        id: existing.id,
        patch: bookmarks_core::BookmarkPatch {
            title: input.title,
            description: input.description.map(Some),
            category_slug: input.category_slug,
        },
    };
    let bookmark = apply(host, existing, patch).await?;
    Ok(SaveResult {
        bookmark,
        created: false,
        enrichment,
    })
}

/// Apply a patch to a stored bookmark; the URL, slug and type never change.
async fn apply(
    host: &dyn Host,
    current: Bookmark,
    input: UpdateBookmarkInput,
) -> Result<Bookmark, ToolError> {
    let patch = input.patch;
    let mut category_id = current.category.id;
    let mut category_slug = current.category.slug.clone();
    let mut tags = current.tags.clone();
    if let Some(slug) = patch.category_slug.filter(|s| *s != current.category.slug) {
        let cat = category(host, &slug).await?;
        category_id = cat.id;
        category_slug = cat.slug.clone();
        tags = vec![cat.slug];
    }
    let concept = OkfConcept {
        kind: ConceptKind::Link,
        title: patch.title.unwrap_or(current.title),
        description: patch.description.unwrap_or(current.description),
        resource: current.url,
        category_slug,
        tags,
        slug: current.slug,
        timestamp: None,
    };
    concept.validate()?;
    let fields = Fields {
        title: &concept.title,
        description: concept.description.as_deref(),
        category_id,
        tags: &concept.tags,
    };
    if !bookmarks::update(host, current.id, &fields).await? {
        return Err(ToolError::not_found("No such bookmark"));
    }
    reload(host, current.id).await
}

/// `update_bookmark`.
pub async fn update(host: &dyn Host, input: UpdateBookmarkInput) -> Result<Bookmark, ToolError> {
    input.patch.validate()?;
    let p = &input.patch;
    if p.title.is_none() && p.description.is_none() && p.category_slug.is_none() {
        return Err(ToolError::invalid(
            "Nothing to update: send title, description or categorySlug",
        ));
    }
    let current = bookmarks::by_id(host, input.id)
        .await?
        .ok_or_else(|| ToolError::not_found("No such bookmark"))?;
    apply(host, current, input).await
}

/// `delete_bookmark`.
pub async fn delete(host: &dyn Host, input: IdInput) -> Result<Deleted, ToolError> {
    if bookmarks::delete(host, input.id).await? {
        Ok(Deleted {
            id: input.id,
            deleted: true,
        })
    } else {
        Err(ToolError::not_found("No such bookmark"))
    }
}
