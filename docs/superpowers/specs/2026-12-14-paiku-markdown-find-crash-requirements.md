# Markdown editor find crash (⌘F Next) — Requirements

**Date:** 2026-12-14  
**Owner:** p-ceo  
**Status:** Ready for p-dev  
**Related:** Find bar (`ui/editor_find.rs`, `ui/terminal.rs` `reveal_find_span` / `apply_find_hits`); Markdown preview tables (`ui/markdown_paint.rs` `NSTextTable` / `NSTextTableBlock`). Crash report from Paiku **0.4.29** (2026-12-14).

## Problem

Opening a Markdown preview, pressing ⌘F, typing a query, and clicking **Next** a second time crashes the app. AppKit dies in `NSTextTable drawBackgroundForBlock:…` while redrawing the text view after selection / find-indicator updates (`setSelectedRange` + `showFindIndicatorForRange`). Tables in the GitHub-style MD preview are the trigger surface.

## Goals

- Find-in-preview never crashes on Markdown (with or without tables), including repeated Next / Previous.
- Find still moves between matches, scrolls the hit into view, and shows a clear current-match highlight.
- Code previews (non-MD) keep working as today.

## Non-goals

- Replace / regex / whole-word.
- Workspace-wide search (separate slice).
- Removing Markdown tables from the preview.
- Changing find bar chrome layout.
- A release tag unless the user asks to ship.

## Users & flows

1. User opens a `*.md` / `*.markdown` / `*.mdx` file in the Terminal editor (Markdown preview).
2. ⌘F → types a few letters → Next → Next (and Previous) repeatedly across matches, including hits inside or near tables.
3. Esc clears highlight and hides find. App stays up.

## Functional requirements

- FR1 **No crash.** Repeated Next / Previous / re-query on Markdown preview must not throw AppKit exceptions or quit. Especially when the attributed string contains `NSTextTable` / `NSTextTableBlock`.
- FR2 **Reveal without breaking tables.** Prefer a highlight strategy that does not put the layout manager into the failing `drawBackgroundForBlock` path (e.g. temporary attribute highlight instead of / in addition to selection + find indicator overlapping table cells; or clear table-hostile selection before draw). Document the chosen approach in the p-dev note.
- FR3 **Parity.** Case-insensitive substring, wrap next/prev, empty query clears highlight, Esc dismisses — same as current find contract for non-MD.
- FR4 **Non-MD unchanged.** Syntect / gutter previews still use the existing reveal path if it is already safe; do not regress them.

## Acceptance criteria (for p-qa)

- [ ] AC1 Open a Markdown file that contains at least one table (or `AGENTS.md` / fixture with a table). ⌘F, type a query with ≥2 hits, click Next at least three times and Previous at least once — no crash.
- [ ] AC2 Same flow on Markdown **without** tables — no crash; matches still highlight and scroll into view.
- [ ] AC3 Open a non-MD code file, ⌘F, step matches — still works.
- [ ] AC4 Esc hides find and clears the current-match highlight on MD.
- [ ] AC5 Relevant unit tests for find span / utf16 helpers still pass; add a regression test if the fix is pure-logic testable; otherwise a documented manual AC is enough for the AppKit path.

## Test plan sketch

- Manual: reproduce the 0.4.29 crash recipe on a fixed build; confirm AC1–AC4.
- Automated: existing `editor_find` / find-hit tests; any new pure helper for “safe reveal” ranges.

## Handoff

- Invoke **p-pm** with this path; p-pm drives **p-dev** → **p-qa** to usable **PASS** (no idle handoff).
- Do not commit / tag / publish unless the user asks.
- Install notes: `CARGO_TARGET_DIR` under `$TMPDIR`, `DEVELOPER_DIR`, `./scripts/bundle-paiku-native.sh`, copy to `/Applications/Paiku.app`, `xattr -cr`, ad-hoc `codesign`. Do not run a second Paiku against `:8787`.
- Evidence: crash ASI backtrace — `NSTextTable drawBackgroundForBlock` ← `NSLayoutManager _drawBackgroundForGlyphRange` ← `NSTextView drawRect` after find navigation.

### Crash fingerprint (for p-dev)

- Repro: MD open → ⌘F → type → Next → **second** Next → SIGTRAP / `_crashOnException`.
- Hot path today: `TerminalWorkbench::reveal_find_span` → `setSelectedRange` + `scrollRangeToVisible` + `showFindIndicatorForRange`.
