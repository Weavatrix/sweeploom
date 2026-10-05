//! Shared substring rules for the classifier comparison benches.
//!
//! `classify_bench` and `with_without_bench` each snapshot a pre-`classify_name`
//! heuristic; both used to inline the same leaf normalization and Secret rule,
//! which let the two copies silently drift apart on Secret detection.

/// Lowercase leaf name, matching how the snapshotted heuristics see a path.
pub(crate) fn legacy_leaf(name: &str) -> String {
    let lower = name.replace('\\', "/").to_ascii_lowercase();
    lower.rsplit('/').next().unwrap_or(&lower).to_string()
}

/// Secret rule shared by `classify_legacy` and `classify_without`.
pub(crate) fn is_legacy_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}
