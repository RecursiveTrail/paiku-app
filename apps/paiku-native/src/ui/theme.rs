//! VS Code–style workbench / editor theme presets (parity with desktop `themePresets.ts`).

use objc2::rc::Retained;
use objc2_app_kit::NSColor;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub fn from_hex(hex: &str) -> Option<Self> {
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some(Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
        })
    }

    pub fn ns_color(self) -> Retained<NSColor> {
        NSColor::colorWithCalibratedRed_green_blue_alpha(self.r, self.g, self.b, 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WorkbenchTokens {
    pub canvas: Rgb,
    pub surface: Rgb,
    pub surface_low: Rgb,
    pub surface_high: Rgb,
    pub surface_highest: Rgb,
    pub lowest: Rgb,
    pub ink: Rgb,
    pub ink_muted: Rgb,
    pub outline: Rgb,
    pub accent: Rgb,
    pub code_accent: Rgb,
    pub primary: Rgb,
    /// Paiku Soft uses the authored `#C7C6CA` hairline. Other presets blend.
    pub explicit_outline: bool,
}

impl WorkbenchTokens {
    /// Subtle line for splitters / chrome edges.
    pub fn outline_or_line(self) -> Rgb {
        if self.explicit_outline {
            self.outline
        } else {
            Rgb {
                r: (self.ink.r * 0.35 + self.surface.r * 0.65).clamp(0.0, 1.0),
                g: (self.ink.g * 0.35 + self.surface.g * 0.65).clamp(0.0, 1.0),
                b: (self.ink.b * 0.35 + self.surface.b * 0.65).clamp(0.0, 1.0),
            }
        }
    }
}

pub fn is_dark_preset(id: &str) -> bool {
    matches!(id, "dark-plus" | "solarized-dark" | "monokai")
}

/// Terminal pane colors from the saved theme. Paiku Soft / `default` are light
/// (`is_dark` false) and use the theme's own colors — never the charcoal override.
pub fn effective_terminal_colors(
    terminal: &paiku_host::terminal_prefs::TerminalTheme,
) -> (String, String, String, bool) {
    let preset = if terminal.preset == "default" {
        "paiku-soft"
    } else {
        terminal.preset.as_str()
    };
    let dark = if preset == "paiku-soft" {
        false
    } else {
        is_dark_preset(preset)
    };
    (
        terminal.background.clone(),
        terminal.foreground.clone(),
        terminal.cursor.clone(),
        dark,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct EditorTokens {
    pub background: Rgb,
    pub foreground: Rgb,
    pub border: Rgb,
    pub muted: Rgb,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub id: &'static str,
    pub workbench: WorkbenchTokens,
    pub editor: EditorTokens,
}

fn rgb(hex: &str) -> Rgb {
    Rgb::from_hex(hex).unwrap_or(Rgb {
        r: 0.2,
        g: 0.2,
        b: 0.2,
    })
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    Rgb {
        r: (a.r * (1.0 - t) + b.r * t).clamp(0.0, 1.0),
        g: (a.g * (1.0 - t) + b.g * t).clamp(0.0, 1.0),
        b: (a.b * (1.0 - t) + b.b * t).clamp(0.0, 1.0),
    }
}

/// One step from `surface` toward `ink`. Used for unselected file tabs.
pub fn step_toward(surface: Rgb, ink: Rgb, t: f64) -> Rgb {
    mix(surface, ink, t)
}

/// Unselected file-tab fill: one step off the editor surface, toward its foreground.
pub fn editor_tab_idle(background: Rgb, foreground: Rgb) -> Rgb {
    step_toward(background, foreground, 0.12)
}

/// Hover fill for an unselected file tab.
pub fn editor_tab_hover(background: Rgb, foreground: Rgb) -> Rgb {
    step_toward(background, foreground, 0.20)
}

fn wb(
    canvas: &str,
    surface: &str,
    ink: &str,
    ink_muted: &str,
    primary: &str,
) -> WorkbenchTokens {
    let canvas = rgb(canvas);
    let surface = rgb(surface);
    let ink = rgb(ink);
    let primary = rgb(primary);
    WorkbenchTokens {
        canvas,
        surface,
        surface_low: surface,
        surface_high: mix(surface, ink, 0.08),
        surface_highest: mix(surface, ink, 0.14),
        lowest: canvas,
        ink,
        ink_muted: rgb(ink_muted),
        outline: mix(surface, ink, 0.35),
        accent: primary,
        code_accent: rgb("#A31515"),
        primary,
        explicit_outline: false,
    }
}

fn paiku_soft_workbench() -> WorkbenchTokens {
    WorkbenchTokens {
        canvas: rgb("#FDF8F8"),
        surface: rgb("#F1EDEC"),
        surface_low: rgb("#F7F3F2"),
        surface_high: rgb("#EBE7E7"),
        surface_highest: rgb("#E5E2E1"),
        lowest: rgb("#FFFFFF"),
        ink: rgb("#1C1B1B"),
        ink_muted: rgb("#46464A"),
        outline: rgb("#C7C6CA"),
        accent: rgb("#0051D5"),
        code_accent: rgb("#AE3022"),
        primary: rgb("#0051D5"),
        explicit_outline: true,
    }
}

fn ed(background: &str, foreground: &str, border: &str, muted: &str) -> EditorTokens {
    EditorTokens {
        background: rgb(background),
        foreground: rgb(foreground),
        border: rgb(border),
        muted: rgb(muted),
    }
}

fn build_presets() -> Vec<ThemePreset> {
    vec![
        ThemePreset {
            id: "paiku-soft",
            workbench: paiku_soft_workbench(),
            editor: ed("#FFFFFF", "#1C1B1B", "#C7C6CA", "#46464A"),
        },
        ThemePreset {
            id: "light-plus",
            workbench: wb("#f3f3f3", "#ffffff", "#333333", "#6c6c6c", "#005fb8"),
            editor: ed("#ffffff", "#000000", "#e5e5e5", "#6c6c6c"),
        },
        ThemePreset {
            id: "quiet-light",
            workbench: wb("#f5f2e9", "#f5f2e9", "#333333", "#6a6a6a", "#4b69c6"),
            editor: ed("#f5f2e9", "#333333", "#ddd6c4", "#6a6a6a"),
        },
        ThemePreset {
            id: "dark-plus",
            workbench: wb("#1e1e1e", "#252526", "#cccccc", "#9d9d9d", "#0e639c"),
            editor: ed("#1e1e1e", "#d4d4d4", "#3c3c3c", "#858585"),
        },
        ThemePreset {
            id: "solarized-dark",
            workbench: wb("#002b36", "#073642", "#839496", "#657b83", "#268bd2"),
            editor: ed("#002b36", "#839496", "#094352", "#657b83"),
        },
        ThemePreset {
            id: "monokai",
            workbench: wb("#272822", "#1e1f1c", "#f8f8f2", "#a6a69a", "#a6e22e"),
            editor: ed("#272822", "#f8f8f2", "#49483e", "#75715e"),
        },
    ]
}

fn presets() -> &'static [ThemePreset] {
    static PRESETS: OnceLock<Vec<ThemePreset>> = OnceLock::new();
    PRESETS.get_or_init(build_presets).as_slice()
}

pub fn get_preset(id: &str) -> &'static ThemePreset {
    let normalized = if id == "default" { "paiku-soft" } else { id };
    presets()
        .iter()
        .find(|p| p.id == normalized)
        .unwrap_or(&presets()[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cover_desktop_ids() {
        for id in [
            "paiku-soft",
            "light-plus",
            "quiet-light",
            "dark-plus",
            "solarized-dark",
            "monokai",
        ] {
            assert_eq!(get_preset(id).id, id);
        }
    }

    #[test]
    fn hex_parse() {
        let c = Rgb::from_hex("#ff8800").unwrap();
        assert!((c.r - 1.0).abs() < 0.01);
        assert!((c.g - 0x88 as f64 / 255.0).abs() < 0.01);
    }

    fn assert_hex(c: Rgb, hex: &str) {
        let e = Rgb::from_hex(hex).unwrap();
        assert!(
            (c.r - e.r).abs() < 0.004 && (c.g - e.g).abs() < 0.004 && (c.b - e.b).abs() < 0.004,
            "expected {hex}"
        );
    }

    #[test]
    fn paiku_soft_terminal_is_light_not_charcoal() {
        let soft = paiku_host::terminal_prefs::preset_theme("paiku-soft").unwrap();
        let (bg, fg, cursor, dark) = effective_terminal_colors(&soft);
        assert_eq!(bg, "#FFFFFF");
        assert_eq!(fg, "#1C1B1B");
        assert_eq!(cursor, "#0051D5");
        assert!(!dark);
        assert_ne!(bg, "#1F242E");
        let alias = paiku_host::terminal_prefs::preset_theme("default").unwrap();
        let (bg, _, _, dark) = effective_terminal_colors(&alias);
        assert_eq!(bg, "#FFFFFF");
        assert!(!dark);
    }

    #[test]
    fn dark_presets_keep_their_backgrounds() {
        for (id, bg_hex) in [
            ("dark-plus", "#1e1e1e"),
            ("solarized-dark", "#002b36"),
            ("monokai", "#272822"),
        ] {
            let theme = paiku_host::terminal_prefs::preset_theme(id).unwrap();
            let (bg, _, _, dark) = effective_terminal_colors(&theme);
            assert_eq!(bg, bg_hex, "{id}");
            assert!(dark, "{id}");
        }
    }

    #[test]
    fn edited_paiku_soft_is_not_replaced_by_charcoal() {
        let mut theme = paiku_host::terminal_prefs::preset_theme("paiku-soft").unwrap();
        theme.background = "#112233".into();
        let (bg, fg, _, dark) = effective_terminal_colors(&theme);
        assert_eq!(bg, "#112233");
        assert_eq!(fg, "#1C1B1B");
        assert!(!dark);
        assert_ne!(bg, "#1F242E");
    }

    #[test]
    fn dark_editor_file_tabs_stay_off_the_workbench() {
        let dark = get_preset("dark-plus").editor;
        let idle = editor_tab_idle(dark.background, dark.foreground);
        let hover = editor_tab_hover(dark.background, dark.foreground);
        assert!(idle.r < 0.45 && idle.g < 0.45 && idle.b < 0.45);
        assert!(idle.r > dark.background.r + 0.02);
        assert!(hover.r > idle.r);
        let soft_surface = get_preset("paiku-soft").workbench.surface;
        assert!((idle.r - soft_surface.r).abs() > 0.4);
        let light = get_preset("paiku-soft").editor;
        let light_idle = editor_tab_idle(light.background, light.foreground);
        assert!(light_idle.r < light.background.r);
        assert!(light_idle.r > 0.7);
    }

    #[test]
    fn paiku_soft_ramp_and_other_presets_keep_tokens() {
        let soft = get_preset("paiku-soft");
        assert_hex(soft.workbench.canvas, "#FDF8F8");
        assert_hex(soft.workbench.surface_low, "#F7F3F2");
        assert_hex(soft.workbench.surface, "#F1EDEC");
        assert_hex(soft.workbench.surface_high, "#EBE7E7");
        assert_hex(soft.workbench.surface_highest, "#E5E2E1");
        assert_hex(soft.workbench.lowest, "#FFFFFF");
        assert_hex(soft.workbench.ink, "#1C1B1B");
        assert_hex(soft.workbench.ink_muted, "#46464A");
        assert_hex(soft.workbench.outline, "#C7C6CA");
        assert_hex(soft.workbench.accent, "#0051D5");
        assert_hex(soft.workbench.code_accent, "#AE3022");
        assert_hex(soft.editor.background, "#FFFFFF");
        assert_hex(soft.editor.foreground, "#1C1B1B");
        assert_hex(get_preset("light-plus").workbench.canvas, "#f3f3f3");
        assert_hex(get_preset("light-plus").editor.background, "#ffffff");
        assert_hex(get_preset("quiet-light").workbench.canvas, "#f5f2e9");
        assert_hex(get_preset("dark-plus").workbench.canvas, "#1e1e1e");
        assert_hex(get_preset("dark-plus").editor.background, "#1e1e1e");
        assert_hex(get_preset("solarized-dark").workbench.canvas, "#002b36");
        assert_hex(get_preset("monokai").workbench.canvas, "#272822");
        assert_hex(get_preset("monokai").editor.foreground, "#f8f8f2");
    }
}
