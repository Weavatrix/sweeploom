//! Pieces shared by the naive bench classifiers. Test-only.
//!
//! `classify_bench::classify_legacy` and `with_without_bench::classify_without`
//! are *not* the same classifier: legacy still knows Sqlite / Log / Settings and
//! the full History list, the improvised one does not, and the benches assert on
//! those gaps. Only the byte-identical parts live here.

use crate::classify::leaf_name;

/// Pre-tightening secret rule: any substring hit is Secret, so
/// `password-reset.md` and `token.md` count. Both naive benches used this
/// exact predicate; the live classifier deliberately does not.
pub(crate) fn naive_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The inline prelude both benches carried before sharing `leaf_name`.
    /// Kept only as the oracle for the equivalence proof below.
    fn old_inline_leaf(name: &str) -> String {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        lower
            .rsplit('/')
            .next()
            .unwrap_or(lower.as_str())
            .to_owned()
    }

    #[test]
    fn shared_leaf_matches_old_inline_prelude() {
        // `to_ascii_lowercase` only rewrites b'A'..=b'Z'; `replace('\\', "/")`
        // only rewrites b'\\'; `rsplit('/')` only inspects b'/'. The three
        // touch disjoint bytes, so lowering before or after the split is the
        // same. These inputs exercise every mix anyway.
        let cases = [
            "",
            "/",
            "\\",
            "AGENTS.md",
            "C:\\Users\\Me\\.cursor\\Skills",
            "~/.codex/History.JSONL",
            "mixed\\Sep/Style\\STATE.vscdb",
            "trailing/slash/",
            "Ärger/TOKEN.Txt",
            "no-separator.DB-WAL",
            "Cache",
            ".Credentials.JSON",
        ];
        for name in cases {
            assert_eq!(leaf_name(name), old_inline_leaf(name), "{name:?}");
        }
    }

    #[test]
    fn naive_secret_keeps_the_old_false_positives() {
        assert!(naive_secret("password-reset.md"));
        assert!(naive_secret("token.md"));
        assert!(naive_secret("auth.json"));
        assert!(naive_secret("my.auth"));
        assert!(!naive_secret("cachet.json"));
        assert!(!naive_secret("agents.md"));
    }
}
