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
    let idx = if bold && index < 8 { index + 8 } else { index };
    table
        .get(idx as usize)
        .copied()
        .unwrap_or([200, 200, 200])
}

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
