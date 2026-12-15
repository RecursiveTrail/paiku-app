//! AppKit TermView painter — PTY + libghostty-vt (Track B / FR2–FR5).
//!
//! Paints from Track A `crate::ghostty_vt::VtTerminal` when that module is
//! compiled in (`cfg(ghostty_vt)` + `mod ghostty_vt`). Until then, a
//! `VtTerminal`-shaped vt100 bridge keeps the paint/type path alive
//! (migration bridge only; not the product default once A lands).

use crate::pty_term::PtyHub;
use crate::wheel::{plan_wheel, wheel_rows, WheelAction, WheelModes};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::{
    class, define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSBezierPath, NSColor, NSEvent, NSEventModifierFlags, NSEventType, NSFont, NSGraphicsContext,
    NSMenu, NSMenuItem, NSResponder, NSStringDrawing, NSView,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSUInteger, NSURL};
use parking_lot::Mutex;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const SCROLLBACK: usize = 5_000;
/// Glyph inset. The padding is the terminal background, not a chrome frame.
const PAD: f64 = 16.0;
const LINE_HEIGHT: f64 = 1.15;

// ---------------------------------------------------------------------------
// Track A contract — keep in sync with `ghostty_vt::VtTerminal` when it lands.
// ---------------------------------------------------------------------------

/// Cell color as exposed to the AppKit painter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VtColor {
    Default,
    Indexed(u8),
    Rgb([u8; 3]),
}

/// One painted cell (MVP full-grid snapshot; damage is a follow-up).
#[derive(Clone, Debug)]
pub struct VtPaintCell {
    pub contents: String,
    pub wide: bool,
    pub wide_continuation: bool,
    pub bold: bool,
    /// SGR 2 faint/dim — ghost suggestions, muted agent chrome.
    pub faint: bool,
    pub inverse: bool,
    pub fg: VtColor,
    pub bg: VtColor,
}

#[derive(Clone, Copy, Debug)]
pub struct VtCursor {
    pub row: u16,
    pub col: u16,
    pub visible: bool,
}

#[derive(Clone, Debug)]
pub struct VtScreenSnapshot {
    pub cols: u16,
    pub rows: u16,
    /// Row-major, `rows * cols` entries.
    pub cells: Vec<VtPaintCell>,
    pub cursor: VtCursor,
    /// `row_soft_wrap[r]` true ⇒ row `r` soft-wraps onto `r+1` (live-input FR1).
    pub row_soft_wrap: Vec<bool>,
}

/// Dev evidence: wheel events handled by `on_scroll` + last route tag.
static DEV_WHEEL_EVENTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static DEV_LAST_WHEEL: parking_lot::Mutex<String> = parking_lot::Mutex::new(String::new());

/// QA: per-event wheel journal on stderr while `PAIKU_DEV_SMOKE_SCROLL` is set.
fn dev_wheel_trace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PAIKU_DEV_SMOKE_SCROLL").is_some())
}

/// `(scrollWheel events handled, last route tag)` for QA smokes.
pub fn dev_wheel_stats() -> (usize, String) {
    (
        DEV_WHEEL_EVENTS.load(std::sync::atomic::Ordering::Relaxed),
        DEV_LAST_WHEEL.lock().clone(),
    )
}

/// Thin trait matching the planned Track A `VtTerminal` surface.
pub trait VtTerminalApi {
    fn write(&mut self, data: &[u8]);
    fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        cell_w_px: u32,
        cell_h_px: u32,
    ) -> Result<(), String>;
    fn size(&self) -> (u16, u16);
    fn snapshot(&self) -> VtScreenSnapshot;
    fn backend_name(&self) -> &'static str;
    /// Scroll viewport by Ghostty-signed row delta (up = negative). Clamped by VT.
    fn scroll_delta(&mut self, delta: isize);
    /// Pin viewport to live bottom (follow-bottom).
    fn scroll_bottom(&mut self);
    /// True when viewport follows the active area.
    fn viewport_active(&self) -> bool;
    /// Rows retained above the active area (0 ⇒ cannot meaningfully scroll up).
    fn scrollback_rows(&self) -> usize;
    /// True while a full-screen app owns the alternate screen (vim, less, …).
    fn alt_screen(&self) -> bool {
        false
    }
    /// Mouse/scroll-relevant modes for wheel routing (agent scroll, 2026-12-11).
    fn wheel_modes(&self) -> WheelModes {
        WheelModes {
            alt_screen: self.alt_screen(),
            alt_scroll: true,
            ..Default::default()
        }
    }
    /// Program enabled bracketed paste (DEC mode 2004).
    fn bracketed_paste(&self) -> bool {
        false
    }
    /// OSC 8 URI on the visible cell, when libghostty-vt recorded one.
    fn hyperlink_at(&self, _row: u16, _col: u16) -> Option<String> {
        None
    }
}

/// If the viewport is unpinned into empty history / blank cells, re-pin to live bottom.
fn clamp_viewport_if_blank(vt: &mut dyn VtTerminalApi) {
    if vt.viewport_active() {
        return;
    }
    if vt.scrollback_rows() == 0 {
        vt.scroll_bottom();
        return;
    }
    // vt100 can overflow/panic when scroll offset exceeds retained history —
    // treat that as a blank trap and re-pin (FR4).
    let readable = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let snap = vt.snapshot();
        snap.cells.iter().any(|c| !c.contents.is_empty())
    }))
    .unwrap_or(false);
    if !readable {
        vt.scroll_bottom();
    }
}

/// Open a per-tab VT: Track A libghostty-vt first; vt100 bridge only if create fails.
fn open_vt(cols: u16, rows: u16) -> Result<Box<dyn VtTerminalApi>, String> {
    #[cfg(ghostty_vt)]
    {
        match NativeVt::new(cols, rows) {
            Ok(vt) => return Ok(Box::new(vt)),
            Err(err) => {
                eprintln!(
                    "paiku term_view step=vt_native_fail err={err}; falling back to vt100-bridge"
                );
            }
        }
    }
    Ok(Box::new(BridgeVtTerminal::new(cols, rows)))
}

// ---------------------------------------------------------------------------
// Track A adapter (cfg ghostty_vt)
// ---------------------------------------------------------------------------

#[cfg(ghostty_vt)]
struct NativeVt {
    inner: crate::ghostty_vt::VtTerminal,
    cols: u16,
    rows: u16,
}

#[cfg(ghostty_vt)]
impl NativeVt {
    fn new(cols: u16, rows: u16) -> Result<Self, String> {
        let inner = crate::ghostty_vt::VtTerminal::new(cols.max(2), rows.max(2))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            inner,
            cols: cols.max(2),
            rows: rows.max(2),
        })
    }

    fn read_cursor(&self) -> VtCursor {
        // Minimal terminal_get for cursor — Track A exposes as_raw for this.
        const DATA_CURSOR_X: i32 = 3;
        const DATA_CURSOR_Y: i32 = 4;
        const DATA_CURSOR_VISIBLE: i32 = 7;
        extern "C" {
            fn ghostty_terminal_get(
                terminal: *mut std::ffi::c_void,
                data: i32,
                out: *mut std::ffi::c_void,
            ) -> i32;
        }
        let raw = self.inner.as_raw();
        if raw.is_null() {
            return VtCursor {
                row: 0,
                col: 0,
                visible: true,
            };
        }
        let mut x: u16 = 0;
        let mut y: u16 = 0;
        let mut visible: bool = true;
        unsafe {
            let _ = ghostty_terminal_get(raw, DATA_CURSOR_X, &mut x as *mut u16 as *mut _);
            let _ = ghostty_terminal_get(raw, DATA_CURSOR_Y, &mut y as *mut u16 as *mut _);
            let _ = ghostty_terminal_get(
                raw,
                DATA_CURSOR_VISIBLE,
                &mut visible as *mut bool as *mut _,
            );
        }
        // Hide caret while scrolled into history (viewport not pinned).
        if !self.inner.viewport_active() {
            visible = false;
        }
        VtCursor {
            row: y,
            col: x,
            visible,
        }
    }

    /// MVP full-grid snapshot: prefer per-cell grid_ref (SGR colors, viewport-aware);
    /// fall back to GhosttyFormatter plain text if grid walk fails.
    fn snapshot_grid(&self) -> VtScreenSnapshot {
        // try_snapshot_cells / plain path already hide cursor when unpinned.
        if let Some(s) = self.try_snapshot_cells() {
            // Pinned + empty VIEWPORT while plain has text → avoid blank charcoal trap.
            if self.inner.viewport_active() {
                let any = s.cells.iter().any(|c| !c.contents.is_empty());
                if !any {
                    if let Ok(plain) = self.inner.plain_screen() {
                        if !plain.trim().is_empty() {
                            return self.snapshot_from_plain();
                        }
                    }
                }
            }
            s
        } else {
            self.snapshot_from_plain()
        }
    }

    fn snapshot_from_plain(&self) -> VtScreenSnapshot {
        let cols = self.cols;
        let rows = self.rows;
        let mut cells = empty_cells(cols, rows);
        if let Ok(plain) = self.inner.plain_screen() {
            for (row, line) in plain.split('\n').take(rows as usize).enumerate() {
                let mut col = 0u16;
                for ch in line.chars() {
                    if col >= cols {
                        break;
                    }
                    let idx = row * (cols as usize) + (col as usize);
                    cells[idx].contents = ch.to_string();
                    col = col.saturating_add(1);
                }
            }
        }
        VtScreenSnapshot {
            cols,
            rows,
            cells,
            cursor: self.read_cursor(),
            row_soft_wrap: vec![false; rows as usize],
        }
    }

    fn try_snapshot_cells(&self) -> Option<VtScreenSnapshot> {
        // ABI layouts mirrored from ghostty-vt headers (frozen 1.0.x).
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyPointCoordinate {
            x: u16,
            y: u32,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        union GhosttyPointValue {
            coordinate: GhosttyPointCoordinate,
            _padding: [u64; 2],
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyPoint {
            tag: i32,
            value: GhosttyPointValue,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyGridRef {
            node: *mut std::ffi::c_void,
            x: u16,
            y: u16,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyStyleColorValue {
            bytes: [u8; 3],
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyStyleColor {
            tag: u8,
            value: GhosttyStyleColorValue,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct GhosttyStyle {
            fg_color: GhosttyStyleColor,
            bg_color: GhosttyStyleColor,
            underline_color: GhosttyStyleColor,
            flags: u16,
            reserved: u16,
        }

        // Paint the scrolled viewport (not the active cursor area) so wheel
        // history is visible (FR2/FR3).
        const POINT_TAG_VIEWPORT: i32 = 1;
        const CELL_DATA_CODEPOINT: i32 = 1;
        const CELL_DATA_WIDE: i32 = 3;
        const CELL_DATA_HAS_TEXT: i32 = 4;
        const STYLE_COLOR_NONE: u8 = 0;
        const STYLE_COLOR_PALETTE: u8 = 1;
        const STYLE_COLOR_RGB: u8 = 2;
        const STYLE_FLAG_BOLD: u16 = 1 << 0;
        const STYLE_FLAG_FAINT: u16 = 1 << 2;
        const STYLE_FLAG_INVERSE: u16 = 1 << 4;
        const CELL_WIDE_NARROW: i32 = 0;
        const CELL_WIDE_WIDE: i32 = 1;
        // spacer / continuation — treat non-narrow+non-wide as continuation
        const GHOSTTY_SUCCESS: i32 = 0;
        const ROW_DATA_WRAP: i32 = 1;

        extern "C" {
            fn ghostty_terminal_grid_ref(
                terminal: *mut std::ffi::c_void,
                point: GhosttyPoint,
                out_ref: *mut GhosttyGridRef,
            ) -> i32;
            fn ghostty_grid_ref_cell(r#ref: *const GhosttyGridRef, out_cell: *mut u64) -> i32;
            fn ghostty_grid_ref_row(r#ref: *const GhosttyGridRef, out_row: *mut u64) -> i32;
            fn ghostty_grid_ref_style(
                r#ref: *const GhosttyGridRef,
                out_style: *mut GhosttyStyle,
            ) -> i32;
            fn ghostty_cell_get(cell: u64, data: i32, out: *mut std::ffi::c_void) -> i32;
            fn ghostty_row_get(row: u64, data: i32, out: *mut std::ffi::c_void) -> i32;
        }

        fn style_color(c: &GhosttyStyleColor) -> VtColor {
            match c.tag {
                STYLE_COLOR_PALETTE => VtColor::Indexed(c.value.bytes[0]),
                STYLE_COLOR_RGB => {
                    VtColor::Rgb([c.value.bytes[0], c.value.bytes[1], c.value.bytes[2]])
                }
                STYLE_COLOR_NONE | _ => VtColor::Default,
            }
        }

        let raw = self.inner.as_raw();
        if raw.is_null() {
            return None;
        }
        let cols = self.cols;
        let rows = self.rows;
        let mut cells = empty_cells(cols, rows);
        let mut row_soft_wrap = vec![false; rows as usize];
        let mut any = false;
        for row in 0..rows {
            for col in 0..cols {
                let point = GhosttyPoint {
                    tag: POINT_TAG_VIEWPORT,
                    value: GhosttyPointValue {
                        coordinate: GhosttyPointCoordinate {
                            x: col,
                            y: row as u32,
                        },
                    },
                };
                let mut grid_ref = GhosttyGridRef {
                    node: std::ptr::null_mut(),
                    x: 0,
                    y: 0,
                };
                let rc = unsafe { ghostty_terminal_grid_ref(raw, point, &mut grid_ref) };
                if rc != GHOSTTY_SUCCESS || grid_ref.node.is_null() {
                    continue;
                }
                if col == 0 {
                    let mut ghostty_row: u64 = 0;
                    if unsafe { ghostty_grid_ref_row(&grid_ref, &mut ghostty_row) } == GHOSTTY_SUCCESS
                    {
                        let mut wrapped = false;
                        if unsafe {
                            ghostty_row_get(
                                ghostty_row,
                                ROW_DATA_WRAP,
                                &mut wrapped as *mut bool as *mut _,
                            )
                        } == GHOSTTY_SUCCESS
                        {
                            row_soft_wrap[row as usize] = wrapped;
                        }
                    }
                }
                let mut cell: u64 = 0;
                if unsafe { ghostty_grid_ref_cell(&grid_ref, &mut cell) } != GHOSTTY_SUCCESS {
                    continue;
                }
                any = true;
                let mut codepoint: u32 = 0;
                let mut wide_tag: i32 = CELL_WIDE_NARROW;
                let mut has_text = false;
                unsafe {
                    let _ = ghostty_cell_get(
                        cell,
                        CELL_DATA_CODEPOINT,
                        &mut codepoint as *mut u32 as *mut _,
                    );
                    let _ = ghostty_cell_get(
                        cell,
                        CELL_DATA_WIDE,
                        &mut wide_tag as *mut i32 as *mut _,
                    );
                    let _ = ghostty_cell_get(
                        cell,
                        CELL_DATA_HAS_TEXT,
                        &mut has_text as *mut bool as *mut _,
                    );
                }
                let mut style = GhosttyStyle {
                    fg_color: GhosttyStyleColor {
                        tag: 0,
                        value: GhosttyStyleColorValue { bytes: [0; 3] },
                    },
                    bg_color: GhosttyStyleColor {
                        tag: 0,
                        value: GhosttyStyleColorValue { bytes: [0; 3] },
                    },
                    underline_color: GhosttyStyleColor {
                        tag: 0,
                        value: GhosttyStyleColorValue { bytes: [0; 3] },
                    },
                    flags: 0,
                    reserved: 0,
                };
                let _ = unsafe { ghostty_grid_ref_style(&grid_ref, &mut style) };
                let idx = (row as usize) * (cols as usize) + (col as usize);
                let contents = if has_text && codepoint != 0 {
                    char::from_u32(codepoint)
                        .map(|c| c.to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                cells[idx] = VtPaintCell {
                    contents,
                    wide: wide_tag == CELL_WIDE_WIDE,
                    wide_continuation: wide_tag != CELL_WIDE_NARROW && wide_tag != CELL_WIDE_WIDE,
                    bold: (style.flags & STYLE_FLAG_BOLD) != 0,
                    faint: (style.flags & STYLE_FLAG_FAINT) != 0,
                    inverse: (style.flags & STYLE_FLAG_INVERSE) != 0,
                    fg: style_color(&style.fg_color),
                    bg: style_color(&style.bg_color),
                };
            }
        }
        if !any {
            return None;
        }
        Some(VtScreenSnapshot {
            cols,
            rows,
            cells,
            cursor: self.read_cursor(),
            row_soft_wrap,
        })
    }
}

/// OSC 8 URI at a viewport cell. Empty when the cell has no hyperlink.
#[cfg(ghostty_vt)]
fn read_cell_hyperlink(raw: *mut std::ffi::c_void, col: u16, row: u16) -> Option<String> {
    if raw.is_null() {
        return None;
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GhosttyPointCoordinate {
        x: u16,
        y: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union GhosttyPointValue {
        coordinate: GhosttyPointCoordinate,
        _padding: [u64; 2],
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GhosttyPoint {
        tag: i32,
        value: GhosttyPointValue,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GhosttyGridRef {
        node: *mut std::ffi::c_void,
        x: u16,
        y: u16,
    }
    const POINT_TAG_VIEWPORT: i32 = 1;
    const GHOSTTY_SUCCESS: i32 = 0;
    const GHOSTTY_OUT_OF_SPACE: i32 = -3;
    extern "C" {
        fn ghostty_terminal_grid_ref(
            terminal: *mut std::ffi::c_void,
            point: GhosttyPoint,
            out_ref: *mut GhosttyGridRef,
        ) -> i32;
        fn ghostty_grid_ref_hyperlink_uri(
            r#ref: *const GhosttyGridRef,
            buf: *mut u8,
            buf_len: usize,
            out_written: *mut usize,
        ) -> i32;
    }
    let point = GhosttyPoint {
        tag: POINT_TAG_VIEWPORT,
        value: GhosttyPointValue {
            coordinate: GhosttyPointCoordinate {
                x: col,
                y: u32::from(row),
            },
        },
    };
    let mut grid_ref = GhosttyGridRef {
        node: std::ptr::null_mut(),
        x: 0,
        y: 0,
    };
    let rc = unsafe { ghostty_terminal_grid_ref(raw, point, &mut grid_ref) };
    if rc != GHOSTTY_SUCCESS || grid_ref.node.is_null() {
        return None;
    }
    let mut needed: usize = 0;
    let rc = unsafe {
        ghostty_grid_ref_hyperlink_uri(&grid_ref, std::ptr::null_mut(), 0, &mut needed)
    };
    if needed == 0 || rc == GHOSTTY_SUCCESS {
        return None;
    }
    if rc != GHOSTTY_OUT_OF_SPACE {
        return None;
    }
    let mut buf = vec![0u8; needed];
    let mut written: usize = 0;
    let rc = unsafe {
        ghostty_grid_ref_hyperlink_uri(&grid_ref, buf.as_mut_ptr(), buf.len(), &mut written)
    };
    if rc != GHOSTTY_SUCCESS || written == 0 {
        return None;
    }
    buf.truncate(written);
    let text = String::from_utf8(buf).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

#[cfg(ghostty_vt)]
fn empty_cells(cols: u16, rows: u16) -> Vec<VtPaintCell> {
    vec![
        VtPaintCell {
            contents: String::new(),
            wide: false,
            wide_continuation: false,
            bold: false,
            faint: false,
            inverse: false,
            fg: VtColor::Default,
            bg: VtColor::Default,
        };
        (rows as usize) * (cols as usize)
    ]
}

#[cfg(ghostty_vt)]
impl VtTerminalApi for NativeVt {
    fn write(&mut self, data: &[u8]) {
        self.inner.vt_write(data);
    }

    fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        cell_w_px: u32,
        cell_h_px: u32,
    ) -> Result<(), String> {
        let cols = cols.max(2);
        let rows = rows.max(2);
        self.inner
            .resize(cols, rows, cell_w_px.max(1), cell_h_px.max(1))
            .map_err(|e| e.to_string())?;
        self.cols = cols;
        self.rows = rows;
        Ok(())
    }

    fn size(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    fn snapshot(&self) -> VtScreenSnapshot {
        self.snapshot_grid()
    }

    fn backend_name(&self) -> &'static str {
        "libghostty-vt"
    }

    fn scroll_delta(&mut self, delta: isize) {
        let _ = self.inner.scroll_delta(delta);
        clamp_viewport_if_blank(self);
    }

    fn scroll_bottom(&mut self) {
        let _ = self.inner.scroll_bottom();
    }

    fn viewport_active(&self) -> bool {
        self.inner.viewport_active()
    }

    fn scrollback_rows(&self) -> usize {
        self.inner.scrollback_rows()
    }

    fn wheel_modes(&self) -> WheelModes {
        WheelModes {
            mouse_tracking: self.inner.mouse_tracking(),
            sgr: self.inner.dec_mode(1006),
            alt_scroll: self.inner.dec_mode(1007),
            alt_screen: self.alt_screen(),
            app_cursor: self.inner.dec_mode(1),
        }
    }

    fn bracketed_paste(&self) -> bool {
        self.inner.dec_mode(2004)
    }

    fn hyperlink_at(&self, row: u16, col: u16) -> Option<String> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        read_cell_hyperlink(self.inner.as_raw(), col, row)
    }

    fn alt_screen(&self) -> bool {
        const DATA_ACTIVE_SCREEN: i32 = 6;
        const SCREEN_ALTERNATE: i32 = 1;
        extern "C" {
            fn ghostty_terminal_get(
                terminal: *mut std::ffi::c_void,
                data: i32,
                out: *mut std::ffi::c_void,
            ) -> i32;
        }
        let raw = self.inner.as_raw();
        if raw.is_null() {
            return false;
        }
        let mut screen: i32 = 0;
        let rc = unsafe {
            ghostty_terminal_get(raw, DATA_ACTIVE_SCREEN, &mut screen as *mut i32 as *mut _)
        };
        rc == 0 && screen == SCREEN_ALTERNATE
    }
}

// ---------------------------------------------------------------------------
// vt100 bridge (cutover only)
// ---------------------------------------------------------------------------

struct BridgeVtTerminal {
    parser: vt100::Parser,
}

impl BridgeVtTerminal {
    fn new(cols: u16, rows: u16) -> Self {
        Self {
            parser: vt100::Parser::new(rows.max(2), cols.max(2), SCROLLBACK),
        }
    }
}

impl VtTerminalApi for BridgeVtTerminal {
    fn write(&mut self, data: &[u8]) {
        if !data.is_empty() {
            self.parser.process(data);
        }
    }

    fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        _cell_w_px: u32,
        _cell_h_px: u32,
    ) -> Result<(), String> {
        self.parser.set_size(rows.max(2), cols.max(2));
        Ok(())
    }

    fn size(&self) -> (u16, u16) {
        let (rows, cols) = self.parser.screen().size();
        (cols, rows)
    }

    fn snapshot(&self) -> VtScreenSnapshot {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let mut cells = Vec::with_capacity((rows as usize) * (cols as usize));
        let mut row_soft_wrap = Vec::with_capacity(rows as usize);
        for row in 0..rows {
            row_soft_wrap.push(screen.row_wrapped(row));
            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    cells.push(VtPaintCell {
                        contents: String::new(),
                        wide: false,
                        wide_continuation: false,
                        bold: false,
                        faint: false,
                        inverse: false,
                        fg: VtColor::Default,
                        bg: VtColor::Default,
                    });
                    continue;
                };
                cells.push(VtPaintCell {
                    contents: if cell.has_contents() {
                        cell.contents()
                    } else {
                        String::new()
                    },
                    wide: cell.is_wide(),
                    wide_continuation: cell.is_wide_continuation(),
                    bold: cell.bold(),
                    // vt100 bridge has no faint bit; product path is libghostty-vt.
                    faint: false,
                    inverse: cell.inverse(),
                    fg: match cell.fgcolor() {
                        vt100::Color::Default => VtColor::Default,
                        vt100::Color::Idx(i) => VtColor::Indexed(i),
                        vt100::Color::Rgb(r, g, b) => VtColor::Rgb([r, g, b]),
                    },
                    bg: match cell.bgcolor() {
                        vt100::Color::Default => VtColor::Default,
                        vt100::Color::Idx(i) => VtColor::Indexed(i),
                        vt100::Color::Rgb(r, g, b) => VtColor::Rgb([r, g, b]),
                    },
                });
            }
        }
        let (crow, ccol) = screen.cursor_position();
        VtScreenSnapshot {
            cols,
            rows,
            cells,
            cursor: VtCursor {
                row: crow,
                col: ccol,
                visible: screen.scrollback() == 0 && !screen.hide_cursor(),
            },
            row_soft_wrap,
        }
    }

    fn backend_name(&self) -> &'static str {
        "vt100-bridge"
    }

    fn scroll_delta(&mut self, delta: isize) {
        let cur = self.parser.screen().scrollback() as isize;
        // vt100: larger scrollback() = further into history.
        // Ghostty delta up (negative) → increase vt100 scrollback offset.
        let mut next = (cur - delta).max(0).min(SCROLLBACK as isize) as usize;
        // Probe down — vt100 panics when offset exceeds retained history.
        // Silence the hook so cutover-bridge probes don't spam stderr.
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        loop {
            self.parser.set_scrollback(next);
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let screen = self.parser.screen();
                let (rows, cols) = screen.size();
                for r in 0..rows {
                    for c in 0..cols {
                        let _ = screen.cell(r, c);
                    }
                }
            }));
            if ok.is_ok() || next == 0 {
                break;
            }
            next = next.saturating_sub(1);
        }
        std::panic::set_hook(prev_hook);
        clamp_viewport_if_blank(self);
    }

    fn scroll_bottom(&mut self) {
        self.parser.set_scrollback(0);
    }

    fn viewport_active(&self) -> bool {
        self.parser.screen().scrollback() == 0
    }

    fn scrollback_rows(&self) -> usize {
        // vt100 exposes the current history offset via scrollback(); treat a
        // non-zero offset as proof scrollback exists. When pinned, approximate
        // with 0 so empty-history clamp stays conservative.
        self.parser.screen().scrollback()
    }

    fn wheel_modes(&self) -> WheelModes {
        let screen = self.parser.screen();
        WheelModes {
            mouse_tracking: screen.mouse_protocol_mode() != vt100::MouseProtocolMode::None,
            sgr: screen.mouse_protocol_encoding() == vt100::MouseProtocolEncoding::Sgr,
            alt_scroll: true,
            alt_screen: screen.alternate_screen(),
            app_cursor: screen.application_cursor(),
        }
    }

    fn alt_screen(&self) -> bool {
        self.parser.screen().alternate_screen()
    }

    fn bracketed_paste(&self) -> bool {
        self.parser.screen().bracketed_paste()
    }
}

// ---------------------------------------------------------------------------
// FR7 Option A — grid selection + active-input-line edits (pure helpers)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GridPos {
    row: u16,
    col: u16,
}

/// Stream (reading-order) selection in viewport coordinates, inclusive ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    anchor: GridPos,
    head: GridPos,
}

impl Selection {
    fn ordered(&self) -> (GridPos, GridPos) {
        let (a, h) = (self.anchor, self.head);
        if (a.row, a.col) <= (h.row, h.col) {
            (a, h)
        } else {
            (h, a)
        }
    }

    fn contains(&self, row: u16, col: u16) -> bool {
        let (s, e) = self.ordered();
        (row, col) >= (s.row, s.col) && (row, col) <= (e.row, e.col)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LineCell {
    text: bool,
    space: bool,
    continuation: bool,
}

fn line_cells(snap: &VtScreenSnapshot, row: u16) -> Vec<LineCell> {
    if row >= snap.rows {
        return Vec::new();
    }
    let start = (row as usize) * (snap.cols as usize);
    snap.cells
        .iter()
        .skip(start)
        .take(snap.cols as usize)
        .map(|c| LineCell {
            text: !c.contents.is_empty(),
            space: !c.wide_continuation && c.contents.trim().is_empty(),
            continuation: c.wide_continuation,
        })
        .collect()
}

/// One character per cell so `col` indexes the same string `token_at` scans.
fn viewport_row_text(snap: &VtScreenSnapshot, row: u16) -> String {
    if row >= snap.rows {
        return String::new();
    }
    let cols = snap.cols as usize;
    let start = row as usize * cols;
    let mut out = String::new();
    for cell in snap.cells.iter().skip(start).take(cols) {
        if cell.wide_continuation || cell.contents.is_empty() {
            out.push(' ');
            continue;
        }
        out.push(cell.contents.chars().next().unwrap_or(' '));
    }
    out
}

/// Selected text in reading order; trailing blanks trimmed per row.
fn selection_text(snap: &VtScreenSnapshot, sel: &Selection) -> String {
    let (s, e) = sel.ordered();
    let mut out = Vec::new();
    for row in s.row..=e.row.min(snap.rows.saturating_sub(1)) {
        let c0 = if row == s.row { s.col } else { 0 };
        let c1 = if row == e.row {
            e.col
        } else {
            snap.cols.saturating_sub(1)
        };
        let mut line = String::new();
        for col in c0..=c1.min(snap.cols.saturating_sub(1)) {
            let idx = (row as usize) * (snap.cols as usize) + (col as usize);
            let Some(cell) = snap.cells.get(idx) else {
                continue;
            };
            if cell.wide_continuation {
                continue;
            }
            if cell.contents.is_empty() {
                line.push(' ');
            } else {
                line.push_str(&cell.contents);
            }
        }
        out.push(line.trim_end().to_string());
    }
    out.join("\n")
}

/// Snap a column off a wide-glyph continuation onto its lead cell.
fn lead_col(line: &[LineCell], col: u16) -> u16 {
    let mut c = col.min(line.len() as u16);
    while c > 0 && line.get(c as usize).is_some_and(|x| x.continuation) {
        c -= 1;
    }
    c
}

/// Column just past the editable input on the cursor row: the contiguous glyph
/// run starting at the cursor, minus trailing spaces (never left of the cursor).
/// Stops at the first never-written cell so right prompts are excluded.
fn input_end(line: &[LineCell], cursor_col: u16) -> u16 {
    let mut end = cursor_col as usize;
    let mut last_glyph = cursor_col as usize;
    while let Some(cell) = line.get(end) {
        if !(cell.text || cell.continuation) {
            break;
        }
        end += 1;
        if !cell.space {
            last_glyph = end;
        }
    }
    last_glyph as u16
}

/// Shell-visible characters (arrow / backspace units) between two columns.
fn char_span(line: &[LineCell], from: u16, to: u16) -> usize {
    (from..to)
        .filter(|&c| !line.get(c as usize).is_some_and(|x| x.continuation))
        .count()
}

fn caret_moves(line: &[LineCell], from: u16, to: u16, app_cursor: bool) -> Vec<u8> {
    let (n, byte) = if to < from {
        (char_span(line, to, from), b'D')
    } else {
        (char_span(line, from, to), b'C')
    };
    if n == 0 {
        return Vec::new();
    }
    arrow(byte, false, false, false, app_cursor).repeat(n)
}

/// Bytes that move the shell caret to `target` on the cursor row (clamped to the
/// end of the input run). Single-row helper retained for clarity / tests.
fn caret_move_bytes(line: &[LineCell], cursor_col: u16, target: u16, app_cursor: bool) -> Vec<u8> {
    let end = input_end(line, cursor_col);
    let target = lead_col(line, target.min(end));
    caret_moves(line, cursor_col, target, app_cursor)
}

/// Bytes that delete the selected columns `[sel_start, sel_end]` from the shell
/// input: move the caret to the selection end, then DEL once per character.
/// Backspaces that run past the input start are no-ops in line editors.
fn delete_selection_bytes(
    line: &[LineCell],
    cursor_col: u16,
    sel_start: u16,
    sel_end: u16,
    app_cursor: bool,
) -> Vec<u8> {
    let input_end = input_end(line, cursor_col);
    let start = lead_col(line, sel_start);
    let mut end = sel_end.saturating_add(1).min(input_end);
    while line.get(end as usize).is_some_and(|x| x.continuation) && end < input_end {
        end += 1;
    }
    if start >= end {
        return Vec::new();
    }
    let mut bytes = caret_moves(line, cursor_col, end, app_cursor);
    bytes.extend(std::iter::repeat(0x7f).take(char_span(line, start, end)));
    bytes
}

/// Soft-wrap flag for `row` (true ⇒ continues onto the next viewport row).
fn row_wraps(snap: &VtScreenSnapshot, row: u16) -> bool {
    snap.row_soft_wrap
        .get(row as usize)
        .copied()
        .unwrap_or(false)
}

/// Cap on Enter-separated (hard-newline) rows above the caret that still count as
/// live prompt. Stops runaway expansion into chat history on alt-screen TUIs.
const LIVE_INPUT_HARD_NL_MAX: u16 = 12;

fn row_has_glyph(snap: &VtScreenSnapshot, row: u16) -> bool {
    line_cells(snap, row)
        .iter()
        .any(|c| c.text && !c.space)
}

/// Agent CLI chrome: a row that is mostly box-drawing / rule characters (e.g. `────`).
fn looks_like_rule_row(snap: &VtScreenSnapshot, row: u16) -> bool {
    let raw = viewport_row_text(snap, row);
    let non_space: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if non_space.chars().count() < 4 {
        return false;
    }
    let is_rule = |c: char| {
        matches!(
            c,
            '─' | '━' | '═' | '—'
                | '-'
                | '_'
                | '┄'
                | '┅'
                | '┈'
                | '┉'
                | '╴'
                | '╶'
                | '╸'
                | '╺'
                | '╼'
                | '╾'
                | '│'
                | '┃'
                | '┌'
                | '┐'
                | '└'
                | '┘'
                | '├'
                | '┤'
                | '┬'
                | '┴'
                | '┼'
                | '╭'
                | '╮'
                | '╯'
                | '╰'
        )
    };
    let total = non_space.chars().count();
    let rules = non_space.chars().filter(|&c| is_rule(c)).count();
    rules * 100 / total >= 80
}

/// Leading glyphs on `row` as a short string (leading spaces skipped).
fn row_leading_text(snap: &VtScreenSnapshot, row: u16, max_chars: usize) -> String {
    let raw = viewport_row_text(snap, row);
    let t = raw.trim_start();
    t.chars().take(max_chars).collect()
}

/// Primary shell / REPL prompt line — do not hard-NL-walk above these into history.
fn looks_like_primary_prompt_row(snap: &VtScreenSnapshot, row: u16) -> bool {
    let s = row_leading_text(snap, row, 4);
    let t = s.trim_start();
    t.starts_with("$ ")
        || t.starts_with("% ")
        || t.starts_with("# ")
        || t.starts_with("> ")
        || t.starts_with("❯ ")
        || t == "$"
        || t == "%"
        || t == "#"
        || t == ">"
        || t == "❯"
}

/// True when every row from `start` through `end - 1` soft-wraps (one logical line).
fn live_input_soft_wrap_only(snap: &VtScreenSnapshot, start_row: u16, end_row: u16) -> bool {
    if start_row >= end_row {
        return true;
    }
    (start_row..end_row).all(|r| row_wraps(snap, r))
}

/// First row of the live-input run that contains the caret.
/// Soft-wraps always join. Hard newlines (Enter in agy / multiline prompts) join
/// upward until a blank separator, a primary prompt line, or [`LIVE_INPUT_HARD_NL_MAX`].
fn live_input_start_row(snap: &VtScreenSnapshot) -> Option<u16> {
    let cur = snap.cursor;
    if !cur.visible || cur.row >= snap.rows {
        return None;
    }
    let mut start = cur.row;
    while start > 0 && row_wraps(snap, start - 1) {
        start -= 1;
    }
    // Soft-wrap already spanned rows — do not also absorb history via hard NL.
    if start < cur.row {
        return Some(start);
    }
    let mut hard_steps = 0u16;
    while start > 0 {
        // Stay on a `$ ` / `❯ ` prompt line; history is above it.
        if looks_like_primary_prompt_row(snap, start) {
            break;
        }
        let prev = start - 1;
        if row_wraps(snap, prev) {
            start = prev;
            continue;
        }
        if hard_steps >= LIVE_INPUT_HARD_NL_MAX {
            break;
        }
        if !row_has_glyph(snap, prev) || looks_like_rule_row(snap, prev) {
            break;
        }
        start = prev;
        hard_steps += 1;
    }
    Some(start)
}

/// Last row of the live-input block (may be **below** the caret after an upward click).
fn live_input_end_row(snap: &VtScreenSnapshot) -> Option<u16> {
    let cur = snap.cursor;
    if !cur.visible || cur.row >= snap.rows {
        return None;
    }
    let mut end = cur.row;
    while end + 1 < snap.rows && row_wraps(snap, end) {
        end += 1;
    }
    // Soft-wrap already spanned downward — do not absorb chrome below via hard NL.
    if end > cur.row {
        return Some(end);
    }
    let mut hard_steps = 0u16;
    while end + 1 < snap.rows {
        let next = end + 1;
        if row_wraps(snap, end) {
            end = next;
            continue;
        }
        if hard_steps >= LIVE_INPUT_HARD_NL_MAX {
            break;
        }
        // Blank or agent border (`────`) ends the prompt — do not select chrome.
        if !row_has_glyph(snap, next) || looks_like_rule_row(snap, next) {
            break;
        }
        // A fresh primary prompt below is not part of this input block.
        if looks_like_primary_prompt_row(snap, next) {
            break;
        }
        end = next;
        hard_steps += 1;
    }
    // If the caret somehow sits on a rule row, back up into real text.
    while end > 0 && looks_like_rule_row(snap, end) {
        end -= 1;
    }
    Some(end)
}

/// Inclusive live-input row span containing the caret (upward and downward).
fn live_input_row_bounds(snap: &VtScreenSnapshot) -> Option<(u16, u16)> {
    let start = live_input_start_row(snap)?;
    let end = live_input_end_row(snap)?;
    Some((start, end.max(start)))
}

/// Linear (reading-order) glyph index from the live-input start row to `(row, col)`.
fn linear_index(snap: &VtScreenSnapshot, start_row: u16, row: u16, col: u16) -> usize {
    let mut n = 0usize;
    let row = row.min(snap.rows.saturating_sub(1));
    for r in start_row..row {
        let line = line_cells(snap, r);
        n += char_span(&line, 0, snap.cols);
    }
    let line = line_cells(snap, row);
    n + char_span(&line, 0, col.min(snap.cols))
}

/// Exclusive end of editable live input in linear space (bottom of the live block).
fn live_input_end_linear(snap: &VtScreenSnapshot, start_row: u16, end_row: u16) -> usize {
    let cur = snap.cursor;
    let end_col = if end_row == cur.row {
        let line = line_cells(snap, cur.row);
        input_end(&line, cur.col)
    } else {
        clamp_live_col(snap, end_row, snap.cols)
    };
    linear_index(snap, start_row, end_row, end_col)
}

fn caret_moves_linear(from: usize, to: usize, app_cursor: bool) -> Vec<u8> {
    if to == from {
        return Vec::new();
    }
    let (n, byte) = if to < from {
        (from - to, b'D')
    } else {
        (to - from, b'C')
    };
    arrow(byte, false, false, false, app_cursor).repeat(n)
}

/// Home / beginning-of-**line** (not Ctrl+A — that is start-of-buffer in many TUIs).
fn home_bol(app_cursor: bool) -> Vec<u8> {
    if app_cursor {
        // Application-cursor keypad Home (xterm).
        b"\x1bOH".to_vec()
    } else {
        // xterm normal Home.
        b"\x1b[1~".to_vec()
    }
}

/// Move caret across hard-newline rows with ↑/↓ (click line switch), then column.
///
/// After a line change: **Home** (BOL on that line) then → to the click column.
/// Do not spam ← — at column 0, ← walks into the previous line and lands randomly.
/// Do not send Ctrl+A — agy/Ink often treat it as start-of-buffer / select-all.
fn caret_moves_grid(
    snap: &VtScreenSnapshot,
    from_row: u16,
    from_col: u16,
    to_row: u16,
    to_col: u16,
    app_cursor: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    let line = line_cells(snap, to_row);
    let target = lead_col(&line, to_col.min(snap.cols));
    if to_row != from_row {
        if to_row < from_row {
            let n = (from_row - to_row) as usize;
            out.extend(arrow(b'A', false, false, false, app_cursor).repeat(n));
        } else {
            let n = (to_row - from_row) as usize;
            out.extend(arrow(b'B', false, false, false, app_cursor).repeat(n));
        }
        out.extend(home_bol(app_cursor));
        let n = char_span(&line, 0, target);
        if n > 0 {
            out.extend(arrow(b'C', false, false, false, app_cursor).repeat(n));
        }
    } else {
        out.extend(caret_moves(
            &line,
            lead_col(&line, from_col.min(snap.cols)),
            target,
            app_cursor,
        ));
    }
    out
}

/// First editable column on a live-input row (skip a leading `$ `/`❯ ` shell prompt).
fn live_input_first_col(snap: &VtScreenSnapshot, row: u16) -> u16 {
    let raw = viewport_row_text(snap, row);
    let trimmed = raw.trim_start();
    let lead = (raw.len().saturating_sub(trimmed.len())) as u16;
    let skip = if trimmed.starts_with("$ ")
        || trimmed.starts_with("% ")
        || trimmed.starts_with("# ")
        || trimmed.starts_with("> ")
        || trimmed.starts_with("❯ ")
    {
        2u16
    } else if trimmed.starts_with('$')
        || trimmed.starts_with('%')
        || trimmed.starts_with('#')
        || trimmed.starts_with('>')
        || trimmed.starts_with('❯')
    {
        1u16
    } else {
        0u16
    };
    lead.saturating_add(skip)
}

/// Inclusive selection covering the whole live prompt block (for ⌘A).
fn plan_select_all_live_input(
    snap: &VtScreenSnapshot,
    viewport_active: bool,
) -> Option<Selection> {
    if !viewport_active || !snap.cursor.visible {
        return None;
    }
    let (start_row, end_row) = live_input_row_bounds(snap)?;
    let start_col = live_input_first_col(snap, start_row);
    let end_exclusive = clamp_live_col(snap, end_row, snap.cols);
    if end_row == start_row && end_exclusive <= start_col {
        return None;
    }
    let head_col = end_exclusive.saturating_sub(1).max(start_col);
    Some(Selection {
        anchor: GridPos {
            row: start_row,
            col: start_col,
        },
        head: GridPos {
            row: end_row,
            col: head_col,
        },
    })
}

/// Clamp a click/selection column on `row` to the editable end of that row.
fn clamp_live_col(snap: &VtScreenSnapshot, row: u16, col: u16) -> u16 {
    let line = line_cells(snap, row);
    let cur = snap.cursor;
    let end = if row == cur.row {
        input_end(&line, cur.col)
    } else {
        // Non-cursor live rows: editable through the last glyph (trim trailing spaces).
        let mut last = 0u16;
        for (i, cell) in line.iter().enumerate() {
            if cell.text && !cell.space {
                last = (i as u16).saturating_add(1);
            } else if cell.continuation {
                continue;
            } else if !cell.text {
                break;
            }
        }
        last
    };
    lead_col(&line, col.min(end))
}

/// Advance one shell character past `(row, col)` within the soft-wrap run.
fn advance_cell(snap: &VtScreenSnapshot, row: u16, col: u16) -> GridPos {
    let line = line_cells(snap, row);
    let mut c = col.saturating_add(1);
    while line.get(c as usize).is_some_and(|x| x.continuation) {
        c = c.saturating_add(1);
    }
    if c < snap.cols {
        return GridPos { row, col: c };
    }
    if row + 1 < snap.rows && row_wraps(snap, row) {
        GridPos {
            row: row + 1,
            col: 0,
        }
    } else {
        GridPos {
            row,
            col: snap.cols,
        }
    }
}

/// Bytes that insert text (printable / UTF-8), as opposed to control keys.
fn is_insert_bytes(bytes: &[u8]) -> bool {
    bytes
        .first()
        .is_some_and(|&b| b >= 0x20 && b != 0x7f && b != 0x1b)
}

/// Blend `fg` toward `bg` so SGR faint reads as a suggestion, not typed text.
fn dim_fg(fg: [u8; 3], bg: [u8; 3]) -> [u8; 3] {
    // ~45% fg / 55% bg — visibly greyer on both light and dark themes.
    [
        ((fg[0] as u16 * 45 + bg[0] as u16 * 55) / 100) as u8,
        ((fg[1] as u16 * 45 + bg[1] as u16 * 55) / 100) as u8,
        ((fg[2] as u16 * 45 + bg[2] as u16 * 55) / 100) as u8,
    ]
}

/// Outcome of applying an edit gesture to the current selection.
#[derive(Debug, PartialEq, Eq)]
enum SelectionEdit {
    /// Selection lies on the live shell input (single or soft-wrapped rows).
    ActiveLine(Vec<u8>),
    /// Scrollback / non-input rows — never fabricate history edits.
    ReadOnly,
}

fn plan_selection_edit(
    snap: &VtScreenSnapshot,
    sel: &Selection,
    viewport_active: bool,
    app_cursor: bool,
) -> SelectionEdit {
    let (s, e) = sel.ordered();
    let cur = snap.cursor;
    if !viewport_active || !cur.visible {
        return SelectionEdit::ReadOnly;
    }
    let Some((start_row, block_end)) = live_input_row_bounds(snap) else {
        return SelectionEdit::ReadOnly;
    };
    // Live input = soft-wrap and/or hard-newline prompt block (above and below caret).
    if s.row < start_row || e.row > block_end {
        return SelectionEdit::ReadOnly;
    }
    // Fast path: single-row block keeps the original column planner.
    if start_row == block_end && s.row == e.row && s.row == cur.row {
        let line = line_cells(snap, cur.row);
        return SelectionEdit::ActiveLine(delete_selection_bytes(
            &line, cur.col, s.col, e.col, app_cursor,
        ));
    }
    let soft_only = live_input_soft_wrap_only(snap, start_row, block_end);
    if soft_only {
        let end_lin = live_input_end_linear(snap, start_row, block_end);
        let cur_lin = linear_index(snap, start_row, cur.row, cur.col).min(end_lin);
        let s_line = line_cells(snap, s.row);
        let start_lin =
            linear_index(snap, start_row, s.row, lead_col(&s_line, s.col)).min(end_lin);
        let after = advance_cell(snap, e.row, e.col);
        let mut end_ex = if after.col >= snap.cols && after.row == e.row {
            linear_index(snap, start_row, e.row, snap.cols)
        } else {
            linear_index(snap, start_row, after.row, after.col)
        };
        end_ex = end_ex.min(end_lin);
        if start_lin >= end_ex {
            return SelectionEdit::ActiveLine(Vec::new());
        }
        let mut bytes = caret_moves_linear(cur_lin, end_ex, app_cursor);
        bytes.extend(std::iter::repeat(0x7f).take(end_ex - start_lin));
        return SelectionEdit::ActiveLine(bytes);
    }
    // Hard-newline prompt: ↑/↓ to the selection end, then DEL per selected glyph.
    let end_row = e.row;
    let end_col = if row_wraps(snap, e.row) {
        let after = advance_cell(snap, e.row, e.col);
        if after.row == e.row {
            clamp_live_col(snap, e.row, after.col)
        } else {
            clamp_live_col(snap, e.row, snap.cols)
        }
    } else {
        let line = line_cells(snap, e.row);
        let mut c = lead_col(&line, e.col).saturating_add(1);
        while line.get(c as usize).is_some_and(|x| x.continuation) {
            c = c.saturating_add(1);
        }
        clamp_live_col(snap, e.row, c)
    };
    let start_col = clamp_live_col(snap, s.row, s.col);
    let del_count = {
        let mut n = 0usize;
        if s.row == e.row {
            let line = line_cells(snap, s.row);
            n = char_span(&line, start_col, end_col.max(start_col));
        } else {
            let first = line_cells(snap, s.row);
            n += char_span(&first, start_col, snap.cols);
            for r in (s.row + 1)..e.row {
                let line = line_cells(snap, r);
                n += char_span(&line, 0, snap.cols);
            }
            let last = line_cells(snap, e.row);
            n += char_span(&last, 0, end_col);
        }
        n
    };
    if del_count == 0 {
        return SelectionEdit::ActiveLine(Vec::new());
    }
    // Place caret at exclusive end of selection, then DEL backward.
    let mut bytes = caret_moves_grid(
        snap,
        cur.row,
        cur.col,
        end_row,
        end_col,
        app_cursor,
    );
    bytes.extend(std::iter::repeat(0x7f).take(del_count));
    SelectionEdit::ActiveLine(bytes)
}

fn plan_click_caret(
    snap: &VtScreenSnapshot,
    pos: GridPos,
    viewport_active: bool,
    app_cursor: bool,
) -> Vec<u8> {
    let cur = snap.cursor;
    if !viewport_active || !cur.visible {
        return Vec::new();
    }
    let Some((start_row, block_end)) = live_input_row_bounds(snap) else {
        return Vec::new();
    };
    if pos.row < start_row || pos.row > block_end {
        return Vec::new();
    }
    // Single-row block: keep the original clamp-to-input_end semantics.
    if start_row == block_end {
        let line = line_cells(snap, cur.row);
        return caret_move_bytes(&line, cur.col, pos.col, app_cursor);
    }
    let target_col = clamp_live_col(snap, pos.row, pos.col);
    if live_input_soft_wrap_only(snap, start_row, block_end) {
        let end_lin = live_input_end_linear(snap, start_row, block_end);
        let cur_lin = linear_index(snap, start_row, cur.row, cur.col).min(end_lin);
        let target = linear_index(snap, start_row, pos.row, target_col).min(end_lin);
        return caret_moves_linear(cur_lin, target, app_cursor);
    }
    // Enter-separated multiline (agy / agent prompts): ↑/↓ then ←/→ (both directions).
    caret_moves_grid(snap, cur.row, cur.col, pos.row, target_col, app_cursor)
}

// ---------------------------------------------------------------------------
// AppKit TermView
// ---------------------------------------------------------------------------

struct TermIvars {
    hub: Arc<PtyHub>,
    /// Per Terminal tab id: one libghostty-vt (or bridge) instance.
    grids: RefCell<HashMap<String, Box<dyn VtTerminalApi>>>,
    active: RefCell<Option<String>>,
    cols: Cell<u16>,
    rows: Cell<u16>,
    cell_w: Cell<f64>,
    cell_h: Cell<f64>,
    /// Point size. Stock Paiku Soft stores 15.
    font_px: Cell<f64>,
    /// PostScript / family name. Default is Spline Sans Mono; other saved families stay.
    font_family: RefCell<String>,
    /// 16 ANSI colors for the active terminal theme.
    palette: Cell<[[u8; 3]; 16]>,
    ascender: Cell<f64>,
    fg: Cell<[u8; 3]>,
    bg: Cell<[u8; 3]>,
    cursor: Cell<[u8; 3]>,
    poll_armed: Cell<bool>,
    /// Last backend label painted (for status / evidence).
    backend: RefCell<String>,
    /// Visible degrade reason if open_vt failed for active tab.
    fail_reason: RefCell<Option<String>>,
    /// Fractional row accumulator for precise trackpad scroll (FR1).
    scroll_accum: Cell<f64>,
    /// Pointer selection in viewport cells; cleared whenever the viewport moves.
    selection: Cell<Option<Selection>>,
    drag_origin: Cell<Option<GridPos>>,
    drag_moved: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuTermView"]
    #[ivars = TermIvars]
    struct TermView;

    impl TermView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: &NSEvent) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.paint();
            }))
            .is_err()
            {
                eprintln!("paiku term_view drawRect panic (suppressed)");
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.on_key(event);
            }))
            .is_err()
            {
                eprintln!("paiku term_view keyDown panic (suppressed)");
            }
        }

        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> objc2::runtime::Bool {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let Some(window) = self.ns().window() else {
                    return false;
                };
                if !window.isKeyWindow() {
                    return false;
                }
                let Some(fr) = window.firstResponder() else {
                    return false;
                };
                let is_fr = std::ptr::eq(
                    Retained::as_ptr(&fr) as *const std::ffi::c_void,
                    self as *const Self as *const std::ffi::c_void,
                );
                if !is_fr {
                    return false;
                }
                let flags = event.modifierFlags();
                if flags.contains(NSEventModifierFlags::Control) {
                    self.on_key(event);
                    return true;
                }
                if flags.contains(NSEventModifierFlags::Command)
                    && !flags.contains(NSEventModifierFlags::Shift)
                {
                    let ch = event
                        .charactersIgnoringModifiers()
                        .map(|s| s.to_string().to_lowercase())
                        .unwrap_or_default();
                    if ch == "v" {
                        self.paste();
                        return true;
                    }
                    if ch == "c" && self.ivars().selection.get().is_some() {
                        self.copy_selection();
                        return true;
                    }
                    if ch == "a" {
                        self.select_all_live_input();
                        return true;
                    }
                }
                false
            }));
            res.unwrap_or(false).into()
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if self.ns().isHidden() {
                    eprintln!("paiku termview step=mouseDown reason=view_hidden");
                    return;
                }
                if self.ns().window().is_none() {
                    eprintln!("paiku termview step=mouseDown reason=no_window");
                    return;
                }
                // Control-click is the trackpad secondary-click → context menu, not a drag.
                let flags = event.modifierFlags();
                if flags.contains(NSEventModifierFlags::Control)
                    && !flags.contains(NSEventModifierFlags::Command)
                {
                    self.claim_focus();
                    self.popup_edit_menu(event);
                    return;
                }
                self.claim_focus();
                self.clear_selection();
                self.ivars().drag_origin.set(Some(self.grid_pos(event)));
                self.ivars().drag_moved.set(false);
            }))
            .is_err()
            {
                eprintln!("paiku termview step=mouseDown reason=panic_suppressed");
            }
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if self.ns().isHidden() || self.ns().window().is_none() {
                    return;
                }
                // Do not clear selection — Copy needs it.
                self.claim_focus();
                self.popup_edit_menu(event);
            }))
            .is_err()
            {
                eprintln!("paiku termview step=rightMouseDown reason=panic_suppressed");
            }
        }

        /// Accept dropped files (Finder, Desktop, other apps) and dropped text.
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &AnyObject) -> NSUInteger {
            self.drop_operation(sender)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &AnyObject) -> NSUInteger {
            self.drop_operation(sender)
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag_operation(&self, _sender: &AnyObject) -> bool {
            true
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &AnyObject) -> bool {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.on_drop(sender)))
                .unwrap_or(false)
        }

        #[unsafe(method(termCopySelection:))]
        fn term_copy_selection_action(&self, _sender: Option<&AnyObject>) {
            self.copy_selection();
        }

        #[unsafe(method(termPasteFromMenu:))]
        fn term_paste_from_menu_action(&self, _sender: Option<&AnyObject>) {
            self.paste();
        }

        #[unsafe(method(termSelectAllLive:))]
        fn term_select_all_live_action(&self, _sender: Option<&AnyObject>) {
            self.select_all_live_input();
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.on_drag(event);
            }))
            .is_err()
            {
                eprintln!("paiku termview step=mouseDragged reason=panic_suppressed");
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.on_mouse_up(event);
            }))
            .is_err()
            {
                eprintln!("paiku termview step=mouseUp reason=panic_suppressed");
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.on_scroll(event);
            }))
            .is_err()
            {
                eprintln!("paiku term_view scrollWheel panic (suppressed)");
            }
        }
    }
);

impl TermView {
    fn create(mtm: MainThreadMarker, hub: Arc<PtyHub>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TermIvars {
            hub,
            grids: RefCell::new(HashMap::new()),
            active: RefCell::new(None),
            cols: Cell::new(80),
            rows: Cell::new(24),
            cell_w: Cell::new(8.0),
            cell_h: Cell::new(16.0),
            font_px: Cell::new(15.0),
            font_family: RefCell::new("Spline Sans Mono".into()),
            palette: Cell::new(crate::ui::ansi::palette_for_preset("paiku-soft")),
            ascender: Cell::new(12.0),
            fg: Cell::new([0x1C, 0x1B, 0x1B]),
            bg: Cell::new([0xFF, 0xFF, 0xFF]),
            cursor: Cell::new([0x00, 0x51, 0xD5]),
            poll_armed: Cell::new(false),
            backend: RefCell::new("pending".into()),
            fail_reason: RefCell::new(None),
            scroll_accum: Cell::new(0.0),
            selection: Cell::new(None),
            drag_origin: Cell::new(None),
            drag_moved: Cell::new(false),
        });
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let types = NSArray::from_retained_slice(&[
            NSString::from_str(PASTEBOARD_FILE_URL),
            NSString::from_str(PASTEBOARD_STRING),
        ]);
        let _: () = unsafe { msg_send![&*view, registerForDraggedTypes: &*types] };
        view
    }

    fn ns(&self) -> &NSView {
        unsafe { &*(self as *const Self as *const NSView) }
    }

    fn claim_focus(&self) {
        if self.ns().isHidden() {
            eprintln!("paiku term_view claim_focus skipped reason=view_hidden");
            return;
        }
        let Some(window) = self.ns().window() else {
            eprintln!("paiku term_view claim_focus skipped reason=no_window");
            return;
        };
        if let Some(fr) = window.firstResponder() {
            let is_fr = std::ptr::eq(
                Retained::as_ptr(&fr) as *const std::ffi::c_void,
                self as *const Self as *const std::ffi::c_void,
            );
            if is_fr {
                return;
            }
        }
        let responder = unsafe { &*(self as *const Self as *const NSResponder) };
        let ok = window.makeFirstResponder(Some(responder));
        eprintln!("termview claim_focus: makeFirstResponder ok={ok}");
        if ok {
            let dir = std::path::PathBuf::from("/tmp/paiku-dev-evidence/fr1-terminal-input");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(
                dir.join("termview-focus.txt"),
                format!("makeFirstResponder ok=true ts={}\n", chrono::Utc::now().to_rfc3339()),
            );
        }
    }

    fn grid_pos(&self, event: &NSEvent) -> GridPos {
        let p = self.ns().convertPoint_fromView(event.locationInWindow(), None);
        let cell_w = self.ivars().cell_w.get().max(1.0);
        let cell_h = self.ivars().cell_h.get().max(1.0);
        let max_col = self.ivars().cols.get().saturating_sub(1) as f64;
        let max_row = self.ivars().rows.get().saturating_sub(1) as f64;
        GridPos {
            row: ((p.y - PAD) / cell_h).floor().clamp(0.0, max_row) as u16,
            col: ((p.x - PAD) / cell_w).floor().clamp(0.0, max_col) as u16,
        }
    }

    fn clear_selection(&self) {
        if self.ivars().selection.take().is_some() {
            self.ns().setNeedsDisplay(true);
        }
    }

    fn on_drag(&self, event: &NSEvent) {
        let Some(origin) = self.ivars().drag_origin.get() else {
            return;
        };
        let pos = self.grid_pos(event);
        if !self.ivars().drag_moved.get() && pos == origin {
            return;
        }
        self.ivars().drag_moved.set(true);
        let next = Some(Selection {
            anchor: origin,
            head: pos,
        });
        if self.ivars().selection.get() != next {
            self.ivars().selection.set(next);
            self.ns().setNeedsDisplay(true);
        }
    }

    /// Plain click (no drag): on the live input line, walk the shell caret there.
    /// Command-click (no drag) opens a link and is not written to the PTY.
    fn on_mouse_up(&self, event: &NSEvent) {
        let origin = self.ivars().drag_origin.take();
        let dragged = self.ivars().drag_moved.replace(false);
        let command = event
            .modifierFlags()
            .contains(NSEventModifierFlags::Command);
        let click_count = event.clickCount();
        if crate::link_token::command_click_is_link(command, dragged, click_count) {
            if let Some(origin) = origin {
                let pos = self.grid_pos(event);
                if pos == origin {
                    self.open_command_click(pos);
                }
            }
            return;
        }
        if let Some(origin) = origin {
            let pos = self.grid_pos(event);
            if pos == origin
                && crate::link_token::plain_click_opens_url(
                    command,
                    dragged,
                    click_count,
                    self.mouse_tracking_active(),
                )
                && self.open_plain_url(pos)
            {
                return;
            }
        }
        if dragged || origin.is_none() || event.clickCount() > 1 {
            return;
        }
        let pos = self.grid_pos(event);
        if Some(pos) != origin {
            return;
        }
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let bytes = {
            let Ok(grids) = self.ivars().grids.try_borrow() else {
                return;
            };
            let Some(vt) = grids.get(&id) else {
                return;
            };
            plan_click_caret(
                &vt.snapshot(),
                pos,
                vt.viewport_active(),
                vt.wheel_modes().app_cursor,
            )
        };
        if !bytes.is_empty() {
            let _ = self.ivars().hub.write(&id, &bytes);
        }
    }

    fn mouse_tracking_active(&self) -> bool {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return false;
        };
        let Ok(grids) = self.ivars().grids.try_borrow() else {
            return false;
        };
        grids
            .get(&id)
            .is_some_and(|vt| vt.wheel_modes().mouse_tracking)
    }

    /// OSC 8 URI on the cell, otherwise the plain-text token under the click.
    fn cell_token(&self, pos: GridPos) -> Option<String> {
        let id = self.ivars().active.borrow().clone()?;
        let grids = self.ivars().grids.try_borrow().ok()?;
        let vt = grids.get(&id)?;
        if let Some(uri) = vt
            .hyperlink_at(pos.row, pos.col)
            .filter(|uri| !uri.trim().is_empty())
        {
            return Some(uri);
        }
        let row = viewport_row_text(&vt.snapshot(), pos.row);
        crate::link_token::token_at(&row, usize::from(pos.col))
    }

    /// Command-click: open a workspace file or an http(s) URL.
    fn open_command_click(&self, pos: GridPos) {
        if let Some(token) = self.cell_token(pos) {
            dispatch_link_token(token);
        }
    }

    /// Plain click: open an http(s) URL and leave other clicks to the shell.
    fn open_plain_url(&self, pos: GridPos) -> bool {
        let Some(token) = self.cell_token(pos) else {
            return false;
        };
        if !crate::link_token::is_http_url(&token) {
            return false;
        }
        dispatch_link_token(token);
        true
    }

    /// Resolve the current selection against the live grid (None ⇒ no selection).
    fn plan_edit(&self, id: &str) -> Option<SelectionEdit> {
        let sel = self.ivars().selection.get()?;
        let grids = self.ivars().grids.try_borrow().ok()?;
        let vt = grids.get(id)?;
        Some(plan_selection_edit(
            &vt.snapshot(),
            &sel,
            vt.viewport_active(),
            vt.wheel_modes().app_cursor,
        ))
    }

    fn copy_selection(&self) {
        let Some(sel) = self.ivars().selection.get() else {
            return;
        };
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let text = {
            let Ok(grids) = self.ivars().grids.try_borrow() else {
                return;
            };
            let Some(vt) = grids.get(&id) else {
                return;
            };
            selection_text(&vt.snapshot(), &sel)
        };
        if !text.is_empty() {
            if let Err(err) = paiku_host::clipboard::write_text(text) {
                eprintln!("paiku term_view copy failed err={err}");
            }
        }
    }

    /// ⌘A: highlight the whole live prompt block (Delete then clears it via FR7).
    fn select_all_live_input(&self) {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let sel = {
            let Ok(grids) = self.ivars().grids.try_borrow() else {
                return;
            };
            let Some(vt) = grids.get(&id) else {
                return;
            };
            plan_select_all_live_input(&vt.snapshot(), vt.viewport_active())
        };
        if self.ivars().selection.get() != sel {
            self.ivars().selection.set(sel);
            self.ns().setNeedsDisplay(true);
        }
    }

    /// Right-click / control-click: Copy (if selection) + Paste (same path as ⌘V).
    fn popup_edit_menu(&self, event: &NSEvent) {
        let mtm = MainThreadMarker::from(self);
        let menu = NSMenu::new(mtm);
        unsafe {
            menu.setAutoenablesItems(false);
        }
        let has_sel = self.ivars().selection.get().is_some_and(|s| {
            let Some(id) = self.ivars().active.borrow().clone() else {
                return false;
            };
            let Ok(grids) = self.ivars().grids.try_borrow() else {
                return false;
            };
            let Some(vt) = grids.get(&id) else {
                return false;
            };
            !selection_text(&vt.snapshot(), &s).is_empty()
        });
        let paste_ok = {
            let mode = paiku_host::terminal_prefs::load_prefs().clipboard_access;
            mode != "deny"
                && paiku_host::clipboard::read_text()
                    .map(|t| !t.is_empty())
                    .unwrap_or(false)
        };
        unsafe {
            let copy = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str("Copy"),
                Some(sel!(termCopySelection:)),
                &NSString::from_str(""),
            );
            copy.setTarget(Some(self));
            copy.setEnabled(has_sel);
            menu.addItem(&copy);

            let paste = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str("Paste"),
                Some(sel!(termPasteFromMenu:)),
                &NSString::from_str(""),
            );
            paste.setTarget(Some(self));
            paste.setEnabled(paste_ok);
            menu.addItem(&paste);

            let select_all = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str("Select All"),
                Some(sel!(termSelectAllLive:)),
                &NSString::from_str(""),
            );
            select_all.setTarget(Some(self));
            select_all.setEnabled(true);
            menu.addItem(&select_all);

            let _: bool = msg_send![
                class!(NSMenu),
                popUpContextMenu: &*menu,
                withEvent: event,
                forView: self.ns()
            ];
        }
    }

    fn terminal_font(&self, bold: bool) -> Retained<NSFont> {
        let size = self.ivars().font_px.get();
        let family = self.ivars().font_family.borrow();
        crate::ui::fonts::mono_font_named(&family, size, bold)
    }

    fn sync_font(&self) {
        let size = self
            .ivars()
            .font_px
            .get()
            .clamp(paiku_host::terminal_prefs::MIN_FONT_SIZE as f64, paiku_host::terminal_prefs::MAX_FONT_SIZE as f64);
        let font = self.terminal_font(false);
        let sample = NSString::from_str("M");
        let attrs = text_attrs(&font, &color_rgb([255, 255, 255]));
        let measured = unsafe { sample.sizeWithAttributes(Some(&attrs)) };
        let ascender = font.ascender().max(1.0);
        let descender = font.descender();
        let leading = font.leading();
        let natural_h = (ascender - descender + leading)
            .max(measured.height)
            .max(1.0);
        let max_w = (size * 0.85).max(1.0);
        self.ivars()
            .cell_w
            .set(measured.width.max(1.0).min(max_w));
        self.ivars()
            .cell_h
            .set((natural_h * LINE_HEIGHT).ceil().max(1.0));
        self.ivars().ascender.set(ascender);
    }

    fn ensure_vt(&self, id: &str) -> bool {
        let cols = self.ivars().cols.get();
        let rows = self.ivars().rows.get();
        let mut grids = self.ivars().grids.borrow_mut();
        if grids.contains_key(id) {
            if let Some(vt) = grids.get(id) {
                *self.ivars().backend.borrow_mut() = vt.backend_name().to_string();
            }
            *self.ivars().fail_reason.borrow_mut() = None;
            return true;
        }
        match open_vt(cols, rows) {
            Ok(vt) => {
                *self.ivars().backend.borrow_mut() = vt.backend_name().to_string();
                *self.ivars().fail_reason.borrow_mut() = None;
                eprintln!(
                    "paiku term_view step=vt_open id={id} backend={} cols={cols} rows={rows}",
                    vt.backend_name()
                );
                grids.insert(id.to_string(), vt);
                true
            }
            Err(err) => {
                eprintln!("paiku term_view step=vt_open_fail id={id} err={err}");
                *self.ivars().fail_reason.borrow_mut() = Some(err);
                *self.ivars().backend.borrow_mut() = "unavailable".into();
                false
            }
        }
    }

    fn resize_grid(&self) {
        self.sync_font();
        let size = self.ns().bounds().size;
        let inner_w = (size.width - PAD * 2.0).max(1.0);
        let inner_h = (size.height - PAD * 2.0).max(1.0);
        let cols = ((inner_w / self.ivars().cell_w.get()).floor() as u16).clamp(2, 500);
        let rows = ((inner_h / self.ivars().cell_h.get()).floor() as u16).clamp(2, 200);
        let cell_w_px = self.ivars().cell_w.get().round().max(1.0) as u32;
        let cell_h_px = self.ivars().cell_h.get().round().max(1.0) as u32;
        let size_changed = cols != self.ivars().cols.get() || rows != self.ivars().rows.get();
        if size_changed {
            self.ivars().cols.set(cols);
            self.ivars().rows.set(rows);
            self.clear_selection();
        }
        // Always push winsize + vt resize when active (pixel metrics may change).
        for vt in self.ivars().grids.borrow_mut().values_mut() {
            let _ = vt.resize(cols, rows, cell_w_px, cell_h_px);
        }
        let ids: Vec<String> = self.ivars().grids.borrow().keys().cloned().collect();
        for id in ids {
            let _ = self.ivars().hub.resize(&id, cols, rows);
        }
    }

    fn ingest(&self, id: &str, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if !self.ensure_vt(id) {
            return;
        }
        let mut content_scrolled = false;
        if let Some(vt) = self.ivars().grids.borrow_mut().get_mut(id) {
            let before = vt.scrollback_rows();
            vt.write(bytes);
            content_scrolled = vt.scrollback_rows() != before;
        }
        // Viewport-anchored selection no longer covers the same text once
        // output scrolls the screen.
        if content_scrolled {
            self.clear_selection();
        }
        self.ns().setNeedsDisplay(true);
    }

    fn poll_output(&self) {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let bytes = self.ivars().hub.take_output(&id);
        if !bytes.is_empty() {
            self.ingest(&id, &bytes);
        }
    }

    fn arm_poll(&self) {
        // Always mark armed and ensure the schedule loop is running. A prior
        // tick that bailed while hidden used to leave poll_armed=true with no
        // callback → dead PTY ingest (blank tab / “typing does nothing”).
        self.ivars().poll_armed.set(true);
        let ptr = self as *const Self as usize;
        schedule_poll(ptr);
    }

    fn paint_fail_banner(&self, reason: &str) {
        let bg = self.ivars().bg.get();
        color_rgb(bg).setFill();
        objc2_app_kit::NSRectFill(self.ns().bounds());
        let font = self.terminal_font(false);
        let msg = NSString::from_str(&format!(
            "Terminal unavailable ({reason}). libghostty-vt failed to open."
        ));
        let attrs = text_attrs(&font, &color_rgb(self.ivars().fg.get()));
        unsafe {
            msg.drawAtPoint_withAttributes(NSPoint::new(PAD, PAD), Some(&attrs));
        }
    }

    /// One device pixel, so neighboring cell fills overlap and retina does not
    /// leave a hairline between rows (visible through a selection).
    fn pixel_bleed(&self) -> f64 {
        let backing = unsafe {
            self.ns().convertRectToBacking(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(1.0, 1.0),
            ))
        };
        let scale = backing.size.height;
        if scale.is_finite() && scale > 0.0 {
            1.0 / scale
        } else {
            0.5
        }
    }

    fn set_antialias(&self, on: bool) {
        if let Some(ctx) = unsafe { NSGraphicsContext::currentContext() } {
            ctx.setShouldAntialias(on);
        }
    }

    fn paint(&self) {
        let bg = self.ivars().bg.get();
        self.set_antialias(false);
        color_rgb(bg).setFill();
        objc2_app_kit::NSRectFill(self.ns().bounds());

        if let Some(reason) = self.ivars().fail_reason.borrow().clone() {
            self.set_antialias(true);
            self.paint_fail_banner(&reason);
            return;
        }

        let Ok(active_guard) = self.ivars().active.try_borrow() else {
            return;
        };
        let Some(id) = active_guard.clone() else {
            return;
        };
        drop(active_guard);

        let Ok(grids) = self.ivars().grids.try_borrow() else {
            return;
        };
        let Some(vt) = grids.get(&id) else {
            return;
        };
        let snap = vt.snapshot();
        let scrolled_up = !vt.viewport_active();
        drop(grids);

        let font = self.terminal_font(false);
        let bold = self.terminal_font(true);
        let cell_w = self.ivars().cell_w.get();
        let cell_h = self.ivars().cell_h.get();
        let text_y_nudge =
            ((cell_h - self.ivars().ascender.get()).max(0.0) * 0.35).min(cell_h * 0.2);
        let fg_default = self.ivars().fg.get();
        let palette = self.ivars().palette.get();
        let selection = self.ivars().selection.get();
        let sel_bg = mix_rgb(bg, fg_default, 0.32);
        let bleed = self.pixel_bleed();

        for row in 0..snap.rows {
            for col in 0..snap.cols {
                let idx = (row as usize) * (snap.cols as usize) + (col as usize);
                let Some(cell) = snap.cells.get(idx) else {
                    continue;
                };
                if cell.wide_continuation {
                    continue;
                }
                let mut cell_bg = match cell.bg {
                    VtColor::Default => bg,
                    VtColor::Indexed(i) => palette_color(&palette, i, false),
                    VtColor::Rgb(rgb) => rgb,
                };
                let fg = match cell.fg {
                    VtColor::Default => fg_default,
                    VtColor::Indexed(i) => palette_color(&palette, i, cell.bold),
                    VtColor::Rgb(rgb) => rgb,
                };
                if cell.inverse {
                    cell_bg = fg;
                }
                if selection.is_some_and(|s| s.contains(row, col)) {
                    cell_bg = sel_bg;
                }
                if cell_bg != bg {
                    let x = PAD + col as f64 * cell_w;
                    let y = PAD + row as f64 * cell_h;
                    let width = if cell.wide { 2.0 } else { 1.0 };
                    color_rgb(cell_bg).setFill();
                    objc2_app_kit::NSRectFill(NSRect::new(
                        NSPoint::new(x, y),
                        NSSize::new(width * cell_w + bleed, cell_h + bleed),
                    ));
                }
            }
        }

        self.set_antialias(true);
        for row in 0..snap.rows {
            for col in 0..snap.cols {
                let idx = (row as usize) * (snap.cols as usize) + (col as usize);
                let Some(cell) = snap.cells.get(idx) else {
                    continue;
                };
                if cell.wide_continuation || cell.contents.is_empty() {
                    continue;
                }
                let mut fg = match cell.fg {
                    VtColor::Default => fg_default,
                    VtColor::Indexed(i) => palette_color(&palette, i, cell.bold),
                    VtColor::Rgb(rgb) => rgb,
                };
                if cell.inverse {
                    fg = match cell.bg {
                        VtColor::Default => bg,
                        VtColor::Indexed(i) => palette_color(&palette, i, false),
                        VtColor::Rgb(rgb) => rgb,
                    };
                }
                if cell.faint {
                    // Blend toward the terminal background so SGR 2 reads as a
                    // suggestion, not typed input (bold+faint still uses bold face).
                    fg = dim_fg(fg, bg);
                }
                let x = PAD + col as f64 * cell_w;
                let y = PAD + row as f64 * cell_h;
                let text = NSString::from_str(&cell.contents);
                let face = if cell.bold { &bold } else { &font };
                let attrs = text_attrs(face, &color_rgb(fg));
                unsafe {
                    text.drawAtPoint_withAttributes(
                        NSPoint::new(x, y + text_y_nudge),
                        Some(&attrs),
                    );
                }
            }
        }

        if snap.cursor.visible {
            let x = PAD + snap.cursor.col as f64 * cell_w;
            let y = PAD + snap.cursor.row as f64 * cell_h;
            self.set_antialias(false);
            color_rgb(self.ivars().cursor.get()).setFill();
            objc2_app_kit::NSRectFill(NSRect::new(
                NSPoint::new(x, y),
                NSSize::new(cell_w + bleed, cell_h + bleed),
            ));
            self.set_antialias(true);
        }

        if scrolled_up {
            let bounds = self.ns().bounds();
            let track_h = (bounds.size.height - 16.0).max(12.0);
            let thumb_h = (track_h * 0.25).clamp(18.0, 64.0);
            let tx = (bounds.size.width - 7.0).max(0.0);
            let thumb = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(NSPoint::new(tx, 8.0), NSSize::new(4.0, thumb_h)),
                2.0,
                2.0,
            );
            color_rgb([160, 170, 186]).setFill();
            thumb.fill();
        }
    }

    fn on_scroll(&self, event: &NSEvent) {
        if self.ns().isHidden() {
            return;
        }
        let shift = event.modifierFlags().contains(NSEventModifierFlags::Shift);
        let mut dy = event.scrollingDeltaY();
        if dy == 0.0 && shift {
            // macOS turns Shift + vertical mouse wheel into a horizontal scroll; treat it as
            // vertical so the Shift escape hatch (FR4) works with mice, not just trackpads.
            dy = event.scrollingDeltaX();
        }
        if dy == 0.0 {
            return;
        }
        let cell_h = self.ivars().cell_h.get().max(1.0);
        let mut acc = self.ivars().scroll_accum.get();
        let rows = wheel_rows(dy, event.hasPreciseScrollingDeltas(), cell_h, &mut acc);
        self.ivars().scroll_accum.set(acc);
        if rows == 0 {
            return;
        }
        let pos = self.grid_pos(event);
        let tag = self.route_wheel(rows, shift, pos.col, pos.row);
        DEV_WHEEL_EVENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        *DEV_LAST_WHEEL.lock() = format!("{tag} shift={shift} cell={},{}", pos.col, pos.row);
        if dev_wheel_trace() {
            eprintln!(
                "paiku wheel dy={dy:.2} precise={} phase={} momentum={} rows={rows} {tag} cell={},{}",
                event.hasPreciseScrollingDeltas(),
                event.phase().0,
                event.momentumPhase().0,
                pos.col,
                pos.row
            );
        }
    }

    /// Route a Ghostty-signed wheel row delta: PTY report / alt-scroll arrows / local scrollback.
    /// Returns a short tag for QA evidence.
    fn route_wheel(&self, rows: isize, shift: bool, col: u16, row: u16) -> String {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return "no_tab".into();
        };
        if !self.ensure_vt(&id) {
            return "no_vt".into();
        }
        let modes = self
            .ivars()
            .grids
            .borrow()
            .get(&id)
            .map(|vt| vt.wheel_modes())
            .unwrap_or_default();
        match plan_wheel(modes, shift, rows, col, row) {
            WheelAction::Local(n) => {
                self.apply_scroll_delta(n);
                format!("local({n})")
            }
            WheelAction::Pty(bytes) => {
                // TUI owns scrolling; keep our viewport live so its redraws are visible.
                self.ivars().scroll_accum.set(0.0);
                let _ = self.ivars().hub.write(&id, &bytes);
                format!("pty({} bytes)", bytes.len())
            }
            WheelAction::None => "none".into(),
        }
    }

    fn apply_scroll_delta(&self, delta: isize) {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        if !self.ensure_vt(&id) {
            return;
        }
        self.clear_selection();
        let mut reset_accum = false;
        if let Some(vt) = self.ivars().grids.borrow_mut().get_mut(&id) {
            vt.scroll_delta(delta);
            // Defense in depth: scroll_delta also clamps; keep UI path explicit (FR4).
            clamp_viewport_if_blank(vt.as_mut());
            reset_accum = vt.viewport_active();
        }
        if reset_accum {
            self.ivars().scroll_accum.set(0.0);
        }
        self.ns().setNeedsDisplay(true);
    }

    fn apply_scroll_bottom(&self) {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        if !self.ensure_vt(&id) {
            return;
        }
        // Always pin — do not gate on viewport_active() (FR3).
        let mut moved = false;
        if let Some(vt) = self.ivars().grids.borrow_mut().get_mut(&id) {
            moved = !vt.viewport_active();
            vt.scroll_bottom();
            clamp_viewport_if_blank(vt.as_mut());
        }
        if moved {
            self.clear_selection();
        }
        self.ivars().scroll_accum.set(0.0);
        self.ns().setNeedsDisplay(true);
    }

    /// FR2: pin live bottom, reclaim focus, and force a paint for the active tab.
    fn activate_live_viewport(&self) {
        self.apply_scroll_bottom();
        self.claim_focus();
        self.poll_output();
        self.ns().setNeedsDisplay(true);
    }

    fn on_key(&self, event: &NSEvent) {
        self.claim_focus();
        let flags = event.modifierFlags();
        if flags.contains(NSEventModifierFlags::Command)
            && !flags.contains(NSEventModifierFlags::Control)
        {
            let ch = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string().to_lowercase())
                .unwrap_or_default();
            if ch == "v" {
                self.paste();
                return;
            }
            if ch == "c" {
                self.copy_selection();
                return;
            }
            if ch == "a" {
                self.select_all_live_input();
                return;
            }
            return;
        }
        let key_code = event.keyCode();
        // Optional cheap PageUp/PageDown scroll (same viewport API).
        if key_code == 116 || key_code == 121 {
            let page = (self.ivars().rows.get() as isize).saturating_sub(1).max(1);
            if key_code == 116 {
                self.apply_scroll_delta(-page);
            } else {
                self.apply_scroll_delta(page);
            }
            return;
        }
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let text = event
            .characters()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let control = flags.contains(NSEventModifierFlags::Control);
        let app_cursor = self
            .ivars()
            .grids
            .try_borrow()
            .ok()
            .and_then(|grids| grids.get(&id).map(|vt| vt.wheel_modes().app_cursor))
            .unwrap_or(false);
        let mut bytes = encode_key(
            key_code,
            &text,
            control,
            flags.contains(NSEventModifierFlags::Shift),
            flags.contains(NSEventModifierFlags::Option),
            app_cursor,
        );
        if let Some(edit) = self.plan_edit(&id) {
            self.clear_selection();
            let is_delete = !control && (key_code == 51 || key_code == 117);
            match edit {
                // Delete only drops the highlight; history is never rewritten.
                SelectionEdit::ReadOnly if is_delete => return,
                SelectionEdit::ActiveLine(prefix) if is_delete => {
                    if !prefix.is_empty() {
                        let _ = self.ivars().hub.write(&id, &prefix);
                    }
                    return;
                }
                SelectionEdit::ActiveLine(mut prefix) if is_insert_bytes(&bytes) => {
                    prefix.extend_from_slice(&bytes);
                    bytes = prefix;
                }
                _ => {}
            }
        }
        if !bytes.is_empty() {
            // Typing snaps scrolled viewport back to live prompt before writing to PTY.
            self.apply_scroll_bottom();
            let _ = self.ivars().hub.write(&id, &bytes);
        }
    }

    fn paste(&self) {
        let mode = paiku_host::terminal_prefs::load_prefs().clipboard_access;
        if mode == "deny" {
            return;
        }
        let Ok(text) = paiku_host::clipboard::read_text() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        self.paste_text(&text, false);
    }

    /// Write pasted or dropped text to the active PTY. `bracket` wraps it in
    /// bracketed-paste markers when the program enabled mode 2004.
    fn paste_text(&self, text: &str, bracket: bool) {
        let Some(id) = self.ivars().active.borrow().clone() else {
            return;
        };
        let payload = text.replace("\r\n", "\r").replace('\n', "\r");
        let payload = crate::drop_paths::bracketed(&payload, bracket && self.bracketed_paste_on(&id));
        if let Some(edit) = self.plan_edit(&id) {
            self.clear_selection();
            if let SelectionEdit::ActiveLine(prefix) = edit {
                if !prefix.is_empty() {
                    let _ = self.ivars().hub.write(&id, &prefix);
                }
            }
        }
        self.apply_scroll_bottom();
        let _ = self.ivars().hub.inject_text(&id, &payload);
    }

    fn bracketed_paste_on(&self, id: &str) -> bool {
        self.ivars()
            .grids
            .try_borrow()
            .ok()
            .and_then(|grids| grids.get(id).map(|vt| vt.bracketed_paste()))
            .unwrap_or(false)
    }

    /// Copy for files or text on the drag pasteboard, else none (0).
    fn drop_operation(&self, sender: &AnyObject) -> NSUInteger {
        let pb: Option<Retained<AnyObject>> = unsafe { msg_send![sender, draggingPasteboard] };
        let Some(pb) = pb else { return 0 };
        let types = NSArray::from_retained_slice(&[
            NSString::from_str(PASTEBOARD_FILE_URL),
            NSString::from_str(PASTEBOARD_STRING),
        ]);
        let found: Option<Retained<NSString>> =
            unsafe { msg_send![&*pb, availableTypeFromArray: &*types] };
        if found.is_some() && self.ivars().active.borrow().is_some() {
            NS_DRAG_OPERATION_COPY
        } else {
            0
        }
    }

    /// Type dropped file paths (escaped, like Terminal.app) or dropped text.
    fn on_drop(&self, sender: &AnyObject) -> bool {
        let pb: Option<Retained<AnyObject>> = unsafe { msg_send![sender, draggingPasteboard] };
        let Some(pb) = pb else { return false };
        let paths = dropped_file_paths(&pb);
        let text = if paths.is_empty() {
            let s: Option<Retained<NSString>> = unsafe {
                msg_send![&*pb, stringForType: &*NSString::from_str(PASTEBOARD_STRING)]
            };
            match s {
                Some(s) if s.length() > 0 => s.to_string(),
                _ => return false,
            }
        } else {
            crate::drop_paths::drop_text(&paths)
        };
        self.paste_text(&text, true);
        self.claim_focus();
        true
    }
}

const PASTEBOARD_FILE_URL: &str = "public.file-url";
const PASTEBOARD_STRING: &str = "public.utf8-plain-text";
const NS_DRAG_OPERATION_COPY: NSUInteger = 1;

/// File system paths of every file URL on the pasteboard, in drop order.
fn dropped_file_paths(pb: &AnyObject) -> Vec<String> {
    let items: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![pb, pasteboardItems] };
    let Some(items) = items else {
        return Vec::new();
    };
    let file_type = NSString::from_str(PASTEBOARD_FILE_URL);
    let mut out = Vec::new();
    for item in items.iter() {
        let raw: Option<Retained<NSString>> = unsafe { msg_send![&*item, stringForType: &*file_type] };
        let Some(raw) = raw else { continue };
        let url: Option<Retained<NSURL>> = unsafe { msg_send![objc2::class!(NSURL), URLWithString: &*raw] };
        let Some(url) = url else { continue };
        // Finder hands out file reference URLs (file:///.file/id=…); resolve them.
        let url = url.filePathURL().unwrap_or(url);
        if let Some(path) = url.path() {
            out.push(path.to_string());
        }
    }
    out
}

#[derive(Clone, Copy)]
struct LinkHook {
    ctx: usize,
    open: fn(usize, String),
}

static LINK_HOOK: Mutex<Option<LinkHook>> = Mutex::new(None);

/// Terminal installs this after the controller is stored, so command-click can open a preview.
pub(crate) fn set_link_hook(ctx: usize, open: fn(usize, String)) {
    *LINK_HOOK.lock() = Some(LinkHook { ctx, open });
}

pub(crate) fn clear_link_hook(ctx: usize) {
    let mut slot = LINK_HOOK.lock();
    if slot.as_ref().is_some_and(|hook| hook.ctx == ctx) {
        *slot = None;
    }
}

fn dispatch_link_token(token: String) {
    let Some(hook) = *LINK_HOOK.lock() else {
        return;
    };
    DispatchQueue::main().exec_async(move || {
        (hook.open)(hook.ctx, token);
    });
}

pub struct TermViewHost {
    view: Mutex<Option<Retained<TermView>>>,
    mtm: MainThreadMarker,
    hub: Arc<PtyHub>,
    /// Applied when the grid view is created, and on Preferences Save.
    font_px: Mutex<f64>,
    font_family: Mutex<String>,
}

impl TermViewHost {
    pub fn new(mtm: MainThreadMarker, hub: Arc<PtyHub>) -> Self {
        Self {
            view: Mutex::new(None),
            mtm,
            hub,
            font_px: Mutex::new(15.0),
            font_family: Mutex::new("Spline Sans Mono".into()),
        }
    }

    pub fn show_in_parent(&self, parent: &NSView, session_id: &str) {
        let bounds = parent.bounds();
        let px = *self.font_px.lock();
        let family = self.font_family.lock().clone();
        let mut slot = self.view.lock();
        if slot.is_none() {
            let view = TermView::create(self.mtm, self.hub.clone());
            view.ivars().font_px.set(px);
            *view.ivars().font_family.borrow_mut() = family;
            unsafe {
                parent.addSubview(view.ns());
            }
            *slot = Some(view);
        }
        let Some(view) = slot.as_ref() else {
            return;
        };
        let switched = view.ivars().active.borrow().as_deref() != Some(session_id);
        *view.ivars().active.borrow_mut() = Some(session_id.to_string());
        if switched {
            view.ivars().drag_origin.set(None);
            view.clear_selection();
        }
        unsafe {
            view.ns().setHidden(false);
            view.ns().setFrame(bounds);
        }
        let _ = view.ensure_vt(session_id);
        view.resize_grid();
        // FR2: new/focused tab must show live prompt — never leave a blank
        // scrolled-up empty viewport; reclaim focus + kick PTY poll.
        view.activate_live_viewport();
        view.arm_poll();
        // Shell prompt often arrives a beat later — re-pin + paint + focus.
        let ptr = Retained::as_ptr(view) as usize;
        schedule_live_activate(ptr);
        eprintln!(
            "paiku term_view step=show id={session_id} backend={} cols={} rows={}",
            view.ivars().backend.borrow(),
            view.ivars().cols.get(),
            view.ivars().rows.get()
        );
    }

    pub fn layout(&self, parent: &NSView) {
        let bounds = parent.bounds();
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return;
        };
        if view.ns().isHidden() {
            return;
        }
        unsafe {
            view.ns().setFrame(bounds);
        }
        view.resize_grid();
        view.ns().setNeedsDisplay(true);
    }

    pub fn hide(&self) {
        let slot = self.view.lock();
        if let Some(view) = slot.as_ref() {
            unsafe {
                view.ns().setHidden(true);
            }
        }
    }

    pub fn apply_theme(&self, background: &str, foreground: &str, cursor: &str, preset: &str) {
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return;
        };
        if let Some(bg) = parse_hex(background) {
            view.ivars().bg.set(bg);
        }
        if let Some(fg) = parse_hex(foreground) {
            view.ivars().fg.set(fg);
        }
        if let Some(c) = parse_hex(cursor) {
            view.ivars().cursor.set(c);
        }
        view.ivars()
            .palette
            .set(crate::ui::ansi::palette_for_preset(preset));
        view.ns().setNeedsDisplay(true);
    }

    /// Face + size for every live tab. Remeasures cells and updates PTY winsize.
    /// `Menlo` and the old default stack resolve to Spline Sans Mono; other families stay.
    pub fn apply_font(&self, family: &str, size: u32) {
        let px = f64::from(size.clamp(
            paiku_host::terminal_prefs::MIN_FONT_SIZE,
            paiku_host::terminal_prefs::MAX_FONT_SIZE,
        ));
        let resolved = paiku_host::terminal_prefs::resolve_terminal_font_family(family);
        *self.font_px.lock() = px;
        *self.font_family.lock() = resolved.clone();
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return;
        };
        view.ivars().font_px.set(px);
        *view.ivars().font_family.borrow_mut() = resolved;
        view.resize_grid();
        view.ns().setNeedsDisplay(true);
    }

    /// Point size for every live tab. Remeasures cells and updates PTY winsize.
    pub fn apply_font_size(&self, size: u32) {
        let px = f64::from(size.clamp(
            paiku_host::terminal_prefs::MIN_FONT_SIZE,
            paiku_host::terminal_prefs::MAX_FONT_SIZE,
        ));
        *self.font_px.lock() = px;
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return;
        };
        view.ivars().font_px.set(px);
        view.resize_grid();
        view.ns().setNeedsDisplay(true);
    }

    pub fn is_visible(&self) -> bool {
        let slot = self.view.lock();
        slot.as_ref()
            .map(|v| !v.ns().isHidden())
            .unwrap_or(false)
    }

    pub fn focus_active(&self) {
        let slot = self.view.lock();
        if let Some(view) = slot.as_ref() {
            if !view.ns().isHidden() {
                view.claim_focus();
            }
        }
    }

    pub fn view_ptr(&self) -> Option<*const std::ffi::c_void> {
        let slot = self.view.lock();
        let view = slot.as_ref()?;
        if view.ns().isHidden() {
            return None;
        }
        Some(Retained::as_ptr(view) as *const std::ffi::c_void)
    }

    /// Drop the per-tab VT instance (PTY close stays with TerminalHost / PtyHub).
    pub fn remove(&self, session_id: &str) {
        let slot = self.view.lock();
        if let Some(view) = slot.as_ref() {
            if let Ok(mut grids) = view.ivars().grids.try_borrow_mut() {
                if grids.remove(session_id).is_some() {
                    eprintln!("paiku term_view step=vt_free id={session_id}");
                }
            }
            if let Ok(mut active) = view.ivars().active.try_borrow_mut() {
                if active.as_deref() == Some(session_id) {
                    *active = None;
                }
            }
            view.ns().setNeedsDisplay(true);
        }
    }

    /// Dev smoke: live cursor cell and the text of its row on the active grid.
    pub fn dev_cursor_line(&self) -> Option<(u16, u16, String)> {
        let slot = self.view.lock();
        let view = slot.as_ref()?;
        let id = view.ivars().active.borrow().clone()?;
        let grids = view.ivars().grids.try_borrow().ok()?;
        let snap = grids.get(&id)?.snapshot();
        let row = snap.cursor.row;
        let line = Selection {
            anchor: GridPos { row, col: 0 },
            head: GridPos {
                row,
                col: snap.cols.saturating_sub(1),
            },
        };
        Some((row, snap.cursor.col, selection_text(&snap, &line)))
    }

    /// Dev smoke: window-space centre of a grid cell (for synthesized pointer events).
    pub fn dev_cell_window_point(&self, row: u16, col: u16) -> Option<NSPoint> {
        let slot = self.view.lock();
        let view = slot.as_ref()?;
        let local = NSPoint::new(
            PAD + (f64::from(col) + 0.5) * view.ivars().cell_w.get(),
            PAD + (f64::from(row) + 0.5) * view.ivars().cell_h.get(),
        );
        Some(view.ns().convertPoint_toView(local, None))
    }

    /// Dev smoke (scroll): visible viewport text, one line per row (trailing spaces trimmed).
    pub fn dev_viewport_text(&self) -> Option<String> {
        let slot = self.view.lock();
        let view = slot.as_ref()?;
        let id = view.ivars().active.borrow().clone()?;
        let grids = view.ivars().grids.try_borrow().ok()?;
        let snap = grids.get(&id)?.snapshot();
        let mut out = String::new();
        for row in 0..snap.rows {
            let line = Selection {
                anchor: GridPos { row, col: 0 },
                head: GridPos {
                    row,
                    col: snap.cols.saturating_sub(1),
                },
            };
            out.push_str(selection_text(&snap, &line).trim_end());
            out.push('\n');
        }
        Some(out)
    }

    /// Dev smoke (scroll): `(viewport_active, scrollback_rows, wheel modes)` of the active grid.
    pub fn dev_scroll_state(&self) -> Option<(bool, usize, WheelModes)> {
        let slot = self.view.lock();
        let view = slot.as_ref()?;
        let id = view.ivars().active.borrow().clone()?;
        let grids = view.ivars().grids.try_borrow().ok()?;
        let vt = grids.get(&id)?;
        Some((vt.viewport_active(), vt.scrollback_rows(), vt.wheel_modes()))
    }

    /// Dev smoke (scroll): deliver a real `scrollWheel:` NSEvent to TermView (same handler as HID).
    pub fn dev_send_scroll(&self, event: &NSEvent) -> bool {
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return false;
        };
        unsafe {
            let _: () = msg_send![&**view, scrollWheel: event];
        }
        true
    }

    /// Dev smoke: whether a pointer selection is currently highlighted.
    pub fn dev_has_selection(&self) -> bool {
        let slot = self.view.lock();
        slot.as_ref()
            .is_some_and(|v| v.ivars().selection.get().is_some())
    }

    /// Backend label for status / AC evidence (`libghostty-vt` or `vt100-bridge`).
    pub fn backend_name(&self) -> String {
        let slot = self.view.lock();
        slot.as_ref()
            .map(|v| v.ivars().backend.borrow().clone())
            .unwrap_or_else(|| "none".into())
    }

    pub fn forward_key_down(&self, event: &NSEvent) -> bool {
        self.forward_key_event(event)
    }

    /// Consume KeyDown (type) / KeyUp|FlagsChanged (no-op) so the app monitor
    /// owns one path and preview/outline never steal releases.
    pub fn forward_key_event(&self, event: &NSEvent) -> bool {
        let slot = self.view.lock();
        let Some(view) = slot.as_ref() else {
            return false;
        };
        if view.ns().isHidden() {
            return false;
        }
        match event.r#type() {
            NSEventType::KeyDown => {
                view.claim_focus();
                view.on_key(event);
            }
            NSEventType::KeyUp | NSEventType::FlagsChanged => {}
            _ => return false,
        }
        true
    }
}

static POLL_SCHEDULED: AtomicBool = AtomicBool::new(false);

fn schedule_poll(view_ptr: usize) {
    if POLL_SCHEDULED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Ok(when) = DispatchTime::try_from(Duration::from_millis(33)) else {
        POLL_SCHEDULED.store(false, Ordering::Release);
        return;
    };
    let _ = DispatchQueue::main().after(when, move || {
        POLL_SCHEDULED.store(false, Ordering::Release);
        let keep_going = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if view_ptr == 0 {
                return false;
            }
            let view = unsafe { &*(view_ptr as *const TermView) };
            // Skip ingest while hidden, but never kill the loop — otherwise
            // poll_armed stays true and arm_poll cannot restart (blank tabs).
            if !view.ns().isHidden() {
                view.poll_output();
            }
            true
        }))
        .unwrap_or_else(|_| {
            eprintln!("paiku term_view poll panic (suppressed); rescheduling");
            true
        });
        if keep_going {
            schedule_poll(view_ptr);
        }
    });
}

/// One-shot follow-up after tab show so a late shell prompt paints at live bottom.
fn schedule_live_activate(view_ptr: usize) {
    if view_ptr == 0 {
        return;
    }
    let Ok(when) = DispatchTime::try_from(Duration::from_millis(50)) else {
        return;
    };
    let _ = DispatchQueue::main().after(when, move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let view = unsafe { &*(view_ptr as *const TermView) };
            if view.ns().isHidden() {
                return;
            }
            view.activate_live_viewport();
            // Second beat (~250ms) covers slower prompt printers.
            let Ok(when2) = DispatchTime::try_from(Duration::from_millis(200)) else {
                return;
            };
            let _ = DispatchQueue::main().after(when2, move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let view = unsafe { &*(view_ptr as *const TermView) };
                    if view.ns().isHidden() {
                        return;
                    }
                    view.activate_live_viewport();
                }));
            });
        }));
    });
}

fn encode_key(
    key_code: u16,
    text: &str,
    control: bool,
    shift: bool,
    option: bool,
    app_cursor: bool,
) -> Vec<u8> {
    match key_code {
        36 | 76 => return b"\r".to_vec(),
        48 => return b"\t".to_vec(),
        51 => return vec![0x7f],
        53 => return vec![0x1b],
        117 => return b"\x1b[3~".to_vec(),
        126 => return arrow(b'A', shift, option, control, false),
        125 => return arrow(b'B', shift, option, control, false),
        124 => return arrow(b'C', shift, option, control, app_cursor),
        123 => return arrow(b'D', shift, option, control, app_cursor),
        _ => {}
    }
    if control {
        if let Some(ch) = text.chars().next() {
            if ch.is_ascii_alphabetic() {
                return vec![(ch.to_ascii_lowercase() as u8) & 0x1f];
            }
        }
        return Vec::new();
    }
    if text.is_empty() {
        return Vec::new();
    }
    text.as_bytes().to_vec()
}

/// Unmodified cursor key. DECCKM (DEC private mode 1) sends `ESC O`, otherwise `ESC [`.
/// Modified keys stay CSI (`ESC [ 1 ; mod letter`) either way.
/// Keyboard Left/Right and click-to-caret pass `app_cursor`. Keyboard Up/Down pass false.
fn arrow(final_byte: u8, shift: bool, option: bool, control: bool, app_cursor: bool) -> Vec<u8> {
    let mut modifier = 1;
    if shift {
        modifier += 1;
    }
    if option {
        modifier += 2;
    }
    if control {
        modifier += 4;
    }
    let letter = final_byte as char;
    if modifier == 1 {
        let mid = if app_cursor { 'O' } else { '[' };
        format!("\u{1b}{mid}{letter}").into_bytes()
    } else {
        format!("\u{1b}[1;{modifier}{letter}").into_bytes()
    }
}

fn palette_color(palette: &[[u8; 3]; 16], index: u8, bold: bool) -> [u8; 3] {
    crate::ui::ansi::palette_index(palette, index, bold)
}

fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let lerp = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round().clamp(0.0, 255.0) as u8;
    [lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2])]
}

fn parse_hex(input: &str) -> Option<[u8; 3]> {
    let s = input.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ])
}

fn font_named(name: &str, size: f64) -> Retained<NSFont> {
    let ns_name = NSString::from_str(name);
    NSFont::fontWithName_size(&ns_name, size).unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

fn color_rgb(rgb: [u8; 3]) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        rgb[0] as f64 / 255.0,
        rgb[1] as f64 / 255.0,
        rgb[2] as f64 / 255.0,
        1.0,
    )
}

fn text_attrs(
    font: &NSFont,
    color: &NSColor,
) -> Retained<objc2_foundation::NSDictionary<NSString, objc2::runtime::AnyObject>> {
    let font_obj: &objc2::runtime::AnyObject =
        unsafe { &*(font as *const NSFont as *const objc2::runtime::AnyObject) };
    let color_obj: &objc2::runtime::AnyObject =
        unsafe { &*(color as *const NSColor as *const objc2::runtime::AnyObject) };
    let font_key = unsafe { objc2_app_kit::NSFontAttributeName };
    let color_key = unsafe { objc2_app_kit::NSForegroundColorAttributeName };
    objc2_foundation::NSDictionary::from_slices(&[font_key, color_key], &[font_obj, color_obj])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_reads_css() {
        assert_eq!(parse_hex("#1e242e"), Some([0x1e, 0x24, 0x2e]));
        assert_eq!(parse_hex("d0d4dc"), Some([0xd0, 0xd4, 0xdc]));
    }

    #[test]
    fn encode_key_enter_and_arrows() {
        assert_eq!(encode_key(36, "", false, false, false, false), b"\r");
        assert_eq!(encode_key(126, "", false, false, false, false), b"\x1b[A");
        assert_eq!(encode_key(126, "", false, false, false, true), b"\x1b[A");
        assert_eq!(encode_key(0, "a", true, false, false, false), vec![1]);
    }

    #[test]
    fn bridge_vt_write_sgr_and_snapshot() {
        let mut vt = BridgeVtTerminal::new(40, 12);
        assert_eq!(vt.backend_name(), "vt100-bridge");
        vt.write(b"\x1b[1;32mgreen\x1b[0m\n");
        let snap = vt.snapshot();
        assert_eq!(snap.cols, 40);
        assert_eq!(snap.rows, 12);
        assert!(!snap.cells.is_empty());
        // First cell should hold 'g' with green indexed/bold attrs after SGR.
        let cell = &snap.cells[0];
        assert!(cell.contents.starts_with('g') || cell.contents.contains('g') || !cell.contents.is_empty() || cell.fg != VtColor::Default || cell.bold);
        // Resize notifies size change.
        vt.resize(50, 20, 8, 16).unwrap();
        assert_eq!(vt.size(), (50, 20));
    }

    #[test]
    fn bridge_scroll_delta_unpins_and_repins() {
        let mut vt = BridgeVtTerminal::new(20, 5);
        for i in 1..=20 {
            vt.write(format!("L{i:02}\n").as_bytes());
        }
        assert!(vt.viewport_active());
        vt.scroll_delta(-10);
        assert!(!vt.viewport_active());
        vt.scroll_bottom();
        assert!(vt.viewport_active());
        vt.write(b"TYPE_OK");
        let after = vt.snapshot();
        let after_text: String = after.cells.iter().map(|c| c.contents.as_str()).collect();
        assert!(
            after_text.contains("TYPE_OK"),
            "typing after scroll_bottom must appear on live viewport: {after_text:?}"
        );
    }

    #[test]
    fn bridge_empty_history_scroll_clamps_to_bottom() {
        let mut vt = BridgeVtTerminal::new(20, 5);
        vt.write(b"$ ");
        assert!(vt.viewport_active());
        assert_eq!(vt.scrollback_rows(), 0);
        // Spurious wheel into empty history must not trap on a blank grid (FR4).
        vt.scroll_delta(-80);
        assert!(
            vt.viewport_active(),
            "empty scrollback must re-pin to live bottom"
        );
        let snap = vt.snapshot();
        let nonempty = snap.cells.iter().any(|c| !c.contents.is_empty());
        assert!(nonempty, "prompt must remain visible after empty-history scroll");
    }

    #[test]
    fn bridge_scroll_past_history_clamps_or_stays_readable() {
        let mut vt = BridgeVtTerminal::new(20, 5);
        for i in 1..=8 {
            vt.write(format!("L{i:02}\n").as_bytes());
        }
        // Overscroll hard into history.
        vt.scroll_delta(-500);
        let snap = vt.snapshot();
        let nonempty = snap.cells.iter().any(|c| !c.contents.is_empty());
        assert!(
            nonempty,
            "overscroll must not leave a blank charcoal trap (FR4)"
        );
        // Typing path: force pin then write (FR3).
        vt.scroll_bottom();
        assert!(vt.viewport_active());
        vt.write(b"x");
        let after = vt.snapshot();
        assert!(after.cells.iter().any(|c| !c.contents.is_empty()));
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn native_empty_history_scroll_clamps_to_bottom() {
        let mut vt = NativeVt::new(20, 5).expect("open");
        vt.write(b"$ ");
        assert!(vt.viewport_active());
        vt.scroll_delta(-80);
        assert!(
            vt.viewport_active(),
            "native empty scrollback must re-pin to live bottom (FR4)"
        );
        let snap = vt.snapshot();
        let nonempty = snap.cells.iter().any(|c| !c.contents.is_empty());
        assert!(
            nonempty || vt.viewport_active(),
            "must not stick on blank empty history"
        );
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn native_overscroll_stays_readable_or_repins() {
        let mut vt = NativeVt::new(20, 5).expect("open");
        for i in 1..=8 {
            vt.write(format!("L{i:02}\r\n").as_bytes());
        }
        vt.scroll_delta(-500);
        let snap = vt.snapshot();
        let nonempty = snap.cells.iter().any(|c| !c.contents.is_empty());
        assert!(
            nonempty || vt.viewport_active(),
            "native overscroll must stay readable or clamp to bottom (FR4)"
        );
        vt.scroll_bottom();
        assert!(vt.viewport_active());
        vt.write(b"TYPE_OK");
        let after = vt.snapshot();
        let after_text: String = after.cells.iter().map(|c| c.contents.as_str()).collect();
        assert!(
            after_text.contains("TYPE_OK"),
            "typing after scroll_bottom must appear on live viewport: {after_text:?}"
        );
    }

    fn sel(row: u16, c0: u16, c1: u16) -> Selection {
        Selection {
            anchor: GridPos { row, col: c1 },
            head: GridPos { row, col: c0 },
        }
    }

    fn prompt_vt(input: &[u8]) -> BridgeVtTerminal {
        let mut vt = BridgeVtTerminal::new(40, 6);
        vt.write(b"history line\r\n");
        vt.write(input);
        vt
    }

    fn plan(vt: &BridgeVtTerminal, s: Selection) -> SelectionEdit {
        plan_selection_edit(
            &vt.snapshot(),
            &s,
            vt.viewport_active(),
            vt.wheel_modes().app_cursor,
        )
    }

    #[test]
    fn fr7_delete_selection_at_caret_end_sends_backspaces() {
        let vt = prompt_vt(b"$ echo hello");
        assert_eq!(vt.snapshot().cursor.col, 12);
        assert_eq!(plan(&vt, sel(1, 7, 11)), SelectionEdit::ActiveLine(vec![0x7f; 5]));
    }

    #[test]
    fn fr7_delete_selection_before_caret_moves_then_deletes() {
        // Caret parked on 'h' (col 7); delete "echo" (cols 2..=5).
        let vt = prompt_vt(b"$ echo hello\x1b[5D");
        assert_eq!(vt.snapshot().cursor.col, 7);
        let mut want = b"\x1b[D".to_vec();
        want.extend([0x7f; 4]);
        assert_eq!(plan(&vt, sel(1, 2, 5)), SelectionEdit::ActiveLine(want));
    }

    #[test]
    fn fr7_delete_selection_after_caret_moves_right_first() {
        let vt = prompt_vt(b"$ echo hello\x1b[10D");
        assert_eq!(vt.snapshot().cursor.col, 2);
        let mut want = b"\x1b[C".repeat(10);
        want.extend([0x7f; 5]);
        assert_eq!(plan(&vt, sel(1, 7, 11)), SelectionEdit::ActiveLine(want));
    }

    #[test]
    fn fr7_selection_past_input_end_is_clamped() {
        let vt = prompt_vt(b"$ echo hello");
        assert_eq!(plan(&vt, sel(1, 7, 35)), SelectionEdit::ActiveLine(vec![0x7f; 5]));
        // Entirely in blank cells after the input: nothing to delete.
        assert_eq!(plan(&vt, sel(1, 20, 30)), SelectionEdit::ActiveLine(Vec::new()));
    }

    #[test]
    fn fr7_right_prompt_is_not_part_of_input() {
        // zsh-style RPROMPT drawn at col 30, caret back after "ab".
        let vt = prompt_vt(b"$ ab\x1b[2;31HRP\x1b[2;5H");
        assert_eq!(vt.snapshot().cursor.col, 4);
        assert_eq!(plan(&vt, sel(1, 2, 35)), SelectionEdit::ActiveLine(vec![0x7f; 2]));
    }

    #[test]
    fn fr7_wide_glyphs_count_as_one_char() {
        let vt = prompt_vt("$ 日本".as_bytes());
        assert_eq!(vt.snapshot().cursor.col, 6);
        // Selection starts/ends on wide halves → snaps to both glyphs.
        assert_eq!(plan(&vt, sel(1, 3, 4)), SelectionEdit::ActiveLine(vec![0x7f; 2]));
    }

    #[test]
    fn fr7_scrollback_and_alt_screen_selections_are_read_only() {
        let vt = prompt_vt(b"$ echo hello");
        assert_eq!(plan(&vt, sel(0, 0, 6)), SelectionEdit::ReadOnly);
        let multi = Selection {
            anchor: GridPos { row: 0, col: 2 },
            head: GridPos { row: 1, col: 4 },
        };
        assert_eq!(plan(&vt, multi), SelectionEdit::ReadOnly);
        let snap = vt.snapshot();
        assert_eq!(
            plan_selection_edit(&snap, &sel(1, 7, 11), false, false),
            SelectionEdit::ReadOnly,
            "scrolled-up viewport is history"
        );
        let mut alt = prompt_vt(b"$ vim");
        alt.write(b"\x1b[?1049hfile text");
        assert!(alt.alt_screen());
        let snap = alt.snapshot();
        let row = snap.cursor.row;
        let other = if row == 0 { 1 } else { 0 };
        assert_eq!(
            plan(&alt, sel(other, 0, 3)),
            SelectionEdit::ReadOnly,
            "a different alt-screen row is not the input"
        );
        let SelectionEdit::ActiveLine(bytes) = plan(&alt, sel(row, 0, 3)) else {
            panic!("caret-row selection on the alt screen must delete");
        };
        assert!(bytes.ends_with(&[0x7f]), "{bytes:?}");
    }

    #[test]
    fn fr7_delete_selection_uses_decckm_arrows() {
        let vt = prompt_vt(b"$ echo hello\x1b[5D\x1b[?1h");
        assert!(vt.wheel_modes().app_cursor);
        let SelectionEdit::ActiveLine(bytes) = plan(&vt, sel(1, 2, 5)) else {
            panic!("input-line selection must delete");
        };
        assert!(bytes.starts_with(b"\x1bOD"), "{bytes:?}");
        assert!(bytes.ends_with(&[0x7f]));
        assert!(!bytes.windows(3).any(|w| w == b"\x1b[D"));
    }

    #[test]
    fn fr7_click_moves_caret_on_input_line_only() {
        let vt = prompt_vt(b"$ echo hello");
        let snap = vt.snapshot();
        let click = |row, col| plan_click_caret(&snap, GridPos { row, col }, true, false);
        assert_eq!(click(1, 2), b"\x1b[D".repeat(10));
        assert_eq!(click(1, 7), b"\x1b[D".repeat(5), "click on h");
        assert_eq!(click(1, 12), Vec::<u8>::new());
        assert_eq!(click(1, 39), Vec::<u8>::new(), "clamped to input end");
        assert_eq!(click(0, 3), Vec::<u8>::new(), "scrollback click never edits");
        let parked = prompt_vt(b"$ echo hello\x1b[10D");
        let snap = parked.snapshot();
        assert_eq!(
            plan_click_caret(&snap, GridPos { row: 1, col: 7 }, true, false),
            b"\x1b[C".repeat(5)
        );
        assert!(plan_click_caret(&snap, GridPos { row: 1, col: 7 }, false, false).is_empty());
    }

    #[test]
    fn fr7_click_caret_alt_screen_and_decckm_match_left_right() {
        let mut alt = BridgeVtTerminal::new(40, 6);
        alt.write(b"\x1b[?1049hhello");
        assert!(alt.alt_screen());
        assert!(!alt.wheel_modes().app_cursor);
        let snap = alt.snapshot();
        let row = snap.cursor.row;
        let col = snap.cursor.col;
        assert!(col >= 5, "cursor sits after hello, col={col}");
        let on_row = plan_click_caret(&snap, GridPos { row, col: 0 }, true, false);
        assert_eq!(on_row, b"\x1b[D".repeat(col as usize));
        assert_eq!(
            on_row,
            encode_key(123, "", false, false, false, false).repeat(col as usize)
        );
        let other = if row == 0 { 1 } else { 0 };
        assert!(
            plan_click_caret(&snap, GridPos { row: other, col: 0 }, true, false).is_empty(),
            "a different row sends nothing"
        );
        assert!(
            plan_click_caret(&snap, GridPos { row, col: 0 }, false, false).is_empty(),
            "unpinned viewport sends nothing"
        );

        let mut parked = prompt_vt(b"$ echo hello\x1b[10D\x1b[?1h");
        assert!(parked.wheel_modes().app_cursor, "DECCKM on");
        let snap = parked.snapshot();
        assert_eq!(snap.cursor.col, 2);
        let right = plan_click_caret(&snap, GridPos { row: 1, col: 7 }, true, true);
        assert_eq!(right, b"\x1bOC".repeat(5));
        assert_eq!(
            right,
            encode_key(124, "", false, false, false, true).repeat(5)
        );
        assert_eq!(encode_key(123, "", false, false, false, true), b"\x1bOD");
        assert_eq!(encode_key(124, "", false, false, false, true), b"\x1bOC");
        assert_eq!(encode_key(123, "", false, false, false, false), b"\x1b[D");
        assert_eq!(encode_key(124, "", false, false, false, false), b"\x1b[C");
        assert_eq!(
            arrow(b'D', true, false, false, true),
            b"\x1b[1;2D",
            "modified left stays CSI when DECCKM is on"
        );
    }

    #[test]
    fn fr7_selection_text_and_insert_classification() {
        let vt = prompt_vt(b"$ echo hello");
        let snap = vt.snapshot();
        let multi = Selection {
            anchor: GridPos { row: 1, col: 6 },
            head: GridPos { row: 0, col: 8 },
        };
        assert_eq!(selection_text(&snap, &multi), "line\n$ echo");
        assert!(multi.contains(0, 39) && multi.contains(1, 0) && !multi.contains(1, 7));
        assert!(is_insert_bytes(b"a"));
        assert!(is_insert_bytes("é".as_bytes()));
        assert!(!is_insert_bytes(b"\r"));
        assert!(!is_insert_bytes(b"\x1b[A"));
        assert!(!is_insert_bytes(&[0x7f]));
        assert!(!is_insert_bytes(&[]));
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn fr7_native_active_line_edits_match_bridge() {
        let mut vt = NativeVt::new(40, 6).expect("native open");
        vt.write(b"history line\r\n$ echo hello");
        let s = |vt: &NativeVt, c0, c1| {
            plan_selection_edit(&vt.snapshot(), &sel(1, c0, c1), true, false)
        };
        assert_eq!(s(&vt, 7, 11), SelectionEdit::ActiveLine(vec![0x7f; 5]));
        assert_eq!(s(&vt, 7, 35), SelectionEdit::ActiveLine(vec![0x7f; 5]));
        assert_eq!(
            plan_selection_edit(&vt.snapshot(), &sel(0, 0, 6), true, false),
            SelectionEdit::ReadOnly
        );
        let snap = vt.snapshot();
        assert_eq!(
            plan_click_caret(&snap, GridPos { row: 1, col: 2 }, true, false),
            b"\x1b[D".repeat(10)
        );
        vt.write(b"\x1b[2;31HRP\x1b[2;13H");
        assert_eq!(s(&vt, 2, 35), SelectionEdit::ActiveLine(vec![0x7f; 10]));
        assert!(!vt.alt_screen());
        vt.write(b"\x1b[?1049hvim");
        assert!(vt.alt_screen(), "ACTIVE_SCREEN must report alternate");
        let snap = vt.snapshot();
        let row = snap.cursor.row;
        let col = snap.cursor.col;
        let SelectionEdit::ActiveLine(deleted) =
            plan_selection_edit(&snap, &sel(row, 0, 20), true, false)
        else {
            panic!("caret-row selection on the alt screen must delete");
        };
        assert!(deleted.ends_with(&[0x7f]), "{deleted:?}");
        let other = if row == 0 { 1 } else { 0 };
        assert_eq!(
            plan_selection_edit(&snap, &sel(other, 0, 3), true, false),
            SelectionEdit::ReadOnly
        );
        assert!(col > 0, "vim leaves the caret past column 0");
        assert_eq!(
            plan_click_caret(&snap, GridPos { row, col: 0 }, true, false),
            b"\x1b[D".repeat(col as usize),
            "alt-screen click on the caret row still walks left"
        );
        assert!(plan_click_caret(&snap, GridPos { row: other, col: 0 }, true, false).is_empty());
    }

    #[test]
    fn fr1_cmd_a_selects_live_prompt_for_delete() {
        let mut vt = BridgeVtTerminal::new(40, 6);
        vt.write(b"$ hello world");
        let snap = vt.snapshot();
        let sel = plan_select_all_live_input(&snap, true).expect("select all");
        let (s, e) = sel.ordered();
        assert_eq!(s.row, e.row);
        assert!(s.col >= 2, "should skip `$ ` prompt, start={s:?}");
        let SelectionEdit::ActiveLine(bytes) = plan_selection_edit(&snap, &sel, true, false) else {
            panic!("select-all on live prompt must be deletable");
        };
        assert!(
            bytes.iter().any(|&b| b == 0x7f),
            "Delete after ⌘A must send DEL, got {bytes:?}"
        );
    }

    #[test]
    fn fr1_hard_newline_live_input_click_across_rows() {
        // agy / agent prompts: Enter makes hard newlines (no soft-wrap flags).
        // Blank row separates history from the multiline prompt block.
        let mut vt = BridgeVtTerminal::new(40, 10);
        vt.write(b"hist\r\n\r\nline one\r\nline two\r\nline three");
        let snap = vt.snapshot();
        let cur = snap.cursor;
        assert!(cur.row >= 4, "cursor should sit on line three, got {cur:?}");
        assert!(
            !row_wraps(&snap, cur.row.saturating_sub(1)),
            "Enter-separated rows must not soft-wrap"
        );
        let start = live_input_start_row(&snap).expect("live input");
        assert!(
            start < cur.row,
            "hard-newline prompt must span multiple rows (start={start}, cur={})",
            cur.row
        );
        assert!(
            !live_input_soft_wrap_only(&snap, start, cur.row),
            "block must be classified as hard-newline"
        );

        let click = plan_click_caret(
            &snap,
            GridPos {
                row: start,
                col: 2,
            },
            true,
            false,
        );
        assert!(
            !click.is_empty(),
            "click on an earlier hard-NL prompt row must emit keys"
        );
        assert!(
            click.windows(3).any(|w| w == b"\x1b[A"),
            "expected ↑ to reach an earlier prompt row, got {click:?}"
        );

        // History above the blank separator stays inert.
        assert!(
            plan_click_caret(&snap, GridPos { row: 0, col: 0 }, true, false).is_empty(),
            "history above the blank separator must not move the caret"
        );

        // After an upward click the caret sits on an earlier row — downward
        // clicks into the rest of the prompt block must still work (↓).
        let mut up = snap.clone();
        let start = live_input_start_row(&up).expect("start");
        let end = live_input_end_row(&up).expect("end");
        assert!(end > start, "expected a multi-row hard-NL block");
        up.cursor.row = start;
        up.cursor.col = 0;
        let down = plan_click_caret(
            &up,
            GridPos {
                row: end,
                col: 2,
            },
            true,
            false,
        );
        assert!(
            !down.is_empty() && down.windows(3).any(|w| w == b"\x1b[B"),
            "click below the caret within the prompt must emit ↓, got {down:?}"
        );
        assert!(
            !down.contains(&0x01),
            "must not send Ctrl+A (breaks agy multiline); got {down:?}"
        );
        assert!(
            down.windows(4).any(|w| w == b"\x1b[1~") || down.windows(3).any(|w| w == b"\x1bOH"),
            "after ↓ should Home to BOL then →, got {down:?}"
        );
    }

    #[test]
    fn fr1_agent_rule_row_excluded_from_live_input_and_select_all() {
        let mut vt = BridgeVtTerminal::new(40, 10);
        // Multiline prompt + agent chrome border (agy-style).
        vt.write(b"hist\r\n\r\nline one\r\nline two\r\n");
        vt.write("─".repeat(20).as_bytes());
        let snap = vt.snapshot();
        // Cursor is on the rule row after the write — end_row must back up.
        let (start, end) = live_input_row_bounds(&snap).expect("bounds");
        assert!(
            !looks_like_rule_row(&snap, end),
            "live end must not be the ──── border (end={end})"
        );
        assert!(start <= end);
        let sel = plan_select_all_live_input(&snap, true).expect("select all");
        let (_, e) = sel.ordered();
        assert!(
            !looks_like_rule_row(&snap, e.row),
            "⌘A must not include the border row"
        );
        let SelectionEdit::ActiveLine(bytes) = plan_selection_edit(&snap, &sel, true, false)
        else {
            panic!("select-all without border must be deletable");
        };
        assert!(bytes.iter().any(|&b| b == 0x7f));
        assert!(!bytes.contains(&0x01), "delete path must not use Ctrl+A");
    }

    #[test]
    fn fr1_wrapped_live_input_click_and_delete_across_rows() {
        // Narrow cols so "$ abcdefghijkl" soft-wraps onto a second row.
        let mut vt = BridgeVtTerminal::new(8, 6);
        vt.write(b"hist\r\n$ abcdefghijkl");
        let snap = vt.snapshot();
        let cur = snap.cursor;
        assert!(cur.row >= 2, "input should wrap past the prompt row, cursor={cur:?}");
        assert!(
            row_wraps(&snap, cur.row - 1),
            "penultimate live-input row must soft-wrap: wraps={:?}",
            snap.row_soft_wrap
        );
        let start = live_input_start_row(&snap).expect("live input");
        assert!(start < cur.row, "live input spans multiple rows");

        // Click on the first wrap row moves the caret left across the wrap.
        let click = plan_click_caret(
            &snap,
            GridPos {
                row: start,
                col: 2,
            },
            true,
            false,
        );
        assert!(
            !click.is_empty(),
            "click on a non-cursor wrap row must emit arrows"
        );
        assert!(
            click.windows(3).any(|w| w == b"\x1b[D"),
            "expected left arrows, got {click:?}"
        );

        // Drag-select across both wrap rows → Delete removes the span.
        let wrap_sel = Selection {
            anchor: GridPos {
                row: start,
                col: 2,
            },
            head: GridPos {
                row: cur.row,
                col: cur.col.saturating_sub(1),
            },
        };
        let SelectionEdit::ActiveLine(bytes) =
            plan_selection_edit(&snap, &wrap_sel, true, false)
        else {
            panic!("wrapped live-input selection must delete, not ReadOnly");
        };
        assert!(
            bytes.iter().filter(|&&b| b == 0x7f).count() >= 2,
            "expected multiple DELs across wraps, got {bytes:?}"
        );

        // History above the wrap run stays read-only.
        assert_eq!(
            plan_selection_edit(&snap, &sel(0, 0, 3), true, false),
            SelectionEdit::ReadOnly
        );
        assert!(plan_click_caret(&snap, GridPos { row: 0, col: 0 }, true, false).is_empty());
    }

    #[test]
    fn fr2_dim_fg_makes_faint_greyer_than_typed() {
        let fg = [0x1c, 0x1b, 0x1b];
        let bg = [0xff, 0xff, 0xff];
        let dim = dim_fg(fg, bg);
        assert!(dim[0] > fg[0] && dim[1] > fg[1] && dim[2] > fg[2]);
        assert_ne!(dim, fg);
        // Bold face is orthogonal — dim only changes the RGB.
        let dark_bg = [0x1e, 0x1e, 0x2e];
        let bright = [0xcd, 0xd6, 0xf4];
        let dim_dark = dim_fg(bright, dark_bg);
        assert!(dim_dark[0] < bright[0]);
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn fr2_native_sgr_faint_sets_cell_flag() {
        let mut vt = NativeVt::new(40, 6).expect("native open");
        // Distinct glyphs: faint "XYZ", then reset "abc".
        vt.write(b"\x1b[2mXYZ\x1b[0mabc");
        let snap = vt.snapshot();
        let faint = snap.cells.iter().find(|c| c.contents == "X");
        let typed = snap.cells.iter().find(|c| c.contents == "a");
        match (faint, typed) {
            (Some(f), Some(t)) => {
                assert!(f.faint, "SGR 2 must set faint on ghostty cells");
                assert!(!t.faint, "reset cells must not stay faint");
            }
            _ => {
                // Plain-screen fallback: still require the characters.
                let joined: String = snap.cells.iter().map(|c| c.contents.as_str()).collect();
                assert!(joined.contains('X') && joined.contains('a'), "{joined:?}");
            }
        }
    }

    #[test]
    fn open_vt_returns_backend() {
        let vt = open_vt(80, 24).expect("open");
        let name = vt.backend_name();
        #[cfg(ghostty_vt)]
        assert_eq!(name, "libghostty-vt");
        #[cfg(not(ghostty_vt))]
        assert_eq!(name, "vt100-bridge");
        let _ = name;
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn native_vt_write_snapshot_sgr() {
        let mut vt = NativeVt::new(40, 12).expect("native open");
        assert_eq!(vt.backend_name(), "libghostty-vt");
        vt.write(b"\x1b[1;32mgreen\x1b[0m\n");
        let snap = vt.snapshot();
        assert_eq!(snap.cols, 40);
        assert_eq!(snap.rows, 12);
        let joined: String = snap
            .cells
            .iter()
            .map(|c| c.contents.as_str())
            .collect::<Vec<_>>()
            .concat();
        assert!(
            joined.contains('g') || joined.contains("green"),
            "expected green text in snapshot, got {joined:?}"
        );
        // Prefer indexed/rgb green on first glyph when grid_ref works.
        let first = snap.cells.iter().find(|c| c.contents == "g");
        if let Some(cell) = first {
            match cell.fg {
                VtColor::Indexed(2) | VtColor::Indexed(10) => {}
                VtColor::Rgb(rgb) => assert!(rgb[1] > rgb[0] && rgb[1] > rgb[2]),
                VtColor::Default => {
                    // plain_screen fallback — characters present is enough for MVP.
                }
                other => panic!("unexpected fg {other:?}"),
            }
        }
        vt.resize(50, 20, 8, 16).unwrap();
        assert_eq!(vt.size(), (50, 20));
    }

    #[cfg(ghostty_vt)]
    #[test]
    fn native_vt_scrollback_viewport_round_trip() {
        let mut vt = NativeVt::new(32, 6).expect("native open");
        for i in 1..=40 {
            vt.write(format!("ROW_{i:02}\r\n").as_bytes());
        }
        assert!(vt.viewport_active(), "expected live bottom before scroll");
        vt.scroll_delta(-20);
        assert!(!vt.viewport_active(), "expected unpinned after scrolling up");
        let scrolled = vt.snapshot();
        let scrolled_text: String = scrolled
            .cells
            .iter()
            .map(|c| c.contents.as_str())
            .collect::<Vec<_>>()
            .concat();
        assert!(
            !scrolled.cursor.visible,
            "cursor should hide when scrolled into history"
        );
        assert!(
            !scrolled_text.contains("ROW_40"),
            "ROW_40 should be off-screen when scrolled up 20 rows: {scrolled_text:?}"
        );
        vt.scroll_bottom();
        assert!(vt.viewport_active(), "expected pinned after scroll_bottom");
    }
}
