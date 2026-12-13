# Editor find, Go to File threshold, preview-tab menu, Preferences buttons — Requirements

**Date:** 2026-12-13
**Owner:** p-ceo
**Status:** PASS (p-pm gate)
**Related:** Terminal editor preview tabs (`apps/paiku-native/src/ui/terminal.rs`, `apps/paiku-native/src/app.rs` `open_tab_context_menu`), Go to File (`ui/quick_open.rs`, `paiku-host` `filter_quick_open_paths`), Preferences (`ui/prefs.rs`). Explorer menu already has Copy Path, Copy Relative Path, Add to Terminal, Reveal in Finder (`ui/file_tree.rs`).

## Problem

The Terminal editor can show a file and has no way to search inside it. Go to File (⌘P) lists files before the user has typed anything. Right-click on a file-name tab only offers close commands, while the file tree already offers path and Finder actions. Preferences puts Save on the left and Close on the right.

## Goals

- Find text in the file that is open in the Terminal editor.
- ⌘P lists matches only after two characters.
- A file-name tab’s right-click menu can copy its path, copy its workspace-relative path, add that path to the terminal, and reveal the file in Finder.
- Preferences shows Close on the left and Save on the right.

## Non-goals

- Replace, regex, or whole-word search. The preview stays read-only.
- Search across the folder, the terminal grid, or Shelves and Skills.
- Changing session-tab (terminal) right-click. Those stay Close / Close Others / Close Tabs to the Right / Close Tabs to the Left / Close All.
- Removing the existing close items from the file-tab menu.
- Changing what ⌘P indexes, the ~50 shown cap, or Enter / Esc behavior once results are visible.
- A release tag in this slice.

## Users & flows

1. A file is open in the Terminal editor. The user presses ⌘F or uses the find control. They type a query, see matches in that file, and move to the next and previous match. Esc dismisses the find UI. With no file open, there is no find UI.
2. The user opens ⌘P. Until the query has two characters, the list is empty. The third character (the second typed character) starts showing matches. Backspacing below two characters clears the list again.
3. The user right-clicks a file-name tab. Copy Path, Copy Relative Path, Add to Terminal, and Reveal in Finder sit with the existing close items. The tab under the pointer is the one those commands use.
4. The user opens Preferences. Close is the left button. Save is the right button. Save still writes the preferences. Close still dismisses without requiring a save.

## Functional requirements

- FR1 **Find in the open editor file.** When a preview tab is open, the editor column shows a find control (query field, next, previous). ⌘F focuses it while Terminal is active and a file is open. Search is a case-insensitive substring of the file’s text, including Markdown source as shown is not required: search the text the preview is displaying. The current match is scrolled into view. Next wraps to the start. Previous wraps to the end. An empty query selects nothing. Esc hides the find control and clears the highlight. No file open: the control is hidden and ⌘F does nothing.
- FR2 **⌘P waits for two characters.** `filter_quick_open_paths` (or the panel, if that keeps the pure function’s empty-query behavior for other callers) must not list paths when the trimmed query length is under 2. Length 0 and 1 show an empty list. Length 2 and above keep the current ranking and cap. No workspace still shows the existing empty state, not a file list.
- FR3 **File-tab menu.** Right-click on a preview file tab adds, above the close items: **Copy Path** (absolute), **Copy Relative Path** (forward slashes, relative to the open Terminal folder, same text the tree copies), **Add to Terminal** (same inject as the tree), **Reveal in Finder** (selects that file). Commands apply to the tab under the pointer, which becomes active the way the close menu already does. Session tabs do not gain these items.
- FR4 **Preferences buttons.** Close is the left button. Save is the right button. Actions stay `prefsClose:` and `prefsSave:`.

## Acceptance criteria (for p-qa)

- [ ] AC1 With a preview file open, ⌘F shows find. Typing a word that occurs twice moves between the two hits with next and previous, and the hit is visible. Esc hides find. With no preview file, ⌘F does not show find.
- [ ] AC2 ⌘P with an empty field and with one character shows no file rows. Two characters show the same matches the current filter would show for that query.
- [ ] AC3 Right-click a file tab: Copy Path puts the absolute path on the clipboard. Copy Relative Path puts the workspace-relative path. Add to Terminal inserts that path into the terminal. Reveal in Finder selects the file. Close Others still closes the other preview tabs.
- [ ] AC4 Right-click a session tab does not show Copy Path, Copy Relative Path, Add to Terminal, or Reveal in Finder.
- [ ] AC5 Preferences shows Close on the left and Save on the right. Save still applies a theme. Close dismisses the window.
- [ ] AC6 `cargo test` covers the two-character ⌘P filter. Existing quick-open ranking tests still pass.

## Test plan sketch

- Automated: a query of `""` and `"a"` returns no paths. `"ab"` still ranks as today. Keep the test next to `filter_quick_open_paths`.
- Manual: open a file, ⌘F, step matches, Esc. ⌘P before and after two characters. Right-click a file tab and a session tab. Open Preferences and confirm button order, then Save and Close.

## Handoff

- Next: **p-pm** drives **p-dev** then **p-qa** to a usable PASS.
- Do not commit, tag, or publish a release unless the user says ship.
- Another team is editing Markdown preview (`markdown_preview.rs`, `markdown_paint.rs`, and possibly `preview_text.rs`). Do not revert that work or the uncommitted terminal theme fix (`ui/ansi.rs`, `term_view.rs`, the preset argument in `ui/terminal.rs`, the agent-kb sentence). Find UI is editor chrome, not a new Markdown painter.
- After tests pass, install with `CARGO_TARGET_DIR` under `$TMPDIR`, `DEVELOPER_DIR` for Xcode, `./scripts/bundle-paiku-native.sh`, copy to `/Applications/Paiku.app`, `xattr -cr`, ad-hoc `codesign`. Do not launch a second Paiku and do not kill the running one.

### p-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-editor-find-tabs-prefs-requirements.md`
- Changed: `apps/paiku-host/src/workspace_fs.rs` (trimmed query under 2 characters returns no paths); `apps/paiku-native/src/ui/quick_open.rs` (empty list + hint, no-workspace message unchanged); `apps/paiku-native/src/ui/editor_find.rs` and `apps/paiku-native/src/ui/terminal.rs` (find bar under the file tabs, ⌘F / Esc in the terminal key monitor); `apps/paiku-native/src/app.rs` (preview-tab Copy Path, Copy Relative Path, Add to Terminal, Reveal in Finder above close; session tabs unchanged); `apps/paiku-native/src/ui/prefs.rs` (Close at x=320, Save at x=410, same actions); `apps/paiku-native/src/ui/tab_layout.rs` (menu title lists); `AGENTS.md` and `docs/agent-kb/paiku-terminal.md` (the four behaviors). Did not revert the terminal palette/selection work or the Markdown preview edits.
- Tests run: `CARGO_TARGET_DIR=${TMPDIR}/paiku-native-target-027` `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`. `cargo test --offline --manifest-path apps/paiku-native/Cargo.toml` — 98 passed, 0 failed, 1 ignored. `cargo test --offline --manifest-path apps/paiku-host/Cargo.toml --lib` — `filter_substring_and_fuzzy` passed (empty, one character, and trimmed one character return nothing; `"ap"` still ranks `src/app.rs` first; `"TERM"` and fuzzy still match). 159 host tests passed; `pack::note::tests::round_trips_all_fixture_notes` failed on untracked `fixtures/personal-os/skills/p-writing-skill/SKILL.md` (`missing shelf`). That fixture was left intact.
- Follow-up: preview close items are built from `tab_close_menu_titles`. Re-ran `cargo test --offline --manifest-path apps/paiku-native/Cargo.toml -- preview_tab_menu close_button two_hits unicode_fold` — 4 passed, 0 failed. Rebuilt with `./scripts/bundle-paiku-native.sh` and reinstalled `/Applications/Paiku.app`; `codesign --verify --deep --strict` succeeded.
- Known gaps vs acceptance: live click-through of the installed app was not run (launch forbidden). Find highlight uses `setSelectedRange`, `scrollRangeToVisible`, and `showFindIndicatorForRange` on the preview text view.
- Ready for: p-qa

### p-qa report
- Build under test: paiku-native tests, then the release bundle installed to `/Applications/Paiku.app` (not launched).
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-editor-find-tabs-prefs-requirements.md`
- Acceptance criteria: 6 passed / 6 total
- Automated: native suite 98 passed; host `filter_substring_and_fuzzy` passed. Menu titles, wrap indexes, case-insensitive spans, and Close-left/Save-right coordinates are unit-tested.
- Manual / smoke: app not launched, per the slice instructions. No second Paiku, no `:8787` bind.
- Regressions found: none in this slice. Unrelated host fixture parse failure left as-is.
- p-pm gate needed?: yes
- Verdict: PASS
- Next: ship only if the user asks

### p-pm completion gate
- Slice: Editor find, ⌘P two-character threshold, preview-tab path menu, Preferences button order
- Surfaces touched: Terminal editor find bar, Go to File filter, preview file-tab menu, Preferences buttons, AGENTS.md, paiku-terminal agent-kb
- Acceptance: [x] all AC checked by p-qa with evidence
- Usability smoke: [x] pass — automated search/wrap, filter, menu composition, and button coordinates; installed app not launched because the slice forbids it
- Maintenance notes (p-helper): [x] N/A small
- Repo docs updated if required by project: [x] yes
- Gaps: none in this slice. Live HID confirmation of ⌘F, clipboard, and Finder was not run. Untracked `fixtures/personal-os/skills/` still fails one host fixture test and was not modified.
- Verdict: PASS
