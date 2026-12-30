//! Segment-aware, case-sensitive project globs. No character classes or path expansion.

pub(crate) fn valid(value: &str, glob: bool) -> bool {
    !value.is_empty()
        && value.len() <= 4096
        && value.split('/').all(|segment| {
            !matches!(segment, "" | "." | "..")
                && !segment.ends_with(['.', ' '])
                && !segment
                    .chars()
                    .any(|c| c.is_control() || "\\:%?\"<>|[]{}".contains(c))
                && (!segment.contains('*')
                    || (glob && (segment == "**" || !segment.contains("**"))))
        })
}

// A single star may consume any number of characters inside this component.
fn component(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let head = parts.next().unwrap_or_default();
    if head == pattern {
        return name == head;
    }
    let Some(rest) = name.strip_prefix(head) else {
        return false;
    };
    let Some(mut middle) = rest.strip_suffix(parts.next_back().unwrap_or_default()) else {
        return false;
    };
    for part in parts {
        let Some((_, after)) = middle.split_once(part) else {
            return false;
        };
        middle = after;
    }
    true
}

pub(crate) fn matches(pattern: &str, target: &str) -> bool {
    let path: Vec<_> = target.split('/').collect();
    let mut reach = vec![false; path.len() + 1];
    reach[0] = true;
    for part in pattern.split('/') {
        if part == "**" {
            for i in 1..=path.len() {
                reach[i] |= reach[i - 1];
            }
        } else {
            for i in (1..=path.len()).rev() {
                reach[i] = reach[i - 1] && component(part, path[i - 1]);
            }
            reach[0] = false;
        }
    }
    reach[path.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stars_have_distinct_scopes() {
        for name in ["src/a.rs", "src/nested/a.rs", "src/.dir/π.rs"] {
            assert!(matches("src/**/*.rs", name));
        }
        assert!(matches("a*b*c", "a---b---c"));
        assert!(!matches("src/*.rs", "src/lib/a.rs"));
        assert!(!matches("a*a", "a"));
        assert!(!matches("a/**/file", "b/file"));
        for bad in [
            "", "/tmp", "a//b", "../file", "c:/file", "x%2fy", "a/**b", "a\\b",
        ] {
            assert!(!valid(bad, true));
        }
    }
}
