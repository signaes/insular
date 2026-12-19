//! Glob matching for sitemap exclude patterns.

/// Simple glob matching supporting `*` (any characters except `/`) and `**`
/// (any characters including `/`).
pub(super) fn matches_glob(path: &str, pattern: &str) -> bool {
    matches_glob_chars(
        path.chars().collect::<Vec<_>>().as_slice(),
        pattern.chars().collect::<Vec<_>>().as_slice(),
    )
}

fn matches_glob_chars(path: &[char], pattern: &[char]) -> bool {
    let mut p = 0usize;
    let mut s = 0usize;
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while s < path.len() {
        if glob_char_matches(pattern, p, path[s]) {
            p += 1;
            s += 1;
            continue;
        }

        let is_star = is_star_at(pattern, p);

        if is_double_star_at(pattern, p) {
            // `**` matches any sequence of characters, including `/`.
            // Consume the second star and attempt to match the rest.
            return matches_double_star(&path[s..], &pattern[p + 2..]);
        }

        if is_star {
            star_idx = Some(p);
            match_idx = s;
            p += 1;
            continue;
        }

        let Some(star) = star_idx else {
            return false;
        };

        if path[match_idx] == '/' {
            // Single `*` cannot cross a path separator.
            return false;
        }

        p = star + 1;
        match_idx += 1;
        s = match_idx;
    }

    while is_star_at(pattern, p) {
        if is_double_star_at(pattern, p) {
            p += 2;
        } else {
            p += 1;
        }
    }

    p == pattern.len()
}

fn glob_char_matches(pattern: &[char], index: usize, path_char: char) -> bool {
    pattern
        .get(index)
        .is_some_and(|&pattern_char| pattern_char == path_char || pattern_char == '?')
}

fn is_star_at(pattern: &[char], index: usize) -> bool {
    pattern.get(index) == Some(&'*')
}

fn is_double_star_at(pattern: &[char], index: usize) -> bool {
    is_star_at(pattern, index) && pattern.get(index + 1) == Some(&'*')
}

fn matches_double_star(path: &[char], rest: &[char]) -> bool {
    for end in 0..=path.len() {
        if matches_glob_chars(&path[end..], rest) {
            return true;
        }
    }

    false
}
