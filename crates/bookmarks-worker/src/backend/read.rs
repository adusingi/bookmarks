//! The read tools.

use bookmarks_core::Bookmark;
use bookmarks_tools::{
    BookmarkPage, CategoryList, DEFAULT_LIMIT, ErrorKind, GetBookmarkInput, ListBookmarksInput,
    MAX_LIMIT, MAX_QUERY_CHARS, SearchBookmarksInput, ToolError,
};

use crate::host::Host;
use crate::store::bookmarks::{self, Filter};
use crate::store::categories;

fn page_size(limit: Option<u32>) -> Result<u32, ToolError> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT);
    if (1..=MAX_LIMIT).contains(&limit) {
        Ok(limit)
    } else {
        Err(ToolError::invalid(format!(
            "limit must be 1 to {MAX_LIMIT}"
        )))
    }
}

/// A missing category is a 404 that points to `list_categories`.
pub(crate) fn category_not_found(slug: &str) -> ToolError {
    ToolError::new(
        ErrorKind::NotFound,
        "category_not_found",
        format!("No category with slug `{slug}`; list_categories gives the slugs"),
    )
}

async fn check_category(host: &dyn Host, slug: Option<&str>) -> Result<(), ToolError> {
    if let Some(slug) = slug {
        if categories::by_slug(host, slug).await?.is_none() {
            return Err(category_not_found(slug));
        }
    }
    Ok(())
}

async fn page(
    host: &dyn Host,
    filter: &Filter<'_>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<BookmarkPage, ToolError> {
    let limit = page_size(limit)?;
    let offset = offset.unwrap_or(0);
    check_category(host, filter.category).await?;
    let bookmarks = bookmarks::list(host, filter, limit, offset).await?;
    let total = bookmarks::count(host, filter).await?;
    Ok(BookmarkPage {
        bookmarks,
        total,
        limit,
        offset,
    })
}

/// `list_bookmarks`.
pub async fn list(host: &dyn Host, input: ListBookmarksInput) -> Result<BookmarkPage, ToolError> {
    let filter = Filter {
        category: input.category.as_deref(),
        text: None,
    };
    page(host, &filter, input.limit, input.offset).await
}

/// `search_bookmarks`.
pub async fn search(
    host: &dyn Host,
    input: SearchBookmarksInput,
) -> Result<BookmarkPage, ToolError> {
    let q = input.q.trim();
    if q.is_empty() || q.chars().count() > MAX_QUERY_CHARS {
        return Err(ToolError::invalid(format!(
            "q must be 1 to {MAX_QUERY_CHARS} characters"
        )));
    }
    let filter = Filter {
        category: input.category.as_deref(),
        text: Some(q),
    };
    page(host, &filter, input.limit, input.offset).await
}

/// `get_bookmark`.
pub async fn get(host: &dyn Host, input: GetBookmarkInput) -> Result<Bookmark, ToolError> {
    let found = match (input.id, input.slug.as_deref()) {
        (Some(id), None) => bookmarks::by_id(host, id).await?,
        (None, Some(slug)) => bookmarks::by_slug(host, slug).await?,
        _ => return Err(ToolError::invalid("Give exactly one of id and slug")),
    };
    found.ok_or_else(|| ToolError::not_found("No such bookmark"))
}

/// `list_categories`.
pub async fn categories(host: &dyn Host) -> Result<CategoryList, ToolError> {
    Ok(CategoryList {
        categories: categories::list_with_counts(host).await?,
    })
}
