//! One-time first-pack onboarding hints (HOME-scoped markers under `~/.paiku/`).

use std::fs;
use std::path::{Path, PathBuf};

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME not set".into())
}

fn p_setup_hint_marker(home: &Path) -> PathBuf {
    home.join(".paiku").join("p-setup-hint-shown")
}

/// True when the first-pack `p-setup` banner has not been shown yet.
pub fn should_show_p_setup_hint_at(home: &Path) -> bool {
    !p_setup_hint_marker(home).exists()
}

pub fn mark_p_setup_hint_shown_at(home: &Path) -> Result<(), String> {
    let path = p_setup_hint_marker(home);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::write(&path, "1\n").map_err(|e| format!("write {}: {e}", path.display()))
}

/// Returns true at most once per HOME (marks the hint shown).
pub fn take_p_setup_hint() -> bool {
    let Ok(home) = home_dir() else {
        return false;
    };
    if !should_show_p_setup_hint_at(&home) {
        return false;
    }
    let _ = mark_p_setup_hint_shown_at(&home);
    true
}

/// Suggested agent prompt for the first-pack Shelves banner.
pub const P_SETUP_HINT_PROMPT: &str = "Follow p-setup for this pack: plan how to organize notes into shelves/ and skills/, then wait for my OK before moving any files.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_p_setup_hint_once_per_home() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        assert!(should_show_p_setup_hint_at(home));
        mark_p_setup_hint_shown_at(home).unwrap();
        assert!(!should_show_p_setup_hint_at(home));
        assert!(p_setup_hint_marker(home).is_file());
    }
}
