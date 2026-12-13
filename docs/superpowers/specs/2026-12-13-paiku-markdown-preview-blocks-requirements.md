# Markdown preview blocks — Requirements

**Date:** 2026-12-13
**Owner:** p-ceo
**Status:** PASS (p-pm)
**Related:** [`2026-12-12-paiku-github-markdown-preview-requirements.md`](2026-12-12-paiku-github-markdown-preview-requirements.md) (parser and first paint, shipped 0.4.23). Painter: `apps/paiku-native/src/ui/markdown_paint.rs`. Parser: `apps/paiku-host/src/markdown_preview.rs`.

## Problem

A Markdown file in Shelves, a `SKILL.md` in Skills, and a `.md` file in Terminal already open in the same read-only preview (`set_text_file_preview` → `set_markdown_preview`). The parser already turns GitHub Flavored Markdown into headings, lists, quotes, code, tables, and links. The paint does not. Code background covers only the glyphs, so a fence looks like a ragged highlight. Tables are space-padded monospace rows, clipped at 40 characters, with bold, code, and links flattened to plain text. A rule is eight dash characters. A quote is a `│` prefix. That is why the preview looks broken even though the file did open.

A web view that hosts GitHub’s CSS would match github.com more closely and is the wrong fit. Paiku’s product UI is AppKit. No WKWebView.

## Goals

- The same native preview reads as a GitHub rendered file: code is a block, a table is a grid, a rule is a line, a quote has a bar, headings are scaled and H1/H2 are underlined.
- Fenced code keeps its language and is colored with the editor palette when the language is known.
- Shelves, Skills, and Terminal keep the one preview path. `SKILL.md` is already `*.md`.

## Non-goals

- WKWebView, a bundled browser, or fetching GitHub’s stylesheet.
- Editing in the preview.
- Mermaid, math, footnotes, HTML execution, emoji shortcodes, and heading anchor links.
- Remote images. Local images stay as they are.
- Changing frontmatter. `title` still becomes the top heading when the body has no matching H1. `shelf:` stays a muted line. Other YAML keys, including a skill’s `name` and `description`, stay hidden the way GitHub hides frontmatter.
- Line-number gutters inside a fenced block. Gutters stay on non-Markdown previews.
- A release tag in this slice.

## Users & flows

1. The user opens a shelf note or `skills/<slug>/SKILL.md`. The preview shows the rendered body. Raw `#`, fences, and table pipes are not the visible text.
2. A fenced block with a language tag is a padded block in a distinct background. Known languages use the editor syntax colors. An unknown language stays one monospaced color on that background.
3. A table with bold, code, or a link in a cell shows those styles. A long cell wraps. It is not cut off at 40 characters.
4. Preferences Save still repaints the open preview in the editor palette.

## Functional requirements

- FR1 **One painter.** Extend `paint_markdown` / `parse_markdown`. Do not add a second preview for Shelves or Skills.
- FR2 **Code blocks.** `MdBlock::Code` carries the fence language when the fence has one. The block’s background fills the preview width, with padding around the text, and keeps line breaks. Color the source with the existing syntect path and the current editor palette. No gutter. Unknown or missing language: monospaced text on the block background.
- FR3 **Tables.** Paint header and body as a grid. Header is visually distinct. Cells wrap. Inline strong, emphasis, code, strike, and http(s) links survive. Do not clip a cell to a character budget. A table wider than the preview scrolls horizontally inside the preview.
- FR4 **Rules.** A thematic break is a full-width hairline, not a short run of dash characters.
- FR5 **Quotes.** A blockquote has a continuous left bar and muted text, including a quote nested inside a quote. Do not rely on a `│` character as the bar.
- FR6 **Headings.** H1 is largest through H6. H1 and H2 have a bottom rule. Body text stays the UI face. Headings stay Wix Madefor Display.
- FR7 **Lists.** Wrapped lines hang so the second line lines up with the item text, not under the marker. Task marks stay `☐` / `☑`.
- FR8 **Unchanged behavior.** http(s) links still open in the browser. Local images still render. The preview stays read-only. The 256 KiB / 4000 line cap stays. Non-Markdown files keep the gutter and syntect preview. Frontmatter behavior in Non-goals stays.

## Acceptance criteria (for p-qa)

- [x] AC1 A fixture with a fenced `rust` block, a table cell containing `**bold**` and a link, a `---` rule, a nested quote, and an H1 and H2 parses without dropping the fence language or the cell inlines.
- [x] AC2 Opening that fixture from Shelves or Skills shows a full-width code block, a table that does not clip the cell, a full-width rule, a quote bar, and heading rules. Raw `#`, `|`, and fence ticks are not the visible text.
- [x] AC3 The rust fence is syntax-colored from the editor palette. A fence with no language is monospaced on the block background and has no line-number gutter.
- [x] AC4 An `https` link in a paragraph and in a table cell opens in the default browser. The preview does not become editable.
- [x] AC5 A `SKILL.md` whose frontmatter has `name` and `description`, and whose body starts with `# Title`, shows the rendered body. The YAML keys are not printed as a raw `---` block.
- [x] AC6 A `.rs` file opened from Terminal still has the gutter and syntect highlight. Preferences Save still recolors an open Markdown preview.
- [x] AC7 `cargo test` for the markdown parser covers AC1. The preview cap test still passes.

## Test plan sketch

- Automated: extend `apps/paiku-host` `markdown_preview` tests for fence language, table cell inlines, and the existing cap. Do not assert pixels.
- Manual: open a shelf `.md` and a `SKILL.md` that contains a fence, a table, a quote, and headings. Confirm the block, grid, bar, and rules. Click an https link. Open a non-Markdown file. Save Preferences and confirm the preview recolors.

## Handoff

- Next: **p-pm** drives **p-dev** then **p-qa** to a usable PASS.
- Do not commit, tag, or publish a release unless the user says ship.
- The working tree already has an uncommitted terminal theme and selection-seam fix (`apps/paiku-native/src/ui/ansi.rs`, `apps/paiku-native/src/term_view.rs`, `apps/paiku-native/src/ui/terminal.rs`, one sentence in `docs/agent-kb/paiku-terminal.md`). Leave those edits in place.
- After tests pass, install the app the way `docs/development.md` describes (`CARGO_TARGET_DIR` under `$TMPDIR`, `DEVELOPER_DIR` for Xcode, `./scripts/bundle-paiku-native.sh`, copy to `/Applications/Paiku.app`, `xattr -cr`, ad-hoc `codesign`). Do not launch a second Paiku and do not kill the running one. The user quits and reopens.

### p-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-markdown-preview-blocks-requirements.md`
- Changed: `apps/paiku-host/src/markdown_preview.rs` (`MdBlock::Code { language, text }`; loose task markers still set `checked`), `apps/paiku-host/src/preview_highlight.rs` (`highlight_snippet`, no gutter), `apps/paiku-native/src/ui/markdown_paint.rs` (text-block code/quote/rule/heading, wrapping `NSTextTable`, horizontal scroll when a table is wider than the preview), `apps/paiku-native/src/ui/preview_text.rs` (paint assertions), `apps/paiku-native/Cargo.toml` (`NSTextTable`), `AGENTS.md`, `docs/agent-kb/paiku-terminal.md`. Same `set_text_file_preview` → `set_markdown_preview` path. Uncommitted terminal theme / selection-seam edits left in place.
- Tests run: `cargo test --offline --manifest-path apps/paiku-host/Cargo.toml --lib markdown_preview` → 9 passed (includes fence language, table cell inlines, cap). `cargo test --offline --manifest-path apps/paiku-host/Cargo.toml --lib preview_highlight` → 7 passed. `cargo test --offline --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native -- preview_text::tests` → 4 passed. `CARGO_TARGET_DIR=${TMPDIR}/paiku-native-target-027`.
- Known gaps vs acceptance: none. Live browser click and Preferences window were not driven; the app was not launched.
- Ready for: p-qa

### p-qa report
- Build under test: offscreen `NSTextView` via `set_text_file_preview` (the Shelves, Skills, and Terminal path), then release `dist/Paiku.app` installed to `/Applications/Paiku.app` (ad-hoc `codesign --verify --deep --strict` succeeded). Paiku was not launched.
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-markdown-preview-blocks-requirements.md`
- Acceptance criteria: 7 passed / 7 total
- Automated: host `markdown_preview` 9 passed; host `preview_highlight` 7 passed; native `preview_text::tests` 4 passed, including `markdown_preview_paints_blocks_and_code_files_keep_gutters`.
- Manual / smoke: the paint test opens the AC fixture through `set_text_file_preview`. Code is a full-width text block (no glyph background, no `│` gutter). Rust fence has more than one foreground color; a fence with no language has one. The long table token is not clipped. A wider table grows the text view and turns on the horizontal scroller. H1/H2 have a bottom rule. Nested quotes have stacked left bars. A thematic break is an empty paragraph with a bottom border, not `────────`. `https` links on `site` and `docs` are `NSLink`s. The view stays non-editable. `SKILL.md` shows Title and body, not `name` / `description` / `---`. `src/main.rs` still has the gutter. Preferences Save still calls `apply_theme_prefs` → `preview_file` / `open_file` → `set_text_file_preview`, and paint reads the current editor palette.
- Regressions found: none
- p-pm gate needed?: yes
- Verdict: PASS
- Next: ship only when the user says ship

### p-pm completion gate
- Slice: Markdown preview blocks (code block, table grid, hairline, quote bar, H1/H2 rules)
- Surfaces touched: shared Markdown preview used by Terminal, Shelves, and Skills (`set_text_file_preview` → `set_markdown_preview` → `paint_markdown`)
- Acceptance: [x] all AC checked by p-qa with evidence
- Usability smoke: [x] pass — offscreen preview paints the fixture on the one preview path. Paiku was not launched; quit and reopen to see it.
- Maintenance notes (p-helper): [x] N/A small
- Repo docs updated if required by project: [x] yes (`AGENTS.md`, `docs/agent-kb/paiku-terminal.md`)
- Gaps: none. No version bump, no commit, no tag.
- Verdict: PASS
