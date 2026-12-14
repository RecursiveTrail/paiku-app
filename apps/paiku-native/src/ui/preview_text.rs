//! Apply host highlight runs (gutter + syntax) to an AppKit `NSTextView`.

use crate::ui::theme::{is_dark_preset, EditorTokens, Rgb};
use crate::ui::widgets::apply_editor_colors;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, AnyThread};
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSTextView,
};
use objc2_foundation::{NSMutableAttributedString, NSRange, NSString};
use paiku_host::preview_highlight::{
    highlight_text, plain_message, HighlightedPreview, PreviewPalette, Rgb8, TextRun,
};

fn rgb8_from(rgb: Rgb) -> Rgb8 {
    Rgb8::new(
        (rgb.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn palette_for_editor(editor: &EditorTokens, theme_id: &str) -> PreviewPalette {
    PreviewPalette::from_editor(
        rgb8_from(editor.foreground),
        rgb8_from(editor.muted),
        rgb8_from(editor.background),
        is_dark_preset(theme_id),
    )
}

pub fn current_editor_palette() -> PreviewPalette {
    let prefs = paiku_host::terminal_prefs::load_prefs();
    let preset = crate::ui::theme::get_preset(&prefs.editor_theme_id);
    palette_for_editor(&preset.editor, preset.id)
}

pub(crate) fn ns_color(c: Rgb8) -> Retained<NSColor> {
    NSColor::colorWithCalibratedRed_green_blue_alpha(
        c.r as f64 / 255.0,
        c.g as f64 / 255.0,
        c.b as f64 / 255.0,
        1.0,
    )
}

fn build_attributed(
    runs: &[TextRun],
    font_size: f64,
    default_fg: Rgb8,
) -> Retained<NSMutableAttributedString> {
    let font = crate::ui::fonts::mono_font(font_size);
    let mut full = String::new();
    for r in runs {
        full.push_str(&r.text);
    }
    let ns = NSString::from_str(&full);
    let attr = NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &ns);
    unsafe {
        let len = attr.length();
        if len > 0 {
            attr.addAttribute_value_range(NSFontAttributeName, &font, NSRange::new(0, len));
            attr.addAttribute_value_range(
                NSForegroundColorAttributeName,
                &*ns_color(default_fg),
                NSRange::new(0, len),
            );
        }
        let mut loc = 0usize;
        for run in runs {
            let n = run.text.encode_utf16().count();
            if n == 0 {
                continue;
            }
            let color = ns_color(run.color);
            attr.addAttribute_value_range(
                NSForegroundColorAttributeName,
                &*color,
                NSRange::new(loc, n),
            );
            loc += n;
        }
    }
    attr
}

fn apply_highlighted(tv: &NSTextView, doc: &HighlightedPreview, bg: Rgb, fg: Rgb) {
    apply_editor_colors(tv, bg, fg);
    let prefs = paiku_host::terminal_prefs::load_prefs();
    let size = paiku_host::terminal_prefs::editor_type_scale(prefs.editor_font_size).body;
    let attr = build_attributed(&doc.runs, size, rgb8_from(fg));
    unsafe {
        // Monospace, no soft-wrap so gutter stays aligned while scrolling.
        let _: () = msg_send![tv, setRichText: true];
        let _: () = msg_send![tv, setUsesFontPanel: false];
        let _: () = msg_send![tv, setHorizontallyResizable: true];
        let _: () = msg_send![tv, setVerticallyResizable: true];
        let container: Option<&AnyObject> = msg_send![tv, textContainer];
        if let Some(container) = container {
            let _: () = msg_send![container, setWidthTracksTextView: false];
            let _: () = msg_send![container, setContainerSize: objc2_foundation::NSSize::new(10_000.0, f64::MAX)];
        }
        if let Some(storage) = tv.textStorage() {
            storage.setAttributedString(&attr);
        } else {
            tv.setString(&NSString::from_str(
                &doc.runs.iter().map(|r| r.text.as_str()).collect::<String>(),
            ));
        }
    }
}

/// `*.md` / `*.markdown` / `*.mdx` open in Markdown preview mode (Terminal, Shelves, Skills).
pub fn is_markdown_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".mdx")
}

/// Markdown files → [`set_markdown_preview`]; other text → [`set_code_preview`].
pub fn set_text_file_preview(tv: &NSTextView, path: &str, content: &str) {
    if is_markdown_path(path) {
        set_markdown_preview(tv, path, content);
    } else {
        set_code_preview(tv, path, content);
    }
}

/// Render text file content with line gutter + syntax (FR1/FR2).
pub fn set_code_preview(tv: &NSTextView, path: &str, content: &str) {
    let palette = current_editor_palette();
    let doc = highlight_text(path, content, &palette);
    let bg = Rgb {
        r: palette.background.r as f64 / 255.0,
        g: palette.background.g as f64 / 255.0,
        b: palette.background.b as f64 / 255.0,
    };
    let fg = Rgb {
        r: palette.foreground.r as f64 / 255.0,
        g: palette.foreground.g as f64 / 255.0,
        b: palette.foreground.b as f64 / 255.0,
    };
    apply_highlighted(tv, &doc, bg, fg);
}

/// Binary / error message — no fake gutter.
pub fn set_plain_preview(tv: &NSTextView, message: &str) {
    let palette = current_editor_palette();
    let doc = plain_message(message, palette.foreground);
    let bg = Rgb {
        r: palette.background.r as f64 / 255.0,
        g: palette.background.g as f64 / 255.0,
        b: palette.background.b as f64 / 255.0,
    };
    let fg = Rgb {
        r: palette.foreground.r as f64 / 255.0,
        g: palette.foreground.g as f64 / 255.0,
        b: palette.foreground.b as f64 / 255.0,
    };
    apply_highlighted(tv, &doc, bg, fg);
}

/// Render Markdown as a GitHub-style document (headings, lists, tables, code, links).
pub fn set_markdown_preview(tv: &NSTextView, path: &str, content: &str) {
    let palette = current_editor_palette();
    let bg = Rgb {
        r: palette.background.r as f64 / 255.0,
        g: palette.background.g as f64 / 255.0,
        b: palette.background.b as f64 / 255.0,
    };
    let fg = Rgb {
        r: palette.foreground.r as f64 / 255.0,
        g: palette.foreground.g as f64 / 255.0,
        b: palette.foreground.b as f64 / 255.0,
    };
    apply_editor_colors(tv, bg, fg);
    super::markdown_paint::paint_markdown(tv, path, content);
}

/// Enable horizontal scroller on the preview scroll view (code lines).
pub fn enable_preview_hscroll(scroll: &objc2_app_kit::NSScrollView) {
    unsafe {
        scroll.setHasHorizontalScroller(true);
        scroll.setAutohidesScrollers(true);
    }
}

#[cfg(test)]
mod tests {
    use super::{is_markdown_path, set_text_file_preview};
    use objc2::runtime::AnyObject;
    use objc2::{msg_send, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSColor, NSFont, NSForegroundColorAttributeName, NSLinkAttributeName, NSParagraphStyle,
        NSParagraphStyleAttributeName, NSScrollView, NSTextBlockLayer, NSTextTableBlock,
        NSTextView,
    };
    use objc2_foundation::{
        NSAttributedString, NSObjectProtocol, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL,
    };
    use paiku_host::markdown_preview::{frontmatter_title, RULE_LINE};

    #[test]
    fn markdown_extensions_open_markdown_preview() {
        for p in [
            "SKILL.md",
            "shelves/notes/Plan.MD",
            "a.markdown",
            "docs/page.mdx",
        ] {
            assert!(is_markdown_path(p), "{p}");
        }
        for p in ["main.rs", "notes.txt", "md", "readme.md.bak", "skill.json"] {
            assert!(!is_markdown_path(p), "{p}");
        }
    }

    #[test]
    fn skips_frontmatter_title_when_body_h1_matches() {
        let raw = "---\ntitle: \"p-helper\"\n---\n\n# p-helper\n\nBody.\n";
        assert_eq!(frontmatter_title(raw), None);
    }

    #[test]
    fn keeps_frontmatter_title_when_body_h1_differs() {
        let raw = "---\ntitle: \"My note\"\n---\n\n# Different\n\nBody.\n";
        assert_eq!(frontmatter_title(raw).as_deref(), Some("My note"));
    }

    const PREVIEW_FIXTURE: &str = "\
# Title

## Section

See [site](https://example.com/para) in a paragraph.

> outer quote
>
> > nested quote

- a bullet that wraps under the marker when the line is long enough

- [ ] open task

```rust
fn main() {
    let answer = 42;
}
```

```
plain fence
```

| Name | Note |
| --- | --- |
| alpha | **bold** and [docs](https://example.com/docs) plus SupercalifragilisticexpialidociousToken |

---
";

    #[test]
    fn markdown_preview_paints_blocks_and_code_files_keep_gutters() {
        // Offscreen text view. `cargo test` does not run on the AppKit main thread;
        // the marker is only the type-level token objc2 requires to build the view.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(360.0, 640.0));
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        let tv = unsafe {
            let t = NSTextView::alloc(mtm);
            let t: objc2::rc::Retained<NSTextView> = msg_send![t, initWithFrame: frame];
            t
        };
        scroll.setDocumentView(Some(&*tv));

        set_text_file_preview(&tv, "shelves/notes/blocks.md", PREVIEW_FIXTURE);
        let storage = unsafe { tv.textStorage() }.expect("storage");
        let text = storage.string().to_string();
        assert!(text.contains("Title"), "{text}");
        assert!(text.contains("Section"), "{text}");
        assert!(text.contains("fn main"), "{text}");
        assert!(text.contains("plain fence"), "{text}");
        assert!(text.contains("nested quote"), "{text}");
        assert!(text.contains("bold"), "{text}");
        assert!(
            text.contains("SupercalifragilisticexpialidociousToken"),
            "{text}"
        );
        assert!(text.contains("☐"), "{text}");
        assert!(!text.contains("```"), "{text}");
        assert!(!text.contains("| Name |"), "{text}");
        assert!(!text.contains("##"), "{text}");
        assert!(!text.contains("> outer"), "{text}");
        assert!(!text.contains('│'), "{text}");
        assert!(!text.contains(RULE_LINE), "{text}");
        assert!(!tv.isEditable());

        let h1 = font_at(&storage, &text, "Title");
        let h2 = font_at(&storage, &text, "Section");
        assert!(
            h1.pointSize() > h2.pointSize(),
            "H1 should be larger than H2"
        );
        let h1_family = h1.familyName().map(|s| s.to_string()).unwrap_or_default();
        assert!(h1_family.contains("Wix"), "heading face was {h1_family}");

        let title_style = style_at(&storage, &text, "Title");
        assert!(bottom_rule(&title_style), "H1 should underline");
        let section_style = style_at(&storage, &text, "Section");
        assert!(bottom_rule(&section_style), "H2 should underline");

        let bullet = style_at(&storage, &text, "a bullet");
        assert!(
            bullet.headIndent() > bullet.firstLineHeadIndent() + 4.0,
            "list wrap should hang past the marker"
        );

        assert_eq!(left_bars(&style_at(&storage, &text, "outer quote")), 1);
        assert!(
            left_bars(&style_at(&storage, &text, "nested quote")) >= 2,
            "nested quote needs its own bar plus the outer bar"
        );

        let code = style_at(&storage, &text, "fn main");
        assert!(
            block_background(&code),
            "rust fence should be a filled block"
        );
        let code_width = block_width_value(&code);
        let fills_preview = (code_width - 100.0).abs() < 0.1 || (code_width - 328.0).abs() < 1.0;
        assert!(
            fills_preview,
            "code block should fill the preview width, got {code_width}"
        );
        assert!(
            background_attr(&storage, &text, "fn").is_none(),
            "fence fill is the text block, not a glyph highlight"
        );
        assert!(
            foregrounds_in(&storage, &text, "fn main() {") > 1,
            "rust fence should use more than one editor color"
        );
        let plain = foregrounds_in(&storage, &text, "plain fence");
        assert_eq!(plain, 1, "a fence with no language stays one color");
        assert!(block_background(&style_at(&storage, &text, "plain fence")));

        assert!(
            has_table_cell(&style_at(&storage, &text, "bold")),
            "table cells should be text-table blocks"
        );
        assert!(link_at(&storage, &text, "site").contains("https://example.com/para"));
        assert!(link_at(&storage, &text, "docs").contains("https://example.com/docs"));
        assert!(
            has_empty_rule(&storage, &text),
            "a thematic break should be a hairline block"
        );

        let wide = "\
| A | B | C | D | E |
| --- | --- | --- | --- | --- |
| AAAAAAAAAAAAAAAA | BBBBBBBBBBBBBBBB | CCCCCCCCCCCCCCCC | DDDDDDDDDDDDDDDD | EEEEEEEEEEEEEEEE |
";
        unsafe {
            let _: () = msg_send![&*tv, setFrameSize: NSSize::new(360.0, 640.0)];
        }
        set_text_file_preview(&tv, "shelves/notes/wide.md", wide);
        let wide_text = unsafe { tv.textStorage() }
            .expect("storage")
            .string()
            .to_string();
        assert!(wide_text.contains("AAAAAAAAAAAAAAAA"));
        assert!(wide_text.contains("EEEEEEEEEEEEEEEE"));
        assert!(!wide_text.contains('|'));
        let frame_w = tv.frame().size.width;
        assert!(
            frame_w > 360.0,
            "a wide table should grow the preview so it can scroll, width {frame_w}"
        );
        assert!(scroll.hasHorizontalScroller());

        let skill = "---\nname: p-dev\ndescription: Developer\n---\n\n# Title\n\nRendered body.\n";
        set_text_file_preview(&tv, "skills/p-dev/SKILL.md", skill);
        let skill_text = unsafe { tv.textStorage() }
            .expect("storage")
            .string()
            .to_string();
        assert!(skill_text.contains("Title"));
        assert!(skill_text.contains("Rendered body."));
        assert!(!skill_text.contains("name:"));
        assert!(!skill_text.contains("description"));
        assert!(!skill_text.contains("---"));
        assert!(!tv.isEditable());

        set_text_file_preview(&tv, "src/main.rs", "fn main() {\n    let x = 1;\n}\n");
        let code_text = unsafe { tv.textStorage() }
            .expect("storage")
            .string()
            .to_string();
        assert!(code_text.contains('│'), "{code_text}");
        assert!(code_text.contains("fn main"), "{code_text}");
        assert!(code_text.contains("1 "), "{code_text}");
    }

    fn utf16_index(text: &str, needle: &str) -> usize {
        let byte = text
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle} in {text}"));
        text[..byte].encode_utf16().count()
    }

    fn style_at(
        storage: &NSAttributedString,
        text: &str,
        needle: &str,
    ) -> objc2::rc::Retained<NSParagraphStyle> {
        let index = utf16_index(text, needle);
        let key = unsafe { NSParagraphStyleAttributeName };
        let obj =
            unsafe { storage.attribute_atIndex_effectiveRange(key, index, std::ptr::null_mut()) }
                .unwrap_or_else(|| panic!("no paragraph style at {needle}"));
        obj.downcast::<NSParagraphStyle>()
            .unwrap_or_else(|_| panic!("paragraph style type at {needle}"))
    }

    fn font_at(
        storage: &NSAttributedString,
        text: &str,
        needle: &str,
    ) -> objc2::rc::Retained<NSFont> {
        let index = utf16_index(text, needle);
        let key = unsafe { objc2_app_kit::NSFontAttributeName };
        let obj =
            unsafe { storage.attribute_atIndex_effectiveRange(key, index, std::ptr::null_mut()) }
                .unwrap_or_else(|| panic!("no font at {needle}"));
        obj.downcast::<NSFont>()
            .unwrap_or_else(|_| panic!("font type"))
    }

    fn bottom_rule(style: &NSParagraphStyle) -> bool {
        let blocks = style.textBlocks();
        (0..blocks.count()).any(|i| {
            blocks
                .objectAtIndex(i)
                .widthForLayer_edge(NSTextBlockLayer::Border, NSRectEdge::MinY)
                >= 1.0
        })
    }

    fn left_bars(style: &NSParagraphStyle) -> usize {
        let blocks = style.textBlocks();
        (0..blocks.count())
            .filter(|i| {
                blocks
                    .objectAtIndex(*i)
                    .widthForLayer_edge(NSTextBlockLayer::Border, NSRectEdge::MinX)
                    >= 2.0
            })
            .count()
    }

    fn block_background(style: &NSParagraphStyle) -> bool {
        let blocks = style.textBlocks();
        (0..blocks.count()).any(|i| blocks.objectAtIndex(i).backgroundColor().is_some())
    }

    fn block_width_value(style: &NSParagraphStyle) -> f64 {
        let blocks = style.textBlocks();
        let block = (0..blocks.count())
            .map(|i| blocks.objectAtIndex(i))
            .find(|b| b.backgroundColor().is_some())
            .expect("code block");
        block.valueForDimension(objc2_app_kit::NSTextBlockDimension::Width)
    }

    fn background_attr(
        storage: &NSAttributedString,
        text: &str,
        needle: &str,
    ) -> Option<objc2::rc::Retained<AnyObject>> {
        let index = utf16_index(text, needle);
        let key = unsafe { objc2_app_kit::NSBackgroundColorAttributeName };
        unsafe { storage.attribute_atIndex_effectiveRange(key, index, std::ptr::null_mut()) }
    }

    fn foregrounds_in(storage: &NSAttributedString, text: &str, needle: &str) -> usize {
        let start = utf16_index(text, needle);
        let end = start + needle.encode_utf16().count();
        let mut colors: Vec<objc2::rc::Retained<NSColor>> = Vec::new();
        let mut index = start;
        while index < end && index < storage.length() {
            let key = unsafe { NSForegroundColorAttributeName };
            if let Some(obj) = unsafe {
                storage.attribute_atIndex_effectiveRange(key, index, std::ptr::null_mut())
            } {
                if let Ok(color) = obj.downcast::<NSColor>() {
                    if !colors.iter().any(|have| have.isEqual(Some(&*color))) {
                        colors.push(color);
                    }
                }
            }
            index += 1;
        }
        colors.len()
    }

    fn link_at(storage: &NSAttributedString, text: &str, needle: &str) -> String {
        let index = utf16_index(text, needle);
        let key = unsafe { NSLinkAttributeName };
        let obj =
            unsafe { storage.attribute_atIndex_effectiveRange(key, index, std::ptr::null_mut()) }
                .unwrap_or_else(|| panic!("no link at {needle}"));
        if let Some(url) = obj.downcast_ref::<NSURL>() {
            return url
                .absoluteString()
                .map(|s| s.to_string())
                .unwrap_or_default();
        }
        obj.downcast_ref::<NSString>()
            .map(|s| s.to_string())
            .unwrap_or_default()
    }

    fn has_table_cell(style: &NSParagraphStyle) -> bool {
        let blocks = style.textBlocks();
        (0..blocks.count()).any(|i| {
            blocks
                .objectAtIndex(i)
                .downcast_ref::<NSTextTableBlock>()
                .is_some()
        })
    }

    fn has_empty_rule(storage: &NSAttributedString, text: &str) -> bool {
        let mut offset = 0usize;
        for para in text.split('\n') {
            if offset < storage.length() && para.trim().is_empty() {
                let key = unsafe { NSParagraphStyleAttributeName };
                if let Some(obj) = unsafe {
                    storage.attribute_atIndex_effectiveRange(key, offset, std::ptr::null_mut())
                } {
                    if let Ok(style) = obj.downcast::<NSParagraphStyle>() {
                        if bottom_rule(&style) && !block_background(&style) {
                            return true;
                        }
                    }
                }
            }
            offset += para.encode_utf16().count() + 1;
        }
        false
    }

    #[test]
    fn list_item_keeps_inline_code_on_one_line() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(960.0, 400.0));
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        let tv = unsafe {
            let t = NSTextView::alloc(mtm);
            let t: objc2::rc::Retained<NSTextView> = msg_send![t, initWithFrame: frame];
            t
        };
        scroll.setDocumentView(Some(&*tv));
        set_text_file_preview(
            &tv,
            "SKILL.md",
            "1. **Read if present** (skip missing): `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`.\n",
        );
        let text = unsafe { tv.textStorage() }
            .expect("storage")
            .string()
            .to_string();
        assert!(
            text.contains("AGENTS.md, CLAUDE.md"),
            "inline code stays in the paragraph: {text}"
        );
        let lines = line_fragment_count(&tv);
        assert!(
            (1..=2).contains(&lines),
            "list item used {lines} lines:\n{text}"
        );
    }

    /// AppKit's `NSTextTable` drawing sends `-table` to every block that
    /// encloses a cell, so anything before a `NSTextTableBlock` in a
    /// paragraph's `textBlocks` must be a table cell too. A plain
    /// `NSTextBlock` there crashes the app on draw
    /// (`-[NSTextBlock table]: unrecognized selector`).
    fn non_cell_block_encloses_a_cell(storage: &NSAttributedString) -> Option<usize> {
        let key = unsafe { NSParagraphStyleAttributeName };
        let len = storage.length();
        let mut index = 0usize;
        while index < len {
            let mut range = objc2_foundation::NSRange::new(0, 0);
            let obj =
                unsafe { storage.attribute_atIndex_effectiveRange(key, index, &mut range) };
            if let Some(style) = obj.and_then(|o| o.downcast::<NSParagraphStyle>().ok()) {
                let blocks = style.textBlocks();
                let n = blocks.count();
                if let Some(cell) = (0..n)
                    .rev()
                    .find(|&i| blocks.objectAtIndex(i).downcast_ref::<NSTextTableBlock>().is_some())
                {
                    if (0..cell).any(|i| {
                        blocks.objectAtIndex(i).downcast_ref::<NSTextTableBlock>().is_none()
                    }) {
                        return Some(index);
                    }
                }
            }
            index = (range.location + range.length).max(index + 1);
        }
        None
    }

    #[test]
    fn table_cells_are_never_wrapped_in_plain_text_blocks() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let cases = [
            // Wider than a 360pt preview, so the preview scrolls sideways.
            (
                360.0,
                "intro\n\n| Name | Note | More |\n| --- | --- | --- |\n| alpha | SupercalifragilisticexpialidociousTokenWide | another_long_cell_value_here |\n\nafter\n",
            ),
            // Narrow table inside a quote.
            (900.0, "> | a | b |\n> | - | - |\n> | 1 | 2 |\n"),
            // Nested quote, and a wide table inside it.
            (
                360.0,
                "> > | Name | Note | More |\n> > | --- | --- | --- |\n> > | alpha | SupercalifragilisticexpialidociousTokenWide | another_long_cell_value_here |\n",
            ),
        ];
        for (width, md) in cases {
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, 640.0));
            let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
            let tv = unsafe {
                let t = NSTextView::alloc(mtm);
                let t: objc2::rc::Retained<NSTextView> = msg_send![t, initWithFrame: frame];
                t
            };
            scroll.setDocumentView(Some(&*tv));
            set_text_file_preview(&tv, "tables.md", md);
            let storage = unsafe { tv.textStorage() }.expect("storage");
            let text = storage.string().to_string();
            assert!(text.contains("Name") || text.contains('a'), "{text}");
            assert_eq!(
                non_cell_block_encloses_a_cell(&storage),
                None,
                "a plain text block encloses a table cell (width {width}):\n{md}"
            );
        }
    }

    fn line_fragment_count(tv: &NSTextView) -> usize {
        let lm: Option<objc2::rc::Retained<AnyObject>> = unsafe { msg_send![tv, layoutManager] };
        let tc: Option<objc2::rc::Retained<AnyObject>> = unsafe { msg_send![tv, textContainer] };
        let (Some(lm), Some(tc)) = (lm, tc) else {
            return 0;
        };
        let _: () = unsafe { msg_send![&*lm, ensureLayoutForTextContainer: &*tc] };
        let glyphs: usize = unsafe { msg_send![&*lm, numberOfGlyphs] };
        let mut index = 0usize;
        let mut lines = 0usize;
        while index < glyphs && lines < 24 {
            let mut range = objc2_foundation::NSRange::new(0, 0);
            let _: objc2_foundation::NSRect = unsafe {
                msg_send![
                    &*lm,
                    lineFragmentRectForGlyphAtIndex: index,
                    effectiveRange: &mut range
                ]
            };
            if range.length == 0 {
                break;
            }
            index = range.location + range.length;
            lines += 1;
        }
        lines
    }
}
