//! The OKF v0.1 export: the same files as the retired `pnpm okf:export`
//! (Postgres, removed in ticket 08), from D1, as JSON files or a zip.

use bookmarks_core::{
    PopulatedCategory, RenderCategory, RenderLink, link_file_name, render_category_index,
    render_link_concept, render_root_index, to_js_iso,
};
use bookmarks_tools::{OkfBundle, OkfFile, ToolError};

use crate::host::Host;
use crate::store::bookmarks;
use crate::zip;

/// The source label the TS export used.
const SOURCE_LABEL: &str = "the Bookmarks database";

/// The bundle files for `links` (newest first), as the TS export writes them
/// into an empty `knowledge/` folder.
#[must_use]
pub fn files(links: &[RenderLink], generated_at: &str) -> Vec<OkfFile> {
    // Categories in order of their newest link, like the TS Map.
    let mut groups: Vec<(RenderCategory, Vec<&RenderLink>)> = Vec::new();
    for link in links {
        match groups
            .iter_mut()
            .find(|(c, _)| c.slug == link.category.slug)
        {
            Some((_, members)) => members.push(link),
            None => groups.push((link.category.clone(), vec![link])),
        }
    }
    let mut files = Vec::new();
    let mut populated = Vec::new();
    for (category, members) in &groups {
        populated.push(PopulatedCategory {
            category: category.clone(),
            count: members.len(),
        });
        for link in members {
            files.push(OkfFile {
                path: format!("{}/{}", category.slug, link_file_name(link)),
                content: render_link_concept(link),
            });
        }
        let owned: Vec<RenderLink> = members.iter().map(|l| (*l).clone()).collect();
        files.push(OkfFile {
            path: format!("{}/index.md", category.slug),
            content: render_category_index(category, &owned),
        });
    }
    let root = render_root_index(SOURCE_LABEL, generated_at, &populated, links.len());
    files.insert(
        0,
        OkfFile {
            path: "index.md".to_owned(),
            content: root,
        },
    );
    let n = links.len();
    let m = groups.len();
    files.push(OkfFile {
        path: "log.md".to_owned(),
        content: format!(
            "# Change Log\n- {generated_at} — Exported {n} link{} across {m} categor{} from {SOURCE_LABEL}.\n",
            if n == 1 { "" } else { "s" },
            if m == 1 { "y" } else { "ies" },
        ),
    });
    files
}

/// `export_okf`: the whole board as a bundle.
///
/// # Errors
/// 500 when D1 fails.
pub async fn bundle(host: &dyn Host) -> Result<OkfBundle, ToolError> {
    let generated_at = to_js_iso(&crate::store::now_text(host.now_ms()));
    let links: Vec<RenderLink> = bookmarks::all(host)
        .await?
        .into_iter()
        .map(|b| RenderLink {
            url: b.url,
            title: b.title,
            description: b.description,
            kind: b.kind,
            tags: b.tags,
            slug: b.slug,
            created_at: to_js_iso(&b.created_at),
            category: RenderCategory {
                name: b.category.name,
                slug: b.category.slug,
            },
        })
        .collect();
    Ok(OkfBundle {
        files: files(&links, &generated_at),
        generated_at,
    })
}

/// The bundle as a zip archive, every file under `knowledge/`; `None` past
/// the classic zip limits.
#[must_use]
pub fn to_zip(bundle: &OkfBundle) -> Option<Vec<u8>> {
    let entries: Vec<(String, &[u8])> = bundle
        .files
        .iter()
        .map(|f| (format!("knowledge/{}", f.path), f.content.as_bytes()))
        .collect();
    zip::stored(&entries, &bundle.generated_at)
}
