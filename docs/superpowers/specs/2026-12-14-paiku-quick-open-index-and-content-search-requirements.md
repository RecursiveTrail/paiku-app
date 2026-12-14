# Go to File warm index + simple workspace content search — Requirements

**Date:** 2026-12-14  
**Owner:** p-ceo  
**Status:** Ready for p-dev (two sub-slices; ship path-index first if split)  
**Related:** `ui/quick_open.rs`, `paiku-host` `index_workspace_files` / `filter_quick_open_paths`, Terminal Open Folder root. Designs: `design/command-p-search-modal.html` (layout is a separate UX slice).

## Problem

⌘P feels slow on open because the panel **re-walks the workspace on every open** (`index_workspace_files`, cap ~2000). Users also want a simple way to search by **keyword in file contents**, not only by path — without building a heavy IDE indexer.

## Goals

- **Sub-slice A — Warm path index:** Opening Go to File feels instant when the folder index is already warm; disk walk is not on the critical path of showing the panel.
- **Sub-slice B — Content search (simple):** From the same Go to File panel (or a clearly labeled mode/tab inside it), search file **contents** in the Open Terminal Folder and open a hit at a sensible line — keep implementation simple and performance-bounded.

## Non-goals

- Semantic / embedding search; cloud indexing.
- Full ripgrep UI (globs, regex toggles, multi-root) in v1 of content search — substring / plain text is enough.
- Tree-explorer keyword filter (deferred).
- LSP / find-references.
- Changing the Open Terminal Folder scope rules (still that root only; still skip `.git` / `node_modules` / `target` and peers; still do not follow outbound symlinks).
- Pixel UX of the panel (separate modal UX slice) — this slice owns behavior and perf; coordinate so UX does not undo caching.

## Users & flows

### A — Path (Go to File)

1. User has Open Terminal Folder set. Opens ⌘P — panel appears immediately with search focused.
2. Types ≥2 characters — path matches from the warm index (cap ~50 shown).
3. After Open folder / Reload folder / external file changes, index refreshes in the background; next ⌘P uses fresh data without blocking first paint when possible.

### B — Content

1. User switches to content/keyword mode (exact chrome from UX slice or a minimal control if UX not yet landed — prefer one clear mode, not two separate windows).
2. Types a query (minimum length TBD in FR; default **3** characters to limit cost).
3. Sees capped results: path + line preview; Enter opens that file in the preview strip and scrolls near the match when possible.
4. Search stays on a background queue; typing cancels or supersedes in-flight work; UI never freezes the Terminal grid.

## Functional requirements

### Sub-slice A — Warm path index

- FR-A1 **Show panel first.** ⌘P must present the panel and focus the field without waiting for a full synchronous `index_workspace_files` on the main thread.
- FR-A2 **Reuse index.** Keep an in-memory path list for the current `workspace_cwd`. Invalidate / refresh on Open Terminal Folder, Clear workspace, Reload folder, and (debounced) filesystem changes under that root when a watcher already exists — otherwise refresh when stale (e.g. older than N seconds or on each open **off** the main thread, applying results when ready).
- FR-A3 **Caps unchanged.** ~2000 indexed / ~50 shown; query &lt; 2 chars still lists no path rows (existing contract). Design “Recent files” empty-query list is **out of scope** unless the UX slice explicitly requires it and PM unblocks — default: keep empty list until 2 chars.
- FR-A4 **No workspace.** Empty-state as today; no walk of `$HOME` / pack.

### Sub-slice B — Content search (simple)

- FR-B1 **Scope.** Same Open Terminal Folder root and ignore rules as path index. Text files only; skip binaries / oversized files (define a per-file byte cap, e.g. 1 MiB).
- FR-B2 **Query.** Plain case-insensitive substring; minimum **3** trimmed characters before search runs. Cap results (e.g. 50 rows, stop early after enough hits).
- FR-B3 **Async.** Work off the main thread; cancel/supersede on new query; never block PTY / TermView.
- FR-B4 **Open.** Confirm opens (or focuses) preview tab and attempts to reveal the match line for code preview; for Markdown preview, open the file and best-effort scroll/highlight without reintroducing the find-crash class of bugs (coordinate with find-crash fix).
- FR-B5 **Simplicity.** Prefer scan-on-demand over a persistent on-disk content index for this slice. If a tiny in-memory cache of recent content hits helps, keep it optional and bounded. Do **not** add SQLite/embeddings.

## Acceptance criteria (for p-qa)

- [ ] AC-A1 With a warm index (folder already opened, index built once), second ⌘P open does not visibly hitch the UI the way a full sync walk did; panel + focus appear promptly.
- [ ] AC-A2 After changing Open Terminal Folder, results are for the new root (no stale paths from the old root).
- [ ] AC-A3 Path filter still requires 2 characters; caps and ignore rules unchanged.
- [ ] AC-B1 Content mode with a 3+ character query that exists in multiple files returns capped hits with path + line context.
- [ ] AC-B2 Short queries (&lt;3) do not start a heavy scan.
- [ ] AC-B3 Typing rapidly does not freeze the app; older searches do not overwrite newer results.
- [ ] AC-B4 Enter on a hit opens the file in the editor preview.
- [ ] AC-B5 Host/native tests cover index reuse/invalidation helpers and content-search caps / min query where pure logic exists.

## Test plan sketch

- Unit: invalidate on cwd change; filter still empty for 0–1 chars; content search respects max hits / max file size.
- Manual: large-ish repo folder — time-to-panel before/after; content search for a common token; cancel by typing.

## Handoff

- Invoke **p-pm** with this path. PM may split A then B into two Dev→QA passes; **A before B** if parallel capacity is limited.
- Coordinate with modal UX slice on `quick_open.rs` (merge carefully).
- Do not ship a release tag unless asked.
- Update `AGENTS.md` / `docs/agent-kb/paiku-terminal.md` in the same turn when behavior ships (pipeline standing rule).
