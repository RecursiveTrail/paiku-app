# Restore session list cap (10) + Preferences top gap — Requirements

**Date:** 2026-12-14  
**Owner:** p-ceo  
**Status:** Ready for p-dev  
**Related:** `ui/session_picker.rs`, `paiku-host` `list_picker_entries*`; `ui/prefs.rs` (Appearance section y vs panel/header). Shipped modal UX in **0.4.31**.

## Problem

1. Restore Previous Session can list up to the full registry (≤200). The user wants the panel to show **at most the 10 newest** sessions.
2. Preferences has unused empty space **above** the Appearance heading (between the header bar and the first section). The rest of the modal looks fine.

## Goals

- Restore Session shows **≤10** sessions (newest first), including after filter (filter applies within that capped set, or: cap the list to 10 newest before filter — see FR1).
- Preferences removes the dead top gap so Appearance sits snug under the header (similar density to the design / Restore / Go to File panels).
- Count badge / empty states stay coherent with the capped list.

## Non-goals

- Changing on-disk registry cap (`REGISTRY_CAP` 200) — still store up to 200; only the **picker UI list** is capped at 10.
- Expanding multi-agent restore backends.
- Redesigning Preferences beyond fixing top spacing (no other chrome churn).
- Release tag unless the user asks to ship.

## Users & flows

1. User opens Restore Previous Session — sees at most 10 newest sessions; filter narrows within those (or within newest-first capped results — FR1).
2. User opens Preferences — Appearance title is close under the header; no large blank band.

## Functional requirements

- FR1 **Picker display cap = 10.** After building the newest-first picker entry list (existing sort), keep only the first **10** for the panel. Filtering by title/prompt/folder runs on that capped list (or: filter the full list then take 10 newest matches — **prefer: cap to 10 newest first, then filter**, so the badge never implies hundreds of rows). History-fallback path also respects the same **10** UI cap.
- FR2 **Badge / empty.** Session count badge reflects visible rows after filter (already). Empty states unchanged in meaning. Do not claim “200 sessions” in UI.
- FR3 **Prefs top gap.** Reduce or eliminate vertical empty space between the Preferences header bottom and the Appearance heading/subtitle. Keep Close left / Save right, Reset defaults, and section content. Likely cause: panel height larger than stacked content, or Appearance `y` computed leaving slack under the header — tighten layout (shrink panel height and/or raise body so content packs under the header).
- FR4 **Docs.** Update `AGENTS.md` / `docs/agent-kb/paiku-terminal.md` (and session kb if it states ≤200 shown) to say the picker **shows** ≤10 while the registry may still keep ≤200.

## Acceptance criteria (for p-qa)

- [ ] AC1 With more than 10 sessions in the registry, Restore Session lists exactly 10 rows before typing a filter (newest).
- [ ] AC2 Filter still works; visible count ≤10; badge matches visible count.
- [ ] AC3 Preferences: no large empty band above Appearance; header → Appearance spacing looks tight and intentional (manual visual).
- [ ] AC4 Preferences Save / Close / Reset defaults and Restore Session open/restore still work.
- [ ] AC5 Unit test (or host test) asserts picker list helper returns at most 10 entries when given more.

## Test plan sketch

- Host/native: feed >10 fake entries → list length 10.
- Manual: Preferences open — screenshot/eyeball top gap; Restore with a fat registry.

## Handoff

- Invoke **p-pm** with this path; drive **p-dev** → **p-qa** to usable **PASS**.
- Do not commit/tag/release unless the user asks.
- Avoid second Paiku / `:8787` fight; use `$TMPDIR` cargo target + `DEVELOPER_DIR` for builds.
