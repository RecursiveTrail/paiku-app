//! Save-time owner slug helpers for nested shelves (`shelves/<owner>/<topic>/`).
//!
//! Resolution order (documented in `p-helper` `kb/shelves.md`; agents run these against the
//! Open Terminal Folder cwd — host does **not** create empty owner dirs on Open):
//! 1. Prefer `gh`: `gh repo view --json owner --jq .owner.login`
//! 2. Fallback `git`: `git remote get-url origin`, then [`parse_github_owner_from_remote_url`]
//! 3. Else a once-chosen personal slug from [`personal_owner_slug_path`] (skill-led; do not
//!    invent from the machine username silently).

use std::path::{Path, PathBuf};

/// Normalize an org/user segment: lowercase, strip trailing `.git`, keep `[a-z0-9._-]`.
pub fn normalize_owner_slug(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches(".git");
    if trimmed.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() || lower == '.' || lower == '_' || lower == '-' {
            out.push(lower);
        } else {
            return None;
        }
    }
    if out.is_empty() || out.starts_with('.') {
        return None;
    }
    Some(out)
}

/// Parse GitHub `owner` from SSH or HTTPS remote URLs.
///
/// Examples:
/// - `https://github.com/RecursiveTrail/paiku-app.git` → `recursivetrail`
/// - `git@github.com:abhishekcode/foo.git` → `abhishekcode`
/// - `ssh://git@github.com/org/repo` → `org`
pub fn parse_github_owner_from_remote_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }

    // git@host:owner/repo(.git)
    if let Some(rest) = url.strip_prefix("git@") {
        if let Some((_, path)) = rest.split_once(':') {
            return owner_from_github_path(path);
        }
    }

    // ssh://git@github.com/owner/repo
    if let Some(rest) = url.strip_prefix("ssh://") {
        let path = rest
            .split_once('@')
            .map(|(_, host_path)| host_path)
            .unwrap_or(rest);
        if let Some((_, path)) = path.split_once('/') {
            return owner_from_github_path(path);
        }
    }

    // https://github.com/owner/repo.git (optional www.)
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "http://www.github.com/",
    ] {
        if let Some(path) = url.strip_prefix(prefix) {
            return owner_from_github_path(path);
        }
    }

    None
}

fn owner_from_github_path(path: &str) -> Option<String> {
    let owner = path.trim_matches('/').split('/').next().unwrap_or("");
    normalize_owner_slug(owner)
}

/// Pack-local once-chosen personal owner slug (`_meta/owner-slug.txt`).
pub fn personal_owner_slug_path(pack_root: &Path) -> PathBuf {
    pack_root.join("_meta").join("owner-slug.txt")
}

/// Read a previously saved personal owner slug, if any.
pub fn load_personal_owner_slug(pack_root: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(personal_owner_slug_path(pack_root)).ok()?;
    normalize_owner_slug(raw.lines().next().unwrap_or(""))
}

/// Persist a personal owner slug (create `_meta` as needed).
pub fn save_personal_owner_slug(pack_root: &Path, slug: &str) -> std::io::Result<()> {
    let normalized = normalize_owner_slug(slug).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid owner slug")
    })?;
    let path = personal_owner_slug_path(pack_root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, normalized + "\n")
}

/// Default TOC for a new pack's `shelves/INDEX.md` (created only when missing).
pub const SHELVES_INDEX_MD: &str = "\
# Shelves

Browse notes in this pack. Shelves may be **flat** (`preferences/note.md`) or **nested by owner** (`acme/preferences/note.md`).

| Layout | Shelf id | Path |
| --- | --- | --- |
| Flat | `preferences` | `shelves/preferences/*.md` |
| Nested | `owner/topic` | `shelves/<owner>/<topic>/*.md` |
| Legacy | `preferences` | `<pack>/preferences/*.md` (still readable) |

- Agents: follow **`p-helper`** (and `kb/shelves.md`) for create/layout and owner resolution (`gh` then `git`).
- Restructure a messy folder with **`p-setup`** (plan → your permission → moves).
- This file is a TOC — not a shelf. Do not put notes here.
";

/// Default TOC for a new pack's `skills/INDEX.md` (created only when missing).
pub const SKILLS_INDEX_MD: &str = "\
# Skills

Pack skills live under `skills/<slug>/SKILL.md` (optional co-located docs such as `kb/`). Legacy flat `skills/<slug>.md` files may still exist.

- Open a skill folder, then read `SKILL.md`.
- Paiku auto-links pack skills into Claude / Cursor / Agents skill dirs; repair with **`p-setup`** when linking fails.
- Save/retrieve and shelf layout: **`p-helper`** (`kb/shelves.md` for nesting / owner rules).
- This file is a TOC — not a skill.
";

/// Write `shelves/INDEX.md` and `skills/INDEX.md` when absent (never overwrite).
pub fn ensure_index_files(pack: &Path) -> std::io::Result<()> {
    let shelves_index = pack.join(crate::store::SHELVES_DIR).join(crate::store::INDEX_FILE);
    let skills_index = pack.join("skills").join(crate::store::INDEX_FILE);
    if !shelves_index.exists() {
        if let Some(parent) = shelves_index.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&shelves_index, SHELVES_INDEX_MD)?;
    }
    if !skills_index.exists() {
        if let Some(parent) = skills_index.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&skills_index, SKILLS_INDEX_MD)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_https_and_ssh_github_owners() {
        assert_eq!(
            parse_github_owner_from_remote_url(
                "https://github.com/RecursiveTrail/paiku-app.git"
            )
            .as_deref(),
            Some("recursivetrail")
        );
        assert_eq!(
            parse_github_owner_from_remote_url("git@github.com:abhishekcode/foo.git").as_deref(),
            Some("abhishekcode")
        );
        assert_eq!(
            parse_github_owner_from_remote_url("ssh://git@github.com/Org-Name/repo").as_deref(),
            Some("org-name")
        );
        assert!(parse_github_owner_from_remote_url("https://gitlab.com/x/y").is_none());
        assert!(parse_github_owner_from_remote_url("").is_none());
    }

    #[test]
    fn personal_owner_slug_round_trips() {
        let dir = tempdir().unwrap();
        let pack = dir.path().join("Paiku");
        assert!(load_personal_owner_slug(&pack).is_none());
        save_personal_owner_slug(&pack, "AbhishekCode").unwrap();
        assert_eq!(
            load_personal_owner_slug(&pack).as_deref(),
            Some("abhishekcode")
        );
    }

    #[test]
    fn ensure_index_creates_once_without_overwrite() {
        let dir = tempdir().unwrap();
        let pack = dir.path().join("Paiku");
        std::fs::create_dir_all(pack.join("shelves")).unwrap();
        std::fs::create_dir_all(pack.join("skills")).unwrap();
        ensure_index_files(&pack).unwrap();
        assert!(pack.join("shelves/INDEX.md").is_file());
        assert!(pack.join("skills/INDEX.md").is_file());
        std::fs::write(pack.join("shelves/INDEX.md"), "custom\n").unwrap();
        ensure_index_files(&pack).unwrap();
        assert_eq!(
            std::fs::read_to_string(pack.join("shelves/INDEX.md")).unwrap(),
            "custom\n"
        );
    }
}
