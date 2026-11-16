//! Fast-forward decision. Neither side is written here.

use crate::{Error, Result};

/// One file the two sides can compare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hashed {
    /// Relative path using `/`.
    pub path: String,
    /// Hex sha256 of the plaintext.
    pub sha256: String,
}

/// One snapshot's identity and file hashes. Blob ids stay in the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snap {
    /// Random id.
    pub id: String,
    /// Previous snapshot for this pin, when this is not the first.
    pub parent: Option<String>,
    /// File hashes, sorted by path.
    pub files: Vec<Hashed>,
}

/// What `sync` may do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Working tree matches the vault head.
    Same,
    /// Working tree is the head plus edits. A new snapshot may be appended.
    Push,
    /// Working tree matches `base`, which is an ancestor of the head.
    Pull { base: String },
    /// The two sides are not in one line. Write nothing.
    Diverge,
}

pub(crate) fn decide(
    local: &[Hashed],
    snaps: &[Snap],
    head: Option<&str>,
    cursor: Option<&str>,
) -> Result<Step> {
    let Some(head_id) = head else {
        return Ok(if cursor.is_some() {
            Step::Diverge
        } else {
            Step::Push
        });
    };
    let head_snap = find(snaps, head_id)?;
    if same(local, &head_snap.files) {
        return Ok(Step::Same);
    }
    let chain = ancestors(snaps, head_id)?;
    if let Some(cursor_id) = cursor {
        if cursor_id == head_id {
            return Ok(Step::Push);
        }
        if chain.iter().any(|id| id == cursor_id) && same(local, &find(snaps, cursor_id)?.files) {
            return Ok(Step::Pull {
                base: cursor_id.to_owned(),
            });
        }
        return Ok(Step::Diverge);
    }
    for id in chain.iter().skip(1) {
        if same(local, &find(snaps, id)?.files) {
            return Ok(Step::Pull { base: id.clone() });
        }
    }
    Ok(Step::Diverge)
}

pub(crate) fn same(local: &[Hashed], stored: &[Hashed]) -> bool {
    let mut left = local.to_vec();
    let mut right = stored.to_vec();
    left.sort_by(|a, b| a.path.cmp(&b.path));
    right.sort_by(|a, b| a.path.cmp(&b.path));
    left == right
}

fn find<'a>(snaps: &'a [Snap], id: &str) -> Result<&'a Snap> {
    snaps
        .iter()
        .find(|snap| snap.id == id)
        .ok_or_else(|| Error::Bad(format!("missing snapshot {id}")))
}

fn ancestors(snaps: &[Snap], head: &str) -> Result<Vec<String>> {
    let mut chain = Vec::new();
    let mut current = Some(head.to_owned());
    while let Some(id) = current {
        if chain.len() > 1024 || chain.iter().any(|seen| seen == &id) {
            return Err(Error::Bad("snapshot chain".to_owned()));
        }
        let snap = find(snaps, &id)?;
        current = snap.parent.clone();
        chain.push(id);
    }
    Ok(chain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, sha: &str) -> Hashed {
        Hashed {
            path: path.to_owned(),
            sha256: sha.to_owned(),
        }
    }

    fn snap(id: &str, parent: Option<&str>, sha: &str) -> Snap {
        Snap {
            id: id.to_owned(),
            parent: parent.map(str::to_owned),
            files: vec![file("a.txt", sha)],
        }
    }

    #[test]
    fn edits_on_the_head_push_and_an_old_copy_pulls() {
        let snaps = vec![snap("s1", None, "one"), snap("s2", Some("s1"), "two")];
        assert_eq!(
            decide(&[file("a.txt", "two")], &snaps, Some("s2"), Some("s2")).unwrap(),
            Step::Same
        );
        assert_eq!(
            decide(&[file("a.txt", "three")], &snaps, Some("s2"), Some("s2")).unwrap(),
            Step::Push
        );
        assert_eq!(
            decide(&[file("a.txt", "one")], &snaps, Some("s2"), Some("s1")).unwrap(),
            Step::Pull {
                base: "s1".to_owned()
            }
        );
        assert_eq!(
            decide(&[file("a.txt", "nope")], &snaps, Some("s2"), Some("s1")).unwrap(),
            Step::Diverge
        );
    }
}
