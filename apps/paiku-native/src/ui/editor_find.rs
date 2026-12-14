//! Find bar for the Terminal editor preview. Chrome sits beside the text view.
//! Search is a case-insensitive substring of the string the preview is showing.

use crate::ui::theme::Rgb;
use crate::ui::tokens;
use crate::ui::widgets::{chrome_button, label, paint_rgb, tint_chrome_button};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSButton, NSControl, NSControlTextEditingDelegate, NSTextField, NSTextFieldDelegate, NSTextView,
    NSView,
};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};

pub const FIND_BAR_H: f64 = 32.0;

struct FindBridgeIvars {
    owner: Cell<usize>,
    on_query: Cell<Option<fn(usize)>>,
    on_next: Cell<Option<fn(usize)>>,
    on_prev: Cell<Option<fn(usize)>>,
    on_dismiss: Cell<Option<fn(usize)>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuEditorFindBridge"]
    #[ivars = FindBridgeIvars]
    struct FindBridge;

    unsafe impl NSObjectProtocol for FindBridge {}

    unsafe impl NSControlTextEditingDelegate for FindBridge {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, _notification: &NSNotification) {
            fire(self.ivars().owner.get(), self.ivars().on_query.get());
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_text_view_do_command_by_selector(
            &self,
            _control: &NSControl,
            _text_view: &NSTextView,
            command_selector: objc2::runtime::Sel,
        ) -> Bool {
            if command_selector == sel!(insertNewline:)
                || command_selector == sel!(insertNewlineIgnoringFieldEditor:)
            {
                fire(self.ivars().owner.get(), self.ivars().on_next.get());
                return Bool::YES;
            }
            if command_selector == sel!(cancelOperation:) {
                fire(self.ivars().owner.get(), self.ivars().on_dismiss.get());
                return Bool::YES;
            }
            Bool::NO
        }
    }

    unsafe impl NSTextFieldDelegate for FindBridge {}

    impl FindBridge {
        #[unsafe(method(findNext:))]
        fn find_next(&self, _sender: Option<&AnyObject>) {
            fire(self.ivars().owner.get(), self.ivars().on_next.get());
        }

        #[unsafe(method(findPrev:))]
        fn find_prev(&self, _sender: Option<&AnyObject>) {
            fire(self.ivars().owner.get(), self.ivars().on_prev.get());
        }
    }
);

fn fire(owner: usize, cb: Option<fn(usize)>) {
    if owner == 0 {
        return;
    }
    if let Some(cb) = cb {
        cb(owner);
    }
}

impl FindBridge {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FindBridgeIvars {
            owner: Cell::new(0),
            on_query: Cell::new(None),
            on_next: Cell::new(None),
            on_prev: Cell::new(None),
            on_dismiss: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct FindBar {
    bar: Retained<NSView>,
    field: Retained<NSTextField>,
    count: Retained<NSTextField>,
    btn_prev: Retained<NSButton>,
    btn_next: Retained<NSButton>,
    bridge: Retained<FindBridge>,
    open: Cell<bool>,
    query_empty: Cell<bool>,
    hits: RefCell<Vec<(usize, usize)>>,
    index: Cell<Option<usize>>,
}

impl FindBar {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let bar = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(200.0, FIND_BAR_H))
            ];
            v.setHidden(true);
            v
        };
        let field = unsafe {
            let f = NSTextField::alloc(mtm);
            let f: Retained<NSTextField> = msg_send![
                f,
                initWithFrame: NSRect::new(NSPoint::new(6.0, 4.0), NSSize::new(120.0, 24.0))
            ];
            f.setPlaceholderString(Some(&NSString::from_str("Find")));
            f.setFont(Some(&crate::ui::fonts::ui_font(tokens::font_ui())));
            f
        };
        let count = label(
            mtm,
            "",
            NSRect::new(NSPoint::new(0.0, 6.0), NSSize::new(64.0, 18.0)),
        );
        let btn_prev = chrome_button(
            mtm,
            "Previous",
            NSRect::new(NSPoint::new(0.0, 4.0), NSSize::new(84.0, 24.0)),
        );
        let btn_next = chrome_button(
            mtm,
            "Next",
            NSRect::new(NSPoint::new(0.0, 4.0), NSSize::new(64.0, 24.0)),
        );
        let bridge = FindBridge::new(mtm);
        unsafe {
            let target: &AnyObject = &*Retained::as_ptr(&bridge).cast::<AnyObject>();
            btn_prev.setTarget(Some(target));
            btn_prev.setAction(Some(sel!(findPrev:)));
            btn_next.setTarget(Some(target));
            btn_next.setAction(Some(sel!(findNext:)));
            let _: () = msg_send![&*btn_prev, setToolTip: &*NSString::from_str("Previous match")];
            let _: () = msg_send![&*btn_next, setToolTip: &*NSString::from_str("Next match")];
            field.setDelegate(Some(ProtocolObject::from_ref(&*bridge)));
            bar.addSubview(&field);
            bar.addSubview(&count);
            bar.addSubview(&btn_prev);
            bar.addSubview(&btn_next);
        }
        let prefs = paiku_host::terminal_prefs::load_prefs();
        let editor = crate::ui::theme::get_preset(&prefs.editor_theme_id);
        let me = Self {
            bar,
            field,
            count,
            btn_prev,
            btn_next,
            bridge,
            open: Cell::new(false),
            query_empty: Cell::new(true),
            hits: RefCell::new(Vec::new()),
            index: Cell::new(None),
        };
        me.apply_colors(editor.editor.background, editor.editor.foreground);
        me
    }

    pub fn view(&self) -> &NSView {
        &self.bar
    }

    /// `owner` is the TerminalController address. Callbacks run on the main thread
    /// from the field editor, the same way the terminal link hook does.
    pub fn bind(
        &self,
        owner: usize,
        on_query: fn(usize),
        on_next: fn(usize),
        on_prev: fn(usize),
        on_dismiss: fn(usize),
    ) {
        let iv = self.bridge.ivars();
        iv.owner.set(owner);
        iv.on_query.set(Some(on_query));
        iv.on_next.set(Some(on_next));
        iv.on_prev.set(Some(on_prev));
        iv.on_dismiss.set(Some(on_dismiss));
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn set_open(&self, open: bool) {
        self.open.set(open);
        self.bar.setHidden(!open);
    }

    pub fn place(&self, frame: NSRect, visible: bool) {
        unsafe {
            self.bar.setFrame(frame);
            self.bar.setHidden(!visible);
        }
        self.layout_controls(frame.size.width, frame.size.height);
    }

    pub fn query(&self) -> String {
        self.field.stringValue().to_string()
    }

    pub fn focus(&self, select_all: bool) {
        let Some(window) = self.bar.window() else {
            return;
        };
        let _ = window.makeFirstResponder(Some(self.field.as_ref()));
        if select_all {
            unsafe {
                let _: () = msg_send![&*self.field, selectText: Option::<&AnyObject>::None];
            }
        }
    }

    pub fn is_field_editing(&self) -> bool {
        let Some(window) = self.bar.window() else {
            return false;
        };
        let Some(fr) = window.firstResponder() else {
            return false;
        };
        let fr_ptr = Retained::as_ptr(&fr) as *const std::ffi::c_void;
        if let Some(editor) = self.field.currentEditor() {
            if Retained::as_ptr(&editor) as *const std::ffi::c_void == fr_ptr {
                return true;
            }
        }
        Retained::as_ptr(&self.field) as *const std::ffi::c_void == fr_ptr
    }

    pub fn apply_colors(&self, background: Rgb, foreground: Rgb) {
        paint_rgb(&self.bar, background);
        tint_chrome_button(&self.btn_prev, foreground);
        tint_chrome_button(&self.btn_next, foreground);
        unsafe {
            self.field.setTextColor(Some(&foreground.ns_color()));
            self.count.setTextColor(Some(&foreground.ns_color()));
        }
    }

    /// Byte ranges into the displayed preview string. `reset` jumps to the first hit.
    pub fn store_hits(&self, query: &str, hits: Vec<(usize, usize)>, reset: bool) -> Option<usize> {
        let empty = query.is_empty();
        self.query_empty.set(empty);
        let len = hits.len();
        let idx = if empty || len == 0 {
            None
        } else if reset {
            Some(0)
        } else {
            match self.index.get() {
                Some(i) if i < len => Some(i),
                Some(_) => Some(len - 1),
                None => Some(0),
            }
        };
        *self.hits.borrow_mut() = hits;
        self.index.set(idx);
        self.paint_count();
        idx
    }

    /// Next (`delta` > 0) wraps to the start. Previous wraps to the end.
    pub fn step(&self, delta: isize) -> Option<(usize, usize)> {
        let len = self.hits.borrow().len();
        if len == 0 || self.query_empty.get() {
            return None;
        }
        let next = match self.index.get() {
            Some(i) => step_index(len, i, delta),
            None if delta < 0 => len - 1,
            None => 0,
        };
        self.index.set(Some(next));
        let hit = self.hits.borrow().get(next).copied();
        self.paint_count();
        hit
    }

    fn paint_count(&self) {
        let text = if self.query_empty.get() {
            String::new()
        } else {
            let n = self.hits.borrow().len();
            if n == 0 {
                "No matches".to_string()
            } else {
                let i = self.index.get().unwrap_or(0);
                format!("{} of {}", i + 1, n)
            }
        };
        self.count.setStringValue(&NSString::from_str(&text));
    }

    fn layout_controls(&self, w: f64, h: f64) {
        let pad = 6.0;
        let gap = 4.0;
        let (count_w, prev_w, next_w) = if w >= 320.0 {
            (68.0, 84.0, 64.0)
        } else if w >= 220.0 {
            (0.0, 84.0, 64.0)
        } else {
            (0.0, 72.0, 52.0)
        };
        let btn_h = (h - 8.0).clamp(18.0, 24.0);
        let btn_y = ((h - btn_h) * 0.5).max(0.0);
        let next_x = (w - pad - next_w).max(0.0);
        let prev_x = (next_x - gap - prev_w).max(0.0);
        let count_x = if count_w > 0.0 {
            (prev_x - gap - count_w).max(0.0)
        } else {
            prev_x
        };
        let field_right = if count_w > 0.0 { count_x } else { prev_x };
        let field_w = (field_right - gap - pad).max(16.0);
        unsafe {
            self.field.setFrame(NSRect::new(
                NSPoint::new(pad, btn_y),
                NSSize::new(field_w, btn_h),
            ));
            self.count.setFrame(NSRect::new(
                NSPoint::new(count_x, btn_y),
                NSSize::new(count_w.max(0.0), btn_h),
            ));
            self.count.setHidden(count_w <= 0.0);
            self.btn_prev.setFrame(NSRect::new(
                NSPoint::new(prev_x, btn_y),
                NSSize::new(prev_w, btn_h),
            ));
            self.btn_next.setFrame(NSRect::new(
                NSPoint::new(next_x, btn_y),
                NSSize::new(next_w, btn_h),
            ));
        }
    }
}

/// Case-insensitive substring spans as byte offsets. Empty query matches nothing.
/// Hits do not overlap.
pub fn find_case_insensitive(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let q: Vec<char> = query.chars().collect();
    if q.is_empty() || chars.len() < q.len() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut i = 0;
    while i + q.len() <= chars.len() {
        let matched = q
            .iter()
            .enumerate()
            .all(|(k, qc)| same_char_ignore_case(chars[i + k].1, *qc));
        if matched {
            let start = chars[i].0;
            let end_i = i + q.len();
            let end = if end_i < chars.len() {
                chars[end_i].0
            } else {
                text.len()
            };
            hits.push((start, end));
            i += q.len().max(1);
        } else {
            i += 1;
        }
    }
    hits
}

fn same_char_ignore_case(a: char, b: char) -> bool {
    let mut ac = a.to_lowercase();
    let mut bc = b.to_lowercase();
    loop {
        match (ac.next(), bc.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x == y => continue,
            _ => return false,
        }
    }
}

/// UTF-16 location and length for an `NSTextView` range.
pub fn utf16_span(text: &str, byte_start: usize, byte_end: usize) -> (usize, usize) {
    let start = text
        .get(..byte_start)
        .map(|s| s.encode_utf16().count())
        .unwrap_or(0);
    let len = text
        .get(byte_start..byte_end)
        .map(|s| s.encode_utf16().count())
        .unwrap_or(0);
    (start, len)
}

pub fn step_index(len: usize, current: usize, delta: isize) -> usize {
    let n = len as isize;
    if n <= 0 {
        return 0;
    }
    let base = (current as isize).rem_euclid(n);
    (base + delta).rem_euclid(n) as usize
}

/// Markdown previews use `NSTextTable`; selection + `showFindIndicatorForRange`
/// crashes AppKit in `drawBackgroundForBlock`. Those paths use temporary
/// layout-manager attributes instead (see `reveal_find_span`).
pub fn uses_temporary_find_highlight(path: &str) -> bool {
    crate::ui::preview_text::is_markdown_path(path)
}

/// Soft find yellow (~system find indicator) for temporary background highlight.
pub fn find_highlight_color() -> objc2::rc::Retained<objc2_app_kit::NSColor> {
    unsafe {
        objc2_app_kit::NSColor::colorWithCalibratedRed_green_blue_alpha(1.0, 0.86, 0.28, 0.55)
    }
}

/// Drop any previous temporary find background on the preview.
pub fn clear_temporary_find_highlight(tv: &NSTextView) {
    let len = tv.string().length();
    if len == 0 {
        return;
    }
    unsafe {
        let Some(lm) = tv.layoutManager() else {
            return;
        };
        lm.removeTemporaryAttribute_forCharacterRange(
            objc2_app_kit::NSBackgroundColorAttributeName,
            objc2_foundation::NSRange::new(0, len),
        );
    }
}

/// Highlight `range` via layout-manager temporary attributes (no selection /
/// find-indicator). Safe across `NSTextTable` cells.
pub fn apply_temporary_find_highlight(tv: &NSTextView, range: objc2_foundation::NSRange) {
    if range.length == 0 {
        return;
    }
    clear_temporary_find_highlight(tv);
    let color = find_highlight_color();
    unsafe {
        let Some(lm) = tv.layoutManager() else {
            return;
        };
        let value: &AnyObject =
            &*(objc2::rc::Retained::as_ptr(&color) as *const objc2_app_kit::NSColor
                as *const AnyObject);
        lm.addTemporaryAttribute_value_forCharacterRange(
            objc2_app_kit::NSBackgroundColorAttributeName,
            value,
            range,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_hits_wrap_and_empty_query_is_none() {
        let text = "one Alpha two ALPHA three";
        assert!(find_case_insensitive(text, "").is_empty());
        let hits = find_case_insensitive(text, "alpha");
        assert_eq!(hits.len(), 2);
        assert_eq!(text[hits[0].0..hits[0].1].to_lowercase(), "alpha");
        assert_eq!(text[hits[1].0..hits[1].1].to_lowercase(), "alpha");
        assert_eq!(step_index(2, 0, 1), 1);
        assert_eq!(step_index(2, 1, 1), 0);
        assert_eq!(step_index(2, 0, -1), 1);
        assert_eq!(step_index(2, 1, -1), 0);
    }

    #[test]
    fn unicode_fold_maps_to_utf16() {
        let text = "héllo HÉLLO";
        let hits = find_case_insensitive(text, "héllo");
        assert_eq!(hits.len(), 2);
        let (loc, len) = utf16_span(text, hits[1].0, hits[1].1);
        assert_eq!(len, "héllo".encode_utf16().count());
        assert_eq!(loc, text[..hits[1].0].encode_utf16().count());
        assert_eq!(&text[hits[1].0..hits[1].1].to_lowercase(), "héllo");
    }

    #[test]
    fn markdown_paths_use_temporary_find_highlight() {
        assert!(uses_temporary_find_highlight("notes/table.md"));
        assert!(uses_temporary_find_highlight("x.MARKDOWN"));
        assert!(uses_temporary_find_highlight("doc.mdx"));
        assert!(!uses_temporary_find_highlight("src/main.rs"));
        assert!(!uses_temporary_find_highlight("README.txt"));
    }

    #[test]
    fn temporary_find_highlight_survives_repeated_next_on_table_md() {
        use crate::ui::preview_text::set_text_file_preview;
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSScrollView;
        use objc2_foundation::{NSPoint, NSRect, NSSize};

        // Offscreen text view (same pattern as preview_text tests).
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(360.0, 480.0));
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        let tv = unsafe {
            let t = NSTextView::alloc(mtm);
            let t: Retained<NSTextView> = msg_send![t, initWithFrame: frame];
            t
        };
        scroll.setDocumentView(Some(&*tv));

        let md = "\
# Find crash fixture

| Col | Note |
| --- | --- |
| alpha | first hit alpha |
| beta | second hit alpha |

Plain alpha outside the table.
";
        set_text_file_preview(&tv, "notes/find-table.md", md);
        let text = tv.string().to_string();
        let hits = find_case_insensitive(&text, "alpha");
        assert!(
            hits.len() >= 2,
            "expected ≥2 alpha hits in painted MD, got {} in {text:?}",
            hits.len()
        );
        // Reproduce the 0.4.29 crash recipe: reveal first, then second, then first again.
        for &(start, end) in hits.iter().chain(hits.first()) {
            let (loc, len) = utf16_span(&text, start, end);
            assert!(len > 0);
            apply_temporary_find_highlight(&tv, objc2_foundation::NSRange::new(loc, len));
            unsafe {
                tv.setSelectedRange(objc2_foundation::NSRange::new(0, 0));
                tv.scrollRangeToVisible(objc2_foundation::NSRange::new(loc, len));
            }
        }
        clear_temporary_find_highlight(&tv);
    }
}
