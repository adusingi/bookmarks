//! Text search folding (ticket 02 decision, see the crate README).
//!
//! Postgres `ILIKE` matched case-insensitively for every script. SQLite (and
//! so D1) folds only ASCII in `LIKE`, `lower()` and `upper()`, and D1 has no
//! ICU extension. So the Worker stores a folded copy of the title and the
//! description and searches it with `instr()`; the query is folded the same
//! way here. One Rust function folds both sides, so they always agree.

use unicode_normalization::UnicodeNormalization;

/// Fold `text` for search: Unicode NFKC, then full Unicode lower case.
///
/// - Lower case: `CAFÉ` and `café` match, like `ILIKE` did.
/// - NFKC: a composed `é` matches a decomposed `e` + U+0301, and fullwidth
///   `ＡＢＣ` (common in Japanese text) matches `abc`. `ILIKE` did neither;
///   this only adds matches.
/// - Japanese has no case: kana and kanji are unchanged, so a one-character
///   query such as `本` still matches (FTS5 trigram would need three).
#[must_use]
pub fn search_fold(text: &str) -> String {
    text.nfkc().collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_width_and_composition() {
        assert_eq!(search_fold("CAFÉ Crème"), "café crème");
        assert_eq!(search_fold("Cafe\u{301}"), "café");
        assert_eq!(search_fold("ＡＢＣ　ｘ"), "abc x");
        assert_eq!(search_fold("東京の天気"), "東京の天気");
        assert_eq!(search_fold("ΣΟΦΙΑ"), "σοφια");
        assert_eq!(search_fold("Straße"), "straße");
    }

    #[test]
    fn folded_query_is_found_in_folded_text() {
        let title = search_fold("Ünïcödé Tokyo — 日本の旅 ＲＥＡＤＭＥ");
        for q in ["ÜNÏ", "ünïcödé", "tokyo", "日本", "本", "readme", "README"] {
            assert!(title.contains(&search_fold(q)), "{q}");
        }
        assert!(!title.contains(&search_fold("osaka")));
    }
}
