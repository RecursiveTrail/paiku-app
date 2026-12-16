//! ⌘P Quick Open — floating AppKit panel over the Terminal workspace (no WKWebView).
//!
//! Warm path index: show panel + focus immediately; reuse in-memory paths; refresh off
//! the main thread. Content mode: bounded async substring scan (same ignore rules).
//! Folder chip opens a directory sheet to narrow Files/Content to a subdir (in-memory
//! scope; Open/Clear/Reload reset). Modal UX parity (2026-12-14): regions match
//! `design/command-p-search-modal.html`; Files|Content mode kept from P1.

use crate::ui::actions::wire_button;
use crate::ui::fonts::{mono_font, ui_font, ui_font_bold};
use crate::ui::theme::Rgb;
use crate::ui::tokens;
use crate::ui::widgets::{
    apply_symbol_icon, label, paint_card, paint_cream, paint_rgb, primary_button, rounded_button,
};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSButton, NSColor, NSControl, NSControlTextEditingDelegate, NSEvent, NSEventMask,
    NSEventModifierFlags, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSPanel, NSScrollView,
    NSTextAlignment, NSTextField, NSTextFieldDelegate, NSTextView, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString, NSURL};
use paiku_host::workspace_fs::{
    classify_quick_open_scope_pick, filter_paths_under_quick_open_scope, filter_quick_open_paths,
    index_workspace_files, remap_content_hit_under_scope, search_workspace_contents, ContentHit,
    QuickOpenPathIndex, QuickOpenScopePick, CONTENT_SEARCH_MAX_FILE_BYTES,
    CONTENT_SEARCH_MAX_HITS, CONTENT_SEARCH_MIN_CHARS, QUICK_OPEN_INDEX_CAP,
    QUICK_OPEN_INDEX_MAX_AGE, QUICK_OPEN_SHOW_CAP,
};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};

const PANEL_W: f64 = 560.0;
const PANEL_H: f64 = 440.0;
const FOOTER_H: f64 = 48.0;
/// Mode strip + search + section label above the scroll list.
const LIST_TOP_PAD: f64 = 118.0;

fn list_row_h() -> f64 {
    (48.0 * crate::ui::tokens::font_ui() / crate::ui::tokens::FONT_UI)
        .round()
        .max(48.0)
}

/// Carbon / AppKit virtual key codes (charactersIgnoringModifiers is empty for many synthetic keys).
const KEY_RETURN: u16 = 36;
const KEY_ESCAPE: u16 = 53;
const KEY_KEYPAD_ENTER: u16 = 76;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchMode {
    Path,
    Content,
}

/// Confirm result from Go to File (path or content hit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickOpenSelection {
    Path(String),
    Content {
        path: String,
        line: usize,
        query: String,
    },
}

fn muted() -> Retained<NSColor> {
    NSColor::colorWithCalibratedRed_green_blue_alpha(
        tokens::INK_R,
        tokens::INK_G,
        tokens::INK_B,
        0.62,
    )
}

fn surface_low() -> Rgb {
    Rgb {
        r: 0xF7 as f64 / 255.0,
        g: 0xF3 as f64 / 255.0,
        b: 0xF2 as f64 / 255.0,
    }
}

fn outline() -> Rgb {
    Rgb {
        r: 0xC7 as f64 / 255.0,
        g: 0xC6 as f64 / 255.0,
        b: 0xCA as f64 / 255.0,
    }
}

fn single_line(field: &NSTextField) {
    unsafe {
        let _: () = msg_send![field, setLineBreakMode: 4usize];
        let _: () = msg_send![field, setUsesSingleLineMode: true];
    }
}

/// Middle-ellipsis single line for the folder chip (NSLineBreakByTruncatingMiddle = 5).
fn chip_single_line_middle(btn: &NSButton) {
    unsafe {
        let cell: Option<Retained<AnyObject>> = msg_send![btn, cell];
        if let Some(cell) = cell {
            let _: () = msg_send![&*cell, setLineBreakMode: 5usize];
        }
    }
}

fn file_name_of(rel: &str) -> &str {
    Path::new(rel)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(rel)
}

fn folder_basename(cwd: Option<&Path>) -> Option<String> {
    cwd.and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

struct BridgeIvars {
    owner: Cell<Option<*mut QuickOpenController>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuQuickOpenBridge"]
    #[ivars = BridgeIvars]
    struct QuickOpenBridge;

    unsafe impl NSObjectProtocol for QuickOpenBridge {}

    unsafe impl NSControlTextEditingDelegate for QuickOpenBridge {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            if let Some(ptr) = self.ivars().owner.get() {
                unsafe {
                    (*ptr).refilter();
                }
            }
        }

        /// Field-editor path: Return / Esc while NSTextField is firstResponder (not firstResponder luck).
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
                    (*ptr).dispatch_confirm();
                    return Bool::YES;
                }
                if command_selector == sel!(cancelOperation:) {
                    (*ptr).dispatch_cancel();
                    return Bool::YES;
                }
            }
            Bool::NO
        }
    }

    unsafe impl NSTextFieldDelegate for QuickOpenBridge {}

    impl QuickOpenBridge {
        #[unsafe(method(quickOpenModePath:))]
        fn quick_open_mode_path(&self, _sender: Option<&AnyObject>) {
            if let Some(ptr) = self.ivars().owner.get() {
                unsafe {
                    (*ptr).set_mode(SearchMode::Path);
                }
            }
        }

        #[unsafe(method(quickOpenModeContent:))]
        fn quick_open_mode_content(&self, _sender: Option<&AnyObject>) {
            if let Some(ptr) = self.ivars().owner.get() {
                unsafe {
                    (*ptr).set_mode(SearchMode::Content);
                }
            }
        }

        #[unsafe(method(quickOpenPickScope:))]
        fn quick_open_pick_scope(&self, _sender: Option<&AnyObject>) {
            if let Some(ptr) = self.ivars().owner.get() {
                unsafe {
                    (*ptr).present_scope_sheet();
                }
            }
        }
    }
);

impl QuickOpenBridge {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BridgeIvars {
            owner: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct QuickOpenController {
    panel: Retained<NSPanel>,
    search: Retained<NSTextField>,
    folder_chip: Retained<NSButton>,
    section_heading: Retained<NSTextField>,
    section_hint: Retained<NSTextField>,
    empty: Retained<NSTextField>,
    list_host: Retained<NSView>,
    scroll: Retained<NSScrollView>,
    btn_open: Retained<NSButton>,
    btn_cancel: Retained<NSButton>,
    btn_mode_path: Retained<NSButton>,
    btn_mode_content: Retained<NSButton>,
    bridge: Retained<QuickOpenBridge>,
    /// Warm path index for the current workspace (FR-A2).
    path_index: RefCell<QuickOpenPathIndex>,
    indexed: RefCell<Vec<String>>,
    filtered: RefCell<Vec<String>>,
    content_hits: RefCell<Vec<ContentHit>>,
    selected: Cell<usize>,
    mode: Cell<SearchMode>,
    /// Path / content chosen by Enter / double-click; consumed by AppDelegate.
    pending: RefCell<Option<QuickOpenSelection>>,
    /// Generation for async path-index apply (supersede stale walks).
    index_gen: AtomicU64,
    /// Generation for async content search apply.
    content_gen: AtomicU64,
    /// Workspace root for the open panel (cloned for background work).
    active_root: RefCell<Option<PathBuf>>,
    /// Optional workspace-relative search scope (`None` = whole Terminal folder).
    search_scope: RefCell<Option<String>>,
    /// True while the subdir scope sheet is up (key monitor must not steal Esc).
    scope_sheet_open: Cell<bool>,
    event_monitor: Cell<Option<*mut AnyObject>>,
    target: Cell<Option<*const AnyObject>>,
    mtm: MainThreadMarker,
}

impl QuickOpenController {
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
            w.setTitle(&NSString::from_str("Go to File"));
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

        let pad = tokens::SPACE_4;

        // Mode strip + workspace chip (FR3) under the title bar.
        let btn_mode_path = rounded_button(
            mtm,
            "Files",
            NSRect::new(
                NSPoint::new(pad, PANEL_H - 34.0),
                NSSize::new(64.0, 22.0),
            ),
        );
        let btn_mode_content = rounded_button(
            mtm,
            "Content",
            NSRect::new(
                NSPoint::new(pad + 72.0, PANEL_H - 34.0),
                NSSize::new(72.0, 22.0),
            ),
        );
        let folder_chip = rounded_button(
            mtm,
            "",
            NSRect::new(
                NSPoint::new(PANEL_W - pad - 160.0, PANEL_H - 34.0),
                NSSize::new(160.0, 22.0),
            ),
        );
        unsafe {
            folder_chip.setFont(Some(&mono_font(tokens::font_small())));
            folder_chip.setContentTintColor(Some(&muted()));
            folder_chip.setAlignment(NSTextAlignment::Right);
            let _: () = msg_send![&*folder_chip, setToolTip: &*NSString::from_str("Search in folder…")];
            // Quiet hover affordance: soft fill so the chip reads as a control.
            paint_card(
                folder_chip.as_ref(),
                Rgb {
                    r: tokens::CREAM_R,
                    g: tokens::CREAM_G,
                    b: tokens::CREAM_B,
                },
                outline(),
                6.0,
            );
        }
        chip_single_line_middle(&folder_chip);

        // Search row with SF search icon (decorative ⌘P omitted — opener stays ⌘P via menu).
        let search_icon = rounded_button(
            mtm,
            "",
            NSRect::new(
                NSPoint::new(pad, PANEL_H - 68.0),
                NSSize::new(22.0, 22.0),
            ),
        );
        apply_symbol_icon(&search_icon, "magnifyingglass", "Search");
        unsafe {
            let _: () = msg_send![&*search_icon, setBordered: false];
            let _: () = msg_send![&*search_icon, setEnabled: false];
        }

        let search = unsafe {
            let f = NSTextField::alloc(mtm);
            let f: Retained<NSTextField> = msg_send![
                f,
                initWithFrame: NSRect::new(
                    NSPoint::new(pad + 28.0, PANEL_H - 72.0),
                    NSSize::new(PANEL_W - pad * 2.0 - 28.0, 28.0)
                )
            ];
            f.setPlaceholderString(Some(&NSString::from_str("Type a file path…")));
            f.setFont(Some(&ui_font(tokens::font_ui())));
            f
        };

        let section_heading = label(
            mtm,
            "Matches",
            NSRect::new(
                NSPoint::new(pad, PANEL_H - 98.0),
                NSSize::new(200.0, 16.0),
            ),
        );
        {
            section_heading.setFont(Some(&ui_font(tokens::font_small())));
            section_heading.setTextColor(Some(&muted()));
        }
        single_line(&section_heading);

        let section_hint = label(
            mtm,
            "Type 2+ chars to filter",
            NSRect::new(
                NSPoint::new(PANEL_W - pad - 200.0, PANEL_H - 98.0),
                NSSize::new(200.0, 16.0),
            ),
        );
        {
            section_hint.setFont(Some(&ui_font(tokens::font_small())));
            section_hint.setTextColor(Some(&muted()));
            section_hint.setAlignment(NSTextAlignment::Right);
        }
        single_line(&section_hint);

        let empty = label(
            mtm,
            "Open a Terminal folder first",
            NSRect::new(
                NSPoint::new(tokens::SPACE_5, PANEL_H / 2.0 - 20.0),
                NSSize::new(PANEL_W - 2.0 * tokens::SPACE_5, 40.0),
            ),
        );
        {
            empty.setFont(Some(&ui_font(tokens::font_ui())));
            empty.setTextColor(Some(&muted()));
            empty.setAlignment(NSTextAlignment::Center);
        }

        let list_h = PANEL_H - LIST_TOP_PAD - FOOTER_H;
        let scroll = unsafe {
            let s = NSScrollView::alloc(mtm);
            let s: Retained<NSScrollView> = msg_send![
                s,
                initWithFrame: NSRect::new(
                    NSPoint::new(tokens::SPACE_3, FOOTER_H),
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

        // Footer
        let footer = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(PANEL_W, FOOTER_H))
            ];
            v
        };
        paint_rgb(&footer, surface_low());
        let footer_rule = crate::ui::widgets::hairline(
            mtm,
            NSRect::new(NSPoint::new(0.0, FOOTER_H - 1.0), NSSize::new(PANEL_W, 1.0)),
            outline(),
        );
        let hints = label(
            mtm,
            "↑↓ Navigate   ↵ Open   Esc Cancel",
            NSRect::new(NSPoint::new(pad, 14.0), NSSize::new(280.0, 18.0)),
        );
        {
            hints.setFont(Some(&ui_font(tokens::font_small())));
            hints.setTextColor(Some(&muted()));
        }

        let open_w = 72.0;
        let cancel_w = 72.0;
        let btn_open = primary_button(
            mtm,
            "Open",
            NSRect::new(
                NSPoint::new(PANEL_W - pad - open_w, 10.0),
                NSSize::new(open_w, tokens::CHROME_BTN_H),
            ),
        );
        let btn_cancel = rounded_button(
            mtm,
            "Cancel",
            NSRect::new(
                NSPoint::new(PANEL_W - pad - open_w - tokens::SPACE_2 - cancel_w, 10.0),
                NSSize::new(cancel_w, tokens::CHROME_BTN_H),
            ),
        );
        unsafe {
            btn_cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
            // Keep Return key equivalent as backup; field-editor Enter is handled via
            // control:textView:doCommandBySelector: (NSTextField eats Return otherwise).
            btn_open.setKeyEquivalent(&NSString::from_str("\r"));
            // Controllers are created at launch — stay hidden until show() (QA: no early CG window).
            panel.orderOut(None);
        }

        let bridge = QuickOpenBridge::new(mtm);

        unsafe {
            footer.addSubview(&footer_rule);
            footer.addSubview(&hints);
            footer.addSubview(&btn_cancel);
            footer.addSubview(&btn_open);

            content.addSubview(&btn_mode_path);
            content.addSubview(&btn_mode_content);
            content.addSubview(&folder_chip);
            content.addSubview(&search_icon);
            content.addSubview(&search);
            content.addSubview(&section_heading);
            content.addSubview(&section_hint);
            content.addSubview(&empty);
            content.addSubview(&scroll);
            content.addSubview(&footer);
            search.setDelegate(Some(ProtocolObject::from_ref(&*bridge)));
            btn_mode_path.setTarget(Some(&*bridge));
            btn_mode_path.setAction(Some(sel!(quickOpenModePath:)));
            btn_mode_content.setTarget(Some(&*bridge));
            btn_mode_content.setAction(Some(sel!(quickOpenModeContent:)));
            folder_chip.setTarget(Some(&*bridge));
            folder_chip.setAction(Some(sel!(quickOpenPickScope:)));
        }

        Self {
            panel,
            search,
            folder_chip,
            section_heading,
            section_hint,
            empty,
            list_host,
            scroll,
            btn_open,
            btn_cancel,
            btn_mode_path,
            btn_mode_content,
            bridge,
            path_index: RefCell::new(QuickOpenPathIndex::new()),
            indexed: RefCell::new(Vec::new()),
            filtered: RefCell::new(Vec::new()),
            content_hits: RefCell::new(Vec::new()),
            selected: Cell::new(0),
            mode: Cell::new(SearchMode::Path),
            pending: RefCell::new(None),
            index_gen: AtomicU64::new(0),
            content_gen: AtomicU64::new(0),
            active_root: RefCell::new(None),
            search_scope: RefCell::new(None),
            scope_sheet_open: Cell::new(false),
            event_monitor: Cell::new(None),
            target: Cell::new(None),
            mtm,
        }
    }

    pub fn wire_actions(&self, target: &AnyObject) {
        self.target.set(Some(target as *const AnyObject));
        wire_button(&self.btn_open, target, sel!(quickOpenConfirm:));
        wire_button(&self.btn_cancel, target, sel!(quickOpenCancel:));
        // Bridge → self for filter; row buttons target AppDelegate.
        let owner = self as *const QuickOpenController as *mut QuickOpenController;
        self.bridge.ivars().owner.set(Some(owner));
    }

    pub fn is_visible(&self) -> bool {
        unsafe { self.panel.isVisible() }
    }

    /// Drop / refresh path cache when Open Terminal Folder, Clear, or Reload changes the root.
    pub fn notify_workspace(&self, cwd: Option<&Path>) {
        self.clear_search_scope();
        self.path_index
            .borrow_mut()
            .invalidate_for_root_change(cwd);
        if let Some(root) = cwd {
            self.prefetch_index(root);
        } else {
            *self.indexed.borrow_mut() = Vec::new();
        }
        if self.is_visible() {
            self.update_folder_chip(cwd);
            self.refilter();
        }
    }

    /// Force refresh (Reload folder) even when the root is unchanged.
    pub fn invalidate_and_refresh(&self, cwd: Option<&Path>) {
        self.clear_search_scope();
        self.path_index.borrow_mut().clear();
        *self.indexed.borrow_mut() = Vec::new();
        if let Some(root) = cwd {
            self.prefetch_index(root);
        }
        if self.is_visible() {
            self.update_folder_chip(cwd);
            self.refilter();
        }
    }

    fn clear_search_scope(&self) {
        *self.search_scope.borrow_mut() = None;
    }

    fn apply_search_scope(&self, scope: Option<String>) {
        *self.search_scope.borrow_mut() = scope.filter(|s| !s.is_empty());
        self.update_folder_chip(self.active_root.borrow().as_deref());
        // FR7: refilter warm index only — no full re-walk.
        self.refilter();
    }

    /// Background warm walk so the next ⌘P is not on the critical path.
    pub fn prefetch_index(&self, root: &Path) {
        let root_buf = root.to_path_buf();
        let gen = self.index_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let owner = self as *const QuickOpenController as usize;
        std::thread::spawn(move || {
            let paths = index_workspace_files(&root_buf, QUICK_OPEN_INDEX_CAP);
            DispatchQueue::main().exec_async(move || {
                let ctrl = unsafe { &*(owner as *const QuickOpenController) };
                if ctrl.index_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                ctrl.path_index
                    .borrow_mut()
                    .set(root_buf.clone(), paths.clone());
                *ctrl.indexed.borrow_mut() = paths;
                if ctrl.is_visible()
                    && ctrl.mode.get() == SearchMode::Path
                    && ctrl
                        .active_root
                        .borrow()
                        .as_ref()
                        .is_some_and(|r| r == &root_buf)
                {
                    ctrl.refilter();
                }
            });
        });
    }

    /// Invoke AppDelegate confirm (same path as Enter / Open button).
    fn dispatch_confirm(&self) {
        if let Some(target) = self.target.get() {
            unsafe {
                let _: () = msg_send![&*target, quickOpenConfirm: Option::<&AnyObject>::None];
            }
        }
    }

    /// Invoke AppDelegate cancel (same path as Esc / Cancel button).
    fn dispatch_cancel(&self) {
        if let Some(target) = self.target.get() {
            unsafe {
                let _: () = msg_send![&*target, quickOpenCancel: Option::<&AnyObject>::None];
            }
        } else {
            self.hide();
        }
    }

    /// Insert clipboard text into the search field and refilter (FR3).
    fn paste_into_search(&self) {
        let Ok(raw) = paiku_host::clipboard::read_text() else {
            return;
        };
        // Single-line field: first line only, strip C0 controls except tab→space.
        let paste: String = raw
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        if paste.is_empty() {
            return;
        }
        unsafe {
            // Prefer the field editor so caret/selection stay correct.
            let editor: Option<Retained<NSTextView>> = msg_send![
                &*self.panel,
                fieldEditor: true,
                forObject: Some(&*self.search)
            ];
            if let Some(ed) = editor {
                let ns = NSString::from_str(&paste);
                let _: () = msg_send![&*ed, insertText: &*ns];
            } else {
                let cur = self.search.stringValue().to_string();
                self.search
                    .setStringValue(&NSString::from_str(&format!("{cur}{paste}")));
            }
        }
        self.refilter();
    }

    fn set_mode(&self, mode: SearchMode) {
        if self.mode.get() == mode {
            return;
        }
        self.mode.set(mode);
        self.paint_mode_buttons();
        self.update_placeholder();
        self.selected.set(0);
        *self.content_hits.borrow_mut() = Vec::new();
        *self.filtered.borrow_mut() = Vec::new();
        self.refilter();
    }

    fn paint_mode_buttons(&self) {
        let path_on = self.mode.get() == SearchMode::Path;
        let accent = Rgb {
            r: tokens::CREAM_DARK_R,
            g: tokens::CREAM_DARK_G,
            b: tokens::CREAM_DARK_B,
        };
        let idle = Rgb {
            r: tokens::CREAM_R,
            g: tokens::CREAM_G,
            b: tokens::CREAM_B,
        };
        paint_rgb(
            self.btn_mode_path.as_ref(),
            if path_on { accent } else { idle },
        );
        paint_rgb(
            self.btn_mode_content.as_ref(),
            if path_on { idle } else { accent },
        );
    }

    fn update_placeholder(&self) {
        let text = match self.mode.get() {
            SearchMode::Path => "Type a file path…",
            SearchMode::Content => "Search file contents…",
        };
        self.search
            .setPlaceholderString(Some(&NSString::from_str(text)));
    }

    fn update_folder_chip(&self, cwd: Option<&Path>) {
        match cwd {
            Some(root) => {
                let label = match self.search_scope.borrow().as_deref() {
                    Some(scope) if !scope.is_empty() => scope.to_string(),
                    _ => folder_basename(Some(root)).unwrap_or_else(|| "folder".into()),
                };
                self.folder_chip
                    .setTitle(&NSString::from_str(&label));
                self.folder_chip.setHidden(false);
                unsafe {
                    let _: () = msg_send![&*self.folder_chip, setEnabled: true];
                }
            }
            None => {
                self.folder_chip.setTitle(&NSString::from_str(""));
                self.folder_chip.setHidden(true);
                unsafe {
                    let _: () = msg_send![&*self.folder_chip, setEnabled: false];
                }
            }
        }
    }

    /// Directory sheet to pick a subdir scope (FR2/FR3). Never `runModal`.
    fn present_scope_sheet(&self) {
        if self.scope_sheet_open.get() {
            return;
        }
        let Some(root) = self.active_root.borrow().clone() else {
            return;
        };
        if !root.is_dir() {
            return;
        }
        let start = match self.search_scope.borrow().as_deref() {
            Some(scope) if !scope.is_empty() => {
                let joined = root.join(scope);
                if joined.is_dir() {
                    joined
                } else {
                    root.clone()
                }
            }
            _ => root.clone(),
        };

        let mtm = self.mtm;
        let panel = unsafe { NSOpenPanel::openPanel(mtm) };
        unsafe {
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setAllowsMultipleSelection(false);
            panel.setCanCreateDirectories(false);
            panel.setTitle(Some(&NSString::from_str("Search in Folder")));
            panel.setPrompt(Some(&NSString::from_str("Choose")));
            let message = NSString::from_str("Narrow Go to File to a folder inside the Terminal folder.");
            let _: () = msg_send![&*panel, setMessage: &*message];
            let url = NSURL::fileURLWithPath(&NSString::from_str(&start.display().to_string()));
            let _: () = msg_send![&*panel, setDirectoryURL: &*url];
        }

        self.scope_sheet_open.set(true);
        let owner = self as *const QuickOpenController as usize;
        let root_for_cb = root.clone();
        let panel_retained = panel.clone();
        let sheet_parent = self.panel.clone();
        let handler = RcBlock::new(move |response: NSModalResponse| {
            let ctrl = unsafe { &*(owner as *const QuickOpenController) };
            ctrl.scope_sheet_open.set(false);
            unsafe {
                let _: () = msg_send![&*panel_retained, orderOut: std::ptr::null::<AnyObject>()];
            }
            if response == NSModalResponseOK {
                let path = panel_retained
                    .URL()
                    .and_then(|url| url.path())
                    .map(|p| PathBuf::from(p.to_string()));
                if let Some(path) = path {
                    match classify_quick_open_scope_pick(&root_for_cb, &path) {
                        QuickOpenScopePick::WholeRoot => {
                            ctrl.apply_search_scope(None);
                        }
                        QuickOpenScopePick::Subdir(rel) => {
                            ctrl.apply_search_scope(Some(rel));
                        }
                        QuickOpenScopePick::Rejected => {
                            // Keep prior scope (AC7).
                        }
                    }
                }
            }
            // Cancel → prior scope unchanged (AC4). Restore search focus either way.
            unsafe {
                let _accepted = ctrl
                    .panel
                    .makeFirstResponder(Some(ctrl.search.as_ref()));
            }
            let _ = &sheet_parent;
        });
        // Sheet on the Go to File panel so it stays above Terminal and Esc cancels the sheet.
        panel.beginSheetModalForWindow_completionHandler(&self.panel, &handler);
    }

    fn update_section_labels(&self, heading: &str, hint: &str) {
        self.section_heading
            .setStringValue(&NSString::from_str(heading));
        self.section_hint
            .setStringValue(&NSString::from_str(hint));
    }

    /// Dev/QA smoke: stage a relative path as the pending confirm selection.
    pub fn stage_path_for_confirm(&self, relative: &str) -> bool {
        let norm = relative.replace('\\', "/");
        *self.pending.borrow_mut() = Some(QuickOpenSelection::Path(norm));
        true
    }

    /// Show panel immediately; reuse warm index; refresh off the main thread (FR-A1/A2).
    pub fn show(&self, parent: &NSWindow, cwd: Option<&Path>) {
        self.search.setFont(Some(&ui_font(tokens::font_ui())));
        *self.pending.borrow_mut() = None;
        self.search.setStringValue(&NSString::from_str(""));
        self.selected.set(0);
        self.mode.set(SearchMode::Path);
        self.paint_mode_buttons();
        self.update_placeholder();
        self.update_folder_chip(cwd);
        *self.content_hits.borrow_mut() = Vec::new();
        *self.filtered.borrow_mut() = Vec::new();
        *self.active_root.borrow_mut() = cwd.map(|p| p.to_path_buf());

        match cwd {
            Some(root) => {
                // FR-A1: never block first paint on a sync walk.
                let warm = self
                    .path_index
                    .borrow()
                    .warm_paths(root)
                    .map(|p| p.to_vec());
                if let Some(paths) = warm {
                    *self.indexed.borrow_mut() = paths;
                } else {
                    *self.indexed.borrow_mut() = Vec::new();
                }
                unsafe {
                    self.empty.setHidden(true);
                    self.scroll.setHidden(false);
                }
                self.refilter();
                let stale = self
                    .path_index
                    .borrow()
                    .is_stale(QUICK_OPEN_INDEX_MAX_AGE)
                    || !self.path_index.borrow().matches_root(root);
                // Always refresh off-thread when cold/stale; also refresh when warm so
                // external edits eventually appear without hitching open.
                if stale || self.path_index.borrow().warm_paths(root).is_some() {
                    self.prefetch_index(root);
                }
            }
            None => {
                *self.indexed.borrow_mut() = Vec::new();
                self.update_section_labels("Matches", "");
                unsafe {
                    self.empty
                        .setStringValue(&NSString::from_str("Open a Terminal folder first"));
                    self.empty.setHidden(false);
                    self.scroll.setHidden(true);
                }
                self.clear_rows();
            }
        }

        unsafe {
            let parent_frame = parent.frame();
            let x = parent_frame.origin.x + ((parent_frame.size.width - PANEL_W) / 2.0).max(0.0);
            let y =
                parent_frame.origin.y + ((parent_frame.size.height - PANEL_H) / 2.0).max(40.0);
            // PANEL_H is content height; include title bar.
            let frame = self.panel.frameRectForContentRect(NSRect::new(
                NSPoint::new(x, y),
                NSSize::new(PANEL_W, PANEL_H),
            ));
            self.panel.setFrame_display(frame, true);
            parent.addChildWindow_ordered(&self.panel, objc2_app_kit::NSWindowOrderingMode::Above);
            self.panel.makeKeyAndOrderFront(None);
            // NSResponder.becomeFirstResponder returns Bool — never msg_send as ().
            let _accepted = self.panel.makeFirstResponder(Some(self.search.as_ref()));
        }
        self.install_key_monitor();
    }

    pub fn hide(&self) {
        self.remove_key_monitor();
        // Cancel in-flight content scans / index applies that would touch a closed panel.
        self.content_gen.fetch_add(1, Ordering::SeqCst);
        unsafe {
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

    pub fn take_pending_path(&self) -> Option<String> {
        match self.pending.borrow_mut().take() {
            Some(QuickOpenSelection::Path(p)) => Some(p),
            Some(QuickOpenSelection::Content { path, .. }) => Some(path),
            None => None,
        }
    }

    /// Confirm current selection (or consume a pending pick) and hide.
    pub fn confirm_and_take(&self) -> Option<QuickOpenSelection> {
        if let Some(sel) = self.pending.borrow_mut().take() {
            self.hide();
            return Some(sel);
        }
        let sel = match self.mode.get() {
            SearchMode::Path => {
                let filtered = self.filtered.borrow();
                if filtered.is_empty() {
                    None
                } else {
                    let idx = self.selected.get().min(filtered.len() - 1);
                    Some(QuickOpenSelection::Path(filtered[idx].clone()))
                }
            }
            SearchMode::Content => {
                let hits = self.content_hits.borrow();
                if hits.is_empty() {
                    None
                } else {
                    let idx = self.selected.get().min(hits.len() - 1);
                    let h = &hits[idx];
                    let query = self.search.stringValue().to_string();
                    Some(QuickOpenSelection::Content {
                        path: h.path.clone(),
                        line: h.line,
                        query: query.trim().to_string(),
                    })
                }
            }
        };
        self.hide();
        sel
    }

    pub fn pick_row(&self, one_based: isize) {
        if one_based <= 0 {
            return;
        }
        let idx = (one_based as usize) - 1;
        match self.mode.get() {
            SearchMode::Path => {
                let filtered = self.filtered.borrow();
                if idx >= filtered.len() {
                    return;
                }
                let path = filtered[idx].clone();
                drop(filtered);
                *self.pending.borrow_mut() = Some(QuickOpenSelection::Path(path));
            }
            SearchMode::Content => {
                let hits = self.content_hits.borrow();
                if idx >= hits.len() {
                    return;
                }
                let h = hits[idx].clone();
                drop(hits);
                let query = self.search.stringValue().to_string();
                *self.pending.borrow_mut() = Some(QuickOpenSelection::Content {
                    path: h.path,
                    line: h.line,
                    query: query.trim().to_string(),
                });
            }
        }
    }

    pub fn move_selection(&self, delta: isize) {
        let len = match self.mode.get() {
            SearchMode::Path => self.filtered.borrow().len(),
            SearchMode::Content => self.content_hits.borrow().len(),
        };
        if len == 0 {
            return;
        }
        let cur = self.selected.get() as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.selected.set(next);
        self.rebuild_rows();
    }

    fn refilter(&self) {
        match self.mode.get() {
            SearchMode::Path => self.refilter_paths(),
            SearchMode::Content => self.refilter_content(),
        }
    }

    fn refilter_paths(&self) {
        let query = self.search.stringValue().to_string();
        let indexed = self.indexed.borrow();
        let scope = self.search_scope.borrow().clone();
        // FR4: warm index stays Terminal-root keyed; filter to scope before query match.
        let scoped: Vec<String> = filter_paths_under_quick_open_scope(&indexed, scope.as_deref())
            .into_iter()
            .map(|s| s.to_string())
            .collect();
        let hits: Vec<String> = filter_quick_open_paths(&scoped, &query, QUICK_OPEN_SHOW_CAP)
            .into_iter()
            .map(|s| s.to_string())
            .collect();
        let no_workspace = self.active_root.borrow().is_none();
        let indexing = !no_workspace && indexed.is_empty();
        drop(indexed);
        let trimmed = query.trim().chars().count();
        let folder_label = scope
            .clone()
            .or_else(|| folder_basename(self.active_root.borrow().as_deref()));
        let empty_msg = if no_workspace {
            self.update_section_labels("Matches", "");
            "Open a Terminal folder first".to_string()
        } else if indexing && trimmed < 2 {
            self.update_section_labels("Matches", "Indexing…");
            "Indexing…".to_string()
        } else if trimmed < 2 {
            // FR2: no recents — truthful empty until 2+ chars.
            self.update_section_labels(
                "Matches",
                if trimmed == 1 {
                    "Type at least 2 characters"
                } else {
                    "Type 2+ chars to filter"
                },
            );
            "Type at least 2 characters".to_string()
        } else if hits.is_empty() {
            self.update_section_labels("Matches", "0 files");
            if indexing {
                "Indexing…".to_string()
            } else if let Some(name) = folder_label {
                format!("No matching files in {name}")
            } else {
                "No matching files".to_string()
            }
        } else {
            let n = hits.len();
            let hint = if n == 1 {
                "1 file".to_string()
            } else {
                format!("{n} files")
            };
            self.update_section_labels("Matches", &hint);
            String::new()
        };
        *self.filtered.borrow_mut() = hits;
        self.selected.set(0);
        self.apply_empty_msg(&empty_msg);
        self.rebuild_rows();
    }

    fn refilter_content(&self) {
        let query = self.search.stringValue().to_string();
        let trimmed = query.trim().chars().count();
        let no_workspace = self.active_root.borrow().is_none();
        if no_workspace {
            *self.content_hits.borrow_mut() = Vec::new();
            self.update_section_labels("Content", "");
            self.apply_empty_msg("Open a Terminal folder first");
            self.rebuild_rows();
            return;
        }
        if trimmed < CONTENT_SEARCH_MIN_CHARS {
            // FR-B2: do not start a heavy scan.
            self.content_gen.fetch_add(1, Ordering::SeqCst);
            *self.content_hits.borrow_mut() = Vec::new();
            self.update_section_labels("Content", "Type at least 3 characters");
            self.apply_empty_msg("Type at least 3 characters");
            self.rebuild_rows();
            return;
        }
        let Some(root) = self.active_root.borrow().clone() else {
            return;
        };
        let scope = self.search_scope.borrow().clone();
        // FR5: walk only the scoped absolute path; remap hits to Terminal-root-relative.
        let search_root = match scope.as_deref() {
            Some(s) if !s.is_empty() => root.join(s),
            _ => root.clone(),
        };
        self.update_section_labels("Content", "Searching…");
        self.apply_empty_msg("Searching…");
        *self.content_hits.borrow_mut() = Vec::new();
        self.rebuild_rows();
        let gen = self.content_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let q = query.trim().to_string();
        let owner = self as *const QuickOpenController as usize;
        std::thread::spawn(move || {
            let mut hits = search_workspace_contents(
                &search_root,
                &q,
                CONTENT_SEARCH_MAX_HITS,
                CONTENT_SEARCH_MAX_FILE_BYTES,
            );
            if let Some(s) = scope.as_deref().filter(|s| !s.is_empty()) {
                hits = hits
                    .into_iter()
                    .map(|h| remap_content_hit_under_scope(h, s))
                    .collect();
            }
            DispatchQueue::main().exec_async(move || {
                let ctrl = unsafe { &*(owner as *const QuickOpenController) };
                if ctrl.content_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if ctrl.mode.get() != SearchMode::Content || !ctrl.is_visible() {
                    return;
                }
                let n = hits.len();
                let empty_msg = if hits.is_empty() {
                    ctrl.update_section_labels("Content", "0 matches");
                    "No matching contents"
                } else {
                    let hint = if n == 1 {
                        "1 match".to_string()
                    } else {
                        format!("{n} matches")
                    };
                    ctrl.update_section_labels("Content", &hint);
                    ""
                };
                *ctrl.content_hits.borrow_mut() = hits;
                ctrl.selected.set(0);
                ctrl.apply_empty_msg(empty_msg);
                ctrl.rebuild_rows();
            });
        });
    }

    fn apply_empty_msg(&self, empty_msg: &str) {
        if empty_msg.is_empty() {
            unsafe {
                self.empty.setHidden(true);
                self.scroll.setHidden(false);
            }
        } else {
            unsafe {
                self.empty.setStringValue(&NSString::from_str(empty_msg));
                self.empty.setHidden(false);
                // Keep scroll visible when we have a soft prompt but still show empty overlay.
                // Hide list when there are no rows to avoid a blank strip under the message.
                self.scroll.setHidden(true);
            }
        }
    }

    fn clear_rows(&self) {
        unsafe {
            let subviews = self.list_host.subviews();
            for v in subviews.iter() {
                v.removeFromSuperview();
            }
        }
    }

    fn rebuild_rows(&self) {
        self.clear_rows();
        let selected = self.selected.get();
        enum RowData {
            Path(String),
            Content { path: String, line: usize, preview: String },
        }
        let rows: Vec<RowData> = match self.mode.get() {
            SearchMode::Path => self
                .filtered
                .borrow()
                .iter()
                .cloned()
                .map(RowData::Path)
                .collect(),
            SearchMode::Content => self
                .content_hits
                .borrow()
                .iter()
                .map(|h| RowData::Content {
                    path: h.path.clone(),
                    line: h.line,
                    preview: h.preview.clone(),
                })
                .collect(),
        };
        if rows.is_empty() {
            return;
        }
        let row_count = rows.len();
        let width = PANEL_W - 2.0 * tokens::SPACE_3;
        // At least as tall as the scroll clip — short docs sit at the bottom of
        // NSScrollView otherwise (same pattern as session_picker).
        let list_h = PANEL_H - LIST_TOP_PAD - FOOTER_H;
        let content_h = (row_count as f64 * list_row_h()).max(list_h);
        unsafe {
            self.list_host.setFrame(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(width, content_h),
            ));
        }
        for (i, row) in rows.iter().enumerate() {
            let y = content_h - ((i as f64 + 1.0) * list_row_h());
            let row_h = list_row_h() - 2.0;
            let host = unsafe {
                let v = NSView::alloc(self.mtm);
                let v: Retained<NSView> = msg_send![
                    v,
                    initWithFrame: NSRect::new(NSPoint::new(0.0, y), NSSize::new(width, row_h))
                ];
                v
            };
            if i == selected {
                paint_card(
                    &host,
                    Rgb {
                        r: tokens::CREAM_DARK_R,
                        g: tokens::CREAM_DARK_G,
                        b: tokens::CREAM_DARK_B,
                    },
                    Rgb {
                        r: tokens::CREAM_DARK_R,
                        g: tokens::CREAM_DARK_G,
                        b: tokens::CREAM_DARK_B,
                    },
                    6.0,
                );
            }

            let (title_s, sub_s, symbol) = match row {
                RowData::Path(p) => (
                    file_name_of(p).to_string(),
                    p.clone(),
                    "doc.text",
                ),
                RowData::Content { path, line, preview } => (
                    format!("{}:{line}", file_name_of(path)),
                    format!("{path}  —  {preview}"),
                    "text.magnifyingglass",
                ),
            };

            let icon = rounded_button(
                self.mtm,
                "",
                NSRect::new(NSPoint::new(tokens::SPACE_2, row_h - 30.0), NSSize::new(22.0, 22.0)),
            );
            apply_symbol_icon(&icon, symbol, "File");
            unsafe {
                let _: () = msg_send![&*icon, setBordered: false];
                let _: () = msg_send![&*icon, setEnabled: false];
            }

            let text_x = tokens::SPACE_2 + 28.0;
            let text_w = width - text_x - tokens::SPACE_3;
            let title = label(
                self.mtm,
                &title_s,
                NSRect::new(NSPoint::new(text_x, row_h - 26.0), NSSize::new(text_w, 18.0)),
            );
            { title.setFont(Some(&ui_font_bold(tokens::font_ui()))) };
            single_line(&title);
            let sub = label(
                self.mtm,
                &sub_s,
                NSRect::new(NSPoint::new(text_x, row_h - 44.0), NSSize::new(text_w, 16.0)),
            );
            {
                sub.setFont(Some(&mono_font(tokens::font_small())));
                sub.setTextColor(Some(&muted()));
            }
            single_line(&sub);

            let hit = rounded_button(
                self.mtm,
                "",
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, row_h)),
            );
            unsafe {
                let _: () = msg_send![&*hit, setTransparent: true];
                hit.setTag((i as isize) + 1);
                if let Some(target) = self.target.get() {
                    hit.setTarget(Some(&*target));
                    hit.setAction(Some(sel!(quickOpenPickRow:)));
                }
                host.addSubview(&icon);
                host.addSubview(&title);
                host.addSubview(&sub);
                host.addSubview(&hit);
                self.list_host.addSubview(&host);
            }
        }
        let _ = &self.scroll;
    }

    fn install_key_monitor(&self) {
        self.remove_key_monitor();
        let owner = self as *const QuickOpenController as usize;
        let monitor = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::KeyDown,
                &block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                    let ev = event.as_ref();
                    let ctrl = owner as *mut QuickOpenController;
                    if ctrl.is_null() {
                        return event.as_ptr();
                    }
                    // While the scope sheet is up, let AppKit own Esc/keys (AC4).
                    if (*ctrl).scope_sheet_open.get() {
                        return event.as_ptr();
                    }
                    let key = ev
                        .charactersIgnoringModifiers()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let flags = ev.modifierFlags();
                    // ⌘V must paste into the search field (field-editor / menu paste
                    // often misses a floating child NSPanel). Other Cmd chords pass.
                    if flags.contains(NSEventModifierFlags::Command)
                        && !flags.contains(NSEventModifierFlags::Control)
                        && !flags.contains(NSEventModifierFlags::Shift)
                    {
                        let ch = key.to_lowercase();
                        if ch == "v" {
                            (*ctrl).paste_into_search();
                            return std::ptr::null_mut();
                        }
                        return event.as_ptr();
                    }
                    if flags.contains(NSEventModifierFlags::Command) {
                        return event.as_ptr();
                    }
                    let code = ev.keyCode();
                    // Prefer keyCode — synthetic/CGEvent keys often have empty characters.
                    if code == KEY_ESCAPE || key == "\u{1b}" {
                        (*ctrl).dispatch_cancel();
                        return std::ptr::null_mut();
                    }
                    if code == KEY_RETURN || code == KEY_KEYPAD_ENTER || key == "\r" || key == "\n"
                    {
                        (*ctrl).dispatch_confirm();
                        return std::ptr::null_mut();
                    }
                    // Down=125, Up=126
                    if code == 125 {
                        (*ctrl).move_selection(1);
                        std::ptr::null_mut()
                    } else if code == 126 {
                        (*ctrl).move_selection(-1);
                        std::ptr::null_mut()
                    } else {
                        event.as_ptr()
                    }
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

impl Drop for QuickOpenController {
    fn drop(&mut self) {
        self.remove_key_monitor();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_of_basename() {
        assert_eq!(file_name_of("apps/paiku-native/src/main.rs"), "main.rs");
        assert_eq!(file_name_of("AGENTS.md"), "AGENTS.md");
    }

    #[test]
    fn folder_basename_from_path() {
        assert_eq!(
            folder_basename(Some(Path::new("/Volumes/T7/ex-work/work/paiku-app"))),
            Some("paiku-app".into())
        );
        assert_eq!(folder_basename(None), None);
    }

    #[test]
    fn user_visible_placeholders_are_agent_agnostic() {
        for s in [
            "Type a file path…",
            "Search file contents…",
            "Open a Terminal folder first",
            "Type at least 2 characters",
            "Type 2+ chars to filter",
            "No matching files",
            "No matching contents",
            "Go to File",
            "Files",
            "Content",
            "Open",
            "Cancel",
            "Search in folder…",
            "Search in Folder",
            "Choose",
            "Narrow Go to File to a folder inside the Terminal folder.",
        ] {
            let lower = s.to_lowercase();
            assert!(!lower.contains("claude"), "{s}");
            assert!(!lower.contains("codex"), "{s}");
            assert!(!lower.contains("cursor"), "{s}");
        }
    }
}
