//! Paint a parsed GitHub Flavored Markdown document into an `NSTextView`.
//!
//! Blocks, tables, rules, and quote bars are AppKit text blocks so the fill
//! and rules span the preview width. Fenced code uses the editor palette and
//! does not grow a line-number gutter.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAttributedStringAttachmentConveniences, NSBackgroundColorAttributeName, NSColor, NSFont,
    NSFontAttributeName, NSFontManager, NSFontTraitMask, NSForegroundColorAttributeName, NSImage,
    NSLineBreakMode, NSLinkAttributeName, NSMutableParagraphStyle, NSParagraphStyleAttributeName,
    NSStrikethroughStyleAttributeName, NSStringDrawing, NSTextAttachment, NSTextBlock,
    NSTextBlockDimension, NSTextBlockLayer, NSTextBlockValueType, NSTextBlockVerticalAlignment,
    NSTextDelegate, NSTextTable, NSTextTableBlock, NSTextTableLayoutAlgorithm, NSTextView,
    NSTextViewDelegate, NSUnderlineStyleAttributeName,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSMutableAttributedString, NSNumber, NSRange,
    NSRectEdge, NSString, NSUInteger, NSURL,
};
use paiku_host::markdown_preview::{
    openable_http_url, parse_markdown, resolve_local_image, ImageSource, MdBlock, MdDoc, MdInline,
    BULLET, TASK_DONE, TASK_OPEN,
};
use paiku_host::preview_highlight::{highlight_snippet, PreviewPalette, Rgb8, TextRun};
use paiku_host::terminal_prefs::EditorTypeScale;
use std::path::Path;

use super::preview_text::{current_editor_palette, ns_color};

/// Typographic bottom edge of a text block (underline / rule sit here).
const EDGE_BOTTOM: NSRectEdge = NSRectEdge::MinY;
const EDGE_TOP: NSRectEdge = NSRectEdge::MaxY;
const EDGE_LEFT: NSRectEdge = NSRectEdge::MinX;
const EDGE_RIGHT: NSRectEdge = NSRectEdge::MaxX;

pub fn paint_markdown(tv: &NSTextView, path: &str, content: &str) {
    let palette = current_editor_palette();
    let scale = paiku_host::terminal_prefs::editor_type_scale(
        paiku_host::terminal_prefs::load_prefs().editor_font_size,
    );
    let doc = parse_markdown(content);
    // The scroll view's visible width, not the text view's: a wide table
    // stretches the text view past the pane, and a repaint must not read that.
    let visible = unsafe { tv.enclosingScrollView() }
        .map(|scroll| scroll.contentSize().width)
        .filter(|w| *w > 0.0)
        .unwrap_or_else(|| unsafe { tv.frame().size.width });
    let viewport = visible.max(240.0);
    let preview_width = (viewport - 32.0).max(160.0);
    // The app paints on the AppKit main thread. Unit tests build an offscreen
    // text view from a worker thread; `tv.mtm()` rejects that, so tests pass
    // the same unchecked token they used to allocate the view.
    let mtm = MainThreadMarker::new().unwrap_or_else(|| {
        #[cfg(test)]
        {
            unsafe { MainThreadMarker::new_unchecked() }
        }
        #[cfg(not(test))]
        {
            tv.mtm()
        }
    });
    let mut paint = MdPaint::new(mtm, path, &palette, &scale, preview_width);
    paint.widest = paint.widest_table(&doc);
    paint.wide = paint.widest > paint.preview_width + 1.0;
    paint.paint_doc(&doc);
    let layout = if paint.wide {
        (paint.widest + 32.0).max(viewport)
    } else {
        viewport
    };
    apply_markdown_storage(tv, &paint.storage, viewport, layout);
}

struct MdPaint {
    storage: Retained<NSMutableAttributedString>,
    mtm: MainThreadMarker,
    markdown_file: std::path::PathBuf,
    max_image_w: f64,
    preview_width: f64,
    widest: f64,
    wide: bool,
    palette: PreviewPalette,
    body: Retained<NSFont>,
    h1: Retained<NSFont>,
    h2: Retained<NSFont>,
    h3: Retained<NSFont>,
    h4: Retained<NSFont>,
    h5: Retained<NSFont>,
    h6: Retained<NSFont>,
    mono: Retained<NSFont>,
    small: Retained<NSFont>,
    fg: Retained<NSColor>,
    muted: Retained<NSColor>,
    code_fg: Retained<NSColor>,
    link: Retained<NSColor>,
    code_bg: Retained<NSColor>,
    header_bg: Retained<NSColor>,
    cell_bg: Retained<NSColor>,
    hairline: Retained<NSColor>,
    quote_bar: Retained<NSColor>,
}

struct Run<'a> {
    font: &'a NSFont,
    color: &'a NSColor,
    strike: bool,
    link: Option<&'a NSURL>,
    background: Option<&'a NSColor>,
    paragraph: &'a NSMutableParagraphStyle,
}

impl MdPaint {
    fn new(
        mtm: MainThreadMarker,
        path: &str,
        palette: &PreviewPalette,
        scale: &EditorTypeScale,
        preview_width: f64,
    ) -> Self {
        let mono = crate::ui::fonts::mono_font(scale.code);
        let soft = {
            let id = paiku_host::terminal_prefs::load_prefs().editor_theme_id;
            id == "paiku-soft" || id == "default"
        };
        let code_fg = if soft {
            ns_color(Rgb8::new(0xAE, 0x30, 0x22))
        } else {
            ns_color(palette.string)
        };
        let code_bg = if soft {
            ns_color(Rgb8::new(0xF1, 0xED, 0xEC))
        } else {
            ns_color(code_tint(palette.background, palette.is_dark))
        };
        let hair = mix(palette.background, palette.foreground, 28, 100);
        let bar = mix(palette.background, palette.foreground, 42, 100);
        Self {
            storage: NSMutableAttributedString::initWithString(
                NSMutableAttributedString::alloc(),
                &NSString::from_str(""),
            ),
            mtm,
            markdown_file: Path::new(path).to_path_buf(),
            max_image_w: preview_width,
            preview_width,
            widest: 0.0,
            wide: false,
            palette: *palette,
            body: crate::ui::fonts::ui_font(scale.body),
            h1: crate::ui::fonts::heading_font(scale.h1),
            h2: crate::ui::fonts::heading_font(scale.h2),
            h3: crate::ui::fonts::heading_font(scale.h3),
            h4: crate::ui::fonts::heading_font(scale.body),
            h5: crate::ui::fonts::heading_font((scale.body * 0.92).max(scale.small)),
            h6: crate::ui::fonts::heading_font(scale.small),
            mono,
            small: crate::ui::fonts::ui_font(scale.small),
            fg: ns_color(palette.foreground),
            muted: ns_color(palette.muted),
            code_fg,
            link: ns_color(if palette.is_dark {
                Rgb8::new(88, 166, 255)
            } else {
                Rgb8::new(9, 105, 218)
            }),
            code_bg,
            header_bg: ns_color(code_tint(palette.background, palette.is_dark)),
            cell_bg: ns_color(palette.background),
            hairline: ns_color(hair),
            quote_bar: ns_color(bar),
        }
    }

    fn paint_doc(&self, doc: &MdDoc) {
        if let Some(shelf) = &doc.shelf {
            let para = paragraph(0.0, 8.0, 0.0, 0.0, &[], NSLineBreakMode::ByWordWrapping);
            self.append(
                &format!("{shelf}\n"),
                Run {
                    font: &self.small,
                    color: &self.muted,
                    strike: false,
                    link: None,
                    background: None,
                    paragraph: &para,
                },
            );
        }
        for block in &doc.blocks {
            self.paint_block(block, 0.0, 0);
        }
        if doc.truncated {
            let para = paragraph(8.0, 0.0, 0.0, 0.0, &[], NSLineBreakMode::ByWordWrapping);
            self.append(
                "Preview truncated.\n",
                Run {
                    font: &self.small,
                    color: &self.muted,
                    strike: false,
                    link: None,
                    background: None,
                    paragraph: &para,
                },
            );
        }
    }

    fn paint_block(&self, block: &MdBlock, indent: f64, quote_depth: usize) {
        match block {
            MdBlock::Heading { level, inlines } => {
                let (font, color) = self.heading(*level, quote_depth > 0);
                let mut blocks = self.flow_blocks(quote_depth);
                if *level <= 2 {
                    blocks.push(self.bottom_rule_block(quote_depth > 0));
                }
                let before = if quote_depth > 0 { 2.0 } else { 12.0 };
                let after = if quote_depth > 0 { 2.0 } else { 8.0 };
                let para = paragraph(
                    before,
                    after,
                    indent,
                    indent,
                    &blocks,
                    NSLineBreakMode::ByWordWrapping,
                );
                self.inlines(inlines, font, color, false, None, &para);
                self.newline(font, color, &para);
            }
            MdBlock::Paragraph(inlines) => {
                let after = if quote_depth > 0 { 0.0 } else { 10.0 };
                let para = paragraph(
                    0.0,
                    after,
                    indent,
                    indent,
                    &self.flow_blocks(quote_depth),
                    NSLineBreakMode::ByWordWrapping,
                );
                let color = if quote_depth > 0 {
                    &self.muted
                } else {
                    &self.fg
                };
                self.inlines(inlines, &self.body, color, false, None, &para);
                self.newline(&self.body, color, &para);
            }
            MdBlock::Code { language, text } => {
                self.paint_code(language.as_deref(), text, quote_depth)
            }
            MdBlock::Quote(blocks) => {
                for block in blocks {
                    self.paint_block(block, indent, quote_depth + 1);
                }
            }
            MdBlock::List { ordered, items } => {
                self.paint_list(ordered, items, indent, quote_depth);
            }
            MdBlock::Table { header, rows } => self.paint_table(header, rows, quote_depth),
            MdBlock::Rule => {
                let mut blocks = self.flow_blocks(quote_depth);
                blocks.push(self.bottom_rule_block(quote_depth > 0));
                let before = if quote_depth > 0 { 6.0 } else { 10.0 };
                let after = if quote_depth > 0 { 6.0 } else { 10.0 };
                let para = paragraph(
                    before,
                    after,
                    indent,
                    indent,
                    &blocks,
                    NSLineBreakMode::ByWordWrapping,
                );
                let tiny = NSFont::systemFontOfSize(1.0);
                self.append(
                    "\n",
                    Run {
                        font: &tiny,
                        color: &self.hairline,
                        strike: false,
                        link: None,
                        background: None,
                        paragraph: &para,
                    },
                );
            }
        }
    }

    fn paint_code(&self, language: Option<&str>, text: &str, quote_depth: usize) {
        let raw = text.trim_end_matches(['\n', '\r']);
        let highlighted = highlight_snippet(language, raw, &self.palette);
        let mut lines = split_highlight_lines(&highlighted);
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        let last = lines.len() - 1;
        for (index, line) in lines.iter().enumerate() {
            let mut blocks = self.quote_chain(quote_depth);
            if quote_depth == 0 && self.wide {
                blocks.insert(0, self.width_lock_block());
            }
            let top = if index == 0 { 8.0 } else { 0.0 };
            let bottom = if index == last { 8.0 } else { 0.0 };
            blocks.push(self.code_background_block(quote_depth > 0, top, bottom));
            let para = paragraph(0.0, 0.0, 0.0, 0.0, &blocks, NSLineBreakMode::ByCharWrapping);
            if line_is_empty(line) {
                self.append(
                    "\u{00A0}",
                    Run {
                        font: &self.mono,
                        color: &self.fg,
                        strike: false,
                        link: None,
                        background: None,
                        paragraph: &para,
                    },
                );
            } else {
                for run in line {
                    let color = ns_color(run.color);
                    self.append(
                        &run.text,
                        Run {
                            font: &self.mono,
                            color: &color,
                            strike: false,
                            link: None,
                            background: None,
                            paragraph: &para,
                        },
                    );
                }
            }
            self.newline(&self.mono, &self.fg, &para);
        }
    }

    fn paint_list(
        &self,
        ordered: &bool,
        items: &[paiku_host::markdown_preview::MdItem],
        indent: f64,
        quote_depth: usize,
    ) {
        let after = if quote_depth > 0 { 0.0 } else { 3.0 };
        for (index, item) in items.iter().enumerate() {
            let marker = if let Some(checked) = item.checked {
                if checked {
                    TASK_DONE.to_string()
                } else {
                    TASK_OPEN.to_string()
                }
            } else if *ordered {
                format!("{}. ", index + 1)
            } else {
                BULLET.to_string()
            };
            let marker_w = self.measure(&marker, &self.body).max(14.0);
            let head = indent + marker_w;
            let para = paragraph(
                0.0,
                after,
                indent,
                head,
                &self.flow_blocks(quote_depth),
                NSLineBreakMode::ByWordWrapping,
            );
            let color = if quote_depth > 0 {
                &self.muted
            } else {
                &self.fg
            };
            self.marker(&marker, &para);
            if let Some((first_block, rest)) = item.blocks.split_first() {
                if let MdBlock::Paragraph(inlines) = first_block {
                    self.inlines(inlines, &self.body, color, false, None, &para);
                    self.newline(&self.body, color, &para);
                } else {
                    self.newline(&self.body, color, &para);
                    self.paint_block(first_block, head, quote_depth);
                }
                for block in rest {
                    self.paint_block(block, head, quote_depth);
                }
            } else {
                self.newline(&self.body, color, &para);
            }
        }
    }

    fn paint_table(
        &self,
        header: &[Vec<MdInline>],
        rows: &[Vec<Vec<MdInline>>],
        quote_depth: usize,
    ) {
        let cols = header
            .len()
            .max(rows.iter().map(|r| r.len()).max().unwrap_or(0));
        if cols == 0 {
            return;
        }
        let widths = self.column_widths(header, rows, cols);
        let table = NSTextTable::init(NSTextTable::alloc());
        table.setNumberOfColumns(cols);
        table.setCollapsesBorders(true);
        table.setHidesEmptyCells(false);
        table.setLayoutAlgorithm(NSTextTableLayoutAlgorithm::AutomaticLayoutAlgorithm);
        if quote_depth > 0 {
            // The quote bar goes on the table itself. A plain NSTextBlock
            // must never enclose a table cell: see `cell_paragraph_blocks`.
            let abs = NSTextBlockValueType::AbsoluteValueType;
            table.setWidth_type_forLayer_edge(3.0, abs, NSTextBlockLayer::Border, EDGE_LEFT);
            table.setBorderColor_forEdge(Some(&self.quote_bar), EDGE_LEFT);
            table.setWidth_type_forLayer_edge(
                12.0 * quote_depth as f64,
                abs,
                NSTextBlockLayer::Padding,
                EDGE_LEFT,
            );
        }

        let mut grid: Vec<Vec<Vec<MdInline>>> = Vec::with_capacity(rows.len() + 1);
        grid.push(pad_row(header, cols));
        for row in rows {
            grid.push(pad_row(row, cols));
        }
        let bold = self.bold(&self.body);
        for (row_index, row) in grid.iter().enumerate() {
            let header_row = row_index == 0;
            for col in 0..cols {
                let cell =
                    NSTextTableBlock::initWithTable_startingRow_rowSpan_startingColumn_columnSpan(
                        NSTextTableBlock::alloc(),
                        &table,
                        row_index as isize,
                        1,
                        col as isize,
                        1,
                    );
                cell.setVerticalAlignment(NSTextBlockVerticalAlignment::TopAlignment);
                self.style_cell(&cell, widths[col], header_row);
                let blocks = cell_paragraph_blocks(cell);
                let para = paragraph(0.0, 0.0, 0.0, 0.0, &blocks, NSLineBreakMode::ByWordWrapping);
                let font: &NSFont = if header_row { &bold } else { &self.body };
                let color = if quote_depth > 0 {
                    &self.muted
                } else {
                    &self.fg
                };
                let inlines = row.get(col).map(Vec::as_slice).unwrap_or(&[]);
                if inlines.is_empty() {
                    self.append(
                        "\u{00A0}",
                        Run {
                            font,
                            color,
                            strike: false,
                            link: None,
                            background: None,
                            paragraph: &para,
                        },
                    );
                } else {
                    self.inlines(inlines, font, color, false, None, &para);
                }
                self.newline(font, color, &para);
            }
        }
    }

    fn style_cell(&self, cell: &NSTextTableBlock, width: f64, header: bool) {
        let abs = NSTextBlockValueType::AbsoluteValueType;
        cell.setValue_type_forDimension(width, abs, NSTextBlockDimension::Width);
        cell.setValue_type_forDimension(width, abs, NSTextBlockDimension::MinimumWidth);
        cell.setWidth_type_forLayer(1.0, abs, NSTextBlockLayer::Border);
        cell.setBorderColor(Some(&self.hairline));
        cell.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Margin);
        cell.setWidth_type_forLayer(6.0, abs, NSTextBlockLayer::Padding);
        cell.setBackgroundColor(Some(if header {
            &self.header_bg
        } else {
            &self.cell_bg
        }));
    }

    fn flow_blocks(&self, quote_depth: usize) -> Vec<Retained<NSTextBlock>> {
        let mut blocks = Vec::new();
        if quote_depth == 0 && self.wide {
            blocks.push(self.width_lock_block());
        }
        blocks.extend(self.quote_chain(quote_depth));
        blocks
    }

    fn quote_chain(&self, depth: usize) -> Vec<Retained<NSTextBlock>> {
        (0..depth)
            .map(|level| self.quote_block(level > 0))
            .collect()
    }

    fn quote_block(&self, nested: bool) -> Retained<NSTextBlock> {
        let block = NSTextBlock::new();
        self.set_fill_width(&block, nested);
        let abs = NSTextBlockValueType::AbsoluteValueType;
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Border);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Margin);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Padding);
        block.setWidth_type_forLayer_edge(3.0, abs, NSTextBlockLayer::Border, EDGE_LEFT);
        block.setBorderColor_forEdge(Some(&self.quote_bar), EDGE_LEFT);
        block.setWidth_type_forLayer_edge(12.0, abs, NSTextBlockLayer::Padding, EDGE_LEFT);
        block.setWidth_type_forLayer_edge(4.0, abs, NSTextBlockLayer::Padding, EDGE_RIGHT);
        block.setWidth_type_forLayer_edge(1.0, abs, NSTextBlockLayer::Padding, EDGE_TOP);
        block.setWidth_type_forLayer_edge(1.0, abs, NSTextBlockLayer::Padding, EDGE_BOTTOM);
        block
    }

    fn code_background_block(&self, nested: bool, top: f64, bottom: f64) -> Retained<NSTextBlock> {
        let block = NSTextBlock::new();
        self.set_fill_width(&block, nested);
        let abs = NSTextBlockValueType::AbsoluteValueType;
        block.setBackgroundColor(Some(&self.code_bg));
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Border);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Margin);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Padding);
        block.setWidth_type_forLayer_edge(12.0, abs, NSTextBlockLayer::Padding, EDGE_LEFT);
        block.setWidth_type_forLayer_edge(12.0, abs, NSTextBlockLayer::Padding, EDGE_RIGHT);
        block.setWidth_type_forLayer_edge(top, abs, NSTextBlockLayer::Padding, EDGE_TOP);
        block.setWidth_type_forLayer_edge(bottom, abs, NSTextBlockLayer::Padding, EDGE_BOTTOM);
        block
    }

    fn bottom_rule_block(&self, nested: bool) -> Retained<NSTextBlock> {
        let block = NSTextBlock::new();
        self.set_fill_width(&block, nested);
        let abs = NSTextBlockValueType::AbsoluteValueType;
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Border);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Margin);
        block.setWidth_type_forLayer(0.0, abs, NSTextBlockLayer::Padding);
        block.setWidth_type_forLayer_edge(1.0, abs, NSTextBlockLayer::Border, EDGE_BOTTOM);
        block.setBorderColor_forEdge(Some(&self.hairline), EDGE_BOTTOM);
        block.setWidth_type_forLayer_edge(4.0, abs, NSTextBlockLayer::Padding, EDGE_BOTTOM);
        block
    }

    fn width_lock_block(&self) -> Retained<NSTextBlock> {
        let block = NSTextBlock::new();
        block.setValue_type_forDimension(
            self.preview_width,
            NSTextBlockValueType::AbsoluteValueType,
            NSTextBlockDimension::Width,
        );
        block
    }

    /// `nested` blocks fill their parent. Top-level blocks fill the preview,
    /// and stay at that width when a wide table has stretched the container.
    fn set_fill_width(&self, block: &NSTextBlock, nested: bool) {
        if nested || !self.wide {
            block.setValue_type_forDimension(
                100.0,
                NSTextBlockValueType::PercentageValueType,
                NSTextBlockDimension::Width,
            );
        } else {
            block.setValue_type_forDimension(
                self.preview_width,
                NSTextBlockValueType::AbsoluteValueType,
                NSTextBlockDimension::Width,
            );
        }
    }

    fn widest_table(&self, doc: &MdDoc) -> f64 {
        let mut max = 0.0;
        for block in &doc.blocks {
            self.walk_table_width(block, &mut max);
        }
        max
    }

    fn walk_table_width(&self, block: &MdBlock, max: &mut f64) {
        match block {
            MdBlock::Table { header, rows } => {
                let cols = header
                    .len()
                    .max(rows.iter().map(|r| r.len()).max().unwrap_or(0));
                if cols == 0 {
                    return;
                }
                let widths = self.column_widths(header, rows, cols);
                *max = max.max(self.table_outer_width(&widths));
            }
            MdBlock::Quote(inner) => {
                for block in inner {
                    self.walk_table_width(block, max);
                }
            }
            MdBlock::List { items, .. } => {
                for item in items {
                    for block in &item.blocks {
                        self.walk_table_width(block, max);
                    }
                }
            }
            _ => {}
        }
    }

    fn column_widths(
        &self,
        header: &[Vec<MdInline>],
        rows: &[Vec<Vec<MdInline>>],
        cols: usize,
    ) -> Vec<f64> {
        let bold = self.bold(&self.body);
        let mut widths = vec![72.0_f64; cols];
        for col in 0..cols {
            if let Some(cell) = header.get(col) {
                widths[col] = widths[col].max(self.cell_width(cell, &bold));
            }
            for row in rows {
                if let Some(cell) = row.get(col) {
                    widths[col] = widths[col].max(self.cell_width(cell, &self.body));
                }
            }
        }
        widths
    }

    fn cell_width(&self, inlines: &[MdInline], font: &NSFont) -> f64 {
        let plain = inline_plain(inlines);
        let plain = plain.trim();
        if plain.is_empty() {
            return 72.0;
        }
        let full = self.measure(plain, font) + 28.0;
        let longest = plain
            .split_whitespace()
            .map(|word| self.measure(word, font) + 28.0)
            .fold(48.0_f64, f64::max);
        // Wrap prose. A long token keeps its width so the cell is not clipped.
        full.min(260.0).max(longest).max(72.0)
    }

    fn table_outer_width(&self, widths: &[f64]) -> f64 {
        widths.iter().sum::<f64>() + widths.len() as f64 * 8.0 + 16.0
    }

    fn measure(&self, text: &str, font: &NSFont) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        let ns = NSString::from_str(text);
        let font_key = unsafe { NSFontAttributeName };
        let font_obj: &AnyObject = unsafe { &*(font as *const NSFont as *const AnyObject) };
        let attrs = NSDictionary::from_slices(&[font_key], &[font_obj]);
        let size = unsafe { ns.sizeWithAttributes(Some(&attrs)) };
        size.width.max(0.0)
    }

    fn heading(&self, level: u8, quoted: bool) -> (&NSFont, &NSColor) {
        let color = if quoted || level >= 6 {
            &self.muted
        } else {
            &self.fg
        };
        let font = match level {
            1 => &self.h1,
            2 => &self.h2,
            3 => &self.h3,
            4 => &self.h4,
            5 => &self.h5,
            _ => &self.h6,
        };
        (font, color)
    }

    fn marker(&self, text: &str, para: &NSMutableParagraphStyle) {
        self.append(
            text,
            Run {
                font: &self.body,
                color: &self.muted,
                strike: false,
                link: None,
                background: None,
                paragraph: para,
            },
        );
    }

    fn newline(&self, font: &NSFont, color: &NSColor, para: &NSMutableParagraphStyle) {
        self.append(
            "\n",
            Run {
                font,
                color,
                strike: false,
                link: None,
                background: None,
                paragraph: para,
            },
        );
    }

    fn bold(&self, font: &NSFont) -> Retained<NSFont> {
        crate::ui::fonts::bold_variant(font)
    }

    fn italic(&self, font: &NSFont) -> Retained<NSFont> {
        NSFontManager::sharedFontManager(self.mtm)
            .convertFont_toHaveTrait(font, NSFontTraitMask::ItalicFontMask)
    }

    fn inlines(
        &self,
        inlines: &[MdInline],
        font: &NSFont,
        color: &NSColor,
        strike: bool,
        link: Option<&NSURL>,
        para: &NSMutableParagraphStyle,
    ) {
        for inline in inlines {
            match inline {
                MdInline::Text(text) => self.append(
                    text,
                    Run {
                        font,
                        color,
                        strike,
                        link,
                        background: None,
                        paragraph: para,
                    },
                ),
                MdInline::Code(text) => self.append(
                    text,
                    Run {
                        font: &self.mono,
                        color: &self.code_fg,
                        strike,
                        link,
                        background: Some(&self.code_bg),
                        paragraph: para,
                    },
                ),
                MdInline::Emphasis(inner) => {
                    let italic = self.italic(font);
                    self.inlines(inner, &italic, color, strike, link, para);
                }
                MdInline::Strong(inner) => {
                    let bold = self.bold(font);
                    self.inlines(inner, &bold, color, strike, link, para);
                }
                MdInline::Strike(inner) => self.inlines(inner, font, color, true, link, para),
                MdInline::Link { url, children } => {
                    if let Some(http) = openable_http_url(url) {
                        if let Some(nsurl) = NSURL::URLWithString(&NSString::from_str(http)) {
                            self.inlines(children, font, &self.link, strike, Some(&nsurl), para);
                        } else {
                            self.inlines(children, font, color, strike, link, para);
                        }
                    } else {
                        self.inlines(children, font, color, strike, link, para);
                    }
                }
                MdInline::Image { alt, source } => self.image(alt, source, para),
            }
        }
    }

    fn image(&self, alt: &str, source: &ImageSource, para: &NSMutableParagraphStyle) {
        let fallback = if alt.is_empty() { "Image" } else { alt };
        let ImageSource::Local(path) = source else {
            self.append(
                fallback,
                Run {
                    font: &self.body,
                    color: &self.muted,
                    strike: false,
                    link: None,
                    background: None,
                    paragraph: para,
                },
            );
            return;
        };
        let Some(file) = resolve_local_image(&self.markdown_file, path) else {
            self.append(
                fallback,
                Run {
                    font: &self.body,
                    color: &self.muted,
                    strike: false,
                    link: None,
                    background: None,
                    paragraph: para,
                },
            );
            return;
        };
        let Some(image) = NSImage::initWithContentsOfFile(
            NSImage::alloc(),
            &NSString::from_str(&file.to_string_lossy()),
        ) else {
            self.append(
                fallback,
                Run {
                    font: &self.body,
                    color: &self.muted,
                    strike: false,
                    link: None,
                    background: None,
                    paragraph: para,
                },
            );
            return;
        };
        let size = image.size();
        if size.width > self.max_image_w && size.width > 0.0 {
            let scale = self.max_image_w / size.width;
            image.setSize(objc2_foundation::NSSize::new(
                size.width * scale,
                size.height * scale,
            ));
        }
        let attachment = NSTextAttachment::new();
        attachment.setImage(Some(&image));
        let piece = NSAttributedString::attributedStringWithAttachment(&attachment);
        let start = self.storage.length();
        self.storage.appendAttributedString(&piece);
        let end = self.storage.length();
        if end > start {
            unsafe {
                self.storage.addAttribute_value_range(
                    NSParagraphStyleAttributeName,
                    para,
                    NSRange::new(start, end - start),
                );
            }
        }
    }

    fn append(&self, text: &str, run: Run<'_>) {
        if text.is_empty() {
            return;
        }
        let piece = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &NSString::from_str(text),
        );
        let len = piece.length();
        if len == 0 {
            return;
        }
        let range = NSRange::new(0, len);
        unsafe {
            piece.addAttribute_value_range(NSFontAttributeName, run.font, range);
            piece.addAttribute_value_range(NSForegroundColorAttributeName, run.color, range);
            if run.strike {
                piece.addAttribute_value_range(
                    NSStrikethroughStyleAttributeName,
                    &NSNumber::numberWithInteger(1),
                    range,
                );
            }
            if let Some(url) = run.link {
                piece.addAttribute_value_range(NSLinkAttributeName, url, range);
                piece.addAttribute_value_range(
                    NSUnderlineStyleAttributeName,
                    &NSNumber::numberWithInteger(1),
                    range,
                );
            }
            if let Some(bg) = run.background {
                piece.addAttribute_value_range(NSBackgroundColorAttributeName, bg, range);
            }
        }
        // A paragraph style on a run that does not end the paragraph makes
        // AppKit insert a newline at the next font or background change.
        // Set the style once, on the whole paragraph, when its newline arrives.
        let start_len = self.storage.length();
        self.storage.appendAttributedString(&piece);
        if text.contains('\n') {
            let origin = paragraph_origin(&self.storage, start_len);
            let end = self.storage.length();
            if end > origin {
                unsafe {
                    self.storage.addAttribute_value_range(
                        NSParagraphStyleAttributeName,
                        run.paragraph,
                        NSRange::new(origin, end - origin),
                    );
                }
            }
        }
    }
}

/// UTF-16 index of the paragraph that contains `before` (the length before a new piece).
fn paragraph_origin(storage: &NSMutableAttributedString, before: usize) -> usize {
    if before == 0 {
        return 0;
    }
    let utf16: Vec<u16> = storage.string().to_string().encode_utf16().collect();
    let mut i = before.min(utf16.len());
    while i > 0 {
        i -= 1;
        if utf16[i] == u16::from(b'\n') {
            return i + 1;
        }
    }
    0
}

/// `textBlocks` for a table cell paragraph: the cell alone.
///
/// AppKit's `NSTextTable` drawing sends `-table` to every block that encloses
/// a cell, so a plain `NSTextBlock` (width lock, quote bar) in front of the
/// cell crashes on draw with `-[NSTextBlock table]: unrecognized selector`.
/// Quote styling lives on the `NSTextTable`; a wide table needs no width lock
/// because its cells have absolute widths.
fn cell_paragraph_blocks(cell: Retained<NSTextTableBlock>) -> Vec<Retained<NSTextBlock>> {
    vec![cell.into_super()]
}

fn pad_row(row: &[Vec<MdInline>], cols: usize) -> Vec<Vec<MdInline>> {
    let mut out = Vec::with_capacity(cols);
    for col in 0..cols {
        out.push(row.get(col).cloned().unwrap_or_default());
    }
    out
}

fn split_highlight_lines(runs: &[TextRun]) -> Vec<Vec<TextRun>> {
    let mut lines: Vec<Vec<TextRun>> = vec![Vec::new()];
    for run in runs {
        let mut rest = run.text.as_str();
        while let Some(index) = rest.find('\n') {
            let (head, tail) = rest.split_at(index);
            if !head.is_empty() {
                lines.last_mut().unwrap().push(TextRun {
                    text: head.to_string(),
                    color: run.color,
                });
            }
            lines.push(Vec::new());
            rest = &tail[1..];
        }
        if !rest.is_empty() {
            lines.last_mut().unwrap().push(TextRun {
                text: rest.to_string(),
                color: run.color,
            });
        }
    }
    if lines.last().is_some_and(|line| line.is_empty()) && lines.len() > 1 {
        lines.pop();
    }
    lines
}

fn line_is_empty(line: &[TextRun]) -> bool {
    line.iter().all(|run| run.text.is_empty())
}

fn paragraph(
    before: f64,
    after: f64,
    first: f64,
    head: f64,
    blocks: &[Retained<NSTextBlock>],
    wrap: NSLineBreakMode,
) -> Retained<NSMutableParagraphStyle> {
    let style = NSMutableParagraphStyle::new();
    style.setParagraphSpacingBefore(before);
    style.setParagraphSpacing(after);
    style.setFirstLineHeadIndent(first);
    style.setHeadIndent(head);
    style.setLineBreakMode(wrap);
    if !blocks.is_empty() {
        let refs: Vec<&NSTextBlock> = blocks.iter().map(|block| block.as_ref()).collect();
        style.setTextBlocks(&NSArray::from_slice(&refs));
    }
    style
}

fn inline_plain(inlines: &[MdInline]) -> String {
    let mut out = String::new();
    push_plain(&mut out, inlines);
    out.replace('\n', " ")
}

fn push_plain(out: &mut String, inlines: &[MdInline]) {
    for inline in inlines {
        match inline {
            MdInline::Text(text) | MdInline::Code(text) => out.push_str(text),
            MdInline::Emphasis(inner)
            | MdInline::Strong(inner)
            | MdInline::Strike(inner)
            | MdInline::Link {
                children: inner, ..
            } => push_plain(out, inner),
            MdInline::Image { alt, .. } => out.push_str(alt),
        }
    }
}

fn mix(bg: Rgb8, fg: Rgb8, fg_parts: u16, den: u16) -> Rgb8 {
    let ch = |b: u8, f: u8| ((b as u16 * (den - fg_parts) + f as u16 * fg_parts) / den) as u8;
    Rgb8::new(ch(bg.r, fg.r), ch(bg.g, fg.g), ch(bg.b, fg.b))
}

fn code_tint(bg: Rgb8, dark: bool) -> Rgb8 {
    let shift: i16 = if dark { 18 } else { -14 };
    let ch = |v: u8| (v as i16 + shift).clamp(0, 255) as u8;
    Rgb8::new(ch(bg.r), ch(bg.g), ch(bg.b))
}

fn apply_markdown_storage(
    tv: &NSTextView,
    attr: &NSMutableAttributedString,
    viewport: f64,
    layout_width: f64,
) {
    install_markdown_link_clicks(tv);
    let wide = layout_width > viewport + 4.0;
    unsafe {
        let _: () = msg_send![tv, setRichText: true];
        let _: () = msg_send![tv, setUsesFontPanel: false];
        let _: () = msg_send![tv, setEditable: false];
        let _: () = msg_send![tv, setSelectable: true];
        let _: () = msg_send![tv, setVerticallyResizable: true];
        let scroll: Option<Retained<objc2_app_kit::NSScrollView>> =
            msg_send![tv, enclosingScrollView];
        let container: Option<&AnyObject> = msg_send![tv, textContainer];
        if wide {
            let _: () = msg_send![tv, setHorizontallyResizable: true];
            // Height-sizable only, so the scroll view does not squeeze the table
            // back to the clip width. 16 = NSViewHeightSizable.
            let _: () = msg_send![tv, setAutoresizingMask: 16u64];
            let _: () =
                msg_send![tv, setMaxSize: objc2_foundation::NSSize::new(f64::MAX, f64::MAX)];
            let _: () = msg_send![tv, setMinSize: objc2_foundation::NSSize::new(layout_width, 0.0)];
            let h = tv.frame().size.height.max(40.0);
            let _: () = msg_send![
                tv,
                setFrameSize: objc2_foundation::NSSize::new(layout_width, h)
            ];
            if let Some(scroll) = scroll.as_ref() {
                scroll.setHasHorizontalScroller(true);
                scroll.setAutohidesScrollers(true);
            }
            if let Some(container) = container {
                let _: () = msg_send![container, setWidthTracksTextView: false];
                let _: () = msg_send![
                    container,
                    setContainerSize: objc2_foundation::NSSize::new(layout_width, f64::MAX)
                ];
            }
        } else {
            let _: () = msg_send![tv, setHorizontallyResizable: false];
            let _: () = msg_send![tv, setAutoresizingMask: 18u64];
            if let Some(scroll) = scroll.as_ref() {
                let viewport_size: objc2_foundation::NSSize = msg_send![&**scroll, contentSize];
                if viewport_size.width > 0.0 {
                    let h = tv.frame().size.height;
                    let _: () = msg_send![
                        tv,
                        setFrameSize: objc2_foundation::NSSize::new(viewport_size.width, h)
                    ];
                }
            }
            if let Some(container) = container {
                let _: () = msg_send![container, setWidthTracksTextView: true];
                let w = tv.frame().size.width.max(viewport);
                let _: () = msg_send![
                    container,
                    setContainerSize: objc2_foundation::NSSize::new(w, f64::MAX)
                ];
            }
        }
        if let Some(storage) = tv.textStorage() {
            storage.setAttributedString(attr);
        } else {
            tv.setString(&attr.string());
        }
    }
}

struct MarkdownLinkIvars {
    _pad: std::cell::Cell<u8>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PaikuMarkdownLinkDelegate"]
    #[ivars = MarkdownLinkIvars]
    struct MarkdownLinkDelegate;

    unsafe impl NSObjectProtocol for MarkdownLinkDelegate {}

    unsafe impl NSTextDelegate for MarkdownLinkDelegate {}

    unsafe impl NSTextViewDelegate for MarkdownLinkDelegate {
        /// A read-only `NSTextView` does not follow `NSLink` clicks on its own.
        #[unsafe(method(textView:clickedOnLink:atIndex:))]
        fn clicked_on_link(
            &self,
            _text_view: &NSTextView,
            link: &AnyObject,
            _char_index: NSUInteger,
        ) -> Bool {
            let Some(url) = markdown_link_target(link) else {
                return false.into();
            };
            let Some(http) = openable_http_url(&url) else {
                return false.into();
            };
            let _ = crate::updater::open_url(http);
            true.into()
        }
    }
);

fn markdown_link_target(link: &AnyObject) -> Option<String> {
    if let Some(url) = link.downcast_ref::<NSURL>() {
        return url.absoluteString().map(|s| s.to_string());
    }
    link.downcast_ref::<NSString>().map(|s| s.to_string())
}

/// The text view does not retain its delegate, so this object is leaked once.
fn install_markdown_link_clicks(tv: &NSTextView) {
    use std::sync::atomic::{AtomicPtr, Ordering};
    static SLOT: AtomicPtr<MarkdownLinkDelegate> = AtomicPtr::new(std::ptr::null_mut());
    let existing = SLOT.load(Ordering::Acquire);
    let delegate = if existing.is_null() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let created = MarkdownLinkDelegate::alloc(mtm).set_ivars(MarkdownLinkIvars {
            _pad: std::cell::Cell::new(0),
        });
        let created: Retained<MarkdownLinkDelegate> = unsafe { msg_send![super(created), init] };
        let raw = Retained::as_ptr(&created);
        std::mem::forget(created);
        SLOT.store(raw as *mut MarkdownLinkDelegate, Ordering::Release);
        unsafe { &*raw }
    } else {
        unsafe { &*existing }
    };
    let proto = ProtocolObject::<dyn NSTextViewDelegate>::from_ref(delegate);
    tv.setDelegate(Some(&proto));
}
