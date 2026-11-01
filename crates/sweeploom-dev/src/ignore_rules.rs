//! `.gitignore` subset: comments, negation, directory-only rules, and `*` / `?` / `**`.

#[derive(Clone, Debug)]
struct Rule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
}

#[derive(Clone, Debug)]
struct Layer {
    prefix: String,
    rules: Vec<Rule>,
}

/// Ignore rules from the repository root down to a directory.
#[derive(Clone, Debug, Default)]
pub(crate) struct IgnoreRules {
    layers: Vec<Layer>,
}

impl IgnoreRules {
    pub(crate) fn push(&mut self, prefix: &str, text: &str) {
        let rules: Vec<_> = text.lines().filter_map(parse_line).collect();
        if !rules.is_empty() {
            self.layers.push(Layer {
                prefix: prefix.trim_matches('/').to_owned(),
                rules,
            });
        }
    }

    pub(crate) fn ignores(&self, relative: &str, is_dir: bool) -> bool {
        let mut cursor = Some(relative);
        while let Some(path) = cursor {
            if self.matches(path, is_dir || path != relative) {
                return true;
            }
            cursor = path.rsplit_once('/').map(|(parent, _)| parent);
        }
        false
    }

    fn matches(&self, relative: &str, is_dir: bool) -> bool {
        let mut ignored = false;
        for layer in &self.layers {
            let Some(local) = strip_prefix(relative, &layer.prefix) else {
                continue;
            };
            for rule in &layer.rules {
                if rule.dir_only && !is_dir {
                    continue;
                }
                if rule_matches(rule, local) {
                    ignored = !rule.negated;
                }
            }
        }
        ignored
    }
}

fn parse_line(raw: &str) -> Option<Rule> {
    let line = raw.trim_end_matches('\r');
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut body = line.to_owned();
    let negated = body.starts_with('!');
    if negated {
        body.remove(0);
    }
    if body.is_empty() {
        return None;
    }
    let dir_only = body.ends_with('/');
    if dir_only {
        body.pop();
    }
    if let Some(rest) = body.strip_prefix('/') {
        return Some(Rule {
            negated,
            dir_only,
            anchored: true,
            pattern: rest.to_owned(),
        });
    }
    Some(Rule {
        negated,
        dir_only,
        anchored: body.contains('/'),
        pattern: body,
    })
}

fn strip_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() {
        return Some(path);
    }
    if path == prefix {
        return Some("");
    }
    path.strip_prefix(prefix)?.strip_prefix('/')
}

fn rule_matches(rule: &Rule, local: &str) -> bool {
    if local.is_empty() {
        return false;
    }
    if rule.anchored {
        return glob_match(&rule.pattern, local);
    }
    glob_match(&rule.pattern, local)
        || local
            .rsplit('/')
            .next()
            .is_some_and(|name| glob_match(&rule.pattern, name))
}

fn glob_match(pattern: &str, text: &str) -> bool {
    glob(pattern.as_bytes(), text.as_bytes())
}

fn glob(pattern: &[u8], text: &[u8]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    if pattern.starts_with(b"**") {
        return glob_starstar(&pattern[2..], text);
    }
    if pattern[0] == b'*' {
        return glob_star(&pattern[1..], text);
    }
    if pattern[0] == b'?' {
        return !text.is_empty() && text[0] != b'/' && glob(&pattern[1..], &text[1..]);
    }
    !text.is_empty() && pattern[0] == text[0] && glob(&pattern[1..], &text[1..])
}

fn glob_starstar(pattern: &[u8], text: &[u8]) -> bool {
    let rest = pattern.strip_prefix(b"/").unwrap_or(pattern);
    if rest.is_empty() {
        return true;
    }
    let mut offset = 0;
    loop {
        if glob(rest, &text[offset..]) {
            return true;
        }
        if offset >= text.len() {
            return false;
        }
        match text[offset..].iter().position(|byte| *byte == b'/') {
            Some(slash) => offset += slash + 1,
            None => offset = text.len(),
        }
    }
}

fn glob_star(pattern: &[u8], text: &[u8]) -> bool {
    let mut offset = 0;
    loop {
        if glob(pattern, &text[offset..]) {
            return true;
        }
        if offset >= text.len() || text[offset] == b'/' {
            return false;
        }
        offset += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negation_directory_rules_and_children_of_ignored_dirs() {
        let mut rules = IgnoreRules::default();
        rules.push("", "*.log\n!keep.log\nbuild/\ntarget\n");
        assert!(rules.ignores("debug.log", false));
        assert!(rules.ignores("src/debug.log", false));
        assert!(!rules.ignores("keep.log", false));
        assert!(rules.ignores("build", true));
        assert!(!rules.ignores("build.txt", false));
        assert!(rules.ignores("target", true));
        assert!(rules.ignores("target/debug", true));
    }

    #[test]
    fn nested_gitignore_stays_in_its_directory() {
        let mut rules = IgnoreRules::default();
        rules.push("pkg", "/dist\n");
        assert!(rules.ignores("pkg/dist", true));
        assert!(!rules.ignores("dist", true));
    }
}
