//! Command-click tokens in the terminal grid (FR5–FR7).
//!
//! A token is a contiguous run of ASCII letters, digits, and `/ . - _ : ~`.
//! Backticks and parentheses may wrap it and are not part of the token.
//! Paths open only when they resolve to an existing file inside the open
//! Terminal folder. `http://` and `https://` are URLs. Other schemes are ignored.

use std::path::{Component, Path, PathBuf};

/// Command-click with no drag is a link gesture and must not be written to the PTY.
pub fn command_click_is_link(command: bool, dragged: bool, click_count: isize) -> bool {
    command && !dragged && click_count == 1
}

/// A normal click opens an http(s) URL when the terminal is not capturing the mouse.
/// Full-screen programs keep plain clicks. Command-click still uses [`command_click_is_link`].
pub fn plain_click_opens_url(
    command: bool,
    dragged: bool,
    click_count: isize,
    mouse_tracking: bool,
) -> bool {
    !command && !dragged && click_count == 1 && !mouse_tracking
}

/// Token under a 0-based cell column, or `None` when the click is not on a token.
pub fn is_http_url(token: &str) -> bool {
    as_http_url(strip_outer_wrappers(token.trim())).is_some()
}

pub fn token_at(row: &str, col: usize) -> Option<String> {
    let chars: Vec<char> = row.chars().collect();
    if col >= chars.len() {
        return None;
    }
    let anchor = token_anchor(&chars, col)?;
    let mut start = anchor;
    let mut end = anchor + 1;
    while start > 0 && is_token_char(chars[start - 1]) {
        start -= 1;
    }
    while end < chars.len() && is_token_char(chars[end]) {
        end += 1;
    }
    let token: String = chars[start..end].iter().collect();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// What a command-click token should do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkResolve {
    Url(String),
    /// Workspace-relative path of an existing file, forward slashes, no `..`.
    File(String),
    /// Resolved inside the root, but nothing there to open (missing or a directory).
    Missing,
    /// Absolute path or `..` that leaves the open Terminal folder.
    Escapes,
    /// Empty, or a scheme other than http(s) / file.
    Ignore,
}

/// Classify `token` against the open Terminal folder (`root`).
/// `root == None` never opens a file. Relative paths are relative to `root`.
pub fn resolve(root: Option<&Path>, token: &str) -> LinkResolve {
    let token = strip_outer_wrappers(token.trim());
    if token.is_empty() || token.contains('\0') {
        return LinkResolve::Ignore;
    }
    if let Some(url) = as_http_url(token) {
        return LinkResolve::Url(url);
    }
    if let Some(path) = file_uri_path(token) {
        return confine_file(root, &path);
    }
    if is_other_scheme(token) {
        return LinkResolve::Ignore;
    }
    confine_file(root, strip_line_suffix(token))
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '/' | '.' | '-' | '_' | ':' | '~' | '?' | '&' | '=' | '%' | '#' | '+' | '@')
}

fn token_anchor(chars: &[char], col: usize) -> Option<usize> {
    if is_token_char(chars[col]) {
        return Some(col);
    }
    if matches!(chars[col], '(' | '`') {
        let next = col + 1;
        if next < chars.len() && is_token_char(chars[next]) {
            return Some(next);
        }
    }
    if matches!(chars[col], ')' | '`') && col > 0 && is_token_char(chars[col - 1]) {
        return Some(col - 1);
    }
    None
}

fn strip_outer_wrappers(token: &str) -> &str {
    let b = token.as_bytes();
    if b.len() >= 2
        && ((b[0] == b'`' && b[b.len() - 1] == b'`')
            || (b[0] == b'(' && b[b.len() - 1] == b')'))
    {
        return &token[1..token.len() - 1];
    }
    token
}

fn as_http_url(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    let prefix = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        return None;
    };
    if token.len() <= prefix {
        return None;
    }
    Some(token.to_string())
}

fn file_uri_path(token: &str) -> Option<String> {
    let prefix = token.get(..7)?;
    if !prefix.eq_ignore_ascii_case("file://") {
        return None;
    }
    let rest = &token[7..];
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let path = percent_decode(rest);
    if path.starts_with('/') {
        Some(path)
    } else {
        None
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(
                std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""),
                16,
            ) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_other_scheme(token: &str) -> bool {
    if token.contains("://") {
        return true;
    }
    let Some((head, tail)) = token.split_once(':') else {
        return false;
    };
    is_scheme_name(head) && !is_location_suffix(tail)
}

fn is_scheme_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    // Dots stay out of the scheme name so `file.txt:12` remains a path.
    chars.all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-')
}

fn strip_line_suffix(token: &str) -> &str {
    let Some(idx) = token.rfind(':') else {
        return token;
    };
    if is_location_suffix(&token[idx + 1..]) {
        return strip_line_suffix(&token[..idx]);
    }
    token
}

fn is_location_suffix(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let (a, b) = match s.split_once('-') {
        Some((a, b)) => {
            if b.contains('-') {
                return false;
            }
            (a, Some(b))
        }
        None => (s, None),
    };
    is_digits(a) && b.map(is_digits).unwrap_or(true)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn confine_file(root: Option<&Path>, raw: &str) -> LinkResolve {
    let Some(root) = root else {
        return LinkResolve::Missing;
    };
    let raw = raw.trim();
    if raw.is_empty() || raw.contains('\0') {
        return LinkResolve::Ignore;
    }
    let expanded = expand_tilde(raw);
    let joined = if expanded.starts_with('/') {
        PathBuf::from(&expanded)
    } else {
        root.join(&expanded)
    };
    // `/var` and `/private/var` are the same folder. A relative join keeps the
    // workspace spelling; canonicalize rewrites it. Accept either prefix, then
    // confirm the real path stays inside the canonical root (symlink-safe).
    let root_lexical = normalize_lexical(root).unwrap_or_else(|| root.to_path_buf());
    let Some(lexical) = normalize_lexical(&joined) else {
        return LinkResolve::Escapes;
    };
    let root_canon = match root.canonicalize() {
        Ok(path) => path,
        Err(_) => return LinkResolve::Missing,
    };
    if !lexical.starts_with(&root_lexical) && !lexical.starts_with(&root_canon) {
        return LinkResolve::Escapes;
    }
    let Ok(canon) = joined.canonicalize() else {
        return LinkResolve::Missing;
    };
    if !canon.starts_with(&root_canon) {
        return LinkResolve::Escapes;
    }
    if !canon.is_file() {
        return LinkResolve::Missing;
    }
    let Ok(rel) = canon.strip_prefix(&root_canon) else {
        return LinkResolve::Escapes;
    };
    if rel.as_os_str().is_empty() {
        return LinkResolve::Missing;
    }
    LinkResolve::File(rel.to_string_lossy().replace('\\', "/"))
}

fn expand_tilde(raw: &str) -> String {
    if raw == "~" || raw.starts_with("~/") {
        if let Ok(home) = std::env::var("HOME") {
            if home.is_empty() {
                return raw.to_string();
            }
            if raw == "~" {
                return home;
            }
            return format!("{home}/{}", &raw[2..]);
        }
    }
    raw.to_string()
}

fn normalize_lexical(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) => return None,
            Component::RootDir => out.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                _ => return None,
            },
            Component::Normal(part) => out.push(part),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col_of(line: &str, needle: &str) -> usize {
        line.find(needle).expect("needle")
    }

    #[test]
    fn link_token_url_and_other_schemes() {
        let line = "see https://example.com/docs and http://localhost:8787/x";
        let https = token_at(line, col_of(line, "example")).unwrap();
        assert_eq!(https, "https://example.com/docs");
        assert_eq!(
            resolve(None, &https),
            LinkResolve::Url("https://example.com/docs".into())
        );
        let query = "see https://example.com/a?x=1&y=2#top";
        let full = token_at(query, col_of(query, "x=1")).unwrap();
        assert_eq!(full, "https://example.com/a?x=1&y=2#top");
        assert!(is_http_url(&full));
        let http = token_at(line, col_of(line, "localhost")).unwrap();
        assert_eq!(
            resolve(None, &http),
            LinkResolve::Url("http://localhost:8787/x".into())
        );
        assert_eq!(
            resolve(None, "HTTPS://Example.com/A"),
            LinkResolve::Url("HTTPS://Example.com/A".into())
        );
        assert_eq!(resolve(None, "ftp://example.com/a"), LinkResolve::Ignore);
        assert_eq!(resolve(None, "mailto:user@host"), LinkResolve::Ignore);
        assert_eq!(token_at(line, col_of(line, " and ")), None);
        assert!(!command_click_is_link(false, false, 1));
        assert!(command_click_is_link(true, false, 1));
        assert!(!command_click_is_link(true, true, 1));
        assert!(!command_click_is_link(true, false, 2));
        assert!(plain_click_opens_url(false, false, 1, false));
        assert!(!plain_click_opens_url(false, false, 1, true));
        assert!(!plain_click_opens_url(true, false, 1, false));
    }

    #[test]
    fn link_token_relative_path_inside_temp_root() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("apps").join("paiku-native");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("Cargo.toml"), "[package]\n").unwrap();
        let line = "built apps/paiku-native/Cargo.toml ok";
        let token = token_at(&line, col_of(&line, "paiku")).unwrap();
        assert_eq!(token, "apps/paiku-native/Cargo.toml");
        assert_eq!(
            resolve(Some(dir.path()), &token),
            LinkResolve::File("apps/paiku-native/Cargo.toml".into())
        );
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("inside.txt"), "x").unwrap();
        assert_eq!(
            resolve(Some(dir.path()), "sub/../inside.txt"),
            LinkResolve::File("inside.txt".into())
        );
        std::fs::create_dir(dir.path().join("nested-only")).unwrap();
        std::fs::write(dir.path().join("nested-only").join("only-nested.txt"), "x").unwrap();
        assert_eq!(
            resolve(Some(dir.path()), "only-nested.txt"),
            LinkResolve::Missing,
            "a bare name is not searched through the tree"
        );
        std::fs::create_dir(dir.path().join("folder")).unwrap();
        assert_eq!(resolve(Some(dir.path()), "folder"), LinkResolve::Missing);
    }

    #[test]
    fn link_token_absolute_path_inside_temp_root() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.md");
        std::fs::write(&file, "# hi\n").unwrap();
        let abs = file.canonicalize().unwrap();
        let shown = abs.display().to_string();
        let line = format!("open {shown} please");
        let token = token_at(&line, col_of(&line, &shown)).unwrap();
        assert_eq!(token, shown);
        assert_eq!(
            resolve(Some(dir.path()), &token),
            LinkResolve::File("notes.md".into())
        );
        let uri = format!("file://{shown}");
        assert_eq!(
            resolve(Some(dir.path()), &uri),
            LinkResolve::File("notes.md".into())
        );
        let local = format!("file://localhost{shown}");
        assert_eq!(
            resolve(Some(dir.path()), &local),
            LinkResolve::File("notes.md".into())
        );
    }

    #[test]
    fn link_token_path_line_opens_file_without_the_suffix() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("lib.rs"), "fn main() {}\n").unwrap();
        let line = "at lib.rs:12:3 and also lib.rs:4-9";
        let token = token_at(line, col_of(line, "lib.rs:12")).unwrap();
        assert_eq!(token, "lib.rs:12:3");
        assert_eq!(
            resolve(Some(dir.path()), &token),
            LinkResolve::File("lib.rs".into())
        );
        let range = token_at(line, col_of(line, "lib.rs:4")).unwrap();
        assert_eq!(range, "lib.rs:4-9");
        assert_eq!(
            resolve(Some(dir.path()), &range),
            LinkResolve::File("lib.rs".into())
        );
    }

    #[test]
    fn link_token_backticks_and_parentheses() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("README.md"), "# r\n").unwrap();
        let ticks = "see `README.md:8` now";
        assert_eq!(
            token_at(ticks, col_of(ticks, "`")).as_deref(),
            Some("README.md:8")
        );
        assert_eq!(
            token_at(ticks, ticks.len() - " now".len() - 1).as_deref(),
            Some("README.md:8")
        );
        assert_eq!(
            resolve(Some(dir.path()), &token_at(ticks, col_of(ticks, "README")).unwrap()),
            LinkResolve::File("README.md".into())
        );
        let parens = "go (https://example.com/a) next";
        assert_eq!(
            token_at(parens, col_of(parens, "(")).as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(
            token_at(parens, parens.find(')').unwrap()).as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(
            resolve(Some(dir.path()), "(https://example.com/a)"),
            LinkResolve::Url("https://example.com/a".into())
        );
    }

    #[test]
    fn link_token_missing_file_is_quiet() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("present.txt"), "x").unwrap();
        assert_eq!(resolve(Some(dir.path()), "notes.txt"), LinkResolve::Missing);
        assert_eq!(resolve(Some(dir.path()), "present.txt:99"), LinkResolve::File("present.txt".into()));
        assert_eq!(resolve(None, "present.txt"), LinkResolve::Missing);
        assert_eq!(resolve(Some(dir.path()), ""), LinkResolve::Ignore);
    }

    #[test]
    fn link_token_dotdot_escape_and_outside_absolute() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("inside.txt"), "x").unwrap();
        assert_eq!(resolve(Some(dir.path()), "../secret.txt"), LinkResolve::Escapes);
        assert_eq!(
            resolve(Some(dir.path()), "sub/../../secret.txt"),
            LinkResolve::Escapes
        );
        assert_eq!(resolve(Some(dir.path()), "/etc/passwd"), LinkResolve::Escapes);
        let outside = dir.path().join("..");
        let outside = outside.join("not-in-this-root.txt");
        assert_eq!(
            resolve(Some(dir.path()), &outside.display().to_string()),
            LinkResolve::Escapes
        );
        #[cfg(unix)]
        {
            let link = dir.path().join("escape-link");
            std::os::unix::fs::symlink("/etc/passwd", &link).unwrap();
            assert_eq!(resolve(Some(dir.path()), "escape-link"), LinkResolve::Escapes);
        }
    }
}
