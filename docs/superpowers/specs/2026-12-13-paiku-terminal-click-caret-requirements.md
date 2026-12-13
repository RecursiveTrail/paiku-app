# Click to place the terminal caret — Requirements

**Date:** 2026-12-13
**Owner:** p-ceo
**Status:** Ready for p-dev
**Related:** TermView FR7 caret edits in `apps/paiku-native/src/term_view.rs` (`plan_click_caret`, `on_mouse_up`). Arrow encoding is `encode_key` / `arrow`. Wheel routing already knows DECCKM (`wheel.rs`).

## Problem

While typing in the terminal, a mouse click does not move the caret. `plan_click_caret` returns no bytes unless the viewport is pinned, the screen is the primary screen, and the click is on the cursor’s row. A fullscreen agent (Grok, Claude) is the alternate screen, so every click is dropped. On a shell prompt the same row check is the only place a click can land, and the bytes it sends are always `ESC [ D` / `ESC [ C`, which a program that turned on application cursor keys will ignore.

## Goals

- A click on the row where the caret is, while that row is the live input, moves the caret to the column that was clicked.
- This works at a shell prompt and in a fullscreen program’s input row.
- Left and right use the same sequences the Left and Right keys send, including application cursor keys when that mode is on.

## Non-goals

- Moving the caret on any row other than the cursor’s row. Scrollback and earlier output stay read-only. Sending Up or Down would recall shell history.
- A click while the viewport is scrolled into history. That click does not move the caret and does not jump the viewport.
- Reporting mouse clicks to the program (SGR / X10 button reports). Wheel reporting stays as it is. Drag-select and ⌘C stay as they are.
- Command-click file open and plain http(s) click. Those stay and do not also move the caret.
- Wrapped input that occupies rows above the cursor. Only the cursor’s row is clickable in this slice.
- A release tag.

## Users & flows

1. The user types `echo hello` at the shell prompt and clicks the `h`. The caret moves to that character. Clicking past the end of the typed text leaves the caret at the end of the input. Clicking the prompt glyph does not walk into the prompt; the caret stops at the first editable column.
2. The user is typing in a fullscreen agent. A click on the caret’s row moves the caret along that row. A click on an earlier row selects text and does not send arrows.
3. The user has scrolled up into history and clicks. The caret does not move.

## Functional requirements

- FR1 **Cursor row, live bottom.** When the viewport is pinned and the caret is visible, a plain click (no drag, not a link click) on the caret’s row writes the left/right bytes that place the caret on the clicked column. Clamp to the editable run already defined by `input_end` (stop at the first never-written cell so a right prompt is excluded). Do not send Up or Down.
- FR2 **Alternate screen.** The same click works when the alternate screen is active. `plan_click_caret` must not return empty only because `alt_screen` is true.
- FR3 **Arrow bytes.** The sequences match Left and Right from `encode_key`. When DEC private mode 1 (DECCKM) is set, both the keys and this click use application cursor keys (`ESC O D` / `ESC O C`). When it is unset, both use `ESC [ D` / `ESC [ C`.
- FR4 **Other clicks.** A different row, a scrolled-up viewport, a drag, a command-click link, and a plain http(s) click do not write caret-move bytes.

## Acceptance criteria (for p-qa)

- [ ] AC1 At a shell prompt, after typing `echo hello`, a click on `h` moves the caret there. A click past the last character leaves the caret at the end of `hello`.
- [ ] AC2 With the alternate screen on and the caret on a row of typed text, a click on an earlier column of that row produces the same left/right bytes as the primary-screen case. A click on a different row produces no bytes.
- [ ] AC3 With DECCKM on, the click bytes are `ESC O D` / `ESC O C`. With DECCKM off, they are `ESC [ D` / `ESC [ C`. Keyboard Left/Right use those same sequences.
- [ ] AC4 A click while the viewport is not pinned produces no caret-move bytes. Drag-select on scrollback still copies.
- [ ] AC5 `cargo test` covers AC2 and AC3. Existing FR7 delete-selection tests still pass.

## Test plan sketch

- Automated: extend `plan_click_caret` tests so an alt-screen snapshot on the cursor row returns arrow bytes, a different row returns none, and the arrow helper takes the DECCKM flag. Do not require a live shell for the unit tests.
- Manual: type at the zsh prompt and click inside the command. Open a fullscreen agent, click inside its input row, then click an older row and confirm the caret stays put.

## Handoff

- Next: **p-pm** drives **p-dev** then **p-qa** to a usable PASS.
- Do not commit, tag, or publish a release unless the user says ship.
- `term_view.rs` already has an uncommitted theme-palette and selection-seam change (`palette`, `pixel_bleed`, overlapping cell fills). Leave that intact.
- Other teams may be editing Markdown preview and the editor find bar. Do not revert their files. This slice is the click path in `term_view.rs` and the shared arrow helper.
- After tests pass, install with `CARGO_TARGET_DIR` under `$TMPDIR`, `DEVELOPER_DIR` for Xcode, `./scripts/bundle-paiku-native.sh`, copy to `/Applications/Paiku.app`, `xattr -cr`, ad-hoc `codesign`. Do not launch a second Paiku and do not kill the running one.

### p-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-terminal-click-caret-requirements.md`
- Changed: `apps/paiku-native/src/term_view.rs` (`plan_click_caret` no longer returns empty because the alternate screen is active; `arrow` takes the DECCKM flag and is shared by click-to-caret and keyboard Left/Right; `on_mouse_up` / `on_key` sample `wheel_modes().app_cursor`). `input_end` and the command-click / plain http(s) returns are unchanged. Selection-delete still sends CSI left/right. Theme palette / selection-seam edits in the same file were left in place. One sentence added to the product-grid note in `AGENTS.md` and `docs/agent-kb/paiku-terminal.md`. No version bump, no CHANGELOG release.
- Tests run: `CARGO_TARGET_DIR=${TMPDIR}/paiku-native-target-027` `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` `cargo test --offline --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native -- fr7` → 11 passed (including `fr7_click_caret_alt_screen_and_decckm_match_left_right`, `fr7_click_moves_caret_on_input_line_only`, the delete-selection tests, and `fr7_native_active_line_edits_match_bridge`). `encode_key_enter_and_arrows` passed.
- Known gaps vs acceptance: none for AC1–AC5. Delete-on-selection still uses CSI arrows when DECCKM is on (outside this slice). Live window click was not run (do not launch Paiku).
- Ready for: p-qa

### p-qa report
- Build under test: release `dist/Paiku.app` copied to `/Applications/Paiku.app` (ad-hoc signature, `codesign --verify --deep --strict` passed). Unit tests ran against the same sources.
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-terminal-click-caret-requirements.md`
- Acceptance criteria: 5 passed / 5 total
- Automated: `cargo test --offline … -- fr7` 11 passed; `encode_key_enter_and_arrows` passed. AC1: `$ echo hello` click on column 7 (`h`) is five `ESC [ D`; click past the input end is empty. AC2: alt-screen click on the caret row returns the same left bytes; a different row and an unpinned viewport return empty (bridge and native). AC3: DECCKM on → `ESC O D` / `ESC O C` for the click and for key codes 123/124; DECCKM off → `ESC [ D` / `ESC [ C`; Up stays `ESC [ A`. AC4: unpinned viewport returns no bytes; drag/selection helpers and the early command-click and http(s) returns are unchanged. AC5: the new test plus existing FR7 delete tests passed.
- Manual / smoke: live zsh / fullscreen click was not opened. Launch was forbidden. The bytes `on_mouse_up` writes are the ones the unit tests assert.
- Regressions found: none
- p-pm gate needed?: yes
- Verdict: PASS
- Next: ship (no commit, tag, or push)

### p-pm completion gate
- Slice: click on the caret row moves the caret on the primary and alternate screens with DECCKM-aware left/right sequences
- Surfaces touched: TermView click path and shared `arrow` helper; product-grid sentence in `AGENTS.md` and `docs/agent-kb/paiku-terminal.md`
- Acceptance: [x] all AC checked by p-qa with evidence
- Usability smoke: [x] pass — byte plan for the shell prompt, alt screen, other row, unpinned viewport, and DECCKM on/off. Live window not opened (do not launch).
- Maintenance notes (p-helper): [x] N/A small
- Repo docs updated if required by project: [x] yes
- Gaps: selection-delete still sends CSI left/right when DECCKM is on. Keyboard Up/Down stay CSI. No commit, tag, or push.
- Verdict: PASS
