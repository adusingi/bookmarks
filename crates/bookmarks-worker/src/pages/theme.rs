//! What the server needs to know about themes: the `localStorage` key, the
//! default theme and the script that applies the saved theme before the
//! first paint. The themes themselves live in `web/src/themes.ts`; a test
//! checks that these constants match it.

/// `localStorage` key of the chosen theme (same as the Next.js app).
pub const STORAGE_KEY: &str = "bookmarks-theme";

/// The theme of a first visit.
pub const DEFAULT_ID: &str = "mobayilo";

/// The label of [`DEFAULT_ID`] on the theme button before the script runs.
pub const DEFAULT_LABEL: &str = "mobayilo";

/// Runs in `<head>` before the first paint: no flash of the default theme.
/// The same logic as the old `theme-init` script.
pub const INIT_SCRIPT: &str = "try{document.documentElement.dataset.theme=\
localStorage.getItem('bookmarks-theme')||'mobayilo'}catch(e){\
document.documentElement.dataset.theme='mobayilo'}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_uses_the_constants() {
        assert!(INIT_SCRIPT.contains(&format!("getItem('{STORAGE_KEY}')")));
        assert_eq!(INIT_SCRIPT.matches(&format!("'{DEFAULT_ID}'")).count(), 2);
    }
}
