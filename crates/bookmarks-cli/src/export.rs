//! `export okf <dir>`: write the bundle's files under `dir`, so `dir`
//! holds exactly what the Worker's zip holds under `knowledge/`.

use std::fs;
use std::path::{Component, Path, PathBuf};

use bookmarks_tools::OkfBundle;
use serde_json::json;
use serde_json::value::RawValue;

use crate::error::CliError;
use crate::output::Output;

/// Write `raw` (an [`OkfBundle`] as JSON) under `dir`; `-` prints the
/// bundle JSON instead.
///
/// # Errors
/// `usage_error` for a non-empty `dir` without `force`; `export_error`
/// for a bad path from the server or a file that cannot be written.
pub fn write(raw: &RawValue, dir: &str, force: bool, out: Output) -> Result<(), CliError> {
    if dir == "-" {
        crate::output::println_out(raw.get());
        return Ok(());
    }
    let bundle: OkfBundle = serde_json::from_str(raw.get()).map_err(|e| {
        CliError::local("export_error", format!("the server sent a bad bundle: {e}"))
    })?;
    let root = PathBuf::from(dir);
    check_target(&root, force)?;
    let mut paths = Vec::with_capacity(bundle.files.len());
    for file in &bundle.files {
        let rel = safe_relative(&file.path)?;
        let target = root.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| io_error(parent, &e))?;
        }
        fs::write(&target, file.content.as_bytes()).map_err(|e| io_error(&target, &e))?;
        paths.push(file.path.clone());
    }
    let human = format!(
        "Wrote {} files to {} (OKF v0.1 bundle, generated {}).",
        paths.len(),
        root.display(),
        bundle.generated_at
    );
    out.value(
        &json!({ "dir": root.display().to_string(), "generatedAt": bundle.generated_at, "files": paths }),
        &human,
    );
    Ok(())
}

/// `dir` must be missing or empty, unless `force` (then same-named files
/// are overwritten and other files stay).
fn check_target(root: &Path, force: bool) -> Result<(), CliError> {
    if root.exists() && !root.is_dir() {
        return Err(CliError::usage(format!(
            "{} exists and is not a directory",
            root.display()
        )));
    }
    let non_empty = fs::read_dir(root).is_ok_and(|mut d| d.next().is_some());
    if non_empty && !force {
        return Err(
            CliError::usage(format!("{} is not empty", root.display())).hint(
                "use a new directory, or add --force to overwrite (files not in the bundle stay)",
            ),
        );
    }
    Ok(())
}

/// `path` as a relative path with plain components only: a server cannot
/// make the CLI write outside `dir`.
fn safe_relative(path: &str) -> Result<PathBuf, CliError> {
    let p = Path::new(path);
    let ok = !path.is_empty()
        && !path.contains('\\')
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(p.to_path_buf())
    } else {
        Err(CliError::local(
            "export_error",
            format!("the bundle has an unsafe path {path:?}; nothing more was written"),
        ))
    }
}

fn io_error(path: &Path, e: &std::io::Error) -> CliError {
    CliError::local("export_error", format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_paths_are_refused() {
        for bad in ["../x.md", "/etc/x", "a/../../x", "", "a\\..\\x", "./x"] {
            assert!(safe_relative(bad).is_err(), "{bad}");
        }
        assert!(safe_relative("japan/index.md").is_ok());
        assert!(safe_relative("index.md").is_ok());
    }

    #[test]
    fn writes_files_and_refuses_a_full_dir() {
        let dir = std::env::temp_dir().join(format!("bookmarks-cli-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let raw = RawValue::from_string(
            r#"{"generatedAt":"2026-12-06T00:00:00.000Z","files":[{"path":"index.md","content":"a"},{"path":"japan/x.md","content":"b"}]}"#.to_owned(),
        )
        .unwrap();
        let out = Output {
            json: true,
            color: false,
        };
        let d = dir.to_str().unwrap();
        write(&raw, d, false, out).unwrap();
        assert_eq!(fs::read_to_string(dir.join("japan/x.md")).unwrap(), "b");
        assert_eq!(write(&raw, d, false, out).unwrap_err().code, "usage_error");
        write(&raw, d, true, out).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
}
