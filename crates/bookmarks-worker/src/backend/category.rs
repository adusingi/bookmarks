//! The category write tools (same rules as the old `/api/categories` routes).

use bookmarks_core::{Category, CategoryInput};
use bookmarks_tools::{ToolError, UpdateCategoryInput};

use crate::host::Host;
use crate::store::{categories, now_text};

/// `create_category`.
pub async fn create(host: &dyn Host, input: CategoryInput) -> Result<Category, ToolError> {
    input.validate()?;
    if categories::clash(host, &input.name, &input.slug, None)
        .await?
        .is_some()
    {
        return Err(ToolError::conflict("Category name or slug already exists"));
    }
    let created_at = now_text(host.now_ms());
    Ok(categories::insert(host, &input.name, &input.slug, &created_at).await?)
}

/// `update_category`.
pub async fn update(host: &dyn Host, input: UpdateCategoryInput) -> Result<Category, ToolError> {
    let fields = CategoryInput {
        name: input.name,
        slug: input.slug,
    };
    fields.validate()?;
    if categories::by_id(host, input.id).await?.is_none() {
        return Err(ToolError::not_found("No such category"));
    }
    if categories::clash(host, &fields.name, &fields.slug, Some(input.id))
        .await?
        .is_some()
    {
        return Err(ToolError::conflict("Category name or slug already exists"));
    }
    categories::update(host, input.id, &fields.name, &fields.slug)
        .await?
        .ok_or_else(|| ToolError::not_found("No such category"))
}
