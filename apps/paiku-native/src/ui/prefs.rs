//! Preferences panel — Appearance + Agents & Security (modal UX parity 2026-12-14).
//! Theme / clipboard / auto-resume use `NSPopUpButton` selects (not free-text fields).
//! Reset defaults only resets form fields; Save still persists.

use crate::ui::actions::wire_button;
use crate::ui::fonts::{ui_font, ui_font_bold};
use crate::ui::theme::Rgb;
use crate::ui::tokens;
use crate::ui::widgets::{label, paint_card, paint_cream, paint_rgb, rounded_button};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSButton, NSPopUpButton, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use paiku_host::terminal_prefs::{self, TerminalPrefs};

/// Display label → stored theme id (same catalog as desktop `THEME_PRESETS`).
const THEME_OPTIONS: &[(&str, &str)] = &[
    ("Paiku Soft", "paiku-soft"),
    ("Light+", "light-plus"),
    ("Quiet Light", "quiet-light"),
    ("Dark+", "dark-plus"),
    ("Solarized Dark", "solarized-dark"),
    ("Monokai", "monokai"),
];

const CLIPBOARD_OPTIONS: &[(&str, &str)] = &[
    ("Ask", "ask"),
    ("Allow", "allow"),
    ("Deny", "deny"),
];

const BOOL_OPTIONS: &[(&str, &str)] = &[("On", "true"), ("Off", "false")];

const PANEL_W: f64 = 560.0;
/// Packed to content: footer + sections + snug top pad under the title bar (no empty band above Appearance).
const PANEL_H: f64 = 428.0;
/// Close left of Save; same width, 10pt gap.
const PREFS_BTN_W: f64 = 80.0;
const PREFS_SAVE_X: f64 = PANEL_W - tokens::SPACE_4 - PREFS_BTN_W;
const PREFS_CLOSE_X: f64 = PREFS_SAVE_X - 10.0 - PREFS_BTN_W;

pub const AUTO_RESUME_HELPER: &str =
    "On launch, resume agent sessions in Terminal tabs when capture is available";
pub const CLIPBOARD_HELPER: &str = "Prompt before agents read or write the clipboard";

pub struct PrefsController {
    window: Retained<NSWindow>,
    workbench_popup: Retained<NSPopUpButton>,
    editor_popup: Retained<NSPopUpButton>,
    terminal_popup: Retained<NSPopUpButton>,
    workbench_font_popup: Retained<NSPopUpButton>,
    editor_font_popup: Retained<NSPopUpButton>,
    terminal_font_popup: Retained<NSPopUpButton>,
    clipboard_popup: Retained<NSPopUpButton>,
    auto_resume_popup: Retained<NSPopUpButton>,
    btn_reset: Retained<NSButton>,
    btn_save: Retained<NSButton>,
    btn_close: Retained<NSButton>,
}

fn popup(
    mtm: MainThreadMarker,
    frame: NSRect,
    options: &[(&str, &str)],
) -> Retained<NSPopUpButton> {
    let btn = unsafe {
        let b = NSPopUpButton::alloc(mtm);
        let b: Retained<NSPopUpButton> = msg_send![b, initWithFrame: frame pullsDown: false];
        b
    };
    unsafe {
        btn.removeAllItems();
        for (label, _id) in options {
            btn.addItemWithTitle(&NSString::from_str(label));
        }
    }
    btn
}

fn select_by_id(popup: &NSPopUpButton, options: &[(&str, &str)], id: &str) {
    let normalized = if id == "default" { "paiku-soft" } else { id };
    let label = options
        .iter()
        .find(|(_, opt_id)| *opt_id == normalized)
        .map(|(l, _)| *l)
        .unwrap_or(options[0].0);
    unsafe {
        popup.selectItemWithTitle(&NSString::from_str(label));
    }
}

fn font_popup(
    mtm: MainThreadMarker,
    frame: NSRect,
    min: u32,
    max: u32,
) -> Retained<NSPopUpButton> {
    let btn = unsafe {
        let b = NSPopUpButton::alloc(mtm);
        let b: Retained<NSPopUpButton> = msg_send![b, initWithFrame: frame pullsDown: false];
        b
    };
    unsafe {
        btn.removeAllItems();
        for size in min..=max {
            btn.addItemWithTitle(&NSString::from_str(&format!("{size} px")));
        }
    }
    btn
}

fn select_font(popup: &NSPopUpButton, size: u32, min: u32, max: u32) {
    let n = size.clamp(min, max);
    unsafe {
        popup.selectItemWithTitle(&NSString::from_str(&format!("{n} px")));
    }
}

fn selected_font(popup: &NSPopUpButton, fallback: u32) -> u32 {
    unsafe { popup.titleOfSelectedItem() }
        .and_then(|s| {
            s.to_string()
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
        })
        .unwrap_or(fallback)
}

fn selected_id(popup: &NSPopUpButton, options: &[(&str, &str)]) -> String {
    let title = unsafe { popup.titleOfSelectedItem() }
        .map(|s| s.to_string())
        .unwrap_or_default();
    options
        .iter()
        .find(|(label, _)| *label == title)
        .map(|(_, id)| (*id).to_string())
        .unwrap_or_else(|| options[0].1.to_string())
}

fn surface_low() -> Rgb {
    Rgb {
        r: 0xF7 as f64 / 255.0,
        g: 0xF3 as f64 / 255.0,
        b: 0xF2 as f64 / 255.0,
    }
}

fn outline() -> Rgb {
    // `#C7C6CA` outline-variant
    Rgb {
        r: 0xC7 as f64 / 255.0,
        g: 0xC6 as f64 / 255.0,
        b: 0xCA as f64 / 255.0,
    }
}

fn muted_label(mtm: MainThreadMarker, text: &str, frame: NSRect) -> Retained<objc2_app_kit::NSTextField> {
    let f = label(mtm, text, frame);
    f.setFont(Some(&ui_font(tokens::font_small())));
    f.setTextColor(Some(&objc2_app_kit::NSColor::colorWithCalibratedRed_green_blue_alpha(
        tokens::INK_R,
        tokens::INK_G,
        tokens::INK_B,
        0.62,
    )));
    f
}

fn section_title(mtm: MainThreadMarker, text: &str, frame: NSRect) -> Retained<objc2_app_kit::NSTextField> {
    let f = label(mtm, text, frame);
    f.setFont(Some(&ui_font_bold(tokens::font_ui())));
    f
}

impl PrefsController {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(PANEL_W, PANEL_H));
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let window = unsafe {
            let w = NSWindow::alloc(mtm);
            let w: Retained<NSWindow> = msg_send![
                w,
                initWithContentRect: frame,
                styleMask: style,
                backing: 2usize,
                defer: false
            ];
            w.setTitle(&NSString::from_str("Preferences"));
            // Created at launch — stay hidden until show() (avoids early CG "Preferences" window).
            w.orderOut(None);
            w
        };
        let content = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![v, initWithFrame: frame];
            paint_cream(&v);
            window.setContentView(Some(&v));
            v
        };

        let pad = tokens::SPACE_4;
        let field_h = tokens::CHROME_BTN_H;
        let label_col_w = 108.0;
        let font_w = 88.0;
        let theme_x = pad + 12.0 + label_col_w;
        let theme_w = PANEL_W - pad * 2.0 - 24.0 - label_col_w - font_w - 12.0;
        let font_x = theme_x + theme_w + 12.0;

        // Footer bar
        let footer_h = 48.0;
        let footer = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(PANEL_W, footer_h))
            ];
            v
        };
        paint_rgb(&footer, surface_low());
        let footer_rule = crate::ui::widgets::hairline(
            mtm,
            NSRect::new(NSPoint::new(0.0, footer_h - 1.0), NSSize::new(PANEL_W, 1.0)),
            outline(),
        );

        let btn_reset = rounded_button(
            mtm,
            "Reset defaults",
            NSRect::new(
                NSPoint::new(pad, 10.0),
                NSSize::new(120.0, tokens::CHROME_BTN_H),
            ),
        );
        let btn_close = rounded_button(
            mtm,
            "Close",
            NSRect::new(
                NSPoint::new(PREFS_CLOSE_X, 10.0),
                NSSize::new(PREFS_BTN_W, tokens::CHROME_BTN_H),
            ),
        );
        let btn_save = rounded_button(
            mtm,
            "Save",
            NSRect::new(
                NSPoint::new(PREFS_SAVE_X, 10.0),
                NSSize::new(PREFS_BTN_W, tokens::CHROME_BTN_H),
            ),
        );

        // Appearance section (bottom-up y)
        let agents_card_h = 118.0;
        let appearance_card_h = 3.0 * 44.0;
        let body_bottom = footer_h + tokens::SPACE_4;
        let agents_y = body_bottom;
        let appearance_y = agents_y + agents_card_h + 56.0;

        let appearance_title = section_title(
            mtm,
            "Appearance",
            NSRect::new(
                NSPoint::new(pad, appearance_y + appearance_card_h + 22.0),
                NSSize::new(200.0, 18.0),
            ),
        );
        let appearance_sub = muted_label(
            mtm,
            "Choose a preset for each layer",
            NSRect::new(
                NSPoint::new(pad, appearance_y + appearance_card_h + 4.0),
                NSSize::new(400.0, 16.0),
            ),
        );

        let appearance_card = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(
                    NSPoint::new(pad, appearance_y),
                    NSSize::new(PANEL_W - pad * 2.0, appearance_card_h)
                )
            ];
            v
        };
        paint_card(&appearance_card, surface_low(), outline(), 10.0);

        let row_h = 44.0;
        let workbench_popup = popup(
            mtm,
            NSRect::new(
                NSPoint::new(theme_x - pad, row_h * 2.0 + 8.0),
                NSSize::new(theme_w, field_h),
            ),
            THEME_OPTIONS,
        );
        let workbench_font_popup = font_popup(
            mtm,
            NSRect::new(
                NSPoint::new(font_x - pad, row_h * 2.0 + 8.0),
                NSSize::new(font_w, field_h),
            ),
            terminal_prefs::MIN_WORKBENCH_FONT_SIZE,
            terminal_prefs::MAX_WORKBENCH_FONT_SIZE,
        );
        let wb_label = label(
            mtm,
            "Workbench",
            NSRect::new(
                NSPoint::new(12.0, row_h * 2.0 + 12.0),
                NSSize::new(label_col_w, 18.0),
            ),
        );

        let editor_popup = popup(
            mtm,
            NSRect::new(
                NSPoint::new(theme_x - pad, row_h + 8.0),
                NSSize::new(theme_w, field_h),
            ),
            THEME_OPTIONS,
        );
        let editor_font_popup = font_popup(
            mtm,
            NSRect::new(
                NSPoint::new(font_x - pad, row_h + 8.0),
                NSSize::new(font_w, field_h),
            ),
            terminal_prefs::MIN_EDITOR_FONT_SIZE,
            terminal_prefs::MAX_EDITOR_FONT_SIZE,
        );
        let ed_label = label(
            mtm,
            "Editor",
            NSRect::new(
                NSPoint::new(12.0, row_h + 12.0),
                NSSize::new(label_col_w, 18.0),
            ),
        );

        let terminal_popup = popup(
            mtm,
            NSRect::new(NSPoint::new(theme_x - pad, 8.0), NSSize::new(theme_w, field_h)),
            THEME_OPTIONS,
        );
        let terminal_font_popup = font_popup(
            mtm,
            NSRect::new(NSPoint::new(font_x - pad, 8.0), NSSize::new(font_w, field_h)),
            terminal_prefs::MIN_FONT_SIZE,
            terminal_prefs::MAX_FONT_SIZE,
        );
        let term_label = label(
            mtm,
            "Terminal",
            NSRect::new(NSPoint::new(12.0, 12.0), NSSize::new(label_col_w, 18.0)),
        );

        // Dividers inside appearance card
        let div1 = crate::ui::widgets::hairline(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, row_h * 2.0),
                NSSize::new(PANEL_W - pad * 2.0, 1.0),
            ),
            outline(),
        );
        let div2 = crate::ui::widgets::hairline(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, row_h),
                NSSize::new(PANEL_W - pad * 2.0, 1.0),
            ),
            outline(),
        );

        let agents_title = section_title(
            mtm,
            "Agents & Security",
            NSRect::new(
                NSPoint::new(pad, agents_y + agents_card_h + 8.0),
                NSSize::new(240.0, 18.0),
            ),
        );

        let agents_card = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(
                    NSPoint::new(pad, agents_y),
                    NSSize::new(PANEL_W - pad * 2.0, agents_card_h)
                )
            ];
            v
        };
        paint_card(&agents_card, surface_low(), outline(), 10.0);

        let clip_title = label(
            mtm,
            "Clipboard access",
            NSRect::new(NSPoint::new(12.0, 78.0), NSSize::new(220.0, 18.0)),
        );
        let clip_help = muted_label(
            mtm,
            CLIPBOARD_HELPER,
            NSRect::new(NSPoint::new(12.0, 58.0), NSSize::new(300.0, 16.0)),
        );
        let clipboard_popup = popup(
            mtm,
            NSRect::new(
                NSPoint::new(PANEL_W - pad * 2.0 - 140.0, 64.0),
                NSSize::new(128.0, field_h),
            ),
            CLIPBOARD_OPTIONS,
        );

        let agents_div = crate::ui::widgets::hairline(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 52.0),
                NSSize::new(PANEL_W - pad * 2.0, 1.0),
            ),
            outline(),
        );

        let resume_title = label(
            mtm,
            "Auto-resume agents",
            NSRect::new(NSPoint::new(12.0, 28.0), NSSize::new(220.0, 18.0)),
        );
        let resume_help = muted_label(
            mtm,
            AUTO_RESUME_HELPER,
            NSRect::new(NSPoint::new(12.0, 8.0), NSSize::new(360.0, 16.0)),
        );
        let auto_resume_popup = popup(
            mtm,
            NSRect::new(
                NSPoint::new(PANEL_W - pad * 2.0 - 140.0, 14.0),
                NSSize::new(128.0, field_h),
            ),
            BOOL_OPTIONS,
        );

        unsafe {
            appearance_card.addSubview(&wb_label);
            appearance_card.addSubview(&workbench_popup);
            appearance_card.addSubview(&workbench_font_popup);
            appearance_card.addSubview(&ed_label);
            appearance_card.addSubview(&editor_popup);
            appearance_card.addSubview(&editor_font_popup);
            appearance_card.addSubview(&term_label);
            appearance_card.addSubview(&terminal_popup);
            appearance_card.addSubview(&terminal_font_popup);
            appearance_card.addSubview(&div1);
            appearance_card.addSubview(&div2);

            agents_card.addSubview(&clip_title);
            agents_card.addSubview(&clip_help);
            agents_card.addSubview(&clipboard_popup);
            agents_card.addSubview(&agents_div);
            agents_card.addSubview(&resume_title);
            agents_card.addSubview(&resume_help);
            agents_card.addSubview(&auto_resume_popup);

            footer.addSubview(&footer_rule);
            footer.addSubview(&btn_reset);
            footer.addSubview(&btn_close);
            footer.addSubview(&btn_save);

            content.addSubview(&appearance_title);
            content.addSubview(&appearance_sub);
            content.addSubview(&appearance_card);
            content.addSubview(&agents_title);
            content.addSubview(&agents_card);
            content.addSubview(&footer);
        }

        Self {
            window,
            workbench_popup,
            editor_popup,
            terminal_popup,
            workbench_font_popup,
            editor_font_popup,
            terminal_font_popup,
            clipboard_popup,
            auto_resume_popup,
            btn_reset,
            btn_save,
            btn_close,
        }
    }

    pub fn wire_actions(&self, target: &AnyObject) {
        wire_button(&self.btn_save, target, sel!(prefsSave:));
        wire_button(&self.btn_close, target, sel!(prefsClose:));
        wire_button(&self.btn_reset, target, sel!(prefsResetDefaults:));
    }

    pub fn show(&self, prefs: &TerminalPrefs, auto_resume: bool) {
        self.apply_form(prefs, auto_resume);
        unsafe {
            self.window.center();
            self.window.makeKeyAndOrderFront(None);
        }
    }

    /// FR10: reset form fields to product defaults; caller still hits Save to persist.
    pub fn reset_to_defaults(&self) {
        let defaults = terminal_prefs::default_prefs();
        self.apply_form(&defaults, true);
    }

    fn apply_form(&self, prefs: &TerminalPrefs, auto_resume: bool) {
        select_by_id(
            &self.workbench_popup,
            THEME_OPTIONS,
            &prefs.workbench_theme_id,
        );
        select_by_id(&self.editor_popup, THEME_OPTIONS, &prefs.editor_theme_id);
        select_by_id(&self.terminal_popup, THEME_OPTIONS, &prefs.theme.preset);
        select_font(
            &self.workbench_font_popup,
            prefs.workbench_font_size,
            terminal_prefs::MIN_WORKBENCH_FONT_SIZE,
            terminal_prefs::MAX_WORKBENCH_FONT_SIZE,
        );
        select_font(
            &self.editor_font_popup,
            prefs.editor_font_size,
            terminal_prefs::MIN_EDITOR_FONT_SIZE,
            terminal_prefs::MAX_EDITOR_FONT_SIZE,
        );
        select_font(
            &self.terminal_font_popup,
            prefs.theme.font_size,
            terminal_prefs::MIN_FONT_SIZE,
            terminal_prefs::MAX_FONT_SIZE,
        );
        select_by_id(
            &self.clipboard_popup,
            CLIPBOARD_OPTIONS,
            &prefs.clipboard_access,
        );
        select_by_id(
            &self.auto_resume_popup,
            BOOL_OPTIONS,
            if auto_resume { "true" } else { "false" },
        );
    }

    pub fn hide(&self) {
        unsafe {
            self.window.orderOut(None);
        }
    }

    pub fn read_auto_resume(&self) -> bool {
        selected_id(&self.auto_resume_popup, BOOL_OPTIONS) == "true"
    }

    pub fn save_prefs(&self) -> Result<TerminalPrefs, String> {
        let mut prefs = terminal_prefs::load_prefs();
        prefs.workbench_theme_id = selected_id(&self.workbench_popup, THEME_OPTIONS);
        prefs.editor_theme_id = selected_id(&self.editor_popup, THEME_OPTIONS);
        prefs.workbench_font_size = terminal_prefs::clamp_workbench_font_size(selected_font(
            &self.workbench_font_popup,
            prefs.workbench_font_size,
        ));
        prefs.editor_font_size = terminal_prefs::clamp_editor_font_size(selected_font(
            &self.editor_font_popup,
            prefs.editor_font_size,
        ));
        prefs.theme.font_size = selected_font(&self.terminal_font_popup, prefs.theme.font_size)
            .clamp(terminal_prefs::MIN_FONT_SIZE, terminal_prefs::MAX_FONT_SIZE);
        let terminal = selected_id(&self.terminal_popup, THEME_OPTIONS);
        prefs.theme = terminal_prefs::apply_terminal_preset(&prefs.theme, &terminal);
        prefs.clipboard_access =
            terminal_prefs::normalize_clipboard_access(&selected_id(
                &self.clipboard_popup,
                CLIPBOARD_OPTIONS,
            ));
        terminal_prefs::save_prefs(&prefs)?;
        Ok(prefs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_button_is_left_of_save() {
        assert!(PREFS_CLOSE_X + PREFS_BTN_W <= PREFS_SAVE_X);
        assert!(PREFS_CLOSE_X < PREFS_SAVE_X);
    }

    #[test]
    fn auto_resume_helper_is_truthful_and_neutral() {
        assert!(!AUTO_RESUME_HELPER.to_lowercase().contains("mcp"));
        assert!(!AUTO_RESUME_HELPER.contains("Claude"));
        assert!(AUTO_RESUME_HELPER.to_lowercase().contains("agent"));
        assert!(AUTO_RESUME_HELPER.to_lowercase().contains("terminal"));
    }

    #[test]
    fn reset_defaults_keys_match_product_defaults() {
        let d = terminal_prefs::default_prefs();
        assert_eq!(d.workbench_theme_id, "paiku-soft");
        assert_eq!(d.editor_theme_id, "paiku-soft");
        assert_eq!(d.theme.preset, "paiku-soft");
        assert_eq!(d.workbench_font_size, 13);
        assert_eq!(d.editor_font_size, 14);
        assert_eq!(d.clipboard_access, "ask");
        // Terminal font size comes from the paiku-soft preset (15).
        assert_eq!(d.theme.font_size, 15);
    }
}
