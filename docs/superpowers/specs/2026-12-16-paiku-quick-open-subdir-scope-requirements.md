# Go to File — subdir search scope — Requirements

**Date:** 2026-12-16  
**Owner:** p-ceo  
**Status:** PASS (p-pm / p-qa) — branch `feature/quick-open-subdir-scope`  

**Related:** `ui/quick_open.rs`, `paiku-host` `workspace_fs` (`QuickOpenPathIndex`, `index_workspace_files`, `search_workspace_contents`); designs / parity: `design/command-p-search-modal.html`, [`2026-12-14-paiku-modal-ux-parity-requirements.md`](2026-12-14-paiku-modal-ux-parity-requirements.md), [`2026-12-14-paiku-quick-open-index-and-content-search-requirements.md`](2026-12-14-paiku-quick-open-index-and-content-search-requirements.md); agent-kb [`paiku-terminal.md`](../../agent-kb/paiku-terminal.md) §⌘P.  
**Prerequisite polish (separate PR OK):** few-hit list top-align; skip dirs ending in `-target` (e.g. `.paiku-native-target`).

## Problem

⌘P always indexes the full Open Terminal Folder. On large repos (or repos with noisy trees), path and content search feel broad and slow to scan visually. Users want to **narrow search to a subdirectory** without changing the Terminal folder itself. The header folder chip today is display-only (basename), so there is no discoverable control for scope.

## Goals

- Let the user pick a **subdir inside** the Open Terminal Folder as the active Go to File search scope.
- Chip shows a **workspace-relative** path when scoped (e.g. `apps/paiku-native`); full-tree stays basename (current taste).
- Files and Content modes both honor the same scope.
- UX matches Paiku modal taste: cream panel, Instrument Sans / mono chip, sheet (not blocking `runModal` while the grid ticks), no WKWebView, no novelty chrome.

## Non-goals

- Searching **outside** the Open Terminal Folder (no alternate disk root for ⌘P).
- Changing Open Terminal Folder / tree / session cwd when scope changes.
- Persisting scope across launches (`~/.paiku/…`) — in-memory for the session is enough.
- Recent-subdir menu, path-prefix typing as the only scope mechanism, or a second panel.
- New keyboard shortcuts solely for scope (chip click / sheet is enough; Esc still dismisses Go to File, not a nested sheet first — sheet owns its own cancel).
- Rebuilding the warm path index on every scope change.
- Semantic search, globs, multi-root, or relaxing ignore rules (still skip `.git` / `node_modules` / `target` / `*-target` / peers; no outbound symlinks).

## Users & flows

1. User has Open Terminal Folder set. Opens ⌘P — panel + focus as today; chip shows workspace basename; search is whole tree.
2. User clicks the folder chip → **directory sheet** opens, starting at the current scope (or Terminal root). They pick a folder **under** that root (or the root itself). Cancel → scope unchanged; search field keeps focus when the sheet closes.
3. Chip updates to relative path (`apps/paiku-native`), middle-truncated if needed. Files filter and Content scan use that subdir only. Result rows still show **paths relative to the Terminal root** (open/preview/reveal unchanged).
4. User picks the Terminal root again (or navigates the sheet to it and confirms) → scope clears; chip back to basename.
5. Open / Clear / Reload Terminal Folder → scope resets to whole root (and index invalidation rules unchanged).

## UX taste (must)

- Chip reads as a **control**, not dead label: clickable, subtle hover/press if cheap in AppKit, tooltip **“Search in folder…”** (or equivalent short copy). Alignment stays header-right; do not crowd Files | Content.
- Sheet: `beginSheetModalForWindow` / completion-handler style (same family as Open Terminal Folder / pack chooser) — **never** `runModal` on the hot path while TermView ticks.
- Refuse picks outside the Terminal root (resolve + containment check); if the user escapes the sandbox somehow, ignore and keep prior scope.
- Empty / no-workspace: chip hidden or inert as today; no sheet without a root.
- Copy stays agent-agnostic and calm; no vendor names; no engine badges in the panel.

## Functional requirements

- FR1 **Scope state.** `QuickOpenController` holds an optional workspace-relative scope (`search_scope`). `None` / empty = entire Terminal folder. Absolute paths on disk for the sheet start from `workspace_cwd.join(scope)`.
- FR2 **Chip control.** Clicking the chip (when a workspace exists) presents the directory sheet. Label: basename when unscoped; relative path when scoped; single-line mono small; truncate with middle ellipsis when wider than the chip slot.
- FR3 **Containment.** Chosen directory must be the Terminal root or a descendant (after symlink resolve consistent with indexer policy). Outside → no change.
- FR4 **Files mode.** Keep warm index keyed to Terminal root. Before path filter, keep only indexed paths under `scope/` (prefix with `/` boundary so `app` does not match `apps`). Caps and 2-char minimum unchanged.
- FR5 **Content mode.** `search_workspace_contents` (or equivalent) runs with filesystem root = scoped absolute path; returned hit paths remapped or stored as Terminal-root-relative so Open/preview match today. Min 3 chars, caps, cancel/supersede unchanged.
- FR6 **Reset.** Open Terminal Folder, Clear workspace, and Reload folder clear `search_scope`. Changing root also clears it.
- FR7 **No index rebuild on scope.** Scope change must not force a full re-walk of the Terminal root; refilter immediately from the warm list. Content search may walk only the subdir.
- FR8 **List layout.** Short result lists stay top-aligned under the search field (document height ≥ clip; same pattern as session picker / prior polish).

## Acceptance criteria (for p-qa)

- [ ] AC1 With Terminal folder open, click chip → directory sheet; pick `apps/paiku-native` (or any real subdir) → chip shows that relative path.
- [ ] AC2 Files query that previously matched outside the subdir no longer lists those paths; matches inside still appear with Terminal-root-relative paths.
- [ ] AC3 Content mode with the same scope only hits files under that subdir; Open still opens the correct preview path.
- [ ] AC4 Cancel on the sheet leaves prior scope and does not dismiss Go to File.
- [ ] AC5 Choosing the Terminal root restores full-tree search and basename chip.
- [ ] AC6 Open / Clear / Reload Terminal Folder clears scope.
- [ ] AC7 Sheet cannot apply a folder outside the Terminal root.
- [ ] AC8 Scope change does not hitch like a full sync re-index; panel stays responsive.
- [ ] AC9 No workspace → chip not usable to open an unbound sheet; empty state unchanged.
- [ ] AC10 Host unit tests cover prefix scoping / containment helpers where pure logic exists; native smoke optional (`PAIKU_DEV_SMOKE_*` only if already patterned).

## Test plan sketch

- Unit (`paiku-host`): filter paths by relative scope prefix with boundary; reject outside-root candidates; `*-target` skip still green.
- Manual: large repo as Terminal folder → scope to one package → Files + Content; cancel sheet; reset via choosing root; Reload folder clears chip to basename; confirm 1–2 hits still top-aligned.

## Handoff

- Invoke **p-pm** with this path. One Dev→QA pass; merge carefully with any open Quick Open polish PR.
- Update `AGENTS.md` and `docs/agent-kb/paiku-terminal.md` in the **same turn** behavior ships (pipeline standing rule). Do not bump release unless asked.
- After ship, **p-helper** (or PM) may add a short maintenance note under pack/helper KB if useful; not a gate for PASS.

### p-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-16-paiku-quick-open-subdir-scope-requirements.md`
- Changed: `apps/paiku-host/src/workspace_fs.rs` (scope helpers + tests), `apps/paiku-native/src/ui/quick_open.rs` (chip button + sheet + filter/content scope), `AGENTS.md`, `docs/agent-kb/paiku-terminal.md`
- Branch: `feature/quick-open-subdir-scope` (from polish `fix/quick-open-list-align-and-target-skip`)
- Tests run: `cargo test --manifest-path apps/paiku-host/Cargo.toml --lib workspace_fs` (15 ok); `cargo check --manifest-path apps/paiku-native/Cargo.toml` (ok)
- Known gaps vs acceptance: manual AC sheet flows need p-qa smoke on a live build
- Ready for: p-qa
