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
    NSEventModifierFlags, NSFont, NSImage, NSRectFillUsingOperation, NSScrollView,
    NSTextField, NSTextView, NSTrackingArea, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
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

/// Document tab: rounded top (~10pt), optional 1pt outline on the top and sides.
/// `cornerRadius = height/2` capsules are not used here.
pub fn paint_document_tab(view: &NSView, fill: Rgb, border: Option<Rgb>) {
    const RADIUS: f64 = 10.0;
    // Non-flipped AppKit layer: max-Y corners are the visual top.
    const TOP_CORNERS: u64 = (1 << 2) | (1 << 3);
    unsafe {
        view.setWantsLayer(true);
        let layer: Option<&AnyObject> = msg_send![view, layer];
        if let Some(layer) = layer {
            let color =
                NSColor::colorWithCalibratedRed_green_blue_alpha(fill.r, fill.g, fill.b, 1.0);
            let cg: Option<&CgColor> = msg_send![&*color, CGColor];
            let _: () = msg_send![layer, setBackgroundColor: cg];
            let _: () = msg_send![layer, setCornerRadius: RADIUS];
            let _: () = msg_send![layer, setMaskedCorners: TOP_CORNERS];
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
    ensure_tab_join(view, fill, border.is_some());
}

fn ensure_tab_join(view: &NSView, fill: Rgb, show: bool) {
    let mut found: Option<Retained<NSView>> = None;
    unsafe {
        for sub in view.subviews().iter() {
            let ident: *const NSString = msg_send![&*sub, identifier];
            if !ident.is_null() && (*ident).to_string() == "paiku-tab-join" {
                found = Some(sub);
                break;
            }
        }
    }
    if !show {
        if let Some(cover) = found {
            unsafe { cover.setHidden(true) };
        }
        return;
    }
    let bounds = unsafe { view.bounds() };
    let cover = if let Some(cover) = found {
        unsafe { cover.setHidden(false) };
        cover
    } else {
        let mtm = MainThreadMarker::from(view);
        let cover = unsafe {
            let v = NSView::alloc(mtm);
            let v: Retained<NSView> = msg_send![
                v,
                initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(bounds.size.width, 2.0))
            ];
            let _: () = msg_send![&*v, setIdentifier: &*NSString::from_str("paiku-tab-join")];
            view.addSubview(&v);
            v
        };
        cover
    };
    unsafe {
        cover.setFrame(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(bounds.size.width.max(1.0), 2.0),
        ));
    }
    paint_rgb(&cover, fill);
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
    unsafe {
        btn.setTitle(&NSString::from_str(""));
        btn.setImage(Some(&img));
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
    }
}

struct DocTabIvars {
    menu: Cell<bool>,
    preview: Cell<bool>,
    selected: Cell<bool>,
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

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            if self.ivars().selected.get() {
                return;
            }
            paint_document_tab(self.view(), self.ivars().hover.get(), None);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.paint_saved();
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
            selected: Cell::new(false),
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
        }
        this
    }

    fn view(&self) -> &NSView {
        unsafe { &*(self as *const Self as *const NSView) }
    }

    fn note_chrome(&self, selected: bool, idle: Rgb, hover: Rgb, active_fill: Rgb, outline: Rgb) {
        self.ivars().selected.set(selected);
        self.ivars().idle.set(idle);
        self.ivars().hover.set(hover);
        self.ivars().active_fill.set(active_fill);
        self.ivars().outline.set(outline);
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
