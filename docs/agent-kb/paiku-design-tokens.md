# Paiku design tokens (native)

In-repo mini design system for **`apps/paiku-native`**. Source of truth for the Paiku Soft ramp: [`apps/paiku-native/src/ui/tokens.rs`](../../apps/paiku-native/src/ui/tokens.rs) and [`apps/paiku-native/src/ui/theme.rs`](../../apps/paiku-native/src/ui/theme.rs).

## Color

| Token | Value | Use |
|-------|--------|-----|
| Canvas | `#FDF8F8` | Window behind chrome |
| Surface low | `#F7F3F2` | Nav row, explorer |
| Surface | `#F1EDEC` | Session strip, selected mode tab, inline-code chip |
| Surface high | `#EBE7E7` | Hover |
| Surface highest | `#E5E2E1` | Selected tree row |
| Lowest | `#FFFFFF` | Paiku Soft editor background, **Paiku Soft terminal background** |
| Ink | `#1C1B1B` | Selected labels, preview text, **Paiku Soft terminal foreground** |
| Ink muted | `#46464A` | Inactive tabs, tree rows, close glyphs |
| Outline | `#C7C6CA` | Tab and pane borders |
| Accent | `#0051D5` | **Paiku Soft terminal caret** |
| Code accent | `#AE3022` | Paiku Soft Markdown inline code |

`TERM_HEX` (charcoal) is only a parse fallback. It is not the Paiku Soft terminal preset. Other workbench presets keep their own token hex.

## Spacing (pt)

`SPACE_1` 4 · `SPACE_2` 8 · `SPACE_3` 12 · `SPACE_4` 16 · `SPACE_5` 24

## Type (pt)

Defaults: `FONT_UI` 13 · `FONT_TREE` 12 · `FONT_SMALL` 11. Preferences **Workbench** font size (11–18) replaces these at runtime: tree is base−1, small is base−2, and neither goes below 10. Row, tab, and nav heights grow from the 13pt metrics and stay at least 22 / 30 / 36.

**UI face:** **Instrument Sans** (variable TTF + OFL under `apps/paiku-native/resources/fonts/`). Chrome labels, tree, and preview body use `ui::fonts::ui_font` / `ui_font_bold`. Markdown headings use **Wix Madefor Display** (`heading_font`). Default terminal and inline-code mono is **Spline Sans Mono** (`mono_font`). A saved terminal family other than Menlo / `Menlo-Regular` / `default` / the old CSS stack stays; those defaults migrate to Spline Sans Mono. IBM Plex files may still sit in the fonts directory; they are not the UI face.

## Metrics

`ROW_H` 22 · `CHROME_BTN_H` 28 · `TAB_H` 30 · `TREE_WIDTH` 260 · `PREVIEW_WIDTH` 280 · `TREE_INDENT` 14

## Chrome rules

- Mode tabs, session tabs, and file tabs are **folder tabs**: rounded on the visual top only (~10pt), square along the bottom, no bottom border. They are not capsules and not closed rounded rects. A flipped button layer must not round the bottom (`folder_tab_masked_corners`; the shape is drawn in view coordinates). The selected mode tab uses the session-strip color (Surface) and opens down into that strip. Session tabs use the **workbench** color (selected tab is Lowest). The terminal theme paints only the grid. The file-tab strip and the selected file tab use the **editor** background; unselected file tabs are one step off that editor surface (`editor_tab_idle`), not the workbench cream. Inactive session tabs sit on Surface. `+` is a centered plus in the folder-tab box (`add_tab_button`), with no resting disc. Hover is a rounded square (`plus_hover_chip`), not a circle. Primary buttons, badges, and the subagent `⚙ N` capsule may stay rounded.
- Session and preview strips scroll horizontally when tabs, at their minimum width, do not fit. Tabs clip to the strip. No scrollbar is drawn, and the strip does not grow taller to reserve one. `+` is outside the session scroller. Vertical wheel over the strip does nothing; wheel over the grid still scrolls the terminal. Mode header, session strip, and the explorer | editor | terminal row do not share y. A 1pt outline rule separates the session strip from that row. File tabs stay in the editor column.
- Right-click a session or preview tab: Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, Close All. The tab under the pointer becomes active. Session Close All leaves exactly one new default terminal.
- Paiku Soft chrome is the light ramp above. A dark terminal preset paints only the grid; it does not recolor the workbench.
- Under the session-tab row, explorer, editor, and terminal are **one box**. Hairlines separate the columns. There is no gutter and no second frame around the editor or the terminal. File tabs are the top of the editor column inside that box.
- File tree = **`NSOutlineView` Plain** (cell-based) — **not** `SourceList` (view-based-only; expands crash) and **not** `Inset` (rounded card).

## Related

- [`paiku-terminal.md`](paiku-terminal.md)
- [`AGENTS.md`](../../AGENTS.md)
