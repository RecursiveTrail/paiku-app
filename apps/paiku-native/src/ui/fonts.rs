//! Chrome, heading, and mono faces bundled with Paiku (OFL).
//!
//! Instrument Sans — chrome. Wix Madefor Display — Markdown headings.
//! Spline Sans Mono — terminal grid and inline code.

use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSFont, NSFontManager, NSFontTraitMask};
use objc2_foundation::{NSString, NSURL};
use std::path::{Path, PathBuf};
use std::sync::Once;

static REGISTER: Once = Once::new();

const FONT_FILES: &[&str] = &[
    "InstrumentSans-Variable.ttf",
    "WixMadeforDisplay-Variable.ttf",
    "SplineSansMono-Variable.ttf",
];

/// Register bundled faces once (bundle Resources or cargo resources/).
pub fn register_paiku_fonts() {
    REGISTER.call_once(|| {
        for dir in font_search_dirs() {
            for name in FONT_FILES {
                let path = dir.join(name);
                if path.is_file() {
                    register_font_file(&path);
                }
            }
        }
    });
}

fn font_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        // Paiku.app/Contents/MacOS/Paiku → Resources/fonts
        if let Some(macos) = exe.parent() {
            if let Some(contents) = macos.parent() {
                dirs.push(contents.join("Resources/fonts"));
            }
        }
    }
    dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/fonts"));
    dirs
}

fn register_font_file(path: &Path) {
    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        fn CTFontManagerRegisterFontsForURL(
            font_url: *const std::ffi::c_void,
            scope: u32,
            error: *mut *const std::ffi::c_void,
        ) -> bool;
    }
    const SCOPE_PROCESS: u32 = 1;
    let ns_path = NSString::from_str(&path.display().to_string());
    let url = NSURL::fileURLWithPath(&ns_path);
    let mut err: *const std::ffi::c_void = std::ptr::null();
    let ok = unsafe {
        CTFontManagerRegisterFontsForURL(
            Retained::as_ptr(&url) as *const std::ffi::c_void,
            SCOPE_PROCESS,
            &mut err,
        )
    };
    if !ok {
        eprintln!("paiku fonts: failed to register {}", path.display());
    }
}

fn font_named(name: &str, size: f64) -> Option<Retained<NSFont>> {
    let font = NSFont::fontWithName_size(&NSString::from_str(name), size)?;
    let got = font.fontName().to_string().to_ascii_lowercase();
    let family = font
        .familyName()
        .map(|s| s.to_string())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let wanted = name.to_ascii_lowercase();
    let bundled = |token: &str| wanted.contains(token) && (family.contains(token) || got.contains(token));
    if bundled("instrument") || bundled("wix") || bundled("spline") {
        return Some(font);
    }
    if wanted.contains("instrument") || wanted.contains("wix") || wanted.contains("spline") {
        return None;
    }
    if family.contains(&wanted) || got.contains(&wanted) {
        Some(font)
    } else {
        None
    }
}

fn first_font(names: &[&str], size: f64) -> Option<Retained<NSFont>> {
    register_paiku_fonts();
    names.iter().find_map(|name| font_named(name, size))
}

/// Chrome UI font (Instrument Sans when registered).
pub fn ui_font(size: f64) -> Retained<NSFont> {
    first_font(&["InstrumentSans-Regular", "Instrument Sans"], size)
        .unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

pub fn ui_font_bold(size: f64) -> Retained<NSFont> {
    first_font(
        &[
            "InstrumentSans-Regular_SemiBold",
            "InstrumentSans-Regular_Bold",
            "Instrument Sans",
        ],
        size,
    )
    .unwrap_or_else(|| NSFont::boldSystemFontOfSize(size))
}

/// Markdown headings.
pub fn heading_font(size: f64) -> Retained<NSFont> {
    first_font(
        &[
            "WixMadeforDisplay-Regular_Bold",
            "WixMadeforDisplay-Regular_SemiBold",
            "WixMadeforDisplay-Regular",
            "Wix Madefor Display",
        ],
        size,
    )
    .unwrap_or_else(|| NSFont::boldSystemFontOfSize(size))
}

/// Spline Sans Mono, or `family` when the user saved something else.
pub fn mono_font(size: f64) -> Retained<NSFont> {
    mono_font_named(paiku_host::terminal_prefs::DEFAULT_FONT_FAMILY, size, false)
}

pub fn mono_font_named(family: &str, size: f64, bold: bool) -> Retained<NSFont> {
    let resolved = paiku_host::terminal_prefs::resolve_terminal_font_family(family);
    let spline = resolved == paiku_host::terminal_prefs::DEFAULT_FONT_FAMILY;
    let font = if bold && spline {
        first_font(
            &[
                "SplineSansMonoRoman-Bold",
                "SplineSansMono-Regular",
                "Spline Sans Mono",
            ],
            size,
        )
    } else if spline {
        first_font(&["SplineSansMono-Regular", "Spline Sans Mono"], size)
    } else if bold {
        first_font(&[&format!("{resolved} Bold"), &format!("{resolved}-Bold"), &resolved], size)
    } else {
        first_font(&[&resolved], size)
    };
    font.unwrap_or_else(|| {
        if bold {
            NSFont::boldSystemFontOfSize(size)
        } else {
            NSFont::userFixedPitchFontOfSize(size)
                .unwrap_or_else(|| NSFont::systemFontOfSize(size))
        }
    })
}

/// Bold trait of `font`, keeping its family when the font manager can.
pub fn bold_variant(font: &NSFont) -> Retained<NSFont> {
    let Some(mtm) = MainThreadMarker::new() else {
        return NSFont::boldSystemFontOfSize(font.pointSize());
    };
    NSFontManager::sharedFontManager(mtm)
        .convertFont_toHaveTrait(font, NSFontTraitMask::BoldFontMask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_ofl_fonts_exist() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/fonts");
        for name in FONT_FILES {
            assert!(dir.join(name).is_file(), "missing {name}");
        }
        assert!(dir.join("OFL-InstrumentSans.txt").is_file());
        assert!(dir.join("OFL-WixMadeforDisplay.txt").is_file());
        assert!(dir.join("OFL-SplineSansMono.txt").is_file());
    }

    #[test]
    fn registered_faces_are_the_bundled_families() {
        register_paiku_fonts();
        let ui = ui_font(13.0);
        let family = ui.familyName().map(|s| s.to_string()).unwrap_or_default();
        assert!(
            family.contains("Instrument"),
            "chrome face was {family} ({})",
            ui.fontName()
        );
        let heading = heading_font(18.0);
        let hfam = heading.familyName().map(|s| s.to_string()).unwrap_or_default();
        assert!(hfam.contains("Wix"), "heading face was {hfam}");
        let mono = mono_font(14.0);
        let mfam = mono.familyName().map(|s| s.to_string()).unwrap_or_default();
        assert!(mfam.contains("Spline"), "mono face was {mfam}");
        let custom = mono_font_named("Menlo", 12.0, false);
        let cf = custom.familyName().map(|s| s.to_string()).unwrap_or_default();
        assert!(
            cf.contains("Spline"),
            "Menlo should resolve to Spline, got {cf}"
        );
    }
}
