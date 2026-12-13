//! Pure layout for session and preview tab strips.
//!
//! Tabs keep their minimum width. When they do not fit, the strip scrolls
//! and the session `+` stays outside the scroller.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabCloseCmd {
    Close,
    CloseOthers,
    CloseRight,
    CloseLeft,
    CloseAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabMenuFlags {
    pub close: bool,
    pub close_others: bool,
    pub close_right: bool,
    pub close_left: bool,
    pub close_all: bool,
}

/// Path actions on a preview file tab, above the close items. Session tabs omit these.
pub fn preview_path_menu_titles() -> &'static [&'static str] {
    &[
        "Copy Path",
        "Copy Relative Path",
        "Add to Terminal",
        "Reveal in Finder",
    ]
}

/// Close commands shared by session tabs and preview file tabs.
pub fn tab_close_menu_titles() -> &'static [&'static str] {
    &[
        "Close",
        "Close Others",
        "Close Tabs to the Right",
        "Close Tabs to the Left",
        "Close All",
    ]
}

/// Items that would close nothing are disabled.
pub fn tab_menu_flags(count: usize, index: usize) -> TabMenuFlags {
    if count == 0 || index >= count {
        return TabMenuFlags {
            close: false,
            close_others: false,
            close_right: false,
            close_left: false,
            close_all: false,
        };
    }
    TabMenuFlags {
        close: true,
        close_others: count > 1,
        close_right: index + 1 < count,
        close_left: index > 0,
        close_all: true,
    }
}

/// Indices removed by a menu command. `CloseAll` includes every tab; the
/// session strip recreates one default terminal after the last close.
pub fn close_indices(count: usize, index: usize, cmd: TabCloseCmd) -> Vec<usize> {
    if count == 0 || index >= count {
        return Vec::new();
    }
    match cmd {
        TabCloseCmd::Close => vec![index],
        TabCloseCmd::CloseOthers => (0..count).filter(|i| *i != index).collect(),
        TabCloseCmd::CloseRight => ((index + 1)..count).collect(),
        TabCloseCmd::CloseLeft => (0..index).collect(),
        TabCloseCmd::CloseAll => (0..count).collect(),
    }
}

/// Session strip after a close command. An empty result becomes one new tab.
pub fn session_ids_after_close(ids: &[String], index: usize, cmd: TabCloseCmd) -> Vec<String> {
    let drop = close_indices(ids.len(), index, cmd);
    let kept: Vec<String> = ids
        .iter()
        .enumerate()
        .filter(|(i, _)| !drop.contains(i))
        .map(|(_, id)| id.clone())
        .collect();
    if kept.is_empty() {
        vec!["<new-default>".into()]
    } else {
        kept
    }
}

/// Preview strip after a close command. Close All may leave no preview.
pub fn preview_ids_after_close(ids: &[String], index: usize, cmd: TabCloseCmd) -> Vec<String> {
    let drop = close_indices(ids.len(), index, cmd);
    ids.iter()
        .enumerate()
        .filter(|(i, _)| !drop.contains(i))
        .map(|(_, id)| id.clone())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabFrame {
    pub x: f64,
    pub w: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripLayout {
    pub scroll_x: f64,
    pub scroll_w: f64,
    pub plus_x: Option<f64>,
    pub plus_w: f64,
    pub content_w: f64,
    pub overflows: bool,
    pub scroll_offset: f64,
    pub frames: Vec<TabFrame>,
}

/// Title width clamp used by the session strip (about 92–188pt, plus badge growth).
pub fn session_tab_width(title_chars: usize, badge_w: f64) -> f64 {
    let base = (title_chars as f64 * 7.5 + 44.0).clamp(92.0, 188.0);
    if badge_w > 0.0 {
        base + 2.0 * (badge_w + 4.0)
    } else {
        base
    }
}

pub const PREVIEW_TAB_W: f64 = 128.0;
pub const PLUS_W: f64 = 28.0;

/// Vertical box of a folder tab inside the strip.
/// The tab sits on the bottom; 4pt stays clear above the rounded top.
pub fn folder_tab_box(bar_h: f64) -> (f64, f64) {
    let bar_h = bar_h.max(0.0);
    let h = (bar_h - 4.0).clamp(24.0, bar_h.max(24.0));
    (0.0, h)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlusGlyph {
    pub cx: f64,
    pub cy: f64,
    /// Half-length of each stroke. The drawn span is `2 * arm`.
    pub arm: f64,
    pub weight: f64,
}

/// Plus stroke centered in the new-tab control. The span stays near the 14pt
/// close mark and inside the control.
pub fn plus_glyph(width: f64, height: f64) -> PlusGlyph {
    let arm = 5.5_f64.min(width * 0.28).min(height * 0.28).max(3.0);
    PlusGlyph {
        cx: width * 0.5,
        cy: height * 0.5,
        arm,
        weight: 1.35,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlusHoverChip {
    pub x: f64,
    pub y: f64,
    pub side: f64,
    pub radius: f64,
}

/// Hover affordance: a rounded square centered on the tab box.
/// Radius stays under half the side, so it is not a circle.
pub fn plus_hover_chip(width: f64, height: f64) -> PlusHoverChip {
    let side = 22.0_f64.min(width - 4.0).min(height - 4.0).max(16.0);
    PlusHoverChip {
        x: (width - side) * 0.5,
        y: (height - side) * 0.5,
        side,
        radius: 6.0_f64.min(side * 0.3),
    }
}

/// `kCALayerMinXMinYCorner | kCALayerMaxXMinYCorner`.
/// Visual top when the layer's `geometryFlipped` is true.
pub const TAB_CORNERS_MIN_Y: u64 = (1 << 0) | (1 << 1);
/// `kCALayerMinXMaxYCorner | kCALayerMaxXMaxYCorner`.
/// Visual top when the layer is not flipped.
pub const TAB_CORNERS_MAX_Y: u64 = (1 << 2) | (1 << 3);

/// Corners that are the visual top. A flipped layer's min-Y edge is the top.
pub fn folder_tab_masked_corners(layer_flipped: bool) -> u64 {
    if layer_flipped {
        TAB_CORNERS_MIN_Y
    } else {
        TAB_CORNERS_MAX_Y
    }
}

/// Y of the join cover in the view's coordinates: the visual bottom.
pub fn folder_tab_join_y(view_flipped: bool, height: f64, cover: f64) -> f64 {
    if view_flipped {
        (height - cover).max(0.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyColumns {
    pub tree_x: f64,
    pub tree_w: f64,
    pub editor_x: f64,
    pub editor_w: f64,
    pub term_x: f64,
    pub term_w: f64,
}

/// Explorer, editor, and terminal share edges. There is no gutter between them.
pub fn flush_body_columns(width: f64, tree_w: f64, editor_w: f64) -> BodyColumns {
    let width = width.max(0.0);
    let tree_w = tree_w.clamp(0.0, width);
    let editor_w = editor_w.clamp(0.0, (width - tree_w).max(0.0));
    let term_x = tree_w + editor_w;
    BodyColumns {
        tree_x: 0.0,
        tree_w,
        editor_x: tree_w,
        editor_w,
        term_x,
        term_w: (width - term_x).max(0.0),
    }
}

/// Window content split: mode header on top, terminal root directly under it.
/// The two rows share an edge and no interior y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentStack {
    pub nav_y: f64,
    pub nav_h: f64,
    pub body_y: f64,
    pub body_h: f64,
}

pub fn content_stack(content_h: f64, nav_h: f64) -> ContentStack {
    let content_h = content_h.max(0.0);
    let nav_h = nav_h.clamp(0.0, content_h);
    let body_h = content_h - nav_h;
    ContentStack {
        nav_y: body_h,
        nav_h,
        body_y: 0.0,
        body_h,
    }
}

/// Terminal root split: session strip on top, one body row under it.
/// Explorer header, preview tabs, and the terminal grid share `column_header_y`
/// as their top. Strip height is `tab_h` — a scroller does not add a row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalRows {
    pub session_y: f64,
    pub session_h: f64,
    pub body_y: f64,
    pub body_h: f64,
    pub column_header_y: f64,
    pub column_header_h: f64,
}

/// Y of the 1pt rule under the session strip. It sits on the body side of
/// the shared edge, so the folder tabs stay intact and the line still touches them.
pub fn session_body_rule_y(session_y: f64) -> f64 {
    (session_y - 1.0).max(0.0)
}

/// Y of an item centered in a row. `row_y` is the row's bottom in AppKit coordinates.
pub fn centered_in_row(row_y: f64, row_h: f64, item_h: f64) -> f64 {
    let item_h = item_h.min(row_h).max(0.0);
    row_y + ((row_h - item_h) * 0.5).max(0.0)
}

/// Inactive folder tabs sit 2pt above the strip bottom so the 1pt rule stays
/// visible. The selected tab stays on that edge and opens through the rule.
pub fn folder_tab_frame(origin_y: f64, height: f64, selected: bool) -> (f64, f64) {
    if selected {
        (origin_y, height)
    } else {
        let lift = 2.0_f64.min(height * 0.25);
        (origin_y + lift, (height - lift).max(16.0))
    }
}

pub fn terminal_rows(root_h: f64, tab_h: f64) -> TerminalRows {
    let root_h = root_h.max(0.0);
    let tab_h = tab_h.clamp(0.0, root_h);
    let body_h = root_h - tab_h;
    let column_header_h = tab_h.min(body_h);
    TerminalRows {
        session_y: body_h,
        session_h: tab_h,
        body_y: 0.0,
        body_h,
        column_header_y: body_h - column_header_h,
        column_header_h,
    }
}

/// Lay out a horizontal tab strip.
///
/// `plus_w` is `Some` for the session strip (`+` is not inside the scroller).
/// When the tabs fit, `+` sits just after the last tab. When they overflow,
/// `+` is pinned to the trailing edge and `scroll_offset` brings `active` fully into view.
pub fn layout_strip(
    bar_w: f64,
    tab_widths: &[f64],
    gap: f64,
    pad: f64,
    plus_w: Option<f64>,
    active: Option<usize>,
) -> StripLayout {
    let plus = plus_w.unwrap_or(0.0);
    let plus_gap = if plus_w.is_some() { 6.0 } else { 0.0 };
    let n = tab_widths.len();
    let tabs_w = if n == 0 {
        0.0
    } else {
        tab_widths.iter().sum::<f64>() + gap * (n.saturating_sub(1) as f64)
    };
    let available = (bar_w - pad * 2.0 - plus - plus_gap).max(0.0);
    let overflows = tabs_w > available + 0.5 && n > 0;
    let scroll_w = if overflows {
        available
    } else {
        tabs_w
    };
    let scroll_x = pad;
    let plus_x = plus_w.map(|_| {
        if overflows {
            (bar_w - pad - plus).max(scroll_x)
        } else {
            scroll_x + scroll_w + plus_gap
        }
    });
    let mut x = 0.0;
    let mut frames = Vec::with_capacity(n);
    for w in tab_widths {
        frames.push(TabFrame { x, w: *w });
        x += *w + gap;
    }
    let content_w = tabs_w.max(scroll_w);
    let max_offset = (content_w - scroll_w).max(0.0);
    let mut scroll_offset = 0.0;
    if overflows {
        if let Some(i) = active {
            if let Some(frame) = frames.get(i) {
                if frame.x < scroll_offset {
                    scroll_offset = frame.x;
                } else if frame.x + frame.w > scroll_offset + scroll_w {
                    scroll_offset = frame.x + frame.w - scroll_w;
                }
                scroll_offset = scroll_offset.clamp(0.0, max_offset);
            }
        }
    }
    StripLayout {
        scroll_x,
        scroll_w,
        plus_x,
        plus_w: plus,
        content_w,
        overflows,
        scroll_offset,
        frames,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("t{i}")).collect()
    }

    #[test]
    fn preview_tab_menu_adds_path_actions_above_close() {
        let path = preview_path_menu_titles();
        let close = tab_close_menu_titles();
        assert_eq!(
            path,
            &[
                "Copy Path",
                "Copy Relative Path",
                "Add to Terminal",
                "Reveal in Finder",
            ]
        );
        assert!(close.starts_with(&["Close"]));
        assert!(!close.iter().any(|t| path.contains(t)));
        let session: Vec<&str> = close.to_vec();
        assert!(!session.iter().any(|t| {
            matches!(
                *t,
                "Copy Path" | "Copy Relative Path" | "Add to Terminal" | "Reveal in Finder"
            )
        }));
    }

    #[test]
    fn menu_flags_disable_impossible_items() {
        let one = tab_menu_flags(1, 0);
        assert!(one.close && one.close_all);
        assert!(!one.close_others && !one.close_right && !one.close_left);

        let mid = tab_menu_flags(3, 1);
        assert!(mid.close && mid.close_others && mid.close_right && mid.close_left && mid.close_all);

        let first = tab_menu_flags(3, 0);
        assert!(!first.close_left && first.close_right);
        let last = tab_menu_flags(3, 2);
        assert!(last.close_left && !last.close_right);
    }

    #[test]
    fn session_close_all_leaves_one_new_tab() {
        let kept = session_ids_after_close(&ids(4), 1, TabCloseCmd::CloseAll);
        assert_eq!(kept, vec!["<new-default>".to_string()]);
        let one = session_ids_after_close(&ids(1), 0, TabCloseCmd::Close);
        assert_eq!(one, vec!["<new-default>".to_string()]);
    }

    #[test]
    fn close_others_keeps_target_and_sides_are_one_sided() {
        let ids = ids(4);
        assert_eq!(
            session_ids_after_close(&ids, 1, TabCloseCmd::CloseOthers),
            vec!["t1".to_string()]
        );
        assert_eq!(
            session_ids_after_close(&ids, 1, TabCloseCmd::CloseRight),
            vec!["t0".to_string(), "t1".to_string()]
        );
        assert_eq!(
            session_ids_after_close(&ids, 1, TabCloseCmd::CloseLeft),
            vec!["t1".to_string(), "t2".to_string(), "t3".to_string()]
        );
    }

    #[test]
    fn preview_close_all_leaves_nothing() {
        let left = preview_ids_after_close(&ids(3), 2, TabCloseCmd::CloseAll);
        assert!(left.is_empty());
        assert_eq!(
            preview_ids_after_close(&ids(3), 1, TabCloseCmd::CloseOthers),
            vec!["t1".to_string()]
        );
    }

    #[test]
    fn plus_shares_the_folder_tab_box_and_is_not_a_circle() {
        let (tab_y, tab_h) = folder_tab_box(30.0);
        assert!((tab_y - 0.0).abs() < 0.01);
        assert!((tab_h - 26.0).abs() < 0.01);
        let glyph = plus_glyph(PLUS_W, tab_h);
        assert!((glyph.cx - PLUS_W * 0.5).abs() < 0.01);
        assert!((glyph.cy - tab_h * 0.5).abs() < 0.01);
        // A 28pt circle centered in the 30pt strip would sit at y = 15.
        let circle_center = (30.0 - PLUS_W) * 0.5 + PLUS_W * 0.5;
        assert!((tab_y + glyph.cy - circle_center).abs() > 1.0);
        let chip = plus_hover_chip(PLUS_W, tab_h);
        assert!(chip.radius < chip.side * 0.5);
        assert!((chip.x + chip.side * 0.5 - PLUS_W * 0.5).abs() < 0.01);
        assert!((chip.y + chip.side * 0.5 - tab_h * 0.5).abs() < 0.01);
    }

    #[test]
    fn fitting_strip_does_not_scroll_and_plus_follows_last_tab() {
        let widths = vec![92.0, 100.0, 92.0];
        let layout = layout_strip(800.0, &widths, 4.0, 8.0, Some(PLUS_W), Some(0));
        assert!(!layout.overflows);
        assert_eq!(layout.scroll_offset, 0.0);
        assert_eq!(layout.frames[0].w, 92.0);
        let plus = layout.plus_x.unwrap();
        assert!((plus - (layout.scroll_x + layout.content_w + 6.0)).abs() < 0.01);
        assert!(plus + PLUS_W < 800.0);
    }

    #[test]
    fn overflow_pins_plus_and_scrolls_active_into_view() {
        let widths = vec![92.0; 12];
        let layout = layout_strip(400.0, &widths, 4.0, 8.0, Some(PLUS_W), Some(11));
        assert!(layout.overflows);
        assert!(layout.frames.iter().all(|f| (f.w - 92.0).abs() < 0.01));
        let plus = layout.plus_x.unwrap();
        assert!((plus - (400.0 - 8.0 - PLUS_W)).abs() < 0.01);
        assert!(layout.scroll_x + layout.scroll_w <= plus - 4.0);
        let last = layout.frames[11];
        let view_end = layout.scroll_offset + layout.scroll_w;
        assert!(last.x + 0.5 >= layout.scroll_offset);
        assert!(last.x + last.w <= view_end + 0.5);
        let first = layout_strip(400.0, &widths, 4.0, 8.0, Some(PLUS_W), Some(0));
        assert!(first.scroll_offset < 1.0);
    }

    #[test]
    fn preview_strip_has_no_plus_and_clips_when_narrow() {
        let widths = vec![PREVIEW_TAB_W; 6];
        let layout = layout_strip(200.0, &widths, 4.0, 6.0, None, Some(5));
        assert!(layout.plus_x.is_none());
        assert!(layout.overflows);
        assert!(layout.frames.iter().all(|f| (f.w - PREVIEW_TAB_W).abs() < 0.01));
        let last = layout.frames[5];
        assert!(last.x + last.w <= layout.scroll_offset + layout.scroll_w + 0.5);
        let wide = layout_strip(900.0, &widths, 4.0, 6.0, None, Some(0));
        assert!(!wide.overflows);
        assert_eq!(wide.scroll_offset, 0.0);
    }

    #[test]
    fn session_tab_width_respects_floor() {
        assert!((session_tab_width(1, 0.0) - 92.0).abs() < 0.01);
        assert!((session_tab_width(80, 0.0) - 188.0).abs() < 0.01);
        assert!(session_tab_width(4, 20.0) > 92.0);
    }

    #[test]
    fn folder_tab_corners_follow_the_layer_flip() {
        assert_eq!(folder_tab_masked_corners(false), TAB_CORNERS_MAX_Y);
        assert_eq!(folder_tab_masked_corners(true), TAB_CORNERS_MIN_Y);
        assert_ne!(TAB_CORNERS_MIN_Y, TAB_CORNERS_MAX_Y);
    }

    #[test]
    fn folder_tab_join_sits_on_the_visual_bottom() {
        assert!((folder_tab_join_y(false, 30.0, 2.0) - 0.0).abs() < 0.01);
        assert!((folder_tab_join_y(true, 30.0, 2.0) - 28.0).abs() < 0.01);
    }

    #[test]
    fn body_columns_share_edges_with_no_gutter() {
        let cols = flush_body_columns(1000.0, 240.0, 300.0);
        assert!((cols.tree_x).abs() < 0.01);
        assert!((cols.editor_x - cols.tree_w).abs() < 0.01);
        assert!((cols.term_x - (cols.tree_w + cols.editor_w)).abs() < 0.01);
        assert!((cols.tree_w + cols.editor_w + cols.term_w - 1000.0).abs() < 0.01);
        let no_editor = flush_body_columns(1000.0, 240.0, 0.0);
        assert!(no_editor.editor_w.abs() < 0.01);
        assert!((no_editor.term_x - 240.0).abs() < 0.01);
        assert!((no_editor.term_w - 760.0).abs() < 0.01);
    }

    #[test]
    fn chrome_rows_stack_without_shared_y_or_scroller_growth() {
        let content = content_stack(800.0, 36.0);
        assert!((content.nav_y - 764.0).abs() < 0.01);
        assert!((content.nav_h - 36.0).abs() < 0.01);
        assert!((content.body_h - 764.0).abs() < 0.01);
        assert!(content.body_y + content.body_h <= content.nav_y + 0.01);
        assert!(content.nav_y + content.nav_h <= 800.0 + 0.01);

        let rows = terminal_rows(content.body_h, 30.0);
        assert!((rows.session_h - 30.0).abs() < 0.01, "scroller must not grow the strip");
        assert!((rows.session_y + rows.session_h - content.body_h).abs() < 0.01);
        assert!((rows.body_y + rows.body_h - rows.session_y).abs() < 0.01);
        assert!(rows.column_header_y + rows.column_header_h <= rows.session_y + 0.01);
        assert!((rows.column_header_y + rows.column_header_h - rows.body_h).abs() < 0.01);
        assert!((rows.column_header_h - 30.0).abs() < 0.01);
        let rule_y = session_body_rule_y(rows.session_y);
        assert!((rule_y + 1.0 - rows.session_y).abs() < 0.01);
        assert!(rule_y + 1.0 <= rows.body_y + rows.body_h + 0.01);
        assert!(rule_y >= rows.body_y);
        let (idle_y, idle_h) = folder_tab_frame(0.0, 32.0, false);
        assert!(idle_y >= 2.0, "inactive tabs clear the 1pt rule");
        assert!(idle_y + idle_h <= 32.0 + 0.01);
        let (active_y, active_h) = folder_tab_frame(0.0, 32.0, true);
        assert!((active_y - 0.0).abs() < 0.01);
        assert!(active_h > idle_h);
        assert!((centered_in_row(10.0, 30.0, 16.0) - 17.0).abs() < 0.01);
    }
}
