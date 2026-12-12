//! Paiku chrome design tokens — Paiku Soft light workspace.
//!
//! Default ramp matches the Terminal workspace mock. Agents: see
//! `docs/agent-kb/paiku-design-tokens.md`.
//!
//! `TERM_HEX` is only a parse fallback. It is not the Paiku Soft terminal color.

use objc2::rc::Retained;
use objc2_app_kit::NSColor;
use std::sync::atomic::{AtomicU32, Ordering};

/// Paiku Soft canvas `#FDF8F8`.
pub const CREAM_HEX: &str = "#FDF8F8";
pub const CREAM_QUIET_HEX: &str = "#F7F3F2";
pub const PAPER_HEX: &str = "#FFFFFF";
pub const HAIRLINE_HEX: &str = "#C7C6CA";
pub const CREAM_R: f64 = 0xFD as f64 / 255.0;
pub const CREAM_G: f64 = 0xF8 as f64 / 255.0;
pub const CREAM_B: f64 = 0xF8 as f64 / 255.0;

/// Surface-high hover `#EBE7E7`.
pub const CREAM_DARK_R: f64 = 0xEB as f64 / 255.0;
pub const CREAM_DARK_G: f64 = 0xE7 as f64 / 255.0;
pub const CREAM_DARK_B: f64 = 0xE7 as f64 / 255.0;

/// Ink `#1C1B1B`.
pub const INK_R: f64 = 0x1C as f64 / 255.0;
pub const INK_G: f64 = 0x1B as f64 / 255.0;
pub const INK_B: f64 = 0x1B as f64 / 255.0;

/// Accent `#0051D5`.
pub const ACCENT_R: f64 = 0x00 as f64 / 255.0;
pub const ACCENT_G: f64 = 0x51 as f64 / 255.0;
pub const ACCENT_B: f64 = 0xD5 as f64 / 255.0;

/// Parse fallback only — not the Paiku Soft grid (that is `#FFFFFF`).
pub const TERM_HEX: &str = "#1F242E";
pub const TERM_FG_HEX: &str = "#E6E9EF";
pub const TERM_CURSOR_HEX: &str = "#A8C080";
pub const TERM_R: f64 = 0.12;
pub const TERM_G: f64 = 0.14;
pub const TERM_B: f64 = 0.18;

/// Spacing scale (points).
pub const SPACE_1: f64 = 4.0;
pub const SPACE_2: f64 = 8.0;
pub const SPACE_3: f64 = 12.0;
pub const SPACE_4: f64 = 16.0;
pub const SPACE_5: f64 = 24.0;

/// Type sizes (points) at the default workbench size. Preferences chrome stays on these.
pub const FONT_UI: f64 = 13.0;
pub const FONT_TREE: f64 = 12.0;
pub const FONT_SMALL: f64 = 11.0;

static WORKBENCH_FONT: AtomicU32 = AtomicU32::new(13);

/// Remember the saved workbench size so chrome built after Preferences Save uses it.
pub fn set_workbench_font_size(size: u32) {
    let scale = paiku_host::terminal_prefs::chrome_type_scale(size);
    WORKBENCH_FONT.store(scale.ui as u32, Ordering::Relaxed);
}

fn chrome_scale() -> paiku_host::terminal_prefs::ChromeTypeScale {
    paiku_host::terminal_prefs::chrome_type_scale(WORKBENCH_FONT.load(Ordering::Relaxed))
}

pub fn font_ui() -> f64 {
    chrome_scale().ui
}

pub fn font_tree() -> f64 {
    chrome_scale().tree
}

pub fn font_small() -> f64 {
    chrome_scale().small
}

pub fn row_h() -> f64 {
    chrome_scale().row_h
}

pub fn tab_h() -> f64 {
    chrome_scale().tab_h
}

pub fn nav_h() -> f64 {
    chrome_scale().nav_h
}

/// Control metrics.
pub const ROW_H: f64 = 22.0;
pub const CHROME_BTN_H: f64 = 28.0;
pub const TAB_H: f64 = 30.0;
pub const TREE_WIDTH: f64 = 260.0;
pub const PREVIEW_WIDTH: f64 = 280.0;
pub const TREE_INDENT: f64 = 14.0;
/// Fixed preview-file pill width (title truncates; × reserved at trailing edge).
pub const PREVIEW_TAB_W: f64 = 128.0;
pub const PREVIEW_TAB_CLOSE_W: f64 = 18.0;

pub fn cream() -> Retained<NSColor> {
    unsafe { NSColor::colorWithCalibratedRed_green_blue_alpha(CREAM_R, CREAM_G, CREAM_B, 1.0) }
}

pub fn cream_darker() -> Retained<NSColor> {
    unsafe {
        NSColor::colorWithCalibratedRed_green_blue_alpha(
            CREAM_DARK_R,
            CREAM_DARK_G,
            CREAM_DARK_B,
            1.0,
        )
    }
}

pub fn ink() -> Retained<NSColor> {
    unsafe { NSColor::colorWithCalibratedRed_green_blue_alpha(INK_R, INK_G, INK_B, 1.0) }
}

pub fn accent() -> Retained<NSColor> {
    unsafe { NSColor::colorWithCalibratedRed_green_blue_alpha(ACCENT_R, ACCENT_G, ACCENT_B, 1.0) }
}

pub fn term_bg() -> Retained<NSColor> {
    unsafe { NSColor::colorWithCalibratedRed_green_blue_alpha(TERM_R, TERM_G, TERM_B, 1.0) }
}
