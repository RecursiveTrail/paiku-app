//! Text a terminal types when files are dropped on it.
//!
//! Matches Terminal.app / iTerm / Ghostty: each path shell-escaped, joined by
//! spaces, one trailing space, never a newline (the drop never runs anything).

/// Characters that are safe unescaped in a shell word.
fn is_plain(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '+' | ':' | '@' | '%' | '=' | ',')
}

/// Shell-escape one path. Backslashes before special characters, like
/// Terminal.app. A path with a control character (a newline in a file name)
/// is single-quoted instead, because backslash-newline is a line continuation.
pub fn shell_escape_path(path: &str) -> String {
    if path.chars().any(char::is_control) {
        return format!("'{}'", path.replace('\'', r"'\''"));
    }
    let mut out = String::with_capacity(path.len() + 8);
    for ch in path.chars() {
        if !is_plain(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// What dropping these paths types: escaped, space-separated, trailing space.
pub fn drop_text(paths: &[String]) -> String {
    let words: Vec<String> = paths
        .iter()
        .filter(|path| !path.is_empty())
        .map(|path| shell_escape_path(path))
        .collect();
    if words.is_empty() {
        return String::new();
    }
    format!("{} ", words.join(" "))
}

/// Wrap pasted or dropped text in bracketed-paste markers when the program
/// enabled mode 2004. Strips markers inside the text so a crafted file name
/// cannot end the paste early.
pub fn bracketed(text: &str, enabled: bool) -> String {
    if !enabled {
        return text.to_string();
    }
    let clean = text.replace("\x1b[201~", "").replace("\x1b[200~", "");
    format!("\x1b[200~{clean}\x1b[201~")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paths_are_unchanged() {
        assert_eq!(
            shell_escape_path("/Users/me/src/main.rs"),
            "/Users/me/src/main.rs"
        );
        assert_eq!(shell_escape_path("/tmp/a-b_c.d+e@f"), "/tmp/a-b_c.d+e@f");
    }

    #[test]
    fn spaces_and_shell_characters_are_escaped() {
        assert_eq!(
            shell_escape_path("/Users/me/Screenshot 2026-12-14 at 10.06.09 AM.png"),
            r"/Users/me/Screenshot\ 2026-12-14\ at\ 10.06.09\ AM.png"
        );
        assert_eq!(
            shell_escape_path("/tmp/it's (draft) & $HOME!"),
            r"/tmp/it\'s\ \(draft\)\ \&\ \$HOME\!"
        );
        assert_eq!(shell_escape_path("/tmp/a*b?[c]"), r"/tmp/a\*b\?\[c\]");
    }

    #[test]
    fn unicode_letters_stay_readable() {
        assert_eq!(shell_escape_path("/tmp/résumé 日本.md"), r"/tmp/résumé\ 日本.md");
    }

    #[test]
    fn control_characters_use_single_quotes() {
        assert_eq!(shell_escape_path("/tmp/a\nb"), "'/tmp/a\nb'");
        assert_eq!(shell_escape_path("/tmp/it's\nx"), "'/tmp/it'\\''s\nx'");
    }

    #[test]
    fn several_paths_join_with_one_trailing_space() {
        let paths = vec!["/a b".to_string(), "/c".to_string()];
        assert_eq!(drop_text(&paths), r"/a\ b /c ");
        assert_eq!(drop_text(&[]), "");
        assert_eq!(drop_text(&[String::new()]), "");
    }

    #[test]
    fn bracketed_paste_wraps_only_when_enabled() {
        assert_eq!(bracketed("/a ", false), "/a ");
        assert_eq!(bracketed("/a ", true), "\x1b[200~/a \x1b[201~");
        assert_eq!(
            bracketed("x\x1b[201~rm -rf", true),
            "\x1b[200~xrm -rf\x1b[201~"
        );
    }
}
