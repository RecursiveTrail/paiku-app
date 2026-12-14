//! **File → Restore Previous Session…** (⌘⇧O) — session picker (2026-12-11; UX parity 2026-12-14).
//!
//! Floating AppKit panel: filter field, Esc/Enter via field-editor `doCommandBySelector:` + a
//! local key monitor, typed `makeFirstResponder`, `orderOut` until shown. Rows come from
//! `paiku_host::agent_sessions::list_picker_entries*`, loaded on a background thread
//! (`show_loading` → `set_entries`). Click / Enter / Restore Session launches; the AppDelegate
//! owns the tab + resume inject. User-visible copy is agent-agnostic.

use crate::ui::actions::wire_button;
use crate::ui::fonts::{mono_font, ui_font, ui_font_bold};
use crate::ui::theme::Rgb;
use crate::ui::tokens;
use crate::ui::widgets::{
    apply_symbol_icon, label, paint_card, paint_cream, primary_button, rounded_button,
};
use chrono::{DateTime, Utc};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSButton, NSColor, NSControl, NSControlTextEditingDelegate, NSEvent, NSEventMask,
    NSEventModifierFlags, NSPanel, NSScrollView, NSTextField, NSTextFieldDelegate, NSTextView,
    NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};
use paiku_host::agent_sessions::{format_relative_time, PickerEntry};
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

const PANEL_W: f64 = 672.0;
const PANEL_H: f64 = 480.0;
fn list_row_h() -> f64 {
    (64.0 * crate::ui::tokens::font_ui() / crate::ui::tokens::FONT_UI)
        .round()
        .max(64.0)
}
/// Search row + section label above the scroll list.
const LIST_TOP_PAD: f64 = 108.0;
const LIST_BOTTOM: f64 = 56.0;
const KEY_RETURN: u16 = 36;
const KEY_ESCAPE: u16 = 53;
const KEY_KEYPAD_ENTER: u16 = 76;
const KEY_DOWN: u16 = 125;
const KEY_UP: u16 = 126;

pub const EMPTY_INSTALLED: &str =
    "No sessions yet.\nRun an agent in a Paiku Terminal tab and it will show up here.";
pub const EMPTY_NOT_INSTALLED: &str = "No sessions yet.\nPaiku records sessions started in its Terminal tabs once session capture is on. Click “Enable session capture”, then run an agent in a Paiku tab.";
pub const EMPTY_NO_MATCH: &str = "No matching sessions found";
pub const LOADING: &str = "Loading sessions…";
pub const SECTION_LABEL: &str = "Previous sessions started in Paiku";
pub const FILTER_PLACEHOLDER: &str = "Filter previous sessions by title, prompt or folder…";
pub const ENABLE_CAPTURE_TITLE: &str = "Enable session capture";

/// Indices of `entries` matching every whitespace-separated term of `query`
/// (case-insensitive) in title, description or cwd. Empty query → all, in order.
pub fn filter_entries(entries: &[PickerEntry], query: &str) -> Vec<usize> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            if terms.is_empty() {
                return true;
            }
            let hay = format!("{}\n{}\n{}", e.title, e.description, e.cwd).to_lowercase();
            terms.iter().all(|t| hay.contains(t.as_str()))
        })
        .map(|(i, _)| i)
        .collect()
}

/// Secondary meta for tests / tooltips: `folder · 5 min ago[ · From agent history][ · transcript missing]`.
pub fn meta_line(entry: &PickerEntry, now: DateTime<Utc>) -> String {
    let mut parts = vec![entry.folder_label()];
    if let Some(seen) = entry.last_seen {
        parts.push(format_relative_time(seen, now));
    }
    if let Some(src) = entry.source.label() {
        parts.push(src.to_string());
    }
    if entry.transcript_missing {
        parts.push("transcript missing".into());
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

fn short_session_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn count_badge_text(n: usize) -> String {
    if n == 1 {
        "1 session".into()
    } else {
        format!("{n} sessions")
    }
}

fn subtitle_text(entry: &PickerEntry) -> String {
    if entry.description.is_empty() {
        if entry.transcript_missing {
            "No prompt yet · transcript missing".into()
        } else {
            "No prompt yet".into()
        }
    } else if entry.transcript_missing {
        format!("{} · transcript missing", entry.description)
    } else {
        entry.description.clone()
    }
}

fn muted() -> Retained<NSColor> {
    {
        NSColor::colorWithCalibratedRed_green_blue_alpha(
            tokens::INK_R,
            tokens::INK_G,
            tokens::INK_B,
            0.62,
        )
    }
}

fn single_line(field: &NSTextField) {
    unsafe {
        // NSLineBreakByTruncatingTail = 4 (NSUInteger).
        let _: () = msg_send![field, setLineBreakMode: 4usize];
        let _: () = msg_send![field, setUsesSingleLineMode: true];
    }
}

struct BridgeIvars {
    owner: Cell<Option<*mut SessionPickerController>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuSessionPickerBridge"]
    #[ivars = BridgeIvars]
    struct SessionPickerBridge;

    unsafe impl NSObjectProtocol for SessionPickerBridge {}

    unsafe impl NSControlTextEditingDelegate for SessionPickerBridge {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            if let Some(ptr) = self.ivars().owner.get() {
                unsafe { (*ptr).refilter() };
            }
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_text_view_do_command_by_selector(
            &self,
            _control: &NSControl,
            _text_view: &NSTextView,
            command_selector: Sel,
        ) -> Bool {
            let Some(ptr) = self.ivars().owner.get() else {
                return Bool::NO;
            };
            unsafe {
                if command_selector == sel!(insertNewline:)
                    || command_selector == sel!(insertNewlineIgnoringFieldEditor:)
                {
                    (*ptr).dispatch(sel!(sessionPickerConfirm:));
                    return Bool::YES;
                }
                if command_selector == sel!(cancelOperation:) {
                    (*ptr).dispatch(sel!(sessionPickerCancel:));
                    return Bool::YES;
                }
                if command_selector == sel!(moveDown:) {
                    (*ptr).move_selection(1);
                    return Bool::YES;
                }
                if command_selector == sel!(moveUp:) {
                    (*ptr).move_selection(-1);
                    return Bool::YES;
                }
            }
            Bool::NO
        }
    }

    unsafe impl NSTextFieldDelegate for SessionPickerBridge {}
);

impl SessionPickerBridge {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BridgeIvars {
            owner: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct SessionPickerController {
    panel: Retained<NSPanel>,
    search: Retained<NSTextField>,
    count_badge: Retained<NSTextField>,
    section: Retained<NSTextField>,
    empty: Retained<NSTextField>,
    list_host: Retained<NSView>,
    scroll: Retained<NSScrollView>,
    btn_open: Retained<NSButton>,
    btn_cancel: Retained<NSButton>,
    btn_enable: Retained<NSButton>,
    bridge: Retained<SessionPickerBridge>,
    entries: RefCell<Vec<PickerEntry>>,
    filtered: RefCell<Vec<usize>>,
    selected: Cell<usize>,
    loading: Cell<bool>,
    capture_installed: Cell<bool>,
    /// Bumped on every show; a background load for an older generation is dropped.
    generation: Cell<u64>,
    pending: RefCell<Option<PickerEntry>>,
    event_monitor: Cell<Option<*mut AnyObject>>,
    target: Cell<Option<*const AnyObject>>,
    mtm: MainThreadMarker,
}

impl SessionPickerController {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(PANEL_W, PANEL_H));
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let panel = unsafe {
            let w = NSPanel::alloc(mtm);
            let w: Retained<NSPanel> = msg_send![
                w,
                initWithContentRect: frame,
                styleMask: style,
                backing: 2usize,
                defer: false
            ];
            w.setTitle(&NSString::from_str("Restore Previous Session"));
            let _: () = msg_send![&*w, setFloatingPanel: true];
            let _: () = msg_send![&*w, setBecomesKeyOnlyIfNeeded: false];
            let _: () = msg_send![&*w, setHidesOnDeactivate: true];
            w.setReleasedWhenClosed(false);
            w
        };
        let content = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![v, initWithFrame: frame];
            paint_cream(&v);
            panel.setContentView(Some(&v));
            v
        };

        let badge_w = 96.0;
        let search = unsafe {
            let f = NSTextField::alloc(mtm);
            let f: Retained<NSTextField> = msg_send![
                f,
                initWithFrame: NSRect::new(
                    NSPoint::new(tokens::SPACE_4, PANEL_H - 52.0),
                    NSSize::new(PANEL_W - 2.0 * tokens::SPACE_4 - badge_w - tokens::SPACE_2, 28.0)
                )
            ];
            f.setPlaceholderString(Some(&NSString::from_str(FILTER_PLACEHOLDER)));
            f.setFont(Some(&ui_font(tokens::font_ui())));
            f
        };

        let count_badge = label(
            mtm,
            "0 sessions",
            NSRect::new(
                NSPoint::new(PANEL_W - tokens::SPACE_4 - badge_w, PANEL_H - 50.0),
                NSSize::new(badge_w, 22.0),
            ),
        );
        {
            count_badge.setFont(Some(&ui_font(tokens::font_small())));
            count_badge.setTextColor(Some(&muted()));
            count_badge.setAlignment(objc2_app_kit::NSTextAlignment::Right);
        }
        single_line(&count_badge);

        let section = label(
            mtm,
            SECTION_LABEL,
            NSRect::new(
                NSPoint::new(tokens::SPACE_4, PANEL_H - 82.0),
                NSSize::new(PANEL_W - 2.0 * tokens::SPACE_4, 18.0),
            ),
        );
        {
            section.setFont(Some(&ui_font(tokens::font_small())));
            section.setTextColor(Some(&muted()));
        }
        single_line(&section);

        let empty = label(
            mtm,
            LOADING,
            NSRect::new(
                NSPoint::new(tokens::SPACE_5, PANEL_H / 2.0 - 50.0),
                NSSize::new(PANEL_W - 2.0 * tokens::SPACE_5, 90.0),
            ),
        );
        unsafe {
            // Word-wrap (NSLineBreakByWordWrapping = 0) for the multi-line empty state.
            let _: () = msg_send![&*empty, setLineBreakMode: 0usize];
            let _: () = msg_send![&*empty, setUsesSingleLineMode: false];
            empty.setTextColor(Some(&muted()));
        }

        let list_h = PANEL_H - LIST_TOP_PAD - LIST_BOTTOM;
        let scroll = unsafe {
            let s = NSScrollView::alloc(mtm);
            let s: Retained<NSScrollView> = msg_send![
                s,
                initWithFrame: NSRect::new(
                    NSPoint::new(tokens::SPACE_3, LIST_BOTTOM),
                    NSSize::new(PANEL_W - 2.0 * tokens::SPACE_3, list_h)
                )
            ];
            s.setBorderType(objc2_app_kit::NSBorderType::NoBorder);
            s.setHasVerticalScroller(true);
            s.setHasHorizontalScroller(false);
            s.setAutohidesScrollers(true);
            s.setDrawsBackground(false);
            s
        };
        let list_host = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(PANEL_W - 2.0 * tokens::SPACE_3, list_h)
                )
            ];
            paint_cream(&v);
            scroll.setDocumentView(Some(&*v));
            v
        };

        let btn_enable = primary_button(
            mtm,
            ENABLE_CAPTURE_TITLE,
            NSRect::new(
                NSPoint::new(tokens::SPACE_4, 12.0),
                NSSize::new(180.0, tokens::CHROME_BTN_H),
            ),
        );
        let restore_w = 132.0;
        let cancel_w = 72.0;
        let btn_open = primary_button(
            mtm,
            "Restore Session",
            NSRect::new(
                NSPoint::new(PANEL_W - tokens::SPACE_4 - restore_w, 12.0),
                NSSize::new(restore_w, tokens::CHROME_BTN_H),
            ),
        );
        let btn_cancel = rounded_button(
            mtm,
            "Cancel",
            NSRect::new(
                NSPoint::new(
                    PANEL_W - tokens::SPACE_4 - restore_w - tokens::SPACE_2 - cancel_w,
                    12.0,
                ),
                NSSize::new(cancel_w, tokens::CHROME_BTN_H),
            ),
        );
        unsafe {
            btn_cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
            btn_open.setKeyEquivalent(&NSString::from_str("\r"));
            btn_enable.setHidden(true);
            let _: () = msg_send![&*btn_enable, setToolTip: &*NSString::from_str(
                "Adds Paiku session capture hooks for agents started in Terminal tabs"
            )];
            panel.orderOut(None);
        }

        let bridge = SessionPickerBridge::new(mtm);
        unsafe {
            content.addSubview(&search);
            content.addSubview(&count_badge);
            content.addSubview(&section);
            content.addSubview(&scroll);
            content.addSubview(&empty);
            content.addSubview(&btn_enable);
            content.addSubview(&btn_open);
            content.addSubview(&btn_cancel);
            search.setDelegate(Some(ProtocolObject::from_ref(&*bridge)));
        }

        Self {
            panel,
            search,
            count_badge,
            section,
            empty,
            list_host,
            scroll,
            btn_open,
            btn_cancel,
            btn_enable,
            bridge,
            entries: RefCell::new(Vec::new()),
            filtered: RefCell::new(Vec::new()),
            selected: Cell::new(0),
            loading: Cell::new(false),
            capture_installed: Cell::new(true),
            generation: Cell::new(0),
            pending: RefCell::new(None),
            event_monitor: Cell::new(None),
            target: Cell::new(None),
            mtm,
        }
    }

    pub fn wire_actions(&self, target: &AnyObject) {
        self.target.set(Some(target as *const AnyObject));
        wire_button(&self.btn_open, target, sel!(sessionPickerConfirm:));
        wire_button(&self.btn_cancel, target, sel!(sessionPickerCancel:));
        wire_button(&self.btn_enable, target, sel!(sessionPickerEnableCapture:));
        let owner = self as *const SessionPickerController as *mut SessionPickerController;
        self.bridge.ivars().owner.set(Some(owner));
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    fn dispatch(&self, action: Sel) {
        if let Some(target) = self.target.get() {
            unsafe {
                let target: &AnyObject = &*target;
                if action == sel!(sessionPickerConfirm:) {
                    let _: () = msg_send![target, sessionPickerConfirm: Option::<&AnyObject>::None];
                } else if action == sel!(sessionPickerCancel:) {
                    let _: () = msg_send![target, sessionPickerCancel: Option::<&AnyObject>::None];
                }
            }
        } else if action == sel!(sessionPickerCancel:) {
            self.hide();
        }
    }

    /// Show the panel in its loading state; returns the generation the caller must pass to
    /// [`Self::set_entries`] once the background load finishes.
    pub fn show_loading(&self, parent: &NSWindow) -> u64 {
        self.search
            .setFont(Some(&ui_font(tokens::font_ui())));
        let gen = self.generation.get().wrapping_add(1);
        self.generation.set(gen);
        *self.pending.borrow_mut() = None;
        self.entries.borrow_mut().clear();
        self.filtered.borrow_mut().clear();
        self.selected.set(0);
        self.loading.set(true);
        self.search.setStringValue(&NSString::from_str(""));
        self.update_count_badge(0);
        self.set_subtitle(SECTION_LABEL);
        {
            self.btn_enable.setHidden(true);
            self.empty.setStringValue(&NSString::from_str(LOADING));
            self.empty.setHidden(false);
        }
        self.rebuild_rows();
        unsafe {
            let pf = parent.frame();
            let x = pf.origin.x + ((pf.size.width - PANEL_W) / 2.0).max(0.0);
            let y = pf.origin.y + ((pf.size.height - PANEL_H) / 2.0).max(40.0);
            // PANEL_H is the *content* height (layout constants assume it); add the title bar.
            let frame = self.panel.frameRectForContentRect(NSRect::new(
                NSPoint::new(x, y),
                NSSize::new(PANEL_W, PANEL_H),
            ));
            self.panel.setFrame_display(frame, true);
            parent.addChildWindow_ordered(&self.panel, objc2_app_kit::NSWindowOrderingMode::Above);
            self.panel.makeKeyAndOrderFront(None);
            // makeFirstResponder returns Bool — never msg_send as ().
            let _accepted = self.panel.makeFirstResponder(Some(self.search.as_ref()));
        }
        self.install_key_monitor();
        gen
    }

    /// Fill rows from the background load. Stale generations (panel re-opened) are ignored.
    pub fn set_entries(&self, gen: u64, entries: Vec<PickerEntry>, capture_installed: bool) -> bool {
        if gen != self.generation.get() || !self.is_visible() {
            return false;
        }
        self.loading.set(false);
        *self.entries.borrow_mut() = entries;
        self.set_capture_installed(capture_installed);
        self.refilter();
        true
    }

    pub fn set_capture_installed(&self, installed: bool) {
        self.capture_installed.set(installed);
        { self.btn_enable.setHidden(installed) };
        if !self.loading.get() {
            self.refresh_empty_state();
        }
    }

    fn update_count_badge(&self, n: usize) {
        self.count_badge
            .setStringValue(&NSString::from_str(&count_badge_text(n)));
    }

    /// Status / section line under the filter (defaults to [`SECTION_LABEL`]).
    pub fn set_subtitle(&self, text: &str) {
        let t = if text.trim().is_empty() {
            SECTION_LABEL
        } else {
            text
        };
        self.section.setStringValue(&NSString::from_str(t));
        self.section.setHidden(false);
    }

    pub fn hide(&self) {
        self.remove_key_monitor();
        {
            let parent = self.panel.parentWindow();
            if let Some(ref p) = parent {
                p.removeChildWindow(&self.panel);
            }
            self.panel.orderOut(None);
            if let Some(ref p) = parent {
                p.makeKeyAndOrderFront(None);
            }
        }
    }

    /// Row click (1-based tag) → stage that entry for confirm.
    pub fn pick_row(&self, one_based: isize) {
        if one_based <= 0 {
            return;
        }
        let idx = (one_based as usize) - 1;
        let entry = {
            let filtered = self.filtered.borrow();
            let entries = self.entries.borrow();
            filtered.get(idx).and_then(|&i| entries.get(i).cloned())
        };
        if let Some(e) = entry {
            self.selected.set(idx);
            *self.pending.borrow_mut() = Some(e);
        }
    }

    /// Consume the pending pick (or the selected row) and hide. `None` → nothing to launch.
    pub fn confirm_and_take(&self) -> Option<PickerEntry> {
        if self.loading.get() {
            return None;
        }
        let picked = self.pending.borrow_mut().take().or_else(|| {
            let filtered = self.filtered.borrow();
            let entries = self.entries.borrow();
            filtered
                .get(self.selected.get().min(filtered.len().saturating_sub(1)))
                .and_then(|&i| entries.get(i).cloned())
        });
        if picked.is_some() {
            self.hide();
        }
        picked
    }

    pub fn move_selection(&self, delta: isize) {
        let len = self.filtered.borrow().len();
        if len == 0 {
            return;
        }
        let next = (self.selected.get() as isize + delta).rem_euclid(len as isize) as usize;
        self.selected.set(next);
        self.rebuild_rows();
        self.scroll_selected_into_view();
    }

    // ---- QA helpers (dev smoke) ----

    pub fn set_filter_text(&self, text: &str) {
        self.search.setStringValue(&NSString::from_str(text));
        self.refilter();
    }

    pub fn is_loading(&self) -> bool {
        self.loading.get()
    }

    pub fn visible_rows(&self) -> Vec<PickerEntry> {
        let entries = self.entries.borrow();
        self.filtered
            .borrow()
            .iter()
            .filter_map(|&i| entries.get(i).cloned())
            .collect()
    }

    pub fn enable_button_visible(&self) -> bool {
        !self.btn_enable.isHidden()
    }

    pub fn empty_text(&self) -> Option<String> {
        {
            (!self.empty.isHidden()).then(|| self.empty.stringValue().to_string())
        }
    }

    // ---- internals ----

    fn refilter(&self) {
        if self.loading.get() {
            return;
        }
        let query = self.search.stringValue().to_string();
        let hits = filter_entries(&self.entries.borrow(), &query);
        *self.filtered.borrow_mut() = hits;
        self.selected.set(0);
        *self.pending.borrow_mut() = None;
        self.refresh_empty_state();
        self.rebuild_rows();
    }

    fn refresh_empty_state(&self) {
        let n = self.filtered.borrow().len();
        self.update_count_badge(n);
        let text = if n > 0 {
            None
        } else if !self.entries.borrow().is_empty() {
            Some(EMPTY_NO_MATCH)
        } else if self.capture_installed.get() {
            Some(EMPTY_INSTALLED)
        } else {
            Some(EMPTY_NOT_INSTALLED)
        };
        {
            match text {
                Some(t) => {
                    self.empty.setStringValue(&NSString::from_str(t));
                    self.empty.setHidden(false);
                }
                None => self.empty.setHidden(true),
            }
            self.btn_open.setEnabled(n > 0);
            self.section.setHidden(self.loading.get());
        }
    }

    fn scroll_selected_into_view(&self) {
        let len = self.filtered.borrow().len();
        if len == 0 {
            return;
        }
        let content_h = (len as f64 * list_row_h()).max(1.0);
        let y = content_h - ((self.selected.get() as f64 + 1.0) * list_row_h());
        unsafe {
            let _: Bool = msg_send![
                &*self.list_host,
                scrollRectToVisible: NSRect::new(NSPoint::new(0.0, y), NSSize::new(10.0, list_row_h()))
            ];
        }
    }

    fn rebuild_rows(&self) {
        {
            for v in self.list_host.subviews().iter() {
                v.removeFromSuperview();
            }
        }
        let rows = self.visible_rows();
        let selected = self.selected.get();
        let width = PANEL_W - 2.0 * tokens::SPACE_3;
        let list_h = PANEL_H - LIST_TOP_PAD - LIST_BOTTOM;
        let content_h = (rows.len() as f64 * list_row_h()).max(list_h);
        {
            self.list_host
                .setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, content_h)));
        }
        let now = Utc::now();
        let icon_x = tokens::SPACE_2;
        let text_x = icon_x + 28.0;
        let trail_w = 168.0;
        let text_w = (width - text_x - trail_w - tokens::SPACE_2).max(120.0);
        for (i, entry) in rows.iter().enumerate() {
            let y = content_h - ((i as f64 + 1.0) * list_row_h());
            let row_h = list_row_h() - 2.0;
            let row = unsafe {
                let v = NSView::alloc(self.mtm);
                let v: Retained<NSView> = msg_send![
                    v,
                    initWithFrame: NSRect::new(NSPoint::new(0.0, y), NSSize::new(width, row_h))
                ];
                v
            };
            if i == selected {
                let sel_fill = Rgb {
                    r: tokens::CREAM_DARK_R,
                    g: tokens::CREAM_DARK_G,
                    b: tokens::CREAM_DARK_B,
                };
                paint_card(&row, sel_fill, sel_fill, 6.0);
            }
            let icon = rounded_button(
                self.mtm,
                "",
                NSRect::new(NSPoint::new(icon_x, row_h - 30.0), NSSize::new(22.0, 22.0)),
            );
            apply_symbol_icon(&icon, "terminal", "Terminal session");
            unsafe {
                let _: () = msg_send![&*icon, setBordered: false];
                let _: () = msg_send![&*icon, setEnabled: false];
            }

            let id_chip = short_session_id(&entry.session_id);
            let title = label(
                self.mtm,
                &entry.title,
                NSRect::new(NSPoint::new(text_x, row_h - 28.0), NSSize::new(text_w - 76.0, 18.0)),
            );
            { title.setFont(Some(&ui_font_bold(tokens::font_ui()))) };
            single_line(&title);
            let id_label = label(
                self.mtm,
                &id_chip,
                NSRect::new(
                    NSPoint::new(text_x + text_w - 74.0, row_h - 28.0),
                    NSSize::new(70.0, 18.0),
                ),
            );
            {
                id_label.setFont(Some(&mono_font(tokens::font_small())));
                id_label.setTextColor(Some(&muted()));
            }
            single_line(&id_label);

            let desc = label(
                self.mtm,
                &subtitle_text(entry),
                NSRect::new(NSPoint::new(text_x, row_h - 48.0), NSSize::new(text_w, 16.0)),
            );
            {
                desc.setFont(Some(&ui_font(tokens::font_small())));
                desc.setTextColor(Some(&muted()));
            }
            single_line(&desc);

            let folder = entry.folder_label();
            let folder_label = label(
                self.mtm,
                &folder,
                NSRect::new(
                    NSPoint::new(width - trail_w, row_h - 36.0),
                    NSSize::new(trail_w - 72.0, 16.0),
                ),
            );
            {
                folder_label.setFont(Some(&mono_font(tokens::font_small())));
                folder_label.setTextColor(Some(&muted()));
                folder_label.setAlignment(objc2_app_kit::NSTextAlignment::Right);
            }
            single_line(&folder_label);

            let time_text = entry
                .last_seen
                .map(|seen| format_relative_time(seen, now))
                .unwrap_or_default();
            let time = label(
                self.mtm,
                &time_text,
                NSRect::new(
                    NSPoint::new(width - 68.0, row_h - 36.0),
                    NSSize::new(60.0, 16.0),
                ),
            );
            {
                time.setFont(Some(&ui_font(tokens::font_small())));
                time.setTextColor(Some(&muted()));
                time.setAlignment(objc2_app_kit::NSTextAlignment::Right);
            }
            single_line(&time);

            // Transparent full-row button on top: click stages the row (Enter restores).
            let hit = rounded_button(
                self.mtm,
                "",
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, row_h)),
            );
            unsafe {
                let _: () = msg_send![&*hit, setTransparent: true];
                hit.setTag((i as isize) + 1);
                let tip = format!("{}\n{}", entry.cwd, entry.session_id);
                let _: () = msg_send![&*hit, setToolTip: &*NSString::from_str(&tip)];
                if let Some(target) = self.target.get() {
                    hit.setTarget(Some(&*target));
                    hit.setAction(Some(sel!(sessionPickerPickRow:)));
                }
                row.addSubview(&icon);
                row.addSubview(&title);
                row.addSubview(&id_label);
                row.addSubview(&desc);
                row.addSubview(&folder_label);
                row.addSubview(&time);
                row.addSubview(&hit);
                self.list_host.addSubview(&row);
            }
        }
        let _ = &self.scroll;
        let _ = &self.section;
    }

    fn install_key_monitor(&self) {
        self.remove_key_monitor();
        let owner = self as *const SessionPickerController as usize;
        let monitor = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::KeyDown,
                &block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                    let ev = event.as_ref();
                    let ctrl = owner as *mut SessionPickerController;
                    if ctrl.is_null() || !(*ctrl).is_visible() {
                        return event.as_ptr();
                    }
                    if ev.modifierFlags().contains(NSEventModifierFlags::Command) {
                        return event.as_ptr();
                    }
                    let key = ev
                        .charactersIgnoringModifiers()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let code = ev.keyCode();
                    if code == KEY_ESCAPE || key == "\u{1b}" {
                        (*ctrl).dispatch(sel!(sessionPickerCancel:));
                        return std::ptr::null_mut();
                    }
                    if code == KEY_RETURN || code == KEY_KEYPAD_ENTER || key == "\r" || key == "\n"
                    {
                        (*ctrl).dispatch(sel!(sessionPickerConfirm:));
                        return std::ptr::null_mut();
                    }
                    if code == KEY_DOWN {
                        (*ctrl).move_selection(1);
                        return std::ptr::null_mut();
                    }
                    if code == KEY_UP {
                        (*ctrl).move_selection(-1);
                        return std::ptr::null_mut();
                    }
                    event.as_ptr()
                }),
            )
        };
        if let Some(m) = monitor {
            self.event_monitor
                .set(Some(Retained::into_raw(m) as *mut AnyObject));
        }
    }

    fn remove_key_monitor(&self) {
        if let Some(raw) = self.event_monitor.take() {
            unsafe {
                let retained: Retained<AnyObject> = Retained::from_raw(raw).unwrap();
                NSEvent::removeMonitor(&retained);
            }
        }
    }
}

impl Drop for SessionPickerController {
    fn drop(&mut self) {
        self.remove_key_monitor();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paiku_host::agent_sessions::PickerSource;

    fn entry(title: &str, desc: &str, cwd: &str) -> PickerEntry {
        PickerEntry {
            agent: "claude".into(),
            session_id: format!("id-{title}"),
            title: title.into(),
            description: desc.into(),
            cwd: cwd.into(),
            transcript_path: None,
            tab_id: None,
            last_seen: None,
            transcript_missing: false,
            source: PickerSource::Registry,
        }
    }

    #[test]
    fn filter_matches_all_terms_across_title_description_and_folder() {
        let rows = vec![
            entry("Fix flaky login test", "Fix the flaky login test", "/w/auth"),
            entry("Billing exporter", "/p-ceo continue on fixes", "/w/billing"),
            entry("Docs", "write docs", "/w/site"),
        ];
        assert_eq!(filter_entries(&rows, ""), vec![0, 1, 2]);
        assert_eq!(filter_entries(&rows, "FLAKY"), vec![0]);
        assert_eq!(filter_entries(&rows, "billing p-ceo"), vec![1]);
        assert_eq!(filter_entries(&rows, "site"), vec![2], "folder matches");
        assert!(filter_entries(&rows, "nope").is_empty());
    }

    #[test]
    fn meta_line_has_folder_time_source_and_missing_flag() {
        let now = Utc::now();
        let mut e = entry("t", "d", "/Users/me/work/paiku");
        e.last_seen = Some(now - chrono::Duration::minutes(5));
        assert_eq!(meta_line(&e, now), "paiku · 5 min ago");
        e.source = PickerSource::ClaudeHistory;
        e.transcript_missing = true;
        assert_eq!(
            meta_line(&e, now),
            "paiku · 5 min ago · From agent history · transcript missing"
        );
    }

    #[test]
    fn user_visible_copy_is_agent_agnostic() {
        for s in [
            EMPTY_INSTALLED,
            EMPTY_NOT_INSTALLED,
            EMPTY_NO_MATCH,
            LOADING,
            SECTION_LABEL,
            FILTER_PLACEHOLDER,
            ENABLE_CAPTURE_TITLE,
        ] {
            let lower = s.to_lowercase();
            assert!(!lower.contains("claude"), "{s}");
            assert!(!lower.contains("codex"), "{s}");
            assert!(!lower.contains("cursor"), "{s}");
        }
    }

    #[test]
    fn count_badge_pluralizes() {
        assert_eq!(count_badge_text(0), "0 sessions");
        assert_eq!(count_badge_text(1), "1 session");
        assert_eq!(count_badge_text(5), "5 sessions");
    }
}
