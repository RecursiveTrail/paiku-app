# Modal UX parity (Go to File, Restore Session, Preferences) — Requirements

**Date:** 2026-12-14  
**Owner:** p-ceo  
**Status:** Ready for p-dev  
**Design sources:**

- `design/command-p-search-modal.html`
- `design/restore-session-modal.html` (updated 2026-12-14)
- `design/setting-preferences-modal.html`

**Related:** `ui/quick_open.rs`, `ui/session_picker.rs`, `ui/prefs.rs`, chrome tokens (`ui/tokens.rs`).

## Problem

Floating panels (Go to File, Restore Previous Session, Preferences) work but do not match the current design language: denser headers, Material-style icons, clearer list rows, footer action bars, and consistent copy. Session-picker strings still name a single agent brand; product copy should stay **agent-agnostic**.

## Goals

- Visual / structural parity with the three design HTML files for native AppKit panels (layout, hierarchy, density, footer actions) within AppKit constraints — not a WebView.
- User-visible copy is **vendor-neutral** (no Claude / Codex / Cursor product names in titles, empty states, buttons, or placeholders unless a path/filename must appear).
- Preferences gains the design’s structure (Appearance block with theme + font size rows; Agents & Security block; Reset defaults; Close left / Save right — Save already right from prior slice).
- Restore Session matches the updated design: history header, filter field, session count badge, row layout (title + id chip, subtitle, folder chip, relative time), Cancel / Restore Session footer.

## Non-goals

- Adding **new keyboard shortcuts** shown in designs (e.g. decorative ⌘P / ⌘, badges). Existing shortcuts stay (⌘P, ⌘⇧O, ⌘,). Footer ↑↓ / ↵ / Esc **hints** may be shown as labels only; do not invent new keybindings.
- Expanding Restore to multi-agent backends in this slice (data source can remain today’s session list). **Copy** must still read as “sessions started in Paiku,” not one vendor.
- Changing find-crash or warm-index behavior (other slices). If editing `quick_open.rs`, do not remove warm-index work landed in parallel.
- Dark-mode HTML variants; follow existing native theme application.
- Exact Tailwind pixel cloning where AppKit controls differ; match structure and tokens.

## Users & flows

1. **Go to File (⌘P):** Panel matches design: title row, search row with search icon, results list with filename + relative path, empty state, footer Cancel / Open (+ optional navigate hints). Behavior contracts from the index/content-search slice remain in force.
2. **Restore Previous Session (⌘⇧O):** Panel matches design; filter updates count badge; select row; Restore Session / Enter restores; Cancel / Esc dismisses. Empty / not-installed / loading copy is agent-agnostic.
3. **Preferences (⌘,):** Appearance section (Workbench / Editor / Terminal with theme + font size); Agents & Security (clipboard Ask/Allow/Deny; auto-resume toggle with accurate, neutral helper text); Reset defaults; Close / Save.

## Functional requirements

### Shared

- FR0 **No WKWebView.** Native AppKit only; reuse design tokens / Material Symbols if the app already loads them for chrome.
- FR0b **Copy review.** Grep UI strings in these three panels for vendor names; rewrite to “agent(s)” / “sessions” / “Paiku” as appropriate. Prefer design copy when it is already neutral.

### Go to File

- FR1 Structure and density per `command-p-search-modal.html` (header, search, list, footer).
- FR2 Keep existing confirm / dismiss / keyboard navigation. Do not require design “Recent files” unless product already has recents — if not, keep “type 2+ chars” empty list and wording that matches that truth.
- FR3 Workspace folder name chip in the header is allowed when a folder is open (design shows basename).

### Restore Previous Session

- FR4 Structure per `restore-session-modal.html`: header with close, filter + **N sessions** badge, section label “Previous sessions started in Paiku”, rows with terminal icon, title, short id chip, subtitle, folder chip, relative time, footer Cancel + **Restore Session**.
- FR5 Filter behavior unchanged in spirit (title / prompt / folder); badge tracks visible count.
- FR6 Empty state: “No matching sessions found” (or neutral empty when none exist / capture not enabled — rewrite any “Claude” strings).
- FR7 Ignore adding new shortcuts from the design; keep ⌘⇧O as the opener.

### Preferences

- FR8 Appearance section: three rows Workbench / Editor / Terminal — theme popup + font size popup (existing prefs data; redesign chrome).
- FR9 Agents & Security: clipboard segmented Ask / Allow / Deny; auto-resume switch. Helper text must describe **agent session resume in Terminal tabs**, not “MCP and terminal sessions” if that is inaccurate — use truthful neutral wording (e.g. “On launch, resume agent sessions in Terminal tabs when capture is available”).
- FR10 **Reset defaults** restores the prefs defaults the product already defines (document which keys in p-dev note); confirm if destructive, or apply immediately then Save — prefer: reset form fields to defaults; user still hits Save to persist (safer).
- FR11 Close left, Save right (already required); header close control optional per design.

## Acceptance criteria (for p-qa)

- [ ] AC1 Side-by-side: native Go to File vs `design/command-p-search-modal.html` — same major regions (header / search / list / footer); Open + Cancel work.
- [ ] AC2 Side-by-side: Restore vs `design/restore-session-modal.html` — same regions; filter updates count; Restore Session works; Esc/Cancel dismiss.
- [ ] AC3 Preferences matches Appearance + Agents & Security sections; font sizes and themes still Save; Reset defaults then Save restores defaults.
- [ ] AC4 No user-visible “Claude” / “Codex” / “Cursor” product names in these three panels’ titles, placeholders, empty states, or buttons (code comments / hook paths exempt).
- [ ] AC5 Existing keyboard openers still work: ⌘P, ⌘⇧O, ⌘,.
- [ ] AC6 Terminal / find / session restore behavior not regressed beyond intentional copy/layout.

## Test plan sketch

- Manual visual pass against the three HTML files.
- Manual: Save / Reset defaults / clipboard / auto-resume; restore a session; open a file via ⌘P.
- Grep UI string constants for vendor names in `quick_open.rs`, `session_picker.rs`, `prefs.rs`.

## Handoff

- Invoke **p-pm** with this path; drive **p-dev** → **p-qa** to PASS.
- Coordinate merges with warm-index / content-search on `quick_open.rs`.
- Pipeline: update `AGENTS.md` + `docs/agent-kb/paiku-terminal.md` (and session picker kb if needed) when shipping.
- Do not tag a release unless asked.
