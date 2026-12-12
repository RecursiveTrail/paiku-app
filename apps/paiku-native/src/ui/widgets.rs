use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{
    class, define_class, msg_send, sel, AnyThread, ClassType, DefinedClass, MainThreadMarker,
    MainThreadOnly, Message,
};
// `class!` / `AnyObject` used by dock template NSImage alloc.
use objc2_app_kit::{
    NSBezelStyle, NSBezierPath, NSButton, NSColor, NSCompositingOperation, NSEvent,
    NSEventModifierFlags, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSImage,
    NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSRectFillUsingOperation,
    NSScrollView, NSTextAlignment, NSTextField, NSTextView, NSTrackingArea, NSView,
};
use objc2_foundation::{NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString};
use std::cell::Cell;

use super::colors;
use super::theme::Rgb;
use super::tokens;

/// Opaque CFType stub so `msg_send![color, CGColor]` matches AppKit's encoding.
#[repr(C)]
struct CgColor {
    _priv: [u8; 0],
}

// SAFETY: CGColor is a CFType referenced by pointer only.
unsafe impl RefEncode for CgColor {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

pub fn paint_opaque(view: &NSView, r: f64, g: f64, b: f64) {
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let color = NSColor::colorWithCalibratedRed_green_blue_alpha(r, g, b, 1.0);
            let cg: Option<&CgColor> = msg_send![&*color, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
        }
    }
}

/// Filled capsule / pill (circular ends): `cornerRadius = height/2`.
pub fn paint_pill(view: &NSView, rgb: Rgb, height: f64) {
    paint_pill_styled(view, rgb, None, height);
}

/// Capsule / pill with optional 1pt border.
pub fn paint_pill_styled(view: &NSView, rgb: Rgb, border: Option<Rgb>, height: f64) {
    let radius = (height * 0.5).max(1.0);
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let color =
                NSColor::colorWithCalibratedRed_green_blue_alpha(rgb.r, rgb.g, rgb.b, 1.0);
            let cg: Option<&CgColor> = msg_send![&*color, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
            let _: () = msg_send![layer, setCornerRadius: radius];
            let _: () = msg_send![layer, setMasksToBounds: true];
            if let Some(b) = border {
                let bc = NSColor::colorWithCalibratedRed_green_blue_alpha(b.r, b.g, b.b, 1.0);
                let bcg: Option<&CgColor> = msg_send![&*bc, CGColor];
                let _: () = msg_send![layer, setBorderColor: bcg];
                let _: () = msg_send![layer, setBorderWidth: 1.0_f64];
            } else {
                let _: () = msg_send![layer, setBorderWidth: 0.0_f64];
            }
        }
    }
}

/// Soft outline pill for inactive chrome tabs (subtle fill + rounded ends).
pub fn paint_pill_quiet(view: &NSView, fill: Rgb, height: f64) {
    paint_pill(view, fill, height);
}

/// 1pt hairline divider view.
pub fn hairline(mtm: MainThreadMarker, frame: NSRect, rgb: Rgb) -> Retained<NSView> {
    let v = unsafe {
        let v = NSView::alloc(mtm);
        let v: Retained<NSView> = msg_send![v, initWithFrame: frame];
        v
    };
    paint_rgb(&v, rgb);
    v
}

/// Paint a rounded card container (e.g. MCP prompt/JSON cards) with 1pt border.
pub fn paint_card(view: &NSView, fill: Rgb, border: Rgb, radius: f64) {
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let fc = NSColor::colorWithCalibratedRed_green_blue_alpha(fill.r, fill.g, fill.b, 1.0);
            let fcg: Option<&CgColor> = msg_send![&*fc, CGColor];
            let bc =
                NSColor::colorWithCalibratedRed_green_blue_alpha(border.r, border.g, border.b, 1.0);
            let bcg: Option<&CgColor> = msg_send![&*bc, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: fcg];
            let _: () = msg_send![layer, setBorderColor: bcg];
            let _: () = msg_send![layer, setBorderWidth: 1.0_f64];
            let _: () = msg_send![layer, setCornerRadius: radius];
            let _: () = msg_send![layer, setMasksToBounds: true];
        }
    }
}

/// Clear layer fill so a rule behind this view can show through.
pub fn paint_clear(view: &NSView) {
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let clear = NSColor::clearColor();
            let cg: Option<&CgColor> = msg_send![&*clear, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
            let _: () = msg_send![layer, setOpaque: false];
        }
    }
}

pub fn paint_cream(view: &NSView) {
    paint_opaque(view, tokens::CREAM_R, tokens::CREAM_G, tokens::CREAM_B);
}

pub fn paint_term(view: &NSView) {
    paint_opaque(view, tokens::TERM_R, tokens::TERM_G, tokens::TERM_B);
}

pub fn label(mtm: MainThreadMarker, text: &str, frame: NSRect) -> Retained<NSTextField> {
    let field = NSTextField::alloc(mtm);
    let field: Retained<NSTextField> = unsafe { msg_send![field, initWithFrame: frame] };
    unsafe {
        field.setStringValue(&NSString::from_str(text));
        field.setBezeled(false);
        field.setDrawsBackground(false);
        field.setEditable(false);
        field.setSelectable(false);
        field.setFont(Some(&super::fonts::ui_font(tokens::FONT_UI)));
        field.setTextColor(Some(&colors::ink()));
    }
    field
}

/// Soft text control — matches Paiku deskNav links, not stacked system pills.
pub fn chrome_button(mtm: MainThreadMarker, title: &str, frame: NSRect) -> Retained<NSButton> {
    let btn = NSButton::alloc(mtm);
    let btn: Retained<NSButton> = unsafe { msg_send![btn, initWithFrame: frame] };
    unsafe {
        btn.setTitle(&NSString::from_str(title));
        btn.setBezelStyle(NSBezelStyle::Inline);
        btn.setBordered(false);
        btn.setFont(Some(&super::fonts::ui_font(tokens::FONT_UI)));
        btn.setContentTintColor(Some(&colors::ink()));
    }
    btn
}

pub fn rounded_button(mtm: MainThreadMarker, title: &str, frame: NSRect) -> Retained<NSButton> {
    chrome_button(mtm, title, frame)
}

/// Capsule route / session tab control (circular ends via layer corner radius).
pub fn pill_button(mtm: MainThreadMarker, title: &str, frame: NSRect) -> Retained<NSButton> {
    let btn = chrome_button(mtm, title, frame);
    let h = frame.size.height.max(1.0);
    paint_pill(
        btn.as_ref(),
        Rgb {
            r: tokens::CREAM_R,
            g: tokens::CREAM_G,
            b: tokens::CREAM_B,
        },
        h,
    );
    btn
}

/// Document tab: folder shape drawn in `DocTab::drawRect` (rounded visual top,
/// square visual bottom, no bottom border). A layer `cornerRadius` is not used:
/// on a geometry-flipped button layer, max-Y `maskedCorners` round the visual
/// bottom and turn the tab into a closed chip. The mask bits are still set to
/// the visual top (`folder_tab_masked_corners`) so a later background cannot
/// pick the inverted pair. `cornerRadius = height/2` capsules are not used.
pub fn paint_document_tab(view: &NSView, fill: Rgb, border: Option<Rgb>) {
    let _ = (fill, border);
    hide_named_subview(view, "paiku-tab-join");
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let clear = NSColor::clearColor();
            let cg: Option<&CgColor> = msg_send![&*clear, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
            let _: () = msg_send![layer, setCornerRadius: 0.0_f64];
            let _: () = msg_send![layer, setBorderWidth: 0.0_f64];
            let _: () = msg_send![layer, setMasksToBounds: false];
            let _: () = msg_send![layer, setOpaque: false];
            // NSViewBackingLayer does not answer `geometryFlipped` through the
            // same dispatch path. The view's isFlipped matches the drawRect
            // context, which is what actually paints the folder shape.
            let view_flipped: bool = msg_send![view, isFlipped];
            let corners = super::tab_layout::folder_tab_masked_corners(view_flipped);
            let _: () = msg_send![layer, setMaskedCorners: corners];
        }
        view.setNeedsDisplay(true);
    }
}

fn hide_named_subview(view: &NSView, ident: &str) {
    unsafe {
        for sub in view.subviews().iter() {
            let id: *const NSString = msg_send![&*sub, identifier];
            if !id.is_null() && (*id).to_string() == ident {
                sub.setHidden(true);
            }
        }
    }
}

/// Folder-tab path. `view_flipped` follows `NSView::isFlipped`: y = 0 is the
/// visual top when flipped, and the visual bottom otherwise. Only the visual
/// top corners are rounded. When `close` is false, the visual bottom edge is
/// omitted so stroking paints only the visual top and two sides.
fn folder_tab_path_inner(
    bounds: NSRect,
    radius: f64,
    view_flipped: bool,
    close: bool,
) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    let w = bounds.size.width.max(1.0);
    let h = bounds.size.height.max(1.0);
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let x = bounds.origin.x;
    let y = bounds.origin.y;
    if view_flipped {
        // Visual top is min Y. Square the max-Y (visual bottom) edge.
        path.moveToPoint(NSPoint::new(x, y + h));
        path.lineToPoint(NSPoint::new(x, y + r));
        path.appendBezierPathWithArcFromPoint_toPoint_radius(
            NSPoint::new(x, y),
            NSPoint::new(x + r, y),
            r,
        );
        path.lineToPoint(NSPoint::new(x + w - r, y));
        path.appendBezierPathWithArcFromPoint_toPoint_radius(
            NSPoint::new(x + w, y),
            NSPoint::new(x + w, y + r),
            r,
        );
        path.lineToPoint(NSPoint::new(x + w, y + h));
    } else {
        // Visual top is max Y. Square the min-Y (visual bottom) edge.
        path.moveToPoint(NSPoint::new(x, y));
        path.lineToPoint(NSPoint::new(x, y + h - r));
        path.appendBezierPathWithArcFromPoint_toPoint_radius(
            NSPoint::new(x, y + h),
            NSPoint::new(x + r, y + h),
            r,
        );
        path.lineToPoint(NSPoint::new(x + w - r, y + h));
        path.appendBezierPathWithArcFromPoint_toPoint_radius(
            NSPoint::new(x + w, y + h),
            NSPoint::new(x + w, y + h - r),
            r,
        );
        path.lineToPoint(NSPoint::new(x + w, y));
    }
    if close {
        path.closePath();
    }
    path
}

fn folder_tab_path(bounds: NSRect, radius: f64, view_flipped: bool) -> Retained<NSBezierPath> {
    folder_tab_path_inner(bounds, radius, view_flipped, true)
}

fn folder_tab_stroke_path(
    bounds: NSRect,
    radius: f64,
    view_flipped: bool,
) -> Retained<NSBezierPath> {
    folder_tab_path_inner(bounds, radius, view_flipped, false)
}

/// Selected route / session / preview document tab, or a quiet inactive tab.
pub fn style_document_tab(
    btn: &NSButton,
    selected: bool,
    label_ink: Rgb,
    muted: Rgb,
    active_fill: Rgb,
    idle_fill: Rgb,
    hover_fill: Rgb,
    outline: Rgb,
    bold_size: f64,
) {
    let font = if selected {
        super::fonts::ui_font_bold(bold_size)
    } else {
        super::fonts::ui_font(bold_size)
    };
    unsafe {
        btn.setFont(Some(&font));
    }
    tint_chrome_button(btn, if selected { label_ink } else { muted });
    let fill = if selected { active_fill } else { idle_fill };
    let border = if selected { Some(outline) } else { None };
    paint_document_tab(btn, fill, border);
    if let Some(tab) = as_doc_tab(btn) {
        tab.note_chrome(selected, idle_fill, hover_fill, active_fill, outline);
        tab.install_tracking();
    }
}

pub fn style_mode_tab(
    btn: &NSButton,
    selected: bool,
    ink: Rgb,
    muted: Rgb,
    active_fill: Rgb,
    idle_fill: Rgb,
    hover_fill: Rgb,
    outline: Rgb,
) {
    style_document_tab(
        btn,
        selected,
        ink,
        muted,
        active_fill,
        idle_fill,
        hover_fill,
        outline,
        tokens::font_ui(),
    );
}

pub fn style_session_tab(
    btn: &NSButton,
    selected: bool,
    ink: Rgb,
    muted: Rgb,
    active_fill: Rgb,
    idle_fill: Rgb,
    hover_fill: Rgb,
    outline: Rgb,
) {
    style_document_tab(
        btn,
        selected,
        ink,
        muted,
        active_fill,
        idle_fill,
        hover_fill,
        outline,
        tokens::font_tree(),
    );
}

fn as_doc_tab(btn: &NSButton) -> Option<&DocTab> {
    let obj = unsafe { &*(btn as *const NSButton as *const AnyObject) };
    obj.downcast_ref::<DocTab>()
}

/// Horizontal-only tab strip scroller. Vertical wheel does nothing.
/// Shift+vertical wheel and horizontal swipes scroll the strip.
pub fn hstrip(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSScrollView> {
    let strip = HStrip::create(mtm, frame);
    Retained::into_super(strip)
}

pub fn hstrip_document(mtm: MainThreadMarker) -> Retained<NSView> {
    unsafe {
        let v = NSView::alloc(mtm);
        let v: Retained<NSView> = msg_send![
            v,
            initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0))
        ];
        v.setWantsLayer(true);
        v.setClipsToBounds(true);
        v
    }
}

pub fn set_hstrip_offset(scroll: &NSScrollView, offset: f64) {
    pin_hstrip(scroll);
    unsafe {
        let clip: *mut AnyObject = msg_send![scroll, contentView];
        if clip.is_null() {
            return;
        }
        let _: () = msg_send![clip, scrollToPoint: NSPoint::new(offset.max(0.0), 0.0)];
        let _: () = msg_send![scroll, reflectScrolledClipView: clip];
    }
    hide_hstrip_scroller(scroll);
}

/// Keep the strip's clip the full row. A legacy horizontal scroller must not
/// reserve ~15pt or draw a bar.
pub fn pin_hstrip(scroll: &NSScrollView) {
    unsafe {
        scroll.setHasHorizontalScroller(false);
        scroll.setHasVerticalScroller(false);
        scroll.setAutomaticallyAdjustsContentInsets(false);
        scroll.setClipsToBounds(true);
        // NSScrollerStyleOverlay = 1. Hidden as well, so zero height is reserved.
        let _: () = msg_send![scroll, setScrollerStyle: 1i64];
    }
    hide_hstrip_scroller(scroll);
    unsafe {
        let bounds = scroll.bounds();
        let clip: *mut NSView = msg_send![scroll, contentView];
        if !clip.is_null() {
            let clip = &*clip;
            let origin = clip.bounds().origin;
            clip.setFrame(bounds);
            clip.setClipsToBounds(true);
            // setFrame can clear the scroll origin. Put it back.
            let _: () = msg_send![clip, scrollToPoint: origin];
        }
    }
}

fn hide_hstrip_scroller(scroll: &NSScrollView) {
    unsafe {
        let h: Option<Retained<NSView>> = msg_send![scroll, horizontalScroller];
        if let Some(h) = h {
            h.setHidden(true);
            h.setFrame(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(0.0, 0.0),
            ));
        }
        let v: Option<Retained<NSView>> = msg_send![scroll, verticalScroller];
        if let Some(v) = v {
            v.setHidden(true);
        }
    }
}

/// Document tab button. Right-click with `menu` set asks the target to open the tab menu.
pub fn doc_tab_button(
    mtm: MainThreadMarker,
    title: &str,
    frame: NSRect,
    menu: bool,
    preview: bool,
) -> Retained<NSButton> {
    let tab = DocTab::create(mtm, title, frame, menu, preview);
    Retained::into_super(tab)
}

/// New-tab control. The plus is drawn in the center of the folder-tab box.
/// There is no resting disc; hover is a rounded square.
pub fn add_tab_button(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSButton> {
    let btn = AddTabButton::create(mtm, frame);
    Retained::into_super(btn)
}

pub fn style_add_tab_button(btn: &NSButton, ink: Rgb, hover_fill: Rgb) {
    if let Some(add) = as_add_tab(btn) {
        add.note_colors(ink, hover_fill);
    }
}

fn as_add_tab(btn: &NSButton) -> Option<&AddTabButton> {
    let obj = unsafe { &*(btn as *const NSButton as *const AnyObject) };
    obj.downcast_ref::<AddTabButton>()
}

/// Icon-only chrome button (SF Symbol). Falls back to a short title if the symbol is missing.
pub fn icon_button(
    mtm: MainThreadMarker,
    symbol: &str,
    accessibility: &str,
    frame: NSRect,
) -> Retained<NSButton> {
    let btn = chrome_button(mtm, "", frame);
    apply_symbol_icon(&btn, symbol, accessibility);
    btn
}

pub fn apply_symbol_icon(btn: &NSButton, symbol: &str, accessibility: &str) {
    unsafe {
        let img: Option<Retained<NSImage>> = msg_send![
            class!(NSImage),
            imageWithSystemSymbolName: &*NSString::from_str(symbol),
            accessibilityDescription: &*NSString::from_str(accessibility)
        ];
        btn.setTitle(&NSString::from_str(""));
        btn.setImage(img.as_deref());
        // NSImageOnly = 2
        let _: () = msg_send![btn, setImagePosition: 2u64];
        let _: () = msg_send![btn, setToolTip: &*NSString::from_str(accessibility)];
    }
}

/// Explorer Collapse (`dock_to_left`) vs Expand (`dock_to_right`) — Material-style templates.
pub fn apply_explorer_collapse_icon(btn: &NSButton, collapsed: bool) {
    let (img, tip) = if collapsed {
        (dock_template_image(false), "Expand explorer")
    } else {
        (dock_template_image(true), "Collapse explorer")
    };
    style_explorer_icon(btn, &img, tip);
}

/// Material Symbols Outlined `refresh` (fonts.google.com/icons).
pub fn apply_explorer_reload_icon(btn: &NSButton) {
    style_explorer_icon(btn, &refresh_template_image(), "Reload folder");
}

fn style_explorer_icon(btn: &NSButton, img: &NSImage, tip: &str) {
    unsafe {
        btn.setTitle(&NSString::from_str(""));
        btn.setImage(Some(img));
        // NSImageScaleNone = 2. Keep the 18pt glyph; do not stretch it into the button.
        let _: () = msg_send![btn, setImageScaling: 2u64];
        btn.setBordered(false);
        btn.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![btn, layer];
        if let Some(layer) = layer {
            let clear = NSColor::clearColor();
            let cg: Option<&CgColor> = msg_send![&*clear, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
        }
        let _: () = msg_send![btn, setImagePosition: 2u64]; // NSImageOnly
        let _: () = msg_send![btn, setToolTip: &*NSString::from_str(tip)];
    }
}

/// Drawn Material-like dock_to_left (`to_left=true`) / dock_to_right template (18×18).
fn dock_template_image(to_left: bool) -> Retained<NSImage> {
    let size = NSSize::new(18.0, 18.0);
    let img = unsafe {
        let alloc: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let init: *mut AnyObject = msg_send![alloc, initWithSize: size];
        Retained::<NSImage>::from_raw(init as *mut NSImage).expect("NSImage initWithSize")
    };
    unsafe {
        let _: () = msg_send![&*img, lockFocus];
        // lockFocus bitmaps start opaque black; a template of that is a black square.
        NSRectFillUsingOperation(
            NSRect::new(NSPoint::new(0.0, 0.0), size),
            NSCompositingOperation::Clear,
        );
    }
    // Outer rounded rect (panel)
    let frame = NSRect::new(NSPoint::new(1.5, 1.5), NSSize::new(15.0, 15.0));
    let path = unsafe { NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(frame, 2.0, 2.0) };
    unsafe {
        NSColor::blackColor().setStroke();
        path.setLineWidth(1.25);
        path.stroke();
    }
    // Docked strip on left or right
    let strip = if to_left {
        NSRect::new(NSPoint::new(2.5, 2.5), NSSize::new(4.5, 13.0))
    } else {
        NSRect::new(NSPoint::new(11.0, 2.5), NSSize::new(4.5, 13.0))
    };
    unsafe {
        NSColor::blackColor().setFill();
        let fill = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(strip, 1.0, 1.0);
        fill.fill();
        let _: () = msg_send![&*img, unlockFocus];
        let _: () = msg_send![&*img, setTemplate: true];
    }
    img
}

/// Official Material Symbols Outlined `refresh` path, filled as an 18×18 template.
fn refresh_template_image() -> Retained<NSImage> {
    const D: &str = "M480-160q-134 0-227-93t-93-227q0-134 93-227t227-93q69 0 132 28.5T720-690v-110h80v280H520v-80h168q-32-56-87.5-88T480-720q-100 0-170 70t-70 170q0 100 70 170t170 70q77 0 139-44t87-116h84q-28 106-114 173t-196 67Z";
    let size = NSSize::new(18.0, 18.0);
    let img = unsafe {
        let alloc: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let init: *mut AnyObject = msg_send![alloc, initWithSize: size];
        Retained::<NSImage>::from_raw(init as *mut NSImage).expect("NSImage initWithSize")
    };
    let path = material_symbol_path(D, 18.0 / 960.0);
    unsafe {
        let _: () = msg_send![&*img, lockFocus];
        NSRectFillUsingOperation(
            NSRect::new(NSPoint::new(0.0, 0.0), size),
            NSCompositingOperation::Clear,
        );
        NSColor::blackColor().setFill();
        path.fill();
        let _: () = msg_send![&*img, unlockFocus];
        let _: () = msg_send![&*img, setTemplate: true];
    }
    img
}

/// Draw a Material Symbols path. The icon viewBox is `0 -960 960 960`.
fn material_symbol_path(d: &str, scale: f64) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    let map = |x: f64, y: f64| NSPoint::new(x * scale, (y + 960.0) * scale);
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut cmd = ' ';
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut sx = 0.0;
    let mut sy = 0.0;
    let mut qx = 0.0;
    let mut qy = 0.0;
    let mut quad = false;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i] as char;
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        match cmd {
            'M' | 'm' => {
                let (ni, x) = take_svg_num(d, i).expect("move x");
                let (ni, y) = take_svg_num(d, ni).expect("move y");
                i = ni;
                let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                path.moveToPoint(map(x, y));
                cx = x;
                cy = y;
                sx = x;
                sy = y;
                quad = false;
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' | 'l' => {
                let (ni, x) = take_svg_num(d, i).expect("line x");
                let (ni, y) = take_svg_num(d, ni).expect("line y");
                i = ni;
                let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                path.lineToPoint(map(x, y));
                cx = x;
                cy = y;
                quad = false;
            }
            'H' | 'h' => {
                let (ni, x) = take_svg_num(d, i).expect("h");
                i = ni;
                let x = if rel { cx + x } else { x };
                path.lineToPoint(map(x, cy));
                cx = x;
                quad = false;
            }
            'V' | 'v' => {
                let (ni, y) = take_svg_num(d, i).expect("v");
                i = ni;
                let y = if rel { cy + y } else { y };
                path.lineToPoint(map(cx, y));
                cy = y;
                quad = false;
            }
            'Q' | 'q' | 'T' | 't' => {
                let (ctrl_x, ctrl_y, ni) = if cmd == 'T' || cmd == 't' {
                    let (ni, x) = take_svg_num(d, i).expect("t x");
                    let (ni, y) = take_svg_num(d, ni).expect("t y");
                    let (rx, ry) = if quad {
                        (2.0 * cx - qx, 2.0 * cy - qy)
                    } else {
                        (cx, cy)
                    };
                    (rx, ry, (x, y, ni))
                } else {
                    let (ni, x1) = take_svg_num(d, i).expect("q x1");
                    let (ni, y1) = take_svg_num(d, ni).expect("q y1");
                    let (ni, x) = take_svg_num(d, ni).expect("q x");
                    let (ni, y) = take_svg_num(d, ni).expect("q y");
                    let (x1, y1) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                    (x1, y1, (x, y, ni))
                };
                let (x, y, ni) = ni;
                i = ni;
                let (x, y) = if rel { (cx + x, cy + y) } else { (x, y) };
                let c1x = cx + (ctrl_x - cx) * (2.0 / 3.0);
                let c1y = cy + (ctrl_y - cy) * (2.0 / 3.0);
                let c2x = x + (ctrl_x - x) * (2.0 / 3.0);
                let c2y = y + (ctrl_y - y) * (2.0 / 3.0);
                path.curveToPoint_controlPoint1_controlPoint2(map(x, y), map(c1x, c1y), map(c2x, c2y));
                qx = ctrl_x;
                qy = ctrl_y;
                cx = x;
                cy = y;
                quad = true;
            }
            'Z' | 'z' => {
                path.closePath();
                cx = sx;
                cy = sy;
                quad = false;
            }
            _ => break,
        }
    }
    path
}

fn take_svg_num(d: &str, mut i: usize) -> Option<(usize, f64)> {
    let b = d.as_bytes();
    while i < b.len() && (b[i] == b' ' || b[i] == b',') {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    let mut dot = false;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            digits += 1;
            i += 1;
        } else if b[i] == b'.' && !dot {
            dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    let n = d[start..i].parse().ok()?;
    Some((i, n))
}

/// Primary action control — clearer bezel for Copy / Save / Create.
pub fn primary_button(mtm: MainThreadMarker, title: &str, frame: NSRect) -> Retained<NSButton> {
    let btn = NSButton::alloc(mtm);
    let btn: Retained<NSButton> = unsafe { msg_send![btn, initWithFrame: frame] };
    unsafe {
        btn.setTitle(&NSString::from_str(title));
        btn.setBezelStyle(NSBezelStyle::Rounded);
        btn.setBordered(true);
        btn.setFont(Some(&NSFont::systemFontOfSize(tokens::FONT_UI)));
    }
    btn
}

pub fn paint_rgb(view: &NSView, rgb: Rgb) {
    paint_opaque(view, rgb.r, rgb.g, rgb.b);
}

/// No horizontal scroller; vertical only. Call after creating scroll views.
pub fn configure_scroll_no_hscroll(scroll: &NSScrollView) {
    unsafe {
        scroll.setHasHorizontalScroller(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
    }
}

/// Wrap text to scroll width and inset content for readability.
pub fn configure_wrapping_text_view(tv: &NSTextView, width: f64, inset: f64) {
    let w = width.max(40.0);
    unsafe {
        let _: () = msg_send![tv, setHorizontallyResizable: false];
        let _: () = msg_send![tv, setVerticallyResizable: true];
        let _: () = msg_send![tv, setAutoresizingMask: 18u64];
        let container: Option<&AnyObject> = msg_send![tv, textContainer];
        if let Some(container) = container {
            let _: () = msg_send![container, setWidthTracksTextView: true];
            let _: () = msg_send![container, setContainerSize: NSSize::new(w, f64::MAX)];
        }
        let _: () = msg_send![tv, setTextContainerInset: NSSize::new(inset, inset)];
        let _: () = msg_send![tv, setMaxSize: NSSize::new(f64::MAX, f64::MAX)];
        let _: () = msg_send![tv, setMinSize: NSSize::new(0.0, 0.0)];
    }
}

pub fn apply_editor_colors(tv: &NSTextView, bg: Rgb, fg: Rgb) {
    let bg_c = bg.ns_color();
    let fg_c = fg.ns_color();
    tv.setDrawsBackground(true);
    tv.setBackgroundColor(&bg_c);
    tv.setTextColor(Some(&fg_c));
    tv.setInsertionPointColor(Some(&fg_c));
}

pub fn apply_label_ink(field: &NSTextField, ink: Rgb) {
    unsafe {
        field.setTextColor(Some(&ink.ns_color()));
    }
}

pub fn tint_chrome_button(btn: &NSButton, ink: Rgb) {
    unsafe {
        btn.setContentTintColor(Some(&ink.ns_color()));
        let title = btn.title();
        let font = btn.font();
        let attr = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &title,
        );
        let len = attr.length();
        if len > 0 {
            if let Some(font) = font {
                attr.addAttribute_value_range(NSFontAttributeName, &font, NSRange::new(0, len));
            }
            attr.addAttribute_value_range(
                NSForegroundColorAttributeName,
                &*ink.ns_color(),
                NSRange::new(0, len),
            );
            let style = NSMutableParagraphStyle::new();
            style.setAlignment(NSTextAlignment::Center);
            attr.addAttribute_value_range(
                NSParagraphStyleAttributeName,
                &style,
                NSRange::new(0, len),
            );
        }
        btn.setAttributedTitle(&attr);
    }
}

struct DocTabIvars {
    menu: Cell<bool>,
    preview: Cell<bool>,
    shaped: Cell<bool>,
    selected: Cell<bool>,
    hovering: Cell<bool>,
    idle: Cell<Rgb>,
    hover: Cell<Rgb>,
    active_fill: Cell<Rgb>,
    outline: Cell<Rgb>,
}

define_class!(
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuDocTab"]
    #[ivars = DocTabIvars]
    struct DocTab;

    unsafe impl NSObjectProtocol for DocTab {}

    impl DocTab {
        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _event: &NSEvent) {
            if !self.ivars().menu.get() {
                return;
            }
            let _keep = self.retain();
            unsafe {
                let target: *mut AnyObject = msg_send![self, target];
                if target.is_null() {
                    return;
                }
                if self.ivars().preview.get() {
                    let _: () = msg_send![target, termPreviewTabRightClick: self];
                } else {
                    let _: () = msg_send![target, termSessionTabRightClick: self];
                }
            }
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            !self.ivars().shaped.get()
        }

        /// Layer-backed buttons skip `drawRect:` when this is true, and the cell
        /// then paints a closed rounded rect. Folder tabs draw themselves.
        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            false
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            if !self.ivars().shaped.get() {
                unsafe {
                    let _: () = msg_send![super(self), drawRect: dirty];
                }
                return;
            }
            let bounds = unsafe { self.view().bounds() };
            let flipped: bool = unsafe { msg_send![self, isFlipped] };
            let selected = self.ivars().selected.get();
            let fill = if selected {
                self.ivars().active_fill.get()
            } else if self.ivars().hovering.get() {
                self.ivars().hover.get()
            } else {
                self.ivars().idle.get()
            };
            unsafe {
                NSRectFillUsingOperation(bounds, NSCompositingOperation::Clear);
            }
            // Idle tabs are the label only. A filled shape reads as a shadow.
            let show_fill = selected || self.ivars().hovering.get();
            if show_fill {
                let path = folder_tab_path(bounds, 10.0, flipped);
                fill.ns_color().setFill();
                path.fill();
            }
            if selected {
                let stroke_path = folder_tab_stroke_path(bounds, 10.0, flipped);
                self.ivars().outline.get().ns_color().setStroke();
                stroke_path.setLineWidth(1.0);
                stroke_path.stroke();
                // Cover the bottom hairline so the active tab opens into the surface below.
                fill.ns_color().setFill();
                let cover = 2.0;
                let y = bounds.origin.y
                    + super::tab_layout::folder_tab_join_y(flipped, bounds.size.height, cover);
                NSBezierPath::bezierPathWithRect(NSRect::new(
                    NSPoint::new(bounds.origin.x, y),
                    NSSize::new(bounds.size.width, cover),
                ))
                .fill();
            }
            unsafe {
                let cell: *mut AnyObject = msg_send![self, cell];
                if !cell.is_null() {
                    let _: () = msg_send![cell, drawInteriorWithFrame: bounds, inView: self];
                }
            }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            if self.ivars().selected.get() || !self.ivars().shaped.get() {
                return;
            }
            self.ivars().hovering.set(true);
            unsafe {
                self.view().setNeedsDisplay(true);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.ivars().hovering.set(false);
            if self.ivars().shaped.get() {
                unsafe {
                    self.view().setNeedsDisplay(true);
                }
            } else {
                self.paint_saved();
            }
        }
    }
);

impl DocTab {
    fn create(
        mtm: MainThreadMarker,
        title: &str,
        frame: NSRect,
        menu: bool,
        preview: bool,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DocTabIvars {
            menu: Cell::new(menu),
            preview: Cell::new(preview),
            shaped: Cell::new(false),
            selected: Cell::new(false),
            hovering: Cell::new(false),
            idle: Cell::new(Rgb { r: 1.0, g: 1.0, b: 1.0 }),
            hover: Cell::new(Rgb { r: 0.92, g: 0.91, b: 0.91 }),
            active_fill: Cell::new(Rgb { r: 1.0, g: 1.0, b: 1.0 }),
            outline: Cell::new(Rgb { r: 0.78, g: 0.78, b: 0.79 }),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        unsafe {
            this.setTitle(&NSString::from_str(title));
            this.setBezelStyle(NSBezelStyle::Inline);
            this.setBordered(false);
            this.setFont(Some(&super::fonts::ui_font(tokens::font_ui())));
            // NSFocusRingTypeNone = 1. A focus ring reads as a second frame.
            let _: () = msg_send![&*this, setFocusRingType: 1u64];
            let cell: *mut AnyObject = msg_send![&*this, cell];
            if !cell.is_null() {
                let _: () = msg_send![cell, setDrawsBackground: false];
            }
        }
        this
    }

    fn view(&self) -> &NSView {
        unsafe { &*(self as *const Self as *const NSView) }
    }

    fn note_chrome(&self, selected: bool, idle: Rgb, hover: Rgb, active_fill: Rgb, outline: Rgb) {
        self.ivars().shaped.set(true);
        self.ivars().selected.set(selected);
        self.ivars().idle.set(idle);
        self.ivars().hover.set(hover);
        self.ivars().active_fill.set(active_fill);
        self.ivars().outline.set(outline);
        unsafe {
            self.view().setNeedsDisplay(true);
        }
    }

    fn paint_saved(&self) {
        let selected = self.ivars().selected.get();
        let fill = if selected {
            self.ivars().active_fill.get()
        } else {
            self.ivars().idle.get()
        };
        let border = if selected {
            Some(self.ivars().outline.get())
        } else {
            None
        };
        paint_document_tab(self.view(), fill, border);
    }

    fn install_tracking(&self) {
        let view = self.view();
        unsafe {
            let areas: Retained<objc2_foundation::NSArray<NSTrackingArea>> =
                msg_send![view, trackingAreas];
            for area in areas.iter() {
                let _: () = msg_send![view, removeTrackingArea: &*area];
            }
            let opts = objc2_app_kit::NSTrackingAreaOptions::MouseEnteredAndExited
                | objc2_app_kit::NSTrackingAreaOptions::ActiveInActiveApp
                | objc2_app_kit::NSTrackingAreaOptions::InVisibleRect;
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                view.bounds(),
                opts,
                Some(self),
                None,
            );
            let _: () = msg_send![view, addTrackingArea: &*area];
        }
    }
}

struct AddTabIvars {
    hovering: Cell<bool>,
    ink: Cell<Rgb>,
    hover_fill: Cell<Rgb>,
}

define_class!(
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuAddTabButton"]
    #[ivars = AddTabIvars]
    struct AddTabButton;

    unsafe impl NSObjectProtocol for AddTabButton {}

    impl AddTabButton {
        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            false
        }

        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            false
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let bounds = unsafe { self.view().bounds() };
            unsafe {
                NSRectFillUsingOperation(bounds, NSCompositingOperation::Clear);
            }
            if self.ivars().hovering.get() {
                let chip = super::tab_layout::plus_hover_chip(bounds.size.width, bounds.size.height);
                let rect = NSRect::new(
                    NSPoint::new(bounds.origin.x + chip.x, bounds.origin.y + chip.y),
                    NSSize::new(chip.side, chip.side),
                );
                let path = unsafe {
                    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                        rect,
                        chip.radius,
                        chip.radius,
                    )
                };
                self.ivars().hover_fill.get().ns_color().setFill();
                path.fill();
            }
            let glyph = super::tab_layout::plus_glyph(bounds.size.width, bounds.size.height);
            let cx = bounds.origin.x + glyph.cx;
            let cy = bounds.origin.y + glyph.cy;
            let path = NSBezierPath::bezierPath();
            path.moveToPoint(NSPoint::new(cx - glyph.arm, cy));
            path.lineToPoint(NSPoint::new(cx + glyph.arm, cy));
            path.moveToPoint(NSPoint::new(cx, cy - glyph.arm));
            path.lineToPoint(NSPoint::new(cx, cy + glyph.arm));
            unsafe {
                path.setLineWidth(glyph.weight);
                // NSLineCapStyleRound = 1. Round caps keep the plus optically centered.
                let _: () = msg_send![&*path, setLineCapStyle: 1i64];
            }
            self.ivars().ink.get().ns_color().setStroke();
            path.stroke();
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.ivars().hovering.set(true);
            unsafe {
                self.view().setNeedsDisplay(true);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.ivars().hovering.set(false);
            unsafe {
                self.view().setNeedsDisplay(true);
            }
        }
    }
);

impl AddTabButton {
    fn create(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AddTabIvars {
            hovering: Cell::new(false),
            ink: Cell::new(Rgb {
                r: 0.27,
                g: 0.27,
                b: 0.29,
            }),
            hover_fill: Cell::new(Rgb {
                r: 0.92,
                g: 0.91,
                b: 0.91,
            }),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        unsafe {
            this.setTitle(&NSString::from_str(""));
            this.setBezelStyle(NSBezelStyle::Inline);
            this.setBordered(false);
            let _: () = msg_send![&*this, setFocusRingType: 1u64];
            let _: () = msg_send![&*this, setToolTip: &*NSString::from_str("New Terminal Tab")];
            let cell: *mut AnyObject = msg_send![&*this, cell];
            if !cell.is_null() {
                let _: () = msg_send![cell, setDrawsBackground: false];
            }
            this.view().setWantsLayer(true);
            let layer: Option<&AnyObject> = msg_send![this.view(), layer];
            if let Some(layer) = layer {
                let clear = NSColor::clearColor();
                let cg: Option<&CgColor> = msg_send![&*clear, CGColor];
                let _: () = msg_send![layer, setBackgroundColor: cg];
                let _: () = msg_send![layer, setCornerRadius: 0.0_f64];
                let _: () = msg_send![layer, setMasksToBounds: false];
            }
        }
        this.install_tracking();
        this
    }

    fn view(&self) -> &NSView {
        unsafe { &*(self as *const Self as *const NSView) }
    }

    fn note_colors(&self, ink: Rgb, hover_fill: Rgb) {
        self.ivars().ink.set(ink);
        self.ivars().hover_fill.set(hover_fill);
        unsafe {
            self.view().setNeedsDisplay(true);
        }
    }

    fn install_tracking(&self) {
        let view = self.view();
        unsafe {
            let opts = objc2_app_kit::NSTrackingAreaOptions::MouseEnteredAndExited
                | objc2_app_kit::NSTrackingAreaOptions::ActiveInActiveApp
                | objc2_app_kit::NSTrackingAreaOptions::InVisibleRect;
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                view.bounds(),
                opts,
                Some(self),
                None,
            );
            let _: () = msg_send![view, addTrackingArea: &*area];
        }
    }
}

struct HStripIvars {
    tiling: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSScrollView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuHStrip"]
    #[ivars = HStripIvars]
    struct HStrip;

    unsafe impl NSObjectProtocol for HStrip {}

    impl HStrip {
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let shift = event.modifierFlags().contains(NSEventModifierFlags::Shift);
            let dx = unsafe { msg_send![event, scrollingDeltaX] };
            let dy = unsafe { msg_send![event, scrollingDeltaY] };
            let dx: f64 = dx;
            let dy: f64 = dy;
            let precise: bool = unsafe { msg_send![event, hasPreciseScrollingDeltas] };
            let scale = if precise { 1.0 } else { 18.0 };
            let delta = if dx.abs() >= dy.abs() && dx.abs() > 0.01 {
                dx * scale
            } else if shift && dy.abs() > 0.01 {
                dy * scale
            } else {
                return;
            };
            unsafe {
                let clip: *mut AnyObject = msg_send![self, contentView];
                if clip.is_null() {
                    return;
                }
                let bounds: NSRect = msg_send![clip, bounds];
                let doc: *mut NSView = msg_send![self, documentView];
                let doc_w = if doc.is_null() {
                    bounds.size.width
                } else {
                    (*doc).frame().size.width
                };
                let max_x = (doc_w - bounds.size.width).max(0.0);
                let next = (bounds.origin.x - delta).clamp(0.0, max_x);
                let _: () = msg_send![clip, scrollToPoint: NSPoint::new(next, 0.0)];
                let _: () = msg_send![self, reflectScrolledClipView: clip];
            }
            hide_hstrip_scroller(unsafe { &*(self as *const Self as *const NSScrollView) });
        }

        /// Legacy horizontal scrollers steal ~15pt and overlap the next row.
        /// Keep the clip the full strip height and hide the scroller.
        #[unsafe(method(tile))]
        fn tile(&self) {
            if self.ivars().tiling.replace(true) {
                return;
            }
            unsafe {
                let saved: NSRect = msg_send![self, frame];
                let _: () = msg_send![super(self), tile];
                let _: () = msg_send![self, setFrame: saved];
                let scroll = &*(self as *const Self as *const NSScrollView);
                scroll.setHasHorizontalScroller(false);
                scroll.setHasVerticalScroller(false);
                let bounds: NSRect = msg_send![self, bounds];
                let clip: *mut NSView = msg_send![self, contentView];
                if !clip.is_null() {
                    let clip = &*clip;
                    let mut frame = clip.frame();
                    if bounds.size.height - frame.size.height > 0.5 {
                        let origin = clip.bounds().origin;
                        frame.origin = NSPoint::new(bounds.origin.x, bounds.origin.y);
                        frame.size = bounds.size;
                        clip.setFrame(frame);
                        clip.setClipsToBounds(true);
                        let _: () = msg_send![clip, scrollToPoint: origin];
                    } else {
                        clip.setClipsToBounds(true);
                    }
                }
            }
            hide_hstrip_scroller(unsafe { &*(self as *const Self as *const NSScrollView) });
            self.ivars().tiling.set(false);
        }
    }
);

impl HStrip {
    fn create(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(HStripIvars {
            tiling: Cell::new(false),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        unsafe {
            this.setDrawsBackground(false);
            this.setBorderType(objc2_app_kit::NSBorderType::NoBorder);
            this.setClipsToBounds(true);
            // NSScrollElasticityNone = 1 so a vertical wheel does not bounce the strip.
            let _: () = msg_send![&*this, setVerticalScrollElasticity: 1i64];
            let _: () = msg_send![&*this, setHorizontalScrollElasticity: 2i64];
        }
        pin_hstrip(&this);
        this
    }
}
