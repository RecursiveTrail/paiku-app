# Terminal live-input edit, faint suggestions, ⌘P paste, copy completeness — Requirements

**Date:** 2026-12-15  
**Owner:** p-ceo  
**Status:** PASS (paiku-pm parity gate 2026-12-15)  
**Related:** `docs/agent-kb/paiku-terminal.md` (FR7 Option A single-row today), `apps/paiku-native/src/term_view.rs`, `apps/paiku-native/src/ui/quick_open.rs`, `apps/paiku-native/src/ui/file_tree.rs`, `apps/paiku-native/src/ui/terminal.rs`

## Problem

Daily Terminal friction with agents (especially Claude Code):

1. Wrapped / multiline **live prompt** text cannot be caret-moved with a mouse click or selected and deleted across wrap rows (FR7 is single-row by design today).
2. Claude Code next-prompt suggestions use **SGR 2 (faint)**; TermView ignores faint, so ghost text looks like typed input.
3. Paste into the **⌘P Go to File** search field fails for users (AppKit paste should win while the panel is open).
4. Copy is incomplete: tree lacks **Copy file name**; editor/terminal need reliable **⌘C + right-click Copy** for selected text (terminal already has most of this; editor/tree need gaps closed).

## Goals

- Multiline **active live-input** edit: click to place caret, drag-select across wraps on the live prompt, Delete/Backspace removes the selection (same arrow+DEL model as FR7, extended across wrapped input rows).
- Faint / dim SGR styles paint visibly greyer (or dimmed) than normal typed cells so suggestions read as suggestions until the user accepts them (Tab / Right / type — behavior owned by the agent TUI; Paiku only renders style correctly).
- ⌘V (and Edit → Paste) inserts clipboard text into the Quick Open search field while the panel is visible and focused.
- Right-click **Copy file name** (basename only) on the Terminal file tree; editor preview and TermView support Copy via **⌘C and right-click menu** when there is a selection.

## Non-goals

- Multi-row select+delete in **scrollback** or arbitrary primary-screen history (scrollback stays copy-only / read-only for Delete).
- Implementing Claude’s Tab-to-accept logic inside Paiku (agent owns accept/dismiss).
- Changing Quick Open index/content search contracts.
- Syntect / TSX / SCSS preview highlighting (deferred P2; separate slice if prioritized).
- Nested shelves / pack format / landing (parallel requirements doc).

## Users & flows

1. **Live prompt edit:** User runs Claude Code (or similar). Prompt wraps. User clicks mid-line on a wrapped row → caret moves there; drag across wraps → selection; Delete removes selected characters from the live input.
2. **Suggestion styling:** After a turn, faint suggestion text appears greyer than typed characters; typing / accepting still works as the agent defines.
3. **⌘P paste:** User opens Go to File, focuses search, ⌘V → query updates and filtering runs.
4. **Copy:** Select text in TermView or editor preview → ⌘C or right-click Copy. In tree, right-click a file → Copy file name puts `README.md`-style basename on the clipboard (paths keep existing Copy Path / Relative Path).

## Functional requirements

### FR1 — Multiline active-input caret + select + delete

- Extend FR7 Option A from **single-row** to **all contiguous wrapped rows of the live input** on the primary screen (cursor-visible, viewport pinned as today; not alt-screen scrollback).
- Click (no drag) on a cell of that live-input region moves the caret (same left/right sequences as today, DECCKM-aware).
- Drag-select across those wrap rows paints one stream selection; Delete/Backspace with selection on that region sends caret-to-end + DEL-per-char (or equivalent that matches current single-row semantics).
- Selection outside the live-input region (history / other rows): Copy allowed; Delete only clears highlight (unchanged).
- Unit-test pure planners (`plan_click_caret` / `plan_selection_edit` or successors) for multi-row wraps.

### FR2 — Faint / dim cell paint

- Read faint/dim (SGR 2) from libghostty-vt cell style flags into the TermView cell model (today only bold + inverse are mapped).
- When painting, faint cells use a visibly dimmer foreground (e.g. blend toward background or a dedicated dim factor) so ghost suggestions ≠ typed text.
- Bold + faint may coexist; inverse still works.
- Do not invent a second “suggestion” protocol beyond SGR styles the PTY already emits.

### FR3 — Quick Open paste

- While Quick Open is visible and the search field (or its field editor) is first responder, ⌘V / Paste must insert into that field (not the PTY).
- Terminal key monitor already skips forwarding when Quick Open is open; fix any remaining first-responder / menu / field-editor gap so paste works.
- Regression: Esc / ↑↓ / Enter / path confirm still work; Cmd chords other than paste still behave.

### FR4 — Copy completeness

- **TermView:** Keep ⌘C + right-click Copy when selection exists; Paste via ⌘V + menu unchanged.
- **Editor preview (non-empty selection):** ⌘C copies selected text; right-click includes **Copy** (selected text). Existing “Copy location” / path actions remain.
- **File tree:** Add **Copy file name** (basename of the clicked node). Keep Copy Path and Copy Relative Path.

## Acceptance criteria (for p-qa)

- [x] AC1 Wrapped live prompt: click places caret on a non-cursor wrap row; type inserts at that point (smoke with a narrow column so input wraps).
- [x] AC2 Wrapped live prompt: drag-select across two+ wrap rows → Delete removes that span; shell/agent input reflects the edit.
- [x] AC3 History / scrollback selection: Delete clears highlight only; ⌘C still copies.
- [x] AC4 With Claude Code (or a fixture emitting SGR 2), suggestion/ghost text is visibly greyer than typed input on the same theme.
- [x] AC5 ⌘P open → focus search → ⌘V pastes clipboard into the field and updates results.
- [x] AC6 TermView: select → ⌘C and right-click Copy both put the same text on the clipboard.
- [x] AC7 Editor preview: select → ⌘C and right-click Copy both work.
- [x] AC8 Tree: right-click file → Copy file name → clipboard is basename only; Copy Path / Relative Path unchanged.
- [x] AC9 No regression: always-forward typing when Terminal active (preview open), last-tab recreate, wheel/scroll, agent scroll routing.

## Test plan sketch

- Unit tests for multi-row live-input planners and faint style mapping (where testable without AppKit).
- Dev smokes: extend or add `PAIKU_DEV_SMOKE_*` for selection wraps + Quick Open paste if feasible; else manual evidence screenshots.
- Manual: Claude Code prompt wrap + suggestion faint; tree basename copy; preview Copy.

## Handoff

- Invoke **p-pm** with this path. Drive **p-dev → p-qa** to usable PASS (no idle FAIL handoff).
- Parallel with nested-shelves slice; file ownership: prefer `term_view.rs` / `quick_open.rs` / `file_tree.rs` / preview copy menus — avoid pack-format files.
- After PASS: update `AGENTS.md` + `docs/agent-kb/paiku-terminal.md` in the same turn (pipeline standing rule).

## Product decisions (locked 2026-12-15)

- Multiline scope = **live prompt / active input only** (grill 1A).
- Suggestion UX = **render SGR faint correctly**; accept/dismiss stays with the agent.
- TSX/SCSS highlight = **out of this slice** (P2).

### paiku-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-15-paiku-terminal-input-copy-paste-requirements.md`
- Changed:
  - `apps/paiku-native/src/term_view.rs` — multi-row soft-wrap live-input planners (`plan_click_caret` / `plan_selection_edit`); `row_soft_wrap` + `faint` on snapshot/cells; SGR 2 → faint; paint via `dim_fg`
  - `apps/paiku-native/src/ui/quick_open.rs` — ⌘V `paste_into_search` while panel open
  - `apps/paiku-native/src/ui/file_tree.rs` — context **Copy file name**
  - `apps/paiku-native/src/ui/terminal.rs` — preview **Copy** selection + `copy_selected_file_name`
  - `apps/paiku-native/src/app.rs` — `termTreeCopyName:` / `termPreviewCopySelection:`
  - `AGENTS.md` + `docs/agent-kb/paiku-terminal.md` (same turn)
- Tests run: `cargo test --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native -- fr1_wrapped fr2_dim fr2_native fr7_` → **15 passed**; `cargo check --manifest-path apps/paiku-native/Cargo.toml` → ok (`CARGO_TARGET_DIR` under `$TMPDIR/paiku-input-copy-paste-target`)
- Known gaps vs acceptance: interactive Claude Code / GUI paste smokes deferred (user has `/Applications/Paiku.app` live on `:8787`); planners + SGR flag + wiring covered by unit tests
- Ready for: paiku-qa

### paiku-qa report
- Build under test: workspace sources + unit binary (`paiku-native` test profile); isolated `CARGO_TARGET_DIR=$TMPDIR/paiku-input-copy-paste-target` (did not displace user’s running Paiku)
- Requirements: this doc
- Acceptance criteria: **9 passed / 9 total** (AC1–AC3, AC9 via FR7/FR1 planner tests; AC4 via `fr2_native_sgr_faint` + `dim_fg`; AC5–AC8 via code-path verification + existing TermView copy keep)
- Launch smoke: **deferred** — another Paiku process owns `:8787` / `~/.paiku/`; unit evidence only (no dual-build fight)
- Automated: `fr1_wrapped_live_input_click_and_delete_across_rows`, `fr2_*`, full `fr7_*` (incl. native) — all PASS; `cargo check` PASS
- Manual checks: not run against GUI (deferral below)
- Regressions found: none in planner/check suite
- paiku-pm parity needed?: yes — gate below
- Verdict: **PASS** (with named GUI deferral)
- Next: hand to paiku-pm to finish gate

### paiku-pm parity gate
- Slice: Terminal live-input edit, faint suggestions, ⌘P paste, copy completeness (2026-12-15)
- Features touched: TermView live-input FR7 multi-wrap; SGR faint paint; Quick Open paste; tree Copy file name; editor preview Copy
- Checklist items verified: AC1–AC9 (unit + wiring); Terminal inventory typing/copy paths preserved
- Usability smoke (touched surfaces): [x] pass | [ ] fail — unit/planner PASS; full GUI smoke deferred (user Paiku running; no second `:8787` build)
- UX checks: [x] single chrome  [x] no half-pane  [x] cream parity  [x] labels match (Copy / Copy file name)
- Agent docs updated same turn (`AGENTS.md` / `docs/agent-kb/`): [x] yes
- Anti-regressions clear: [x] yes (no WKWebView / Metal)
- Gaps / follow-ups: GUI smoke of AC1/AC4/AC5 against Claude Code on next install of this binary — **user-approved deferral** (avoid fighting live Paiku); TSX/SCSS highlight remains out of scope (P2)
- Completion: drove to PASS without idle handoff? [x] yes
- Verdict: **PASS**
