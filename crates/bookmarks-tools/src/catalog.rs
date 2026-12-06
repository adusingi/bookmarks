//! The tools (map table "Tools agents get"). Each is a unit struct with its
//! metadata; `call` hands the typed input to the [`Backend`].

use bookmarks_core::{Bookmark, Category, CategoryInput, NewBookmark};

use crate::backend::Backend;
use crate::def::{Effects, Method, Param, ParamKind, Rest, RestInput, RestOutput, Scope, Tool};
use crate::error::ToolError;
use crate::types::{
    BookmarkPage, CategoryList, Deleted, GetBookmarkInput, IdInput, ListBookmarksInput, NoInput,
    OkfBundle, SaveResult, SearchBookmarksInput, UpdateBookmarkInput, UpdateCategoryInput,
};

const CATEGORY: Param = Param {
    name: "category",
    description: "Only bookmarks in this category (its slug, see list_categories).",
    required: false,
    kind: ParamKind::Text,
    example: "technology",
};
const LIMIT: Param = Param {
    name: "limit",
    description: "Page size, 1 to 200. Default 50.",
    required: false,
    kind: ParamKind::Integer,
    example: "20",
};
const OFFSET: Param = Param {
    name: "offset",
    description: "Number of results to skip, for paging. Default 0.",
    required: false,
    kind: ParamKind::Integer,
    example: "0",
};
const ID: Param = Param {
    name: "id",
    description: "The numeric id.",
    required: true,
    kind: ParamKind::Integer,
    example: "42",
};

/// Tool metadata and a `call` that forwards to one backend method.
macro_rules! tool {
    (
        $ty:ident, $name:literal, $title:literal, $scope:ident, $effects:expr,
        $rest:expr, $tags:expr, $example:literal,
        $input:ty => $output:ty, $method:ident,
        $description:literal
    ) => {
        #[doc = concat!("`", $name, "`: ", $title, ".")]
        #[derive(Debug, Clone, Copy)]
        pub struct $ty;

        impl Tool for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const DESCRIPTION: &'static str = $description;
            const SCOPE: Scope = Scope::$scope;
            const REST: Rest = $rest;
            const EFFECTS: Effects = $effects;
            const TAGS: &'static [&'static str] = $tags;
            const EXAMPLE: &'static str = $example;
            type Input = $input;
            type Output = $output;

            async fn call(backend: &dyn Backend, input: $input) -> Result<$output, ToolError> {
                backend.$method(input).await
            }
        }
    };
}

const fn get(path: &'static str, path_params: &'static [Param], query: &'static [Param]) -> Rest {
    Rest {
        method: Method::Get,
        path,
        path_params,
        input: RestInput::Query(query),
        output: RestOutput::Json,
    }
}

const fn body(method: Method, path: &'static str, path_params: &'static [Param]) -> Rest {
    Rest {
        method,
        path,
        path_params,
        input: RestInput::JsonBody,
        output: RestOutput::Json,
    }
}

tool!(
    ListBookmarks, "list_bookmarks", "List bookmarks", Public, Effects::READ,
    get("/api/v1/bookmarks", &[], &[CATEGORY, LIMIT, OFFSET]),
    &["bookmarks", "list", "read"], r#"{"category":"technology","limit":20,"offset":0}"#,
    ListBookmarksInput => BookmarkPage, list_bookmarks,
    "List saved bookmarks (links with a title, description, category and tags), newest first. \
     Filter by category slug and page with limit/offset; `total` says how many match. Use \
     search_bookmarks to find bookmarks by words, and list_categories for the category slugs."
);

tool!(
    SearchBookmarks, "search_bookmarks", "Search bookmarks", Public, Effects::READ,
    get("/api/v1/search", &[], &[
        Param {
            name: "q",
            description: "Text to find in titles and descriptions (case-insensitive, any language).",
            required: true,
            kind: ParamKind::Text,
            example: "cloudflare",
        },
        CATEGORY, LIMIT, OFFSET,
    ]),
    &["bookmarks", "search", "read"], r#"{"q":"cloudflare","category":"technology","limit":20,"offset":0}"#,
    SearchBookmarksInput => BookmarkPage, search_bookmarks,
    "Find saved bookmarks whose title or description contains the text `q`, newest first. \
     Matching is a case-insensitive substring match in any language (`D1`, `café`, `東京`); \
     it is not fuzzy and does not rank. Narrow by category slug; page with limit/offset."
);

tool!(
    GetBookmark, "get_bookmark", "Get a bookmark", Public, Effects::READ,
    get("/api/v1/bookmarks/{id}", &[Param {
        name: "id",
        description: "A numeric id, or a bookmark slug such as `rust-book-1a2b3c4`.",
        required: true,
        kind: ParamKind::IdOrSlug,
        example: "42",
    }], &[]),
    &["bookmarks", "read"], r#"{"id":42}"#,
    GetBookmarkInput => Bookmark, get_bookmark,
    "Get one saved bookmark by its numeric `id` or by its `slug` (give one of them). \
     The slug is the stable OKF concept id of a bookmark and appears in its public URL. \
     Returns 404 not_found when there is no such bookmark."
);

tool!(
    ListCategories, "list_categories", "List categories", Public, Effects::READ,
    get("/api/v1/categories", &[], &[]),
    &["categories", "list", "read"], "{}",
    NoInput => CategoryList, list_categories,
    "List every category (id, name, slug) with the number of bookmarks in each, sorted by \
     name. Use the slugs to filter list_bookmarks and search_bookmarks, and as `categorySlug` \
     when you save or update a bookmark."
);

tool!(
    ExportOkf, "export_okf", "Export as an OKF bundle", Public, Effects::READ,
    Rest {
        method: Method::Get,
        path: "/api/v1/export/okf",
        path_params: &[],
        input: RestInput::Query(&[]),
        output: RestOutput::Zip,
    },
    &["export", "okf", "knowledge", "read"], "{}",
    NoInput => OkfBundle, export_okf,
    "Export every bookmark as an Open Knowledge Format (OKF v0.1) bundle: one markdown file \
     with YAML frontmatter per bookmark, a folder per category, index.md files and log.md. \
     The REST route returns a zip file; other interfaces return the files as JSON."
);

tool!(
    SaveBookmark, "save_bookmark", "Save a bookmark", Write,
    Effects { open_world: true, idempotent: true, ..Effects::WRITE },
    Rest { output: RestOutput::JsonCreated, ..body(Method::Post, "/api/v1/bookmarks", &[]) },
    &["bookmarks", "save", "write"],
    r#"{"url":"https://developers.cloudflare.com/d1/","title":"Cloudflare D1","categorySlug":"technology"}"#,
    NewBookmark => SaveResult, save_bookmark,
    "Save a link. Only `url` (absolute http or https) is required. A missing title and \
     description are read from the page (or a metadata service for YouTube and social links); \
     a missing category is picked by AI when configured, else `other`. Enrichment failures never \
     block the save; `enrichment.notes` says what failed. Saving a URL that is already saved \
     updates only the fields you send and returns created=false. Needs owner auth."
);

tool!(
    UpdateBookmark, "update_bookmark", "Update a bookmark", Write,
    Effects { idempotent: true, ..Effects::WRITE },
    body(Method::Patch, "/api/v1/bookmarks/{id}", &[ID]),
    &["bookmarks", "update", "write"], r#"{"id":42,"title":"A better title","categorySlug":"japan"}"#,
    UpdateBookmarkInput => Bookmark, update_bookmark,
    "Change a bookmark's title, description or category (send at least one). A missing field \
     keeps its value; `description: null` clears it. Changing the category also sets the tags \
     to the new category slug. The URL and slug never change. Needs owner auth."
);

tool!(
    DeleteBookmark, "delete_bookmark", "Delete a bookmark", Write,
    Effects { destructive: true, idempotent: true, ..Effects::WRITE },
    Rest {
        method: Method::Delete,
        path: "/api/v1/bookmarks/{id}",
        path_params: &[ID],
        input: RestInput::Query(&[]),
        output: RestOutput::Json,
    },
    &["bookmarks", "delete", "write"], r#"{"id":42}"#,
    IdInput => Deleted, delete_bookmark,
    "Delete one bookmark by its numeric id, for good. There is no undo; check the bookmark \
     with get_bookmark first when unsure. Returns 404 not_found when it does not exist. \
     Needs owner auth."
);

tool!(
    CreateCategory, "create_category", "Create a category", Write, Effects::WRITE,
    body(Method::Post, "/api/v1/categories", &[]),
    &["categories", "create", "write"], r#"{"name":"Cooking","slug":"cooking"}"#,
    CategoryInput => Category, create_category,
    "Create a category with a display `name` (1 to 100 characters) and a URL `slug` \
     (1 to 50 characters of a-z, 0-9 and -). Both must be unused: a clash returns 409 \
     conflict. Needs owner auth."
);

tool!(
    UpdateCategory, "update_category", "Rename a category", Write,
    Effects { idempotent: true, ..Effects::WRITE },
    body(Method::Patch, "/api/v1/categories/{id}", &[ID]),
    &["categories", "update", "write"], r#"{"id":12,"name":"Misc","slug":"misc"}"#,
    UpdateCategoryInput => Category, update_category,
    "Rename a category: set its display `name` and URL `slug` (send both). Another category \
     with the same name or slug returns 409 conflict. Bookmarks stay in the category. \
     Needs owner auth."
);
