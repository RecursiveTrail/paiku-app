# Terminal links, default browser, and single tab rules — Requirements

**Date:** 2026-12-12
**Owner:** p-ceo
**Status:** Shipped in 0.4.27
**Target:** native Paiku (`apps/paiku-native`). No pack-format change. No WKWebView. No GhosttyKit.

## Problem

1. Mode tabs, session tabs, and file tabs each show **two** horizontal lines under the strip. The folder-tab path is closed and stroked, so every tab paints its own bottom edge, and a separate 1pt hairline sits on that same edge (`session_rule`, the nav line, `preview_rule`).
2. A selected file-tree row (for example `Cargo.toml`) draws its label off the vertical center of the highlight. `PaikuTreeCell::titleRectForBounds` resizes the title rect, but `NSTextFieldCell` does not place the glyph baseline in the middle of that rect inside the flipped outline view.
3. **Open in Browser** runs `open <path>`. macOS then uses the default app for that extension. Markdown on this Mac is owned by Xcode, so Xcode opens. The menu must use the app that handles `https://` — the default web browser.
4. Text in the terminal grid is not clickable. A path that exists inside the open Terminal folder should open in the editor. An `http://` or `https://` URL should open in the default browser.

## Goals

- One 1pt separator under the mode header, under the session strip, and under the file-name strip. Only the selected tab paints a border, and only on the left, top, and right (`border-l border-t border-r` in the design). That tab opens through the separator. Inactive tabs have no border. Hover may still change their fill.
- Selected and hovered tree labels sit on the same vertical center as the row highlight, in line with the rows above and below.
- **Open in Browser** (tree and preview) opens HTML and Markdown with the default web browser.
- Command-click in the terminal opens a workspace file in the editor preview, or an `http`/`https` URL in the default browser.

## Non-goals

- Searching the tree for a bare filename that does not resolve under the open folder.
- Opening a path outside the open Terminal folder.
- Plain click, drag-select, caret edit, or wheel routing changes. A program with mouse tracking still receives plain clicks.
- OSC 8 is optional. Plain text on the clicked row is enough.
- Choosing a browser by name. No WKWebView. No Markdown-to-HTML conversion.
- Pack format, MCP, session restore, and theme colors stay as they are.

## Users and flows

1. The tab strips show a single hairline. Only the active tab has a left, top, and right border and joins the surface below. Inactive tabs are text (and a hover fill) with no stroke.
2. Selecting `Cargo.toml` in the file tree centers the name in the gray row, level with `Cargo.lock` above it and `README.md` below it.
3. Right-click `README.md` → **Open in Browser** → the default browser opens the file. The same for `.html` / `.htm` / `.markdown` / `.mdx`.
4. The terminal prints `apps/paiku-native/Cargo.toml` and that file exists under the open folder. Command-click the path → the editor preview focuses that file.
5. The terminal prints `https://example.com`. Command-click the URL → the default browser opens it.
6. Command-click `notes.txt` when that path is not inside the open folder → nothing opens, no alert spam.
7. A normal click still selects text or goes to the running program.

## Functional requirements

- **FR1** Only the selected folder tab strokes a border, and only the visual top and the two sides (design: `border-t border-l border-r`). Inactive tabs do not stroke, do not fill, and do not cast a shadow. They are the label only. Hover may fill, still with no stroke. The selected tab fills, strokes left/top/right, covers the shared hairline (`folder_tab_join_y`), and is ordered in front of that hairline on the mode header, the session strip, and the file-name strip.
- **FR2** Keep exactly one 1pt rule on each of those three strips. Do not add a second rule and do not remove the rule.
- **FR3** Tree row text is drawn on the font baseline that centers the em box in the row bounds of the flipped outline view: `baseline_y = row_top + row_h / 2 + (ascender + descender) / 2` (descender is negative). The highlight stays the full row. Do not rely on `titleRectForBounds` alone.
- **FR4** `tree_open_in_browser` and `preview_open_in_browser` open the absolute file with the application `NSWorkspace` returns for an `https://` URL. Do not call `open <file>` for this action.
- **FR5** Command-click (no drag) on the terminal grid reads the visible row at that cell. If the cell has an OSC 8 URI, use that; otherwise take the token under the click. A token is a contiguous run that may include `/`, `.`, `-`, `_`, `:`, and `~`, and may be wrapped in backticks or parentheses.
- **FR6** `http://` and `https://` tokens open with the existing URL open path (`open <url>`), which uses the default browser. Other schemes do nothing.
- **FR7** A path token opens in the editor only when it resolves to an existing file inside `workspace_cwd` (`confine` / no `..` escape). Relative paths are relative to that folder. `path:line` may open the file; jumping to the line is not required. Directories do not open.
- **FR8** Command-click is not forwarded to the PTY. Plain click, drag, and mouse-tracking reports stay as they are.
- **FR9** Missing targets fail quietly (no modal). A real open failure may use the existing status or alert path.

## Acceptance criteria

- [ ] AC1 Mode, session, and file-name strips each show one separator, not two. Only the active tab has a left, top, and right border. Inactive tabs have no border. The active tab still opens through the separator.
- [ ] AC2 Selected `Cargo.toml` (and any other selected or hovered row) is vertically centered in its highlight and aligned with neighboring rows.
- [ ] AC3 Right-click a `.md` and an `.html` → Open in Browser uses the default web browser, not Xcode or the extension’s default editor.
- [ ] AC4 Command-click a path that exists under the open Terminal folder opens it in the editor preview (focus an existing preview tab; do not duplicate).
- [ ] AC5 Command-click an `https://` URL opens the default browser.
- [ ] AC6 A path outside the open folder does not open. A plain click does not open anything.
- [ ] AC7 Drag-select, copy, paste, scroll, and last-tab recreate still work. No WKWebView.

## Test plan

- Unit-test token parsing: URL, relative path, absolute path inside a temp root, `path:line`, backtick wrapping, a name that does not exist, a path with `..` that escapes the root.
- Unit-test that the folder-tab stroke is not a closed bottom edge (or that the bottom stroke is omitted) while the fill remains a closed shape.
- `cargo test --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native` for the touched tests.
- Do not launch a second Paiku against the user’s `~/.paiku` or `:8787`. Smoke with an isolated `HOME` if a launch is required. Do not install over `/Applications/Paiku.app` until both parts of this slice are in the tree.

## Handoff

- Chrome (FR1–FR3): `apps/paiku-native/src/ui/widgets.rs` (`folder_tab_path` / `DocTab::drawRect`), `apps/paiku-native/src/ui/terminal.rs` and `apps/paiku-native/src/app.rs` (hairline z-order only), `apps/paiku-native/src/ui/file_tree.rs` (`PaikuTreeCell` drawing).
- Links and browser (FR4–FR9): `apps/paiku-native/src/term_view.rs` (command-click), `apps/paiku-native/src/ui/terminal.rs` (`open_path_default` / preview open), `apps/paiku-native/src/updater.rs` `open_url` for http(s).
- Next: p-dev implements, p-qa checks AC1–AC7. p-pm does not PASS on code inspection alone.

### paiku-dev implementation note (FR4–FR9)

- Requirements: `docs/superpowers/specs/2026-12-12-paiku-terminal-links-and-chrome-lines-requirements.md` (links and browser only; FR1–FR3 not touched)
- Changed: `apps/paiku-native/src/link_token.rs` (new), `apps/paiku-native/src/main.rs`, `apps/paiku-native/src/term_view.rs`, `apps/paiku-native/src/ui/terminal.rs`, `apps/paiku-native/src/updater.rs`
- Tests run: `CARGO_TARGET_DIR=$TMPDIR/paiku-native-target-links cargo test --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native -- link_token -- --test-threads=8` → **ok, 7 passed**
- Command-click: `mouseUp` with Command, no drag, click count 1 reads an OSC 8 URI via `ghostty_grid_ref_hyperlink_uri` when libghostty-vt has one, otherwise the plain row token. The token is dispatched on the next main-queue turn to `TerminalController::open_term_link` (hook installed in `wire_actions`). A file inside `workspace_cwd` calls `open_or_focus_preview` (no duplicate tab). `http://` / `https://` call `updater::open_url` (`open <url>`). The gesture returns before any PTY write. Plain click, drag-select, caret edits, paste, and wheel routing are unchanged.
- Default browser: `tree_open_in_browser` and `preview_open_in_browser` call `updater::open_file_with_default_browser`. That asks `NSWorkspace.URLForApplicationToOpenURL(https://example.com)` and runs `open -a <that app> <file>`. It does not call `open <file>`.
- Known gaps vs acceptance: no line jump for `path:line`. Token characters are ASCII alphanumerics plus `/ . - _ : ~`, so spaces and `?&=%#` cut the token. Parentheses and backticks are wrappers, so a `(` inside a URL ends it. Other schemes (including a non-workspace `file://`) do nothing, quietly. URL launch failure sets the status label; missing and out-of-root paths do not alert. No click mouse-report path existed to change; wheel reports are untouched. No GUI smoke (would open the user's browser). FR1–FR3 chrome/tree work is a different change. Ready for paiku-qa on AC3–AC7.
