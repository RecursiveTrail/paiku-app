//! Sandboxed listing and reading of files under the terminal workspace folder.

use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB
const SKIP_DIR_NAMES: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "dist",
    ".next",
    ".turbo",
    ".cache",
    "build",
    "out",
    "coverage",
    "__pycache__",
    ".venv",
    "venv",
    ".idea",
    ".vscode",
    "Pods",
    "DerivedData",
];
const SKIP_FILE_NAMES: &[&str] = &[".DS_Store", "Thumbs.db"];

/// Cap for Quick Open file index (FR2).
pub const QUICK_OPEN_INDEX_CAP: usize = 2000;
/// Cap for Quick Open visible matches (FR2).
pub const QUICK_OPEN_SHOW_CAP: usize = 50;
/// Refresh warm path index when older than this (off the open critical path).
pub const QUICK_OPEN_INDEX_MAX_AGE: Duration = Duration::from_secs(30);
/// Content search: minimum trimmed query length before a scan runs.
pub const CONTENT_SEARCH_MIN_CHARS: usize = 3;
/// Content search: max hits returned (stop early).
pub const CONTENT_SEARCH_MAX_HITS: usize = 50;
/// Content search: skip files larger than this (1 MiB).
pub const CONTENT_SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Whether a directory name should be skipped while walking a workspace.
pub fn should_skip_dir_name(name: &str) -> bool {
    // `*-target` covers custom Cargo dirs (`.paiku-native-target`,
    // `personal-os-desktop-target`) that are not the plain name `target`.
    SKIP_DIR_NAMES.contains(&name)
        || name.starts_with("._")
        || name.ends_with("-target")
}

/// Top-level pack dirs hidden from the Shelves explorer (`skills/` belongs to Skills;
/// `_meta/` is pack metadata, never a shelf).
pub const SHELVES_HIDDEN_DIRS: &[&str] = &["skills", "_meta"];

/// Drop directories whose name matches `hidden` (ASCII case-insensitive). Files are kept.
pub fn hide_top_level_dirs(entries: Vec<DirEntry>, hidden: &[&str]) -> Vec<DirEntry> {
    entries
        .into_iter()
        .filter(|e| {
            !(matches!(e.kind, EntryKind::Dir)
                && hidden.iter().any(|h| e.name.eq_ignore_ascii_case(h)))
        })
        .collect()
}

/// Whether a file name should be omitted from Quick Open indexing.
pub fn should_skip_file_name(name: &str) -> bool {
    SKIP_FILE_NAMES.contains(&name) || name.starts_with("._")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    /// Path relative to the workspace root, using `/` separators.
    pub path: String,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    File,
    Dir,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileContent {
    #[serde(rename_all = "camelCase")]
    Text { path: String, content: String },
    #[serde(rename_all = "camelCase")]
    Binary { path: String, message: String },
    #[serde(rename_all = "camelCase")]
    TooLarge { path: String, message: String },
}

/// Resolve `relative` under `root`, rejecting `..` and absolute escapes.
pub fn resolve_under_root(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("workspace root {}: {e}", root.display()))?;
    let rel = Path::new(relative.trim_start_matches('/'));
    if rel.is_absolute() {
        return Err("path must be relative to the workspace".into());
    }
    for component in rel.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err("path must not contain '..'".into()),
        }
    }
    let joined = if relative.is_empty() || relative == "." {
        root.clone()
    } else {
        root.join(rel)
    };
    // For existing paths, canonicalize and verify prefix. For create/list of
    // missing dirs, verify the parent stays under root.
    if joined.exists() {
        let canon = joined
            .canonicalize()
            .map_err(|e| format!("{}: {e}", joined.display()))?;
        if !canon.starts_with(&root) {
            return Err("path escapes workspace".into());
        }
        Ok(canon)
    } else {
        let parent = joined.parent().unwrap_or(&root);
        let parent_canon = parent
            .canonicalize()
            .map_err(|e| format!("{}: {e}", parent.display()))?;
        if !parent_canon.starts_with(&root) {
            return Err("path escapes workspace".into());
        }
        Ok(joined)
    }
}

pub fn list_dir(root: &Path, relative: &str) -> Result<Vec<DirEntry>, String> {
    let dir = resolve_under_root(root, relative)?;
    if !dir.is_dir() {
        return Err(format!("not a directory: {relative}"));
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        let kind = if meta.is_dir() {
            if should_skip_dir_name(&name) {
                continue;
            }
            EntryKind::Dir
        } else if meta.is_file() {
            if should_skip_file_name(&name) {
                continue;
            }
            EntryKind::File
        } else {
            continue;
        };
        let child_rel = if relative.is_empty() || relative == "." {
            name.clone()
        } else {
            format!("{}/{}", relative.trim_end_matches('/'), name)
        };
        entries.push(DirEntry {
            name,
            path: child_rel.replace('\\', "/"),
            kind,
        });
    }
    entries.sort_by(|a, b| {
        match (&a.kind, &b.kind) {
            (EntryKind::Dir, EntryKind::File) => std::cmp::Ordering::Less,
            (EntryKind::File, EntryKind::Dir) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });
    Ok(entries)
}

/// Build the OS-specific program + args to reveal `path` in the file manager.
pub fn reveal_command(path: &Path) -> Result<(String, Vec<String>), String> {
    #[cfg(target_os = "macos")]
    {
        return Ok((
            "open".into(),
            vec!["-R".into(), path.to_string_lossy().into_owned()],
        ));
    }
    #[cfg(target_os = "windows")]
    {
        // explorer /select,<path> — path must not be separately arg-split incorrectly
        let arg = format!("/select,{}", path.to_string_lossy());
        return Ok(("explorer".into(), vec![arg]));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent()
                .map(|p| p.to_path_buf())
                .ok_or_else(|| "no parent directory".to_string())?
        };
        return Ok(("xdg-open".into(), vec![dir.to_string_lossy().into_owned()]));
    }
    #[allow(unreachable_code)]
    Err("reveal not supported on this OS".into())
}

/// In-memory path list for the current Open Terminal Folder (warm ⌘P index).
#[derive(Debug, Clone, Default)]
pub struct QuickOpenPathIndex {
    root: Option<PathBuf>,
    paths: Vec<String>,
    built_at: Option<Instant>,
}

impl QuickOpenPathIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.root = None;
        self.paths.clear();
        self.built_at = None;
    }

    /// Replace the cached index for `root`.
    pub fn set(&mut self, root: PathBuf, paths: Vec<String>) {
        self.root = Some(root);
        self.paths = paths;
        self.built_at = Some(Instant::now());
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn paths(&self) -> &[String] {
        &self.paths
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// True when this cache holds paths for the same workspace root.
    pub fn matches_root(&self, root: &Path) -> bool {
        self.root.as_ref().is_some_and(|r| roots_equal(r, root))
    }

    /// Warm paths for `root` when the cache matches and is non-empty.
    pub fn warm_paths(&self, root: &Path) -> Option<&[String]> {
        if self.matches_root(root) && !self.paths.is_empty() {
            Some(&self.paths)
        } else {
            None
        }
    }

    pub fn is_stale(&self, max_age: Duration) -> bool {
        match self.built_at {
            Some(t) => t.elapsed() > max_age,
            None => true,
        }
    }

    /// Drop the cache when the workspace root changes (Open / Clear).
    pub fn invalidate_for_root_change(&mut self, new_root: Option<&Path>) {
        match (self.root.as_deref(), new_root) {
            (Some(old), Some(new)) if roots_equal(old, new) => {}
            (None, None) => {}
            _ => self.clear(),
        }
    }
}

fn roots_equal(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// One content-search hit (plain case-insensitive substring).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentHit {
    /// Path relative to the workspace root (`/` separators).
    pub path: String,
    /// 1-based line number in the file.
    pub line: usize,
    /// Trimmed line text (capped for UI).
    pub preview: String,
}

/// Recursively index file paths under `root` for Quick Open.
///
/// Skips ignored dirs/files, unreadable directories, and caps at `max`
/// (`QUICK_OPEN_INDEX_CAP` by default). Relative paths use `/` separators.
/// Prefer a warm [`QuickOpenPathIndex`] on ⌘P open; rebuild off the main thread.
pub fn index_workspace_files(root: &Path, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    if max == 0 {
        return out;
    }
    let Ok(root_canon) = root.canonicalize() else {
        return out;
    };
    let mut stack = vec![root_canon.clone()];
    let mut visited = std::collections::HashSet::from([root_canon.clone()]);
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue, // skip unreadable dirs — no panic/expect
        };
        let mut dirs = Vec::new();
        for entry in entries.flatten() {
            if out.len() >= max {
                return out;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if should_skip_dir_name(&name) {
                    continue;
                }
                // Never walk symlinked dirs that leave the Terminal folder (pack links, cycles).
                match entry.path().canonicalize() {
                    Ok(canon) if canon.starts_with(&root_canon) && visited.insert(canon.clone()) => {
                        dirs.push(canon)
                    }
                    _ => continue,
                }
            } else if meta.is_file() {
                if should_skip_file_name(&name) {
                    continue;
                }
                let Ok(canon) = entry.path().canonicalize() else {
                    continue;
                };
                if !canon.starts_with(&root_canon) {
                    continue;
                }
                let rel = match canon.strip_prefix(&root_canon) {
                    Ok(r) => r,
                    Err(_) => continue,
                };
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        // Depth-first but stable-ish: push dirs in reverse name order so pop is A→Z.
        dirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
        stack.extend(dirs);
    }
    out.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    out
}

/// Normalize a workspace-relative scope string (`/` separators, no leading/trailing `/`).
/// Empty after trim means whole-tree (caller should treat as `None`).
pub fn normalize_quick_open_scope(scope: &str) -> String {
    scope
        .trim()
        .trim_matches('/')
        .replace('\\', "/")
}

/// True when `rel_path` (workspace-relative) lies under `scope` with a `/` boundary
/// so `app` does not match `apps/...`.
pub fn path_under_quick_open_scope(rel_path: &str, scope: &str) -> bool {
    let scope = normalize_quick_open_scope(scope);
    if scope.is_empty() {
        return true;
    }
    let path = rel_path.replace('\\', "/");
    path == scope || path.starts_with(&format!("{scope}/"))
}

/// Keep indexed paths under an optional scope. `None` / empty scope = all paths.
pub fn filter_paths_under_quick_open_scope<'a>(
    paths: &'a [String],
    scope: Option<&str>,
) -> Vec<&'a str> {
    let Some(raw) = scope else {
        return paths.iter().map(|p| p.as_str()).collect();
    };
    let scope = normalize_quick_open_scope(raw);
    if scope.is_empty() {
        return paths.iter().map(|p| p.as_str()).collect();
    }
    paths
        .iter()
        .filter(|p| path_under_quick_open_scope(p, &scope))
        .map(|p| p.as_str())
        .collect()
}

/// Result of choosing a directory as the Go to File search scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickOpenScopePick {
    /// Chosen path is outside the Terminal folder (ignore).
    Rejected,
    /// Chosen path is the Terminal root itself → clear scope.
    WholeRoot,
    /// Descendant directory; value is workspace-relative with `/` separators.
    Subdir(String),
}

/// Classify a directory pick against the Open Terminal Folder root (symlink-aware
/// via canonicalize, consistent with the indexer).
pub fn classify_quick_open_scope_pick(workspace_root: &Path, chosen: &Path) -> QuickOpenScopePick {
    let Ok(root) = workspace_root.canonicalize() else {
        return QuickOpenScopePick::Rejected;
    };
    let Ok(pick) = chosen.canonicalize() else {
        return QuickOpenScopePick::Rejected;
    };
    if !pick.is_dir() {
        return QuickOpenScopePick::Rejected;
    }
    if pick == root {
        return QuickOpenScopePick::WholeRoot;
    }
    if !pick.starts_with(&root) {
        return QuickOpenScopePick::Rejected;
    }
    match pick.strip_prefix(&root) {
        Ok(rel) => {
            let s = rel.to_string_lossy().replace('\\', "/");
            if s.is_empty() {
                QuickOpenScopePick::WholeRoot
            } else {
                QuickOpenScopePick::Subdir(s)
            }
        }
        Err(_) => QuickOpenScopePick::Rejected,
    }
}

/// Prefix a content-hit path (relative to a scoped search root) so it is
/// Terminal-root-relative again.
pub fn remap_content_hit_under_scope(hit: ContentHit, scope: &str) -> ContentHit {
    let scope = normalize_quick_open_scope(scope);
    if scope.is_empty() {
        return hit;
    }
    let rel = hit.path.trim_start_matches('/');
    ContentHit {
        path: if rel.is_empty() {
            scope
        } else {
            format!("{scope}/{rel}")
        },
        line: hit.line,
        preview: hit.preview,
    }
}

/// Case-insensitive substring match, falling back to simple fuzzy (chars in order).
/// A trimmed query shorter than 2 characters returns no paths.
pub fn filter_quick_open_paths<'a>(
    paths: &'a [String],
    query: &str,
    limit: usize,
) -> Vec<&'a str> {
    if limit == 0 {
        return Vec::new();
    }
    let q = query.trim();
    if q.chars().count() < 2 {
        return Vec::new();
    }
    let q_lower = q.to_lowercase();
    let mut scored: Vec<(i32, &str)> = Vec::new();
    for path in paths {
        let lower = path.to_lowercase();
        if let Some(score) = match_score(&lower, &q_lower) {
            scored.push((score, path.as_str()));
        }
    }
    // Lower score = better (0 = exact basename, 1 = substring, 2 = fuzzy).
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())));
    scored.into_iter().take(limit).map(|(_, p)| p).collect()
}

fn match_score(path_lower: &str, query_lower: &str) -> Option<i32> {
    let basename = path_lower.rsplit('/').next().unwrap_or(path_lower);
    if basename == query_lower {
        return Some(0);
    }
    if basename.contains(query_lower) {
        return Some(1);
    }
    if path_lower.contains(query_lower) {
        return Some(2);
    }
    if fuzzy_subsequence(path_lower, query_lower) {
        return Some(3);
    }
    None
}

fn fuzzy_subsequence(hay: &str, needle: &str) -> bool {
    let mut it = hay.chars();
    for ch in needle.chars() {
        loop {
            match it.next() {
                Some(c) if c == ch => break,
                Some(_) => continue,
                None => return false,
            }
        }
    }
    true
}

/// Plain case-insensitive substring search under the Open Terminal Folder.
///
/// Same ignore / symlink rules as [`index_workspace_files`]. Skips binaries and
/// files larger than `max_file_bytes`. Returns at most `max_hits` (stop early).
/// A trimmed query shorter than [`CONTENT_SEARCH_MIN_CHARS`] returns nothing
/// without walking the tree.
pub fn search_workspace_contents(
    root: &Path,
    query: &str,
    max_hits: usize,
    max_file_bytes: u64,
) -> Vec<ContentHit> {
    let q = query.trim();
    if q.chars().count() < CONTENT_SEARCH_MIN_CHARS || max_hits == 0 {
        return Vec::new();
    }
    let q_lower = q.to_lowercase();
    let paths = index_workspace_files(root, QUICK_OPEN_INDEX_CAP);
    let Ok(root_canon) = root.canonicalize() else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for rel in paths {
        if hits.len() >= max_hits {
            break;
        }
        let abs = root_canon.join(Path::new(&rel));
        let Ok(meta) = fs::metadata(&abs) else {
            continue;
        };
        if !meta.is_file() || meta.len() > max_file_bytes {
            continue;
        }
        let Ok(mut file) = fs::File::open(&abs) else {
            continue;
        };
        let mut buf = Vec::with_capacity(meta.len().min(max_file_bytes) as usize);
        if file.read_to_end(&mut buf).is_err() {
            continue;
        }
        if buf.iter().any(|&b| b == 0) {
            continue;
        }
        let Ok(text) = String::from_utf8(buf) else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            if hits.len() >= max_hits {
                break;
            }
            if line.to_lowercase().contains(&q_lower) {
                hits.push(ContentHit {
                    path: rel.clone(),
                    line: i + 1,
                    preview: truncate_preview(line.trim(), 120),
                });
            }
        }
    }
    hits
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn read_file(root: &Path, relative: &str) -> Result<FileContent, String> {
    let path = resolve_under_root(root, relative)?;
    if !path.is_file() {
        return Err(format!("not a file: {relative}"));
    }
    let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
    let rel = relative.replace('\\', "/");
    if meta.len() > MAX_FILE_BYTES {
        return Ok(FileContent::TooLarge {
            path: rel,
            message: format!("File is larger than {MAX_FILE_BYTES} bytes"),
        });
    }
    let mut file = fs::File::open(&path).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.iter().any(|&b| b == 0) {
        return Ok(FileContent::Binary {
            path: rel,
            message: "Binary file — preview not available".into(),
        });
    }
    match String::from_utf8(buf) {
        Ok(content) => Ok(FileContent::Text { path: rel, content }),
        Err(_) => Ok(FileContent::Binary {
            path: rel,
            message: "File is not valid UTF-8 — preview not available".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn list_and_read_under_workspace() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("readme.md"), "# Hi\n").unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("main.rs"), "fn main() {}\n").unwrap();
        fs::create_dir(dir.path().join("node_modules")).unwrap();
        fs::write(dir.path().join("node_modules").join("x"), "x").unwrap();

        let entries = list_dir(dir.path(), "").unwrap();
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"readme.md"));
        assert!(names.contains(&"src"));
        assert!(!names.contains(&"node_modules"));

        let nested = list_dir(dir.path(), "src").unwrap();
        assert_eq!(nested.len(), 1);
        assert_eq!(nested[0].path, "src/main.rs");

        match read_file(dir.path(), "readme.md").unwrap() {
            FileContent::Text { content, .. } => assert!(content.contains("# Hi")),
            other => panic!("expected text, got {other:?}"),
        }
    }

    #[test]
    fn rejects_path_escape() {
        let dir = tempfile::tempdir().unwrap();
        assert!(resolve_under_root(dir.path(), "../outside").is_err());
        assert!(list_dir(dir.path(), "..").is_err());
    }

    #[test]
    fn binary_and_large_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("bin.dat"), b"a\0b").unwrap();
        match read_file(dir.path(), "bin.dat").unwrap() {
            FileContent::Binary { .. } => {}
            other => panic!("expected binary, got {other:?}"),
        }
    }

    #[test]
    fn reveal_command_shape() {
        let p = PathBuf::from("/tmp/example/file.ts");
        let (prog, args) = reveal_command(&p).unwrap();
        #[cfg(target_os = "macos")]
        {
            assert_eq!(prog, "open");
            assert_eq!(
                args,
                vec!["-R".to_string(), p.to_string_lossy().into_owned()]
            );
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(prog, "explorer");
            assert!(args.iter().any(|a| a.contains("file.ts")));
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            // xdg-open parent directory
            assert_eq!(prog, "xdg-open");
            assert_eq!(args.len(), 1);
        }
    }

    #[test]
    fn index_skips_junk_dirs_and_caps() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("main.rs"), "fn main() {}\n").unwrap();
        fs::write(dir.path().join("README.md"), "# hi\n").unwrap();
        fs::write(dir.path().join(".DS_Store"), "x").unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git").join("config"), "x").unwrap();
        fs::create_dir(dir.path().join("node_modules")).unwrap();
        fs::write(dir.path().join("node_modules").join("pkg.js"), "x").unwrap();
        fs::create_dir(dir.path().join("target")).unwrap();
        fs::write(dir.path().join("target").join("debug"), "x").unwrap();
        fs::create_dir(dir.path().join(".paiku-native-target")).unwrap();
        fs::write(
            dir.path().join(".paiku-native-target").join("debug"),
            "x",
        )
        .unwrap();
        fs::create_dir(dir.path().join("personal-os-desktop-target")).unwrap();
        fs::write(
            dir.path().join("personal-os-desktop-target").join("out"),
            "x",
        )
        .unwrap();

        let indexed = index_workspace_files(dir.path(), QUICK_OPEN_INDEX_CAP);
        assert!(indexed.iter().any(|p| p == "README.md"));
        assert!(indexed.iter().any(|p| p == "src/main.rs"));
        assert!(!indexed.iter().any(|p| p.contains(".git")));
        assert!(!indexed.iter().any(|p| p.contains("node_modules")));
        assert!(!indexed.iter().any(|p| p.contains("target")));
        assert!(!indexed.iter().any(|p| p.contains(".paiku-native-target")));
        assert!(!indexed.iter().any(|p| p.contains("personal-os-desktop-target")));
        assert!(!indexed.iter().any(|p| p.contains(".DS_Store")));

        let capped = index_workspace_files(dir.path(), 1);
        assert_eq!(capped.len(), 1);
    }

    #[test]
    fn filter_substring_and_fuzzy() {
        let paths = vec![
            "src/app.rs".into(),
            "src/ui/terminal.rs".into(),
            "docs/readme.md".into(),
            "apps/paiku-native/src/main.rs".into(),
        ];
        let empty = filter_quick_open_paths(&paths, "", 2);
        assert!(empty.is_empty(), "empty query lists nothing");
        let one = filter_quick_open_paths(&paths, "a", QUICK_OPEN_SHOW_CAP);
        assert!(one.is_empty(), "one character lists nothing, got {one:?}");
        let padded = filter_quick_open_paths(&paths, " t ", QUICK_OPEN_SHOW_CAP);
        assert!(padded.is_empty(), "trimmed one character lists nothing");
        let two = filter_quick_open_paths(&paths, "ap", QUICK_OPEN_SHOW_CAP);
        assert_eq!(two.first().copied(), Some("src/app.rs"));

        let sub = filter_quick_open_paths(&paths, "TERM", QUICK_OPEN_SHOW_CAP);
        assert_eq!(sub.first().copied(), Some("src/ui/terminal.rs"));

        let fuzzy = filter_quick_open_paths(&paths, "apkntv", QUICK_OPEN_SHOW_CAP);
        assert!(
            fuzzy.iter().any(|p| p.contains("paiku-native")),
            "expected fuzzy hit, got {fuzzy:?}"
        );

        let none = filter_quick_open_paths(&paths, "zzzz-nope", QUICK_OPEN_SHOW_CAP);
        assert!(none.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn index_stays_inside_terminal_root_and_skips_outside_symlinks() {
        let ws = tempfile::tempdir().unwrap();
        let pack = tempfile::tempdir().unwrap();
        fs::create_dir_all(pack.path().join("skills/p-helper")).unwrap();
        fs::write(pack.path().join("skills/p-helper/SKILL.md"), "# pack\n").unwrap();
        fs::write(pack.path().join("pack-only.md"), "x").unwrap();
        fs::create_dir_all(ws.path().join("src/nested")).unwrap();
        fs::write(ws.path().join("src/nested/deep.rs"), "x").unwrap();
        // Paiku auto-links pack skills into workspace `.cursor/skills` as symlinks.
        fs::create_dir_all(ws.path().join(".cursor/skills")).unwrap();
        std::os::unix::fs::symlink(
            pack.path().join("skills/p-helper"),
            ws.path().join(".cursor/skills/p-helper"),
        )
        .unwrap();
        std::os::unix::fs::symlink(pack.path(), ws.path().join("pack-link")).unwrap();

        let indexed = index_workspace_files(ws.path(), QUICK_OPEN_INDEX_CAP);
        assert_eq!(indexed, vec!["src/nested/deep.rs".to_string()]);
    }

    #[test]
    fn hide_top_level_dirs_only_filters_named_dirs() {
        let entries = vec![
            DirEntry {
                name: "Skills".into(),
                path: "Skills".into(),
                kind: EntryKind::Dir,
            },
            DirEntry {
                name: "preferences".into(),
                path: "preferences".into(),
                kind: EntryKind::Dir,
            },
            DirEntry {
                name: "skills".into(),
                path: "skills".into(),
                kind: EntryKind::File,
            },
            DirEntry {
                name: "manifest.json".into(),
                path: "manifest.json".into(),
                kind: EntryKind::File,
            },
            DirEntry {
                name: "_meta".into(),
                path: "_meta".into(),
                kind: EntryKind::Dir,
            },
        ];
        let kept: Vec<String> = hide_top_level_dirs(entries, SHELVES_HIDDEN_DIRS)
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(kept, vec!["preferences", "skills", "manifest.json"]);
    }

    #[test]
    fn path_index_warm_reuse_and_invalidate_on_root_change() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fs::write(a.path().join("a.rs"), "fn a() {}\n").unwrap();
        fs::write(b.path().join("b.rs"), "fn b() {}\n").unwrap();

        let mut idx = QuickOpenPathIndex::new();
        assert!(idx.warm_paths(a.path()).is_none());
        let paths = index_workspace_files(a.path(), QUICK_OPEN_INDEX_CAP);
        idx.set(a.path().to_path_buf(), paths.clone());
        assert_eq!(idx.warm_paths(a.path()), Some(paths.as_slice()));
        assert!(!idx.is_stale(QUICK_OPEN_INDEX_MAX_AGE));
        assert!(idx.warm_paths(b.path()).is_none());

        idx.invalidate_for_root_change(Some(b.path()));
        assert!(idx.warm_paths(a.path()).is_none());
        assert!(idx.is_empty());

        idx.set(b.path().to_path_buf(), vec!["b.rs".into()]);
        idx.invalidate_for_root_change(None);
        assert!(idx.is_empty());
    }

    #[test]
    fn content_search_min_chars_caps_and_skips_binary_oversized() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src").join("one.rs"),
            "fn alpha() {}\nfn beta() {}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src").join("two.rs"),
            "// ALPHA marker\nfn other() {}\n",
        )
        .unwrap();
        fs::write(dir.path().join("bin.dat"), b"alpha\0nope").unwrap();
        // Oversized text file — skip (cap 1 MiB in the call below uses a tiny test cap).
        let big = "x".repeat(64);
        fs::write(dir.path().join("big.txt"), format!("alpha {big}")).unwrap();
        fs::create_dir(dir.path().join("node_modules")).unwrap();
        fs::write(dir.path().join("node_modules").join("pkg.js"), "alpha").unwrap();

        assert!(
            search_workspace_contents(dir.path(), "al", CONTENT_SEARCH_MAX_HITS, 32).is_empty(),
            "short query must not scan"
        );
        assert!(
            search_workspace_contents(dir.path(), "  ab  ", CONTENT_SEARCH_MAX_HITS, 32).is_empty(),
            "trimmed short query must not scan"
        );

        let hits = search_workspace_contents(dir.path(), "alpha", CONTENT_SEARCH_MAX_HITS, 32);
        assert!(
            hits.iter().any(|h| h.path == "src/one.rs" && h.line == 1),
            "expected src/one.rs:1, got {hits:?}"
        );
        assert!(
            hits.iter().any(|h| h.path == "src/two.rs"),
            "expected case-insensitive hit in two.rs, got {hits:?}"
        );
        assert!(
            !hits.iter().any(|h| h.path.contains("node_modules")),
            "must skip ignore dirs"
        );
        assert!(
            !hits.iter().any(|h| h.path == "bin.dat"),
            "must skip binaries"
        );
        assert!(
            !hits.iter().any(|h| h.path == "big.txt"),
            "must skip oversized files, got {hits:?}"
        );

        let capped =
            search_workspace_contents(dir.path(), "alpha", 1, CONTENT_SEARCH_MAX_FILE_BYTES);
        assert_eq!(capped.len(), 1, "max_hits must stop early");
    }

    #[test]
    fn scope_prefix_uses_path_boundary() {
        assert!(path_under_quick_open_scope("apps/paiku-native/src/main.rs", "apps/paiku-native"));
        assert!(path_under_quick_open_scope("apps/paiku-native", "apps/paiku-native"));
        assert!(!path_under_quick_open_scope("apps/paiku-native-extra/x.rs", "apps/paiku-native"));
        assert!(!path_under_quick_open_scope("apps/other/x.rs", "apps/paiku-native"));
        // `app` must not match `apps/...`
        assert!(!path_under_quick_open_scope("apps/paiku-native/x.rs", "app"));
        assert!(path_under_quick_open_scope("app/main.rs", "app"));
        assert!(path_under_quick_open_scope("any/path.rs", ""));
        assert!(path_under_quick_open_scope("any/path.rs", "  /  "));
    }

    #[test]
    fn filter_paths_under_scope_keeps_boundary() {
        let paths = vec![
            "app/main.rs".into(),
            "apps/paiku-native/src/a.rs".into(),
            "apps/paiku-host/src/b.rs".into(),
            "docs/readme.md".into(),
        ];
        let scoped = filter_paths_under_quick_open_scope(&paths, Some("apps/paiku-native"));
        assert_eq!(scoped, vec!["apps/paiku-native/src/a.rs"]);

        let app = filter_paths_under_quick_open_scope(&paths, Some("app"));
        assert_eq!(app, vec!["app/main.rs"]);

        let all = filter_paths_under_quick_open_scope(&paths, None);
        assert_eq!(all.len(), 4);
        let empty = filter_paths_under_quick_open_scope(&paths, Some(""));
        assert_eq!(empty.len(), 4);
    }

    #[test]
    fn classify_scope_pick_containment() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("apps/paiku-native")).unwrap();
        fs::create_dir_all(root.path().join("apps/other")).unwrap();
        let outside = tempfile::tempdir().unwrap();

        assert_eq!(
            classify_quick_open_scope_pick(root.path(), root.path()),
            QuickOpenScopePick::WholeRoot
        );
        assert_eq!(
            classify_quick_open_scope_pick(root.path(), &root.path().join("apps/paiku-native")),
            QuickOpenScopePick::Subdir("apps/paiku-native".into())
        );
        assert_eq!(
            classify_quick_open_scope_pick(root.path(), outside.path()),
            QuickOpenScopePick::Rejected
        );
        // A file is not a valid scope folder.
        fs::write(root.path().join("apps/paiku-native/x.rs"), "x").unwrap();
        assert_eq!(
            classify_quick_open_scope_pick(
                root.path(),
                &root.path().join("apps/paiku-native/x.rs")
            ),
            QuickOpenScopePick::Rejected
        );
    }

    #[test]
    fn remap_content_hit_prefixes_scope() {
        let hit = ContentHit {
            path: "src/main.rs".into(),
            line: 3,
            preview: "fn main".into(),
        };
        let remapped = remap_content_hit_under_scope(hit, "apps/paiku-native");
        assert_eq!(remapped.path, "apps/paiku-native/src/main.rs");
        assert_eq!(remapped.line, 3);

        let at_root = ContentHit {
            path: "Cargo.toml".into(),
            line: 1,
            preview: "[package]".into(),
        };
        assert_eq!(
            remap_content_hit_under_scope(at_root, "apps/paiku-native").path,
            "apps/paiku-native/Cargo.toml"
        );
    }

    #[test]
    fn content_search_under_subdir_remaps_to_workspace_relative() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("apps/paiku-native/src")).unwrap();
        fs::create_dir_all(dir.path().join("apps/other/src")).unwrap();
        fs::write(
            dir.path().join("apps/paiku-native/src/lib.rs"),
            "fn scoped_marker() {}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("apps/other/src/lib.rs"),
            "fn scoped_marker() {}\n",
        )
        .unwrap();

        let scope = "apps/paiku-native";
        let search_root = dir.path().join(scope);
        let hits = search_workspace_contents(
            &search_root,
            "scoped_marker",
            CONTENT_SEARCH_MAX_HITS,
            CONTENT_SEARCH_MAX_FILE_BYTES,
        );
        let remapped: Vec<_> = hits
            .into_iter()
            .map(|h| remap_content_hit_under_scope(h, scope))
            .collect();
        assert!(
            remapped
                .iter()
                .any(|h| h.path == "apps/paiku-native/src/lib.rs"),
            "expected remapped path, got {remapped:?}"
        );
        assert!(
            !remapped.iter().any(|h| h.path.contains("apps/other")),
            "must not include outside-scope hits"
        );
    }
}
