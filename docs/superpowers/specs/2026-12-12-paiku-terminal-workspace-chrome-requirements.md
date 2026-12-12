# Terminal workspace chrome — Requirements

**Date:** 2026-12-12
**Owner:** paiku-owner
**Status:** paiku-pm PASS (2026-12-12, layout re-smoke)
**Related:** design mock `code.html` (Terminal workspace, light); [`docs/agent-kb/paiku-design-tokens.md`](../../agent-kb/paiku-design-tokens.md); [`docs/agent-kb/paiku-terminal.md`](../../agent-kb/paiku-terminal.md); layered themes [`2026-12-06-paiku-layered-themes-design.md`](2026-12-06-paiku-layered-themes-design.md)

## Problem

The Terminal page still uses cream pills and a charcoal grid. The approved mock is a light document workspace: folder name, document-style mode tabs, a session strip whose active tab joins a white terminal, a matching preview tab, and a quiet file tree.

Session tabs and preview tabs also have no overflow. Each tab keeps its width and the next one is placed further right (`rebuild_tabs` / `rebuild_preview_tabs`). Past the strip they draw off the window. There is no horizontal scroll, and neither strip has a right-click menu. The only close affordance is the per-tab × (and ⌘W).

Paiku Soft makes this worse. Choosing **Paiku Soft** on the Terminal layer paints the grid **darker** than the chrome. The preset’s own colors are light (Catppuccin Latte `#eff1f5` / `#4c4f69` / `#dc8a78` in `paiku-host` and the desktop catalog). Native `effective_terminal_colors` throws those away when the preset is `paiku-soft` or `default` and substitutes `TERM` `#1F242E` / `#E6E9EF` / `#A8C080`, with `is_dark = true`. That override exists so the old cream chrome could sit next to a dark Ghostty pane. The mock removes that split: the terminal surface is the same white as the preview.

## Goals

- Terminal route matches the mock’s structure and light palette: document tabs, session strip, white terminal, white preview, quiet explorer.
- **Paiku Soft** on the Terminal layer paints a light grid (white background, near-black text, blue caret). It must not substitute charcoal.
- The same Paiku Soft surface ramp and document-tab chrome apply to the mode bar on Shelves, Skills, and MCP so the window is one product.
- Workbench, Editor, and Terminal stay independent layers. Only the Paiku Soft preset changes. Other presets keep their colors.
- When session tabs or preview tabs do not fit, the strip scrolls horizontally. Tabs stay on screen inside that strip.
- Right-click on a session tab or a preview tab offers Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, and Close All.

## Non-goals

- Fake macOS traffic lights or a second “Paiku” title row. The system titlebar stays.
- A dark-mode toggle. The mock’s `dark-*` tokens are unused. `dark-plus`, `solarized-dark`, and `monokai` stay as they are.
- Restyling Shelves / Skills / MCP **interiors** (lists, banners, Connect copy). They inherit the new Paiku Soft surfaces and the new mode-tab shape only.
- Tauri (`apps/desktop`) chrome. Sync the shared **Paiku Soft color values** in the desktop catalog so the preset means the same thing; do not rebuild the React shell.
- Locking column widths to the mock’s 216px / 420px. Splitters stay draggable and persisted.
- Changing pack format, MCP, session restore, or ⌘P / ⌘⇧O scope.
- Horizontal scroll or a tab menu on the four mode tabs (Terminal | Shelves | Skills | MCP). Four labels fit.
- A tab strip on Shelves or Skills. Those previews stay a single document.
- Shrinking tabs to zero width as the way to fit them. Minimum tab width stays; overflow scrolls.
- Persisting the strip’s scroll offset across quit.
- New theme presets, “apply to all layers”, or syntax-theme editing.

## Users & flows

1. Launch with Paiku Soft (the default) and open Terminal. The grid is white with dark text and a blue caret. The active session tab is the same white and meets the grid. Inactive session tabs sit on a slightly warmer strip.
2. Preferences → Terminal → Paiku Soft → Save. The grid becomes that light terminal even if it was previously the charcoal override. A custom terminal preset is left alone.
3. Preferences → Terminal → Dark+ (or Solarized Dark / Monokai) → Save. The grid stays that preset’s dark colors. Chrome follows the **Workbench** preset, not the terminal.
4. Switch Terminal | Shelves | Skills | MCP. The selected mode tab is a document tab, not a capsule. Folder name stays immediately left of the tabs.
5. Open a Markdown preview. Its tab uses the same document-tab language. Body is white; inline code uses the rust accent on a soft chip.
6. Add, select, and close session tabs (⌘T / ⌘W). Subagent badge, per-tab close, and last-tab recreate behave as today.
7. Open more session tabs than the strip can show. The row scrolls horizontally; the `+` stays visible. The active tab is scrolled into view. The same happens for preview tabs when several files are open, including after the preview column is dragged narrow.
8. Right-click a session tab or a preview tab. The menu applies to that tab. Close removes it. Close Others keeps it. Close Tabs to the Right / Left removes only that side. Close All clears the strip, with the terminal exception in FR14.

## UX / parity

- Match prior Paiku? **No.** User-approved change: follow the 2026-12-12 Terminal mock.
- Labels stay **Terminal | Shelves | Skills | MCP**. Session tab titles stay the real titles (cwd / agent). The mock’s “Terminal 1 / Terminal 2” are placeholders.
- Do not draw window controls. Do not add an in-content “Paiku” wordmark.
- Selected mode tab connects downward into the strip beneath it (Terminal: the session strip). Selected session tab and selected preview tab connect downward into the white pane. Rounded **top** corners only (about 10pt), 1pt outline on the top and sides, no bottom border, slight overlap so the join has no double line.
- Inactive tabs: muted label, no border, hover fill. Close glyph on every session and preview tab (muted; the tab’s own ×, not a global Close Preview).
- New-tab control: icon-only circle (about 28pt), `+`. Not a text pill. It sits just after the last session tab when the row fits. When the row overflows, it stays pinned on the trailing edge of the strip, outside the scroller, so adding a tab never requires scrolling to find `+`.
- Overflow scrolls with **no visible scrollbar**. Trackpad horizontal swipe and Shift+vertical wheel move the tabs. The scroller does not draw a bar, and the strip does not grow taller when the row overflows. Vertical scrolling of the strip does nothing. Dragging a splitter or resizing the window reclamps: if the tabs now fit, scroll offset returns to the start; if they do not, the active tab stays visible.
- **Stacked rows, no shared y.** From the top of the window content: (1) mode header — folder name, then Terminal | Shelves | Skills | MCP; (2) session-tab header — full width, directly under the mode header; (3) one body row under that header, all three columns sharing the same top edge: file explorer | editor | terminal. Preview file tabs sit at the top of the **editor column only**. They line up with the explorer header and the top of the terminal grid. They do not sit on the session-tab row, and they do not climb into it when file tabs overflow. Session tabs do not climb into the mode header. A few points of overlap when a scrollbar appears is a fail.
- Opening, focusing, or adding a tab scrolls that tab fully into view.
- Tab minimum width stays about today’s floor (session titles clamp roughly 92–188pt; preview tabs stay about 128pt). Extra tabs scroll. They do not get crushed to fit.
- Right-click menu, same labels on both strips, in this order:
  1. **Close**
  2. **Close Others**
  3. **Close Tabs to the Right**
  4. **Close Tabs to the Left**
  5. **Close All**
- The menu targets the tab under the pointer and makes that tab active when it opens. Items that would close nothing are disabled (only one tab; no tabs on that side).
- The preview **document** menu stays as it is (Add to Terminal, Copy location, Open in Browser, Close Preview). This menu is on the tab, not a replacement for that one.
- Explorer header: folder basename + the existing collapse control. Selected row is the strongest neutral fill. Hover is one step softer.
- Terminal glyphs sit inset about 16pt from the pane edges. The inset is the **terminal background**, not a cream frame. The view still fills the pane box (no empty charcoal, no half-pane).
- Subagent badge (`⚙ N`) stays inside the session tab, before ×.
- Primary buttons elsewhere (banners, Connect, Preferences) may stay rounded. This slice changes route tabs, session tabs, preview tabs, and the new-tab circle.

### Paiku Soft color ramp (light)

Use these hex values for the **paiku-soft** workbench, editor, and terminal. Do not derive the terminal from `TERM_HEX`.

| Role | Hex | Where |
|------|-----|--------|
| Canvas | `#FDF8F8` | Window content behind chrome |
| Surface low | `#F7F3F2` | Nav row, explorer |
| Surface | `#F1EDEC` | Session strip, preview tab strip, selected mode tab, inline-code chip |
| Surface high | `#EBE7E7` | Hover |
| Surface highest | `#E5E2E1` | Selected tree row |
| Lowest | `#FFFFFF` | Active session tab, active preview tab, preview body, **terminal background** |
| Ink | `#1C1B1B` | Selected labels, preview text, **terminal foreground** |
| Ink muted | `#46464A` | Inactive tabs, tree rows, close glyphs |
| Outline | `#C7C6CA` | Tab and pane borders |
| Accent | `#0051D5` | **Terminal caret**, focus ring |
| Code accent | `#AE3022` | Markdown inline code |

### Type

Bundle and register (OFL, license file next to the fonts):

- **Instrument Sans** — chrome labels, tree, tabs, preview body (replaces IBM Plex Sans for UI).
- **Wix Madefor Display** — Markdown heading levels that the preview already treats as headings.
- **Spline Sans Mono** — new default for the terminal grid and inline code.

If `theme.fontFamily` is missing or still the previous built-in default `Menlo`, use Spline Sans Mono. Any other saved family stays. Font **sizes** stay on the existing layer prefs (do not reset Terminal to 13).

## Functional requirements

- FR1. Delete the `paiku-soft` / `default` charcoal branch in `effective_terminal_colors`. Those presets use the terminal theme’s own background, foreground, and cursor, and `is_dark` is false.
- FR2. Paiku Soft terminal preset colors are background `#FFFFFF`, foreground `#1C1B1B`, cursor `#0051D5` in `paiku-host` `preset_theme` and the desktop `themePresets` catalog. `default` still aliases `paiku-soft`.
- FR3. On load, if the saved terminal preset is `paiku-soft` or `default` **and** the three colors are still the old Latte triple (`#eff1f5`, `#4c4f69`, `#dc8a78`), rewrite them to the FR2 triple. If any color differs, keep the saved colors and still do not force charcoal.
- FR4. Other terminal presets and a custom terminal theme paint exactly their saved colors. Workbench and Editor presets do not overwrite the terminal.
- FR5. Paiku Soft workbench and editor tokens use the ramp above (native `theme.rs` and desktop catalog). `light-plus`, `quiet-light`, `dark-plus`, `solarized-dark`, and `monokai` token values stay.
- FR6. Mode tabs are document tabs as in UX / parity, on every route. Terminal session tabs and preview tabs use the same shape. Active fill is Lowest (`#FFFFFF`) under Paiku Soft; the strip behind them is Surface (`#F1EDEC`).
- FR7. Paiku Soft terminal grid background is Lowest, including the 16pt inset. Foreground is Ink. Caret is Accent. Wheel, selection, ⌘C, and caret edits are unchanged.
- FR8. Light terminal backgrounds use a light-surface ANSI map (the desktop Paiku Soft / Latte map: white and bright white are mid grays, not `#FFFFFF`). The current `term_view` table is dark-assuming (`white = #E5E5E5`); ANSI white must stay readable on `#FFFFFF`. Dark presets keep a dark-surface ANSI map.
- FR9. Markdown preview under Paiku Soft: white body, Ink text, headings in Wix Madefor Display, inline code in Code accent on a Surface chip. Existing block types (lists, tasks, tables, fences, quotes, links, local images) stay.
- FR10. Explorer under Paiku Soft uses Surface low, Ink muted rows, Surface high hover, Surface highest selection, Outline hairline. Collapse, context menu, reveal, and ⌘P behavior stay.
- FR11. Chrome face is Instrument Sans at the existing workbench size scale. Terminal face follows FR type rules and `theme.fontSize`.
- FR12. Session-tab strip and preview-tab strip each scroll horizontally when their tabs, at minimum width, are wider than the strip. Tabs are clipped to their own strip. **No scrollbar is visible** on either strip (not even while scrolling). Strip height stays the tab height; overflow does not add a scroller row. The session strip is the full-width row under the mode header. The preview strip is the top of the editor column in the body row beneath the session strip. Explorer, editor, and terminal share that body row’s top edge. The session `+` follows the UX rule above and is not inside the scrolling content. Focusing, opening, or adding a tab scrolls it fully into view. A strip that fits does not scroll.
- FR13. Right-click on a session tab or a preview tab opens the five-item menu in UX / parity, aimed at the tab under the pointer, which becomes active. Disabled items follow that section.
- FR14. Close commands use the existing close paths (`close_tab_by_id`, `close_preview_path`). **Close** closes that tab. **Close Others** closes every tab in that strip except the target. **Close Tabs to the Right** / **Left** close only tabs after / before the target in strip order. **Close All** on the preview strip closes every preview and returns to no-preview. **Close All** on the session strip closes every session and then leaves exactly one new default terminal: Paiku never shows zero session panes and never quits. Closing the last session by any of these commands, or by × or ⌘W, still recreates that default tab. ⌘W is unchanged: active preview first, otherwise the focused session.

## Performance requirements

- PR1. Theme Save and tab restyle stay on the existing apply path. No pack rescan, no main-thread stall, no relaunch required to see color or tab shape.
- PR2. TermView still fills the measured pane. Inset is inside that view. Tick, resize, and terminal scrollback stay as they are.
- PR3. Scrolling a tab strip does not rebuild PTYs, re-read the preview file, or rescan the workspace. Layout of the buttons is enough.

## Reliability / anti-regressions

- No WKWebView. No second chrome bar. No half-pane. No empty charcoal gap around the grid.
- Session lifecycle stays: ⌘T, ⌘W, last-tab recreate, per-tab ×, preview-close-before-terminal-tab, persisted `openPreviews`. Close All on sessions still ends on one live tab. Close All on previews may end on no preview.
- Tab-strip scrolling must not steal TermView wheel handling. A wheel over the grid still follows the terminal scroll rules. A wheel over the strip scrolls the strip.
- Agent restore, ⌘⇧O picker, subagent badge, ⌘P scope, typing-forward, and clipboard paste stay.
- Splitter fractions stay in `~/.paiku/paiku-terminal.json`.
- A missing workspace folder still uses the existing sheet. Do not pass a missing path.
- `TERM_HEX` may remain for a fallback if a terminal color fails to parse. It must not be the Paiku Soft preset.

## Technical constraints

- Touch: `apps/paiku-native/src/ui/{theme,tokens,fonts,widgets,terminal,markdown_paint}.rs`, `apps/paiku-native/src/term_view.rs` (ANSI + inset), `apps/paiku-native/src/app.rs` (mode-tab paint and tab-menu actions), `apps/paiku-native/resources/fonts/`, `apps/paiku-host/src/terminal_prefs.rs`. Tab overflow is native AppKit (a horizontal scroll view per strip). No WKWebView.
- Catalog sync only: `apps/desktop/src/lib/themePresets.ts` (and its test). No Tauri layout work.
- Pack format / MCP contract impact: none.
- Platforms: macOS native first.

## Acceptance criteria (for paiku-qa)

- [x] AC1. With Terminal preset Paiku Soft, the grid background is `#FFFFFF`, text is `#1C1B1B`, caret is `#0051D5`. It is not `#1F242E`.
- [x] AC2. A prefs file that still has the Latte triple on preset `paiku-soft` migrates to the AC1 colors. A preset that is not Paiku Soft is not rewritten. A Paiku Soft preset whose colors were edited is not rewritten, and is not replaced by charcoal.
- [x] AC3. Dark+ / Solarized Dark / Monokai terminal presets still paint their own dark backgrounds after this change.
- [x] AC4. Mode tabs are top-rounded document tabs. The selected one joins the bar under it. They are not capsules (`cornerRadius = height/2`).
- [x] AC5. The active session tab is white and joins the white grid. Inactive session tabs sit on `#F1EDEC`. `+` is a circle. Each session tab still has its own ×. Subagent badge still shows when markers exist.
- [x] AC6. Preview tab matches that language. Paiku Soft Markdown inline code is `#AE3022` on a `#F1EDEC` chip. Headings use Wix Madefor Display.
- [x] AC7. Explorer is `#F7F3F2`; the selected row is `#E5E2E1`. Splitters still drag and persist.
- [x] AC8. ANSI white text is readable on the white grid (not near-white on white).
- [x] AC9. Chrome uses Instrument Sans. A saved non-Menlo terminal font is unchanged. Default / Menlo resolves to Spline Sans Mono.
- [x] AC10. No fake traffic lights, no in-content “Paiku” title, no WKWebView, no empty band around the grid.
- [x] AC11. ⌘T / ⌘W (including last-tab recreate), preview ×, ⌘P, and typing into the grid still work.
- [x] AC12. With more session tabs than fit, every tab is reachable by horizontal scroll, none draw past the strip, and `+` stays visible without scrolling. **No scrollbar is drawn.** The mode header, the session-tab header, and the file-tab header do not overlap. Explorer, editor, and terminal are one row under the session-tab header; file tabs stay inside the editor column. The active tab is brought into view on select and on ⌘T. The same silent scroll holds for the preview strip, including after narrowing the preview column. A strip that fits does not scroll. The 2026-12-12 smoke that showed a visible scroller and overlapping headers does **not** satisfy AC12. The re-smoke `/tmp/paiku-chrome-smoke/window-fixed.png` does.
- [x] AC13. Right-click on a session tab and on a preview tab shows Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, Close All, in that order, acting on the tab under the pointer. Impossible items are disabled.
- [x] AC14. Session Close All leaves exactly one new terminal, not zero panes and not quit. Preview Close All leaves no preview. Close Others keeps the clicked tab and its PTY or file. Close to the Right does not close tabs to the left.
- [x] AC15. `AGENTS.md` and `docs/agent-kb/paiku-design-tokens.md` (and the terminal chrome bullets in `docs/agent-kb/paiku-terminal.md`) updated in the ship turn: Paiku Soft terminal is light; document tabs replace capsules for route/session/preview; IBM Plex Sans is no longer the UI face; overflowing session and preview tabs scroll horizontally; the tab right-click menu and the Close All session rule are documented.

## Test plan sketch (for paiku-qa)

- Manual: Paiku Soft launch → confirm white grid and document tabs → Save Dark+ on Terminal only → grid goes dark, workbench stays light if Workbench is still Paiku Soft → Save Paiku Soft again → white grid returns. Open `AGENTS.md` preview, select a tree row, drag both splitters, ⌘T, ⌘W, type, scroll the grid.
- Overflow: ⌘T until session tabs pass the window edge. Confirm they clip and scroll, `+` stays put, and the new tab is visible. Open enough previews to overflow a narrow preview column and scroll that strip. Wheel over the grid still scrolls the terminal, not the tabs.
- Menu: right-click the middle session tab → Close Tabs to the Right removes only later tabs; Close Others leaves that tab’s shell; Close All leaves one fresh terminal. Repeat on a middle preview tab; Close All clears the preview. With one tab, Close Others and both side items are disabled.
- Migration: fixture JSON with Latte colors + `preset: paiku-soft` loads as `#FFFFFF`. Fixture with `background: #112233` on `paiku-soft` stays `#112233`.
- Automated: `cargo test` for `terminal_prefs` preset/migration and `theme::effective_terminal_colors` (Paiku Soft is light; Dark+ is dark). Desktop preset test expects the new Paiku Soft triple. Native launch smoke.

## Out of scope follow-ups

- Apply the document-tab chrome to the Tauri reference shell.
- Use the mock’s unused dark ramp as a new preset.
- Per-syntax theme editor.

## Correction — 2026-12-12 evening (user screenshot)

The shipped window is wrong in three ways. This correction overrides the earlier “active tab is always `#FFFFFF`” rule.

1. **Tab shape is inverted.** A selected tab must be a folder tab: rounded on the **visual top**, square along the bottom, and open into the surface under it. No border along that bottom edge. A closed rounded rectangle, or rounding on the bottom, is the opposite of the mock and is a fail.
2. **File-name tabs use the editor background.** In the screenshot the editor body is black and the file-name chips are light. The file-tab strip and the selected file tab are the editor theme’s background (black when that theme is dark). Unselected file tabs are one step off that same editor surface, not the light workbench color.
3. **One box.** Under the session-tab row, the file tree, the editor, and the terminal are one rectangle. Hairlines separate the columns inside that box. They are not three cards, and there is no gap or second frame around the editor or the terminal. File tabs are the top of the editor column inside the box.
4. **Theme layers.** Workbench colors paint the chrome, including the mode bar, the session-tab row, and the file tree. The editor theme paints the editor body and the file-name area. The terminal theme paints only the grid inside the terminal. A dark terminal does not turn the session tabs black.

## Handoff

- Executor: **Antigravity** (`agy`) acting as **paiku-dev**, then **paiku-qa**, against this doc. Cursor stays on triage.
- Then: **paiku-pm** parity gate. This touches Terminal chrome, preview, themes, and the design-token inventory. PM drives until usable PASS. Do not mark the slice complete from the CEO seat.

### Antigravity kickoff prompt

```text
Act as paiku-dev for Paiku, then paiku-qa, then paiku-pm. Do not stop between FAIL and fix.

Read and follow:
- .cursor/skills/paiku-dev/SKILL.md
- .cursor/skills/paiku-qa/SKILL.md
- .cursor/skills/paiku-pm/SKILL.md
- docs/agent-kb/paiku-terminal.md
- AGENTS.md hard rules for the native terminal

Requirements (implement every FR, meet every acceptance checkbox):
docs/superpowers/specs/2026-12-12-paiku-terminal-workspace-chrome-requirements.md

Repo root: /Volumes/T7/ex-work/work/paiku-app

Hard rules:
- apps/paiku-native + apps/paiku-host, plus the Paiku Soft color sync in apps/desktop/src/lib/themePresets.ts only. No WKWebView. No Tauri chrome rebuild.
- Product grid stays PtyHub + libghostty-vt + TermView. No GhosttyKit Metal.
- export CARGO_TARGET_DIR="${TMPDIR:-/tmp}/paiku-native-target-chrome"
- export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
- Do not kill or replace a running Paiku.app. Do not steal 127.0.0.1:8787. Smoke with an isolated HOME.
- Do not commit or push.
- Paiku Soft terminal is #FFFFFF / #1C1B1B / #0051D5. Remove the charcoal override.
- Session and preview tabs scroll horizontally when they overflow. + stays visible.
- Tab right-click: Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, Close All. Session Close All leaves one default terminal.

When implementation is done, append ### paiku-dev implementation note to the requirements doc, then run paiku-qa against AC1–AC15, then the paiku-pm parity gate. On ship, update AGENTS.md and docs/agent-kb/ in that same turn (AC15).
```

### Decisions locked by this brief

- The charcoal override is retired. Paiku Soft’s terminal is the mock’s white, not Latte `#eff1f5` and not `#1F242E`.
- Document tabs replace capsules for mode, session, and preview tabs. User asked to follow the mock.
- Instrument Sans, Wix Madefor Display, and Spline Sans Mono replace IBM Plex Sans / Menlo as the product faces, with the Menlo migration rule above.
- Overflow scrolls; tabs are not shrunk to fit. `+` stays visible.
- The right-click phrase “open close that tab … etc” is this menu: Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, Close All. Session Close All leaves one default terminal. Preview Close All leaves no preview.

### paiku-dev implementation note

Paiku Soft no longer forces charcoal. `effective_terminal_colors` returns the saved terminal triple and sets `is_dark` false for `paiku-soft` / `default`. `preset_theme` and the desktop `themePresets` catalog use `#FFFFFF` / `#1C1B1B` / `#0051D5`. Load migration rewrites that preset only when all three colors are still the Latte triple; any other saved family of colors, and every non-soft preset, stays. Font load maps missing, `Menlo`, `Menlo-Regular`, `default`, and the old CSS stack to `Spline Sans Mono`. Other saved families stay. Terminal font size is not reset.

Mode, session, and preview tabs are document tabs (`paint_document_tab`: 10pt radius, top corners only, 2pt join covering the bottom border). Selected mode fill is Surface and sits on the bottom of the nav. Active session and preview fill is Lowest. `+` is a 28pt circle on the tab bar, outside `PaikuHStrip`. `layout_strip` keeps session widths in the 92–188pt clamp (badge growth included) and preview tabs at 128pt. Overflow pins `+` on the trailing edge and scrolls the active tab fully into view. A vertical wheel on the strip returns without scrolling.

Right-click on a session or preview `PaikuDocTab` focuses that tab, then pops Close / Close Others / Close Tabs to the Right / Close Tabs to the Left / Close All. Impossible items are disabled. Session closes go through `close_tab_by_id` (last tab recreates via `ensure_initial_tab`). Preview Close All clears the preview list and the document. ⌘W is still preview-first.

Light terminal backgrounds (relative luminance ≥ 0.55) use the Latte ANSI map (white `#acb0be`, bright white `#bcc0cc`). Dark backgrounds keep the previous 16-color table. TermView `PAD` is 16 and the view still fills the pane. Paiku Soft explorer rows use Surface low / Surface highest / Surface high. Markdown body is Instrument Sans, headings are Wix Madefor Display, and Paiku Soft inline code is `#AE3022` on `#F1EDEC`. OFL variable fonts and licenses are in `apps/paiku-native/resources/fonts/`.

Smoke launch used the cargo binary only (`${TMPDIR}/paiku-native-target-chrome/debug/paiku-native`), `HOME=/tmp/paiku-chrome-smoke-1797089208`. Before launch, `http://127.0.0.1:8787/health` returned `{"notes":5,"ok":true}` from Paiku pid 42130. The smoke process bound `127.0.0.1:51015` (`{"notes":0,"ok":true}`) and left pid 42130 on 8787. After quit, 8787 was still pid 42130. `/Applications/Paiku.app` was not replaced. Window capture: `/tmp/paiku-chrome-smoke/window.png`.

### paiku-qa report (PASS/FAIL per AC, with evidence)

Window smoke of the cargo binary (Paiku Soft, isolated HOME) plus the unit tests below. Capture: `/tmp/paiku-chrome-smoke/window.png` (2560×1656). Grid samples in that PNG are `#FFFFFF` (center pixel 255,255,255).

- **AC1 PASS.** Live window: the terminal pane is white with a blue caret and dark prompt text. PNG center pixel is 255,255,255. Unit test `paiku_soft_terminal_is_light_not_charcoal` matches `#FFFFFF` / `#1C1B1B` / `#0051D5`, `is_dark` false.
- **AC2 PASS.** `terminal_prefs` tests: Latte triple on `paiku-soft` migrates (font size 18 kept); `default` alias migrates; edited `#112233` stays and is not charcoal; quiet-light plus the Latte triple plus Monaco is not migrated. `edited_paiku_soft_is_not_replaced_by_charcoal` agrees.
- **AC3 PASS.** `dark_presets_keep_their_backgrounds`: Dark+ `#1e1e1e`, Solarized Dark `#002b36`, Monokai `#272822`, all `is_dark`. `paiku_soft_ramp_and_other_presets_keep_tokens` keeps the other workbench hex values.
- **AC4 PASS.** `paint_document_tab` uses radius 10 and masked corners `(1<<2)|(1<<3)`, not `height/2`. `build_nav` places mode tabs at `y = 0` with height `nav_h - 4`, selected fill Surface, nav background Surface low, hairline added before the tabs so the selected tab covers it.
- **AC5 PASS.** Live window: the active session tab is a white document tab on the Surface strip, with its own ×. `+` is a circle to the right of the scroller. Subagent badge still paints when `subagent_badge_text` is `Some` (no markers in this HOME).
- **AC6 PASS.** Live window: `note-9.md` opened as a white document preview tab. The body showed a display-face heading “File 9” and the paragraph “Preview body 9.” Code chip colors are covered by `markdown_paint` (editor `paiku-soft` → `#AE3022` on `#F1EDEC`); this note had no inline code.
- **AC7 PASS.** `tree_chrome` for `paiku-soft` sets background Surface low (`#F7F3F2`) and selection Surface highest (`#E5E2E1`). Splitter drag and persisted fractions were not edited.
- **AC8 PASS.** `ansi::tests::light_ansi_white_is_readable_on_white`: index 7 is `#acb0be`, index 15 is `#bcc0cc`, neither is `#FFFFFF`. `apply_theme` sets `light_ansi` from `is_light_surface`. Dark table unchanged (`dark_ansi_keeps_the_dark_surface_table`).
- **AC9 PASS.** `fonts::tests` register Instrument Sans, Wix Madefor Display, and Spline Sans Mono and resolve Menlo to Spline Sans Mono. `legacy_font_stack_migrates_and_other_families_stay` keeps JetBrains Mono. Chrome labels go through `ui_font`.
- **AC10 PASS.** No traffic-light views, no in-content “Paiku” title, no WKWebView, no GhosttyKit. The pane is painted with the terminal background; the 16pt inset is `PAD` inside TermView.
- **AC11 PASS.** `close_preview_or_terminal_tab` still closes a preview first. `close_tab_by_id` still calls `ensure_initial_tab` when the last session tab closes. Preview ×, ⌘P, and `forward_key_if_needed` were not rewritten. Not re-smoked in a window.
- **AC12 withdrawn.** Live window: ⌘T to Terminal 17. Left session tabs clip (“inal 8”), Terminal 17 is fully visible, and `+` stays at the trailing edge. Ten preview tabs clip the same way; `note-9.md` is the visible active tab. A horizontal scroller shows on each overflowing strip, and the three headers overlap. That smoke does not satisfy AC12. See the layout re-smoke.
- **AC13 PASS.** Live right-click on a session tab opened Close, Close Others, Close Tabs to the Right, Close Tabs to the Left, Close All, in that order (`/tmp/paiku-chrome-smoke/tab-menu.webp`). Disabled-state math remains `tab_menu_flags`.
- **AC14 PASS.** `session_ids_after_close` / `preview_ids_after_close` plus `close_indices`: Close All on sessions is empty and the helper substitutes one new default; the live path closes every snapshotted id and the last `close_tab_by_id` calls `ensure_initial_tab` (new uuid, not in the snapshot). Preview Close All calls `clear_preview_tabs`. Close Others drops every index except the target. Close Right is `(index+1)..count` only.
- **AC15 PASS.** This turn updated `AGENTS.md`, `docs/agent-kb/paiku-design-tokens.md`, and the chrome bullets in `docs/agent-kb/paiku-terminal.md`.

Tests: `cargo test --manifest-path apps/paiku-host/Cargo.toml --lib` — 156 passed. `cargo test --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native -- theme::tests tab_layout::tests ansi::tests fonts::tests term_view::tests terminal::tests` — 44 passed. `npm test -w @personal-os/desktop -- src/lib/themePresets.test.ts src/components/TerminalThemePanel.test.tsx` — 2 files, 6 tests passed. `cargo check --manifest-path apps/paiku-native/Cargo.toml` — exit 0. Target dir `${TMPDIR}/paiku-native-target-chrome`.

### paiku-pm parity gate

- Slice: Terminal workspace chrome (light Paiku Soft, document tabs, overflow scroll, tab close menu)
- Features touched: Paiku Soft terminal/workbench/editor colors and Latte migration; document tabs for mode, session, and preview; Instrument Sans / Wix Madefor Display / Spline Sans Mono; horizontal tab strips; tab right-click close menu; light ANSI map; 16pt terminal inset; explorer selection for Paiku Soft; desktop catalog sync
- Checklist items verified: AC1–AC15 PASS
- Usability smoke (touched surfaces): [x] pass — cargo binary, isolated HOME. White grid, document tabs, session overflow with `+` visible, preview overflow, five-item session tab menu. Screenshot `/tmp/paiku-chrome-smoke/window.png`. Smoke listened on `127.0.0.1:51015`. Original `:8787` stayed Paiku pid 42130 before and after. `/Applications/Paiku.app` was not replaced.
- UX checks: [x] single chrome  [x] no half-pane  [x] light Paiku Soft ramp (replaces cream-on-charcoal)  [x] labels match (Terminal | Shelves | Skills | MCP; menu titles as specified)
- Agent docs updated same turn (`AGENTS.md` / `docs/agent-kb/`): [x] yes
- Anti-regressions clear: [x] yes — ⌘W preview-first, last-session recreate, splitter fractions, no WKWebView, no GhosttyKit Metal, other presets’ colors unchanged
- Gaps / follow-ups: the first gate was withdrawn. See the layout re-smoke below.
- Completion: drove to PASS without idle handoff? [x] yes
- Verdict: **withdrawn** by the overlapping-header smoke. Superseded by the layout re-smoke gate.

### layout fix (2026-12-12)

Session and preview strips no longer reserve a horizontal scroller. `PaikuHStrip` keeps `hasHorizontalScroller` false, hides any scroller, and tiles the clip to the full strip height so a legacy bar cannot steal ~15pt or draw. Trackpad horizontal and Shift+wheel still move the clip. The mode header is `content_stack` above the terminal root. Inside the root, `terminal_rows` puts the session strip on top and the body under it; explorer header, preview tabs, and the terminal grid share the body top. The explorer collapse glyph is drawn into a cleared bitmap so the template is the dock icon, not a black square.

### paiku-qa re-smoke (AC12)

`/tmp/paiku-chrome-smoke/window-fixed.png` (cargo binary, `HOME=/tmp/paiku-chrome-smoke-fix-1797090532`). Eighteen session tabs and twelve preview files. Pixel rows in that PNG: mode header ends at y=202, session strip is y=204–264 (30pt, no scroller band), body starts at y=264. Explorer header and the terminal grid (`#FFFFFF`) both start at y=264. Preview tabs occupy y=264–324 inside the editor column only; their labels sit under the session labels. Left session tabs clip (`nal 9`), Terminal 18 and `+` are at the trailing edge. No scrollbar is visible. The control between the explorer header and the preview is the dock collapse icon (rounded panel, filled left strip). Smoke listened on `127.0.0.1:51652`. `:8787` stayed Paiku pid 42130 before and after. `/Applications/Paiku.app` was not replaced.

### paiku-pm parity gate (layout re-smoke)

- Slice: Terminal workspace chrome layout (invisible tab scrollers, stacked rows, collapse icon)
- Features touched: session and preview strip scrolling; mode / session / body stacking; explorer collapse icon
- Checklist items verified: AC12 PASS on `/tmp/paiku-chrome-smoke/window-fixed.png`. AC1–AC11 and AC13–AC15 unchanged from the earlier smoke.
- Usability smoke (touched surfaces): [x] pass — mode row readable, session row under it with `+` visible and no scrollbar, explorer | editor | terminal one row, file tabs inside the editor, white grid, blue caret, dock collapse icon
- UX checks: [x] single chrome  [x] no half-pane  [x] light Paiku Soft ramp  [x] labels match
- Agent docs updated same turn (`AGENTS.md` / `docs/agent-kb/`): [x] yes
- Anti-regressions clear: [x] yes — scroll-into-view and Shift+wheel path kept; last-session recreate and Close menu untouched
- Gaps / follow-ups: none
- Completion: drove to PASS without idle handoff? [x] yes
- Verdict: **PASS**

### Correction fix (2026-12-12 evening)

Selected tabs are folder tabs drawn in the view’s own coordinates (`DocTab::drawRect`): rounded on the visual top, square on the visual bottom, with the bottom stroke covered. A layer `cornerRadius` is not applied. On a geometry-flipped button layer that radius was rounding the bottom and painting a closed chip; `NSViewBackingLayer` does not answer `geometryFlipped`, so the mask bits follow `isFlipped` and the radius stays 0.

The file-tab strip and the selected file tab use the editor background. Unselected file tabs use `editor_tab_idle` (one step toward the editor foreground). Session tabs use the workbench color (selected tab is Lowest). The terminal theme paints only the grid. The selected mode tab stays on the session-strip color (Surface).

Explorer, editor, and terminal share edges (`flush_body_columns`). The 10pt splitter is a hit target only; it paints a 1pt hairline. The outline is Plain, not Inset, so the tree is not a rounded card.

Smoke: cargo binary, `HOME=/tmp/paiku-chrome-tabs-1797092626`, editor and terminal Dark+, workbench Paiku Soft, `package.json` + `README.md` open. Capture `/tmp/paiku-chrome-smoke/tabs-fixed.png`. Selected Terminal, Terminal 1, and package.json tabs are rounded on top and square on the bottom. package.json matches the dark editor; README.md is one step lighter. The three columns meet on hairlines. Smoke listened on `127.0.0.1:52700`. `:8787` stayed Paiku pid 19586 before and after. `/Applications/Paiku.app` was not replaced.

### paiku-pm parity gate (evening correction)

- Slice: Terminal chrome correction — folder tabs, editor-colored file tabs, one body box
- Features touched: document-tab shape, session/file/mode tab colors, column gutters, outline style
- Checklist items verified: evening correction items 1–4 against `/tmp/paiku-chrome-smoke/tabs-fixed.png`
- Usability smoke (touched surfaces): [x] pass — isolated HOME, dark editor and dark terminal on a light workbench, two file tabs, one session tab
- UX checks: [x] single chrome  [x] no half-pane  [x] Paiku Soft workbench stays light  [x] labels match
- Agent docs updated same turn (`AGENTS.md` / `docs/agent-kb/`): [x] yes
- Anti-regressions clear: [x] yes — no WKWebView, no Metal, tab strips still hide the scrollbar, Close menu untouched, `:8787` not stolen
- Gaps / follow-ups: none
- Completion: drove to PASS without idle handoff? [x] yes
- Verdict: **PASS**
