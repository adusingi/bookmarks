//! How each registry tool looks as a command (map decision D7).
//!
//! The arguments, help text and HTTP request of a command come from the
//! registry (`bookmarks_tools::TOOLS`): path and query parameters, the input
//! schema, the description, the scope and the REST binding. This table only
//! adds what a terminal needs on top: the command words, which values are
//! positional, nicer flag names and examples. A tool without an entry still
//! becomes a command (`bookmarks <tool-name-with-dashes>`, every value a
//! flag); the drift test (`tests/drift.rs`) then fails until it gets one.

use bookmarks_tools::ToolDef;

/// What a command does beyond one call of its tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One call; prints the result.
    Call,
    /// `save`: the URL may be many URLs, or one URL per line on stdin.
    Save,
    /// `delete`: asks first on a terminal; `--yes` (needed without a
    /// terminal) skips the question.
    Delete,
    /// `export okf <dir>`: writes the bundle's files under a directory.
    Export,
}

/// One tool as a command.
#[derive(Debug, Clone, Copy)]
pub struct CommandSpec {
    /// The registry tool.
    pub tool: &'static str,
    /// The command words, for example `["categories", "create"]`.
    pub path: &'static [&'static str],
    /// Input fields given as positional values, in order. Path parameters
    /// (`{id}`) are always positional and come first.
    pub positionals: &'static [&'static str],
    /// Input field → argument name, where the field name reads badly.
    pub renames: &'static [(&'static str, &'static str)],
    /// Nullable fields that get a `--clear-<name>` flag (sends `null`).
    pub clearable: &'static [&'static str],
    /// Extra behaviour.
    pub kind: Kind,
    /// Real invocations for `--help`. `tests/drift.rs` parses each one.
    pub examples: &'static [&'static str],
}

const CATEGORY: (&str, &str) = ("categorySlug", "category");

/// Every tool's command, in registry order.
pub static COMMANDS: [CommandSpec; 10] = [
    CommandSpec {
        tool: "list_bookmarks",
        path: &["list"],
        positionals: &[],
        renames: &[],
        clearable: &[],
        kind: Kind::Call,
        examples: &[
            "bookmarks list",
            "bookmarks list --category technology --limit 20",
            "bookmarks list --limit 50 --offset 50 --json",
        ],
    },
    CommandSpec {
        tool: "search_bookmarks",
        path: &["search"],
        positionals: &["q"],
        renames: &[("q", "query")],
        clearable: &[],
        kind: Kind::Call,
        examples: &[
            "bookmarks search cloudflare",
            "bookmarks search \"rust book\" --category technology --limit 5",
            "bookmarks search 東京 --json",
        ],
    },
    CommandSpec {
        tool: "get_bookmark",
        path: &["get"],
        positionals: &[],
        renames: &[("id", "id-or-slug")],
        clearable: &[],
        kind: Kind::Call,
        examples: &[
            "bookmarks get 42",
            "bookmarks get rust-the-book-f4441b1 --json",
        ],
    },
    CommandSpec {
        tool: "list_categories",
        path: &["categories", "list"],
        positionals: &[],
        renames: &[],
        clearable: &[],
        kind: Kind::Call,
        examples: &[
            "bookmarks categories list",
            "bookmarks categories list --json",
        ],
    },
    CommandSpec {
        tool: "export_okf",
        path: &["export", "okf"],
        positionals: &[],
        renames: &[],
        clearable: &[],
        kind: Kind::Export,
        examples: &[
            "bookmarks export okf ./knowledge",
            "bookmarks export okf ~/notes/bookmarks --force --json",
            "bookmarks export okf - > bundle.json",
        ],
    },
    CommandSpec {
        tool: "save_bookmark",
        path: &["save"],
        positionals: &["url"],
        renames: &[CATEGORY],
        clearable: &[],
        kind: Kind::Save,
        examples: &[
            "bookmarks save https://developers.cloudflare.com/d1/",
            "bookmarks save https://example.com/ --title \"Example\" --category technology",
            "bookmarks save https://example.com/ --dry-run --json",
            "cat urls.txt | bookmarks save --json",
        ],
    },
    CommandSpec {
        tool: "update_bookmark",
        path: &["update"],
        positionals: &[],
        renames: &[CATEGORY],
        clearable: &["description"],
        kind: Kind::Call,
        examples: &[
            "bookmarks update 42 --title \"A better title\"",
            "bookmarks update 42 --category japan --json",
            "bookmarks update 42 --clear-description",
        ],
    },
    CommandSpec {
        tool: "delete_bookmark",
        path: &["delete"],
        positionals: &[],
        renames: &[],
        clearable: &[],
        kind: Kind::Delete,
        examples: &[
            "bookmarks delete 42",
            "bookmarks delete 42 --yes --json",
            "bookmarks delete 42 --dry-run",
        ],
    },
    CommandSpec {
        tool: "create_category",
        path: &["categories", "create"],
        positionals: &["name"],
        renames: &[],
        clearable: &[],
        kind: Kind::Call,
        examples: &[
            "bookmarks categories create Cooking --slug cooking",
            "bookmarks categories create \"Music & Sound\" --slug music --json",
        ],
    },
    CommandSpec {
        tool: "update_category",
        path: &["categories", "update"],
        positionals: &[],
        renames: &[],
        clearable: &[],
        kind: Kind::Call,
        examples: &["bookmarks categories update 12 --name Misc --slug misc"],
    },
];

/// The spec of `tool`: its table entry, or the default for a tool that
/// has none yet (its name with dashes, every value a flag).
pub fn spec_for(tool: &ToolDef) -> CommandSpec {
    COMMANDS
        .iter()
        .find(|c| c.tool == tool.name)
        .copied()
        .unwrap_or(CommandSpec {
            tool: tool.name,
            path: &[],
            positionals: &[],
            renames: &[],
            clearable: &[],
            kind: Kind::Call,
            examples: &[],
        })
}

/// The command words of `spec` (the default path is the tool name with dashes).
pub fn words(spec: &CommandSpec) -> Vec<String> {
    if spec.path.is_empty() {
        vec![spec.tool.replace('_', "-")]
    } else {
        spec.path.iter().map(|w| (*w).to_owned()).collect()
    }
}

/// The argument name of input field `field` (renamed, else kebab-case).
pub fn arg_name(spec: &CommandSpec, field: &str) -> String {
    match spec.renames.iter().find(|(f, _)| *f == field) {
        Some((_, name)) => (*name).to_owned(),
        None => kebab(field),
    }
}

/// `categorySlug` → `category-slug`, `some_field` → `some-field`.
pub fn kebab(field: &str) -> String {
    let mut out = String::with_capacity(field.len() + 2);
    for c in field.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(if c == '_' { '-' } else { c });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arg_names_are_kebab_case_or_renamed() {
        let save = spec_for(bookmarks_tools::tool("save_bookmark").unwrap());
        assert_eq!(arg_name(&save, "categorySlug"), "category");
        assert_eq!(arg_name(&save, "url"), "url");
        let list = spec_for(bookmarks_tools::tool("list_bookmarks").unwrap());
        assert_eq!(arg_name(&list, "categorySlug"), "category-slug");
        assert_eq!(arg_name(&list, "some_field"), "some-field");
    }
}
