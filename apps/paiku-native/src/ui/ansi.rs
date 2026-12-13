//! 16-color ANSI maps for TermView.
//!
//! Light surfaces use the desktop Paiku Soft / Latte map so ANSI white is a
//! mid gray, not `#FFFFFF` on a white grid. Dark surfaces keep the existing
//! dark-assuming table.

const LIGHT: [[u8; 3]; 16] = [
    [0x5c, 0x5f, 0x77], // black
    [0xd2, 0x0f, 0x39], // red
    [0x40, 0xa0, 0x2b], // green
    [0xdf, 0x8e, 0x1d], // yellow
    [0x1e, 0x66, 0xf5], // blue
    [0xea, 0x76, 0xcb], // magenta
    [0x17, 0x92, 0x99], // cyan
    [0xac, 0xb0, 0xbe], // white
    [0x6c, 0x6f, 0x85], // bright black
    [0xd2, 0x0f, 0x39],
    [0x40, 0xa0, 0x2b],
    [0xdf, 0x8e, 0x1d],
    [0x1e, 0x66, 0xf5],
    [0xea, 0x76, 0xcb],
    [0x17, 0x92, 0x99],
    [0xbc, 0xc0, 0xcc], // bright white
];

const DARK: [[u8; 3]; 16] = [
    [0, 0, 0],
    [205, 49, 49],
    [13, 188, 121],
    [229, 229, 16],
    [36, 114, 200],
    [188, 63, 188],
    [17, 168, 205],
    [229, 229, 229],
    [102, 102, 102],
    [241, 76, 76],
    [35, 209, 139],
    [245, 245, 67],
    [59, 142, 234],
    [214, 112, 214],
    [41, 184, 219],
    [255, 255, 255],
];

pub fn ansi_rgb(index: u8, bold: bool, light_surface: bool) -> [u8; 3] {
    let table = if light_surface { &LIGHT } else { &DARK };
    palette_index(table, index, bold)
}

/// 16-color palette for a terminal theme preset. Each preset has its own
/// colors so Dark+, Monokai, and Solarized do not share one table.
pub fn palette_for_preset(preset: &str) -> [[u8; 3]; 16] {
    match preset {
        "default" | "paiku-soft" => LIGHT,
        "light-plus" => LIGHT_PLUS,
        "quiet-light" => QUIET_LIGHT,
        "solarized-dark" => SOLARIZED_DARK,
        "monokai" => MONOKAI,
        "dark-plus" => DARK,
        _ => DARK,
    }
}

pub fn palette_index(table: &[[u8; 3]; 16], index: u8, bold: bool) -> [u8; 3] {
    let idx = if bold && index < 8 { index + 8 } else { index };
    table
        .get(idx as usize)
        .copied()
        .unwrap_or([200, 200, 200])
}

/// VS Code Light+.
const LIGHT_PLUS: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00],
    [0xcd, 0x31, 0x31],
    [0x00, 0xbc, 0x00],
    [0x94, 0x98, 0x00],
    [0x04, 0x51, 0xa5],
    [0xbc, 0x05, 0xbc],
    [0x05, 0x98, 0xbc],
    [0x55, 0x55, 0x55],
    [0x66, 0x66, 0x66],
    [0xcd, 0x31, 0x31],
    [0x14, 0xce, 0x14],
    [0xb5, 0xba, 0x00],
    [0x04, 0x51, 0xa5],
    [0xbc, 0x05, 0xbc],
    [0x05, 0x98, 0xbc],
    [0xa5, 0xa5, 0xa5],
];

/// Quiet Light — same roles as Light+, on a warm page.
const QUIET_LIGHT: [[u8; 3]; 16] = [
    [0x33, 0x33, 0x33],
    [0xc4, 0x26, 0x26],
    [0x2e, 0x7d, 0x32],
    [0x8a, 0x6d, 0x00],
    [0x4b, 0x69, 0xc6],
    [0xa3, 0x15, 0x7a],
    [0x0e, 0x7c, 0x86],
    [0x5c, 0x56, 0x4e],
    [0x6a, 0x6a, 0x6a],
    [0xd3, 0x3d, 0x3d],
    [0x3c, 0x9a, 0x40],
    [0xa6, 0x84, 0x00],
    [0x3d, 0x5a, 0xb5],
    [0xb5, 0x2e, 0x8c],
    [0x1a, 0x8f, 0x99],
    [0x7a, 0x74, 0x6a],
];

/// Solarized Dark.
const SOLARIZED_DARK: [[u8; 3]; 16] = [
    [0x07, 0x36, 0x42],
    [0xdc, 0x32, 0x2f],
    [0x85, 0x99, 0x00],
    [0xb5, 0x89, 0x00],
    [0x26, 0x8b, 0xd2],
    [0xd3, 0x36, 0x82],
    [0x2a, 0xa1, 0x98],
    [0xee, 0xe8, 0xd5],
    [0x00, 0x2b, 0x36],
    [0xcb, 0x4b, 0x16],
    [0x58, 0x6e, 0x75],
    [0x65, 0x7b, 0x83],
    [0x83, 0x94, 0x96],
    [0x6c, 0x71, 0xc4],
    [0x93, 0xa1, 0xa1],
    [0xfd, 0xf6, 0xe3],
];

/// Monokai.
const MONOKAI: [[u8; 3]; 16] = [
    [0x27, 0x28, 0x22],
    [0xf9, 0x26, 0x72],
    [0xa6, 0xe2, 0x2e],
    [0xf4, 0xbf, 0x75],
    [0x66, 0xd9, 0xef],
    [0xae, 0x81, 0xff],
    [0xa1, 0xef, 0xe4],
    [0xf8, 0xf8, 0xf2],
    [0x75, 0x71, 0x5e],
    [0xf9, 0x26, 0x72],
    [0xa6, 0xe2, 0x2e],
    [0xf4, 0xbf, 0x75],
    [0x66, 0xd9, 0xef],
    [0xae, 0x81, 0xff],
    [0xa1, 0xef, 0xe4],
    [0xf9, 0xf8, 0xf5],
];

/// Relative luminance. Light terminal backgrounds pick the Latte ANSI map.
pub fn is_light_surface(rgb: [u8; 3]) -> bool {
    fn lin(c: u8) -> f64 {
        let s = c as f64 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    let y = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
    y >= 0.55
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_ansi_white_is_readable_on_white() {
        assert_eq!(ansi_rgb(7, false, true), [0xac, 0xb0, 0xbe]);
        assert_eq!(ansi_rgb(15, false, true), [0xbc, 0xc0, 0xcc]);
        assert_eq!(ansi_rgb(7, true, true), [0xbc, 0xc0, 0xcc]);
        assert_ne!(ansi_rgb(7, false, true), [255, 255, 255]);
        assert_ne!(ansi_rgb(15, false, true), [255, 255, 255]);
    }

    #[test]
    fn each_dark_preset_has_its_own_palette() {
        let dark = palette_for_preset("dark-plus");
        let mono = palette_for_preset("monokai");
        let solar = palette_for_preset("solarized-dark");
        assert_ne!(dark[2], mono[2]);
        assert_ne!(dark[0], solar[0]);
        assert_eq!(palette_for_preset("paiku-soft")[7], [0xac, 0xb0, 0xbe]);
        assert_ne!(palette_for_preset("light-plus")[7], dark[7]);
    }

    #[test]
    fn dark_ansi_keeps_the_dark_surface_table() {
        assert_eq!(ansi_rgb(7, false, false), [229, 229, 229]);
        assert_eq!(ansi_rgb(15, false, false), [255, 255, 255]);
        assert_eq!(ansi_rgb(0, false, false), [0, 0, 0]);
    }

    #[test]
    fn luminance_splits_white_from_charcoal() {
        assert!(is_light_surface([255, 255, 255]));
        assert!(is_light_surface([0xef, 0xf1, 0xf5]));
        assert!(!is_light_surface([0x1f, 0x24, 0x2e]));
        assert!(!is_light_surface([0x1e, 0x1e, 0x1e]));
        assert!(!is_light_surface([0x00, 0x2b, 0x36]));
        assert!(!is_light_surface([0x27, 0x28, 0x22]));
    }
}
