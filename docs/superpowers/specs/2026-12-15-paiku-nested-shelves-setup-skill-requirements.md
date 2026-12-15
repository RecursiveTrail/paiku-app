# Nested owner shelves, INDEX.md, p-shelves / p-setup, landing copy — Requirements

**Date:** 2026-12-15  
**Owner:** p-ceo  
**Status:** PASS (p-pm gate 2026-12-15)  
 
**Related:** `docs/pack-format.md`, `apps/paiku-host/src/store.rs`, `apps/paiku-native` Shelves UI, `apps/capture` landing (`LandingPage.tsx`), bundled skills under `resources/default-skills/` / `.cursor/skills/`

## Problem

Shelves today are a **flat** list (`shelves/<shelf>/*.md` + legacy top-level). Users working across GitHub orgs and personal repos need **owner-scoped** context (`recursivetrail/…`, `abhishekcode/…`) with topics nested underneath. Built-in shelf names are still advertised on the landing page, which undercuts “shelves form around how you work.” Onboarding an existing Markdown dump into Paiku still relies on copyable banners; a first-class **`p-setup`** skill should make pack adoption easy with explicit user permission. Agents need a single skill (**`p-shelves`**) for create/use rules; **`p-helper`** should point at it.

## Goals

- Nested shelves on disk: `shelves/<owner>/<topic>/note.md` with shelf id `owner/topic`.
- Create owner/topic folders **when saving** a note for that workspace (not on Open Terminal Folder alone).
- Resolve owner from the **Open Terminal Folder** remote: prefer **`gh`**, fallback **`git`** (logic documented in skills; host/API may share a helper). If no remote → personal slug chosen once (persisted).
- Dual-read **forever**: flat `shelves/<topic>/…` and nested `shelves/<owner>/<topic>/…` both valid; new product writes prefer nested when an owner is known.
- New packs: keep creating `shelves/`, `skills/`, `_meta/`; seed **`shelves/INDEX.md`** and **`skills/INDEX.md`** as human/agent browse TOCs.
- Bundled skills: **`p-shelves`** (rules) + **`p-setup`** (permissioned restructure + skill link); update **`p-helper`** to defer shelf create/update/access rules to `p-shelves`.
- Landing: stop advertising the fixed built-in shelf grid; emphasize dynamic/automatic shelves and skills (`p-helper` / `p-shelves` / `p-setup`). Capture desk UI unchanged in this slice.

## Non-goals

- Changing Capture desk default shelf chrome / localStorage default shelf list (landing marketing only — grill 5A).
- Silent file moves without user permission in `p-setup`.
- Creating owner shelves merely because the user opened a Terminal folder (grill 3B).
- Embeddings / cloud sync / hosted notes.
- Terminal input / faint / ⌘P / copy slice (parallel requirements).

## Users & flows

1. **Save under owner:** User (or agent via `p-helper` / `p-shelves`) saves a preference while Terminal folder is a `recursive-trail/foo` clone → note lands at `shelves/recursivetrail/<topic>/…` (slug rules in skill). INDEX updated or instructed.
2. **No git remote:** First save asks / uses a once-chosen personal owner slug; subsequent saves reuse it.
3. **Browse:** Human or agent opens `shelves/INDEX.md` / `skills/INDEX.md` to see structure.
4. **Existing dump → pack:** User chooses an unstructured folder as pack → runs **`p-setup`** in an agent → skill proposes moves → user confirms → files become Paiku layout; skills linked; indexes written.
5. **Landing visitor:** Reads that shelves grow from work (org/user + topics), not a fixed six-shelf product.

## Functional requirements

### FR1 — Pack format: nested shelves + dual-read

- Extend pack contract (TDD in `pack-core` / host `Store` / MCP dual-read paths first):
  - Nested notes: `shelves/<owner>/<topic>/<note>.md` with frontmatter `shelf: <owner>/<topic>` (or equivalent documented id).
  - Flat notes remain: `shelves/<topic>/<note>.md` with `shelf: <topic>`.
  - Legacy top-level `<topic>/` dual-read stays.
- `list_shelves` returns both flat and nested shelf ids (stable sort).
- Writes from host/HTTP/MCP: when an owner context is supplied or resolved, write nested; otherwise flat remains allowed for compatibility.
- Reserved names: `_meta`, `skills`, `shelves`; INDEX.md is not a shelf.
- Document in `docs/pack-format.md` (version 1 additive if possible; call out any breaking consumer notes).

### FR2 — Owner resolution (save-time)

- Owner slug from Open Terminal Folder remote URL:
  - Prefer **`gh`** (e.g. repo view / remote parsing as available on PATH).
  - Fallback **`git remote get-url origin`** (or equivalent) and parse GitHub `org|user` from SSH/HTTPS URLs.
  - Document the exact commands and slug normalization (lowercase, strip `.git`, org vs user path segment) in **`p-shelves`** (and reuse from `p-setup` / host helper if implemented).
- If unresolved: use a **personal owner slug** stored once (e.g. in `~/.paiku/` or pack `_meta/`) — first-run prompt or skill-led set; do not invent from machine username silently without documenting the rule in the skill.
- Do **not** create empty owner folders on Open Folder alone.

### FR3 — INDEX.md

- On `ensure_pack_layout` / new pack: create `shelves/INDEX.md` and `skills/INDEX.md` if missing (do not overwrite user-edited indexes unless `p-setup` regenerates with permission).
- Content: short human+agent TOC describing how to browse, that shelves may be nested `owner/topic`, and that skills live under `skills/<slug>/`.
- `p-setup` / `p-shelves` may refresh INDEX sections after structural changes when the user agrees.

### FR4 — Shelves UI / MCP

- Shelves explorer shows nested folders under `shelves/` naturally (outline already trees directories).
- MCP `upsert_note` / search / get continue to work with nested `shelf` ids; document examples.
- Empty / unbound states unchanged in spirit.

### FR5 — Skill `p-shelves`

- New bundled folder skill `p-shelves` with rules for:
  - When to create `owner` vs `topic`.
  - Path layout and frontmatter.
  - Owner resolution via **gh then git** (commands in skill).
  - Dual-read / never delete flat shelves unilaterally.
  - Updating INDEX.md.
- Seed like other default skills (missing-slug only).

### FR6 — Skill `p-setup`

- New bundled folder skill `p-setup` whose job is **easy pack setup**:
  - Inspect chosen pack folder (and optional workspace) for unstructured `.md`, flat notes, skill-like folders.
  - Propose a **plan** (moves/renames into `shelves/<owner>/<topic>/`, `skills/<slug>/SKILL.md`, indexes, link commands).
  - **Ask user permission** before mutating; then execute (or emit copyable commands if the agent cannot write).
  - Finish with skill auto-link / copyable link repair consistent with existing Paiku banners.
- Complements existing chooser / migrate banners; does not replace Install Agent Hooks.

### FR7 — Update `p-helper`

- Keep retrieve/save flows.
- Add explicit guidance: for create/update/access **shelf structure and nesting rules**, follow **`p-shelves`**. Users may use either skill to save knowledge; shelf layout authority is `p-shelves`.

### FR8 — Landing marketing (Capture)

- Rewrite Shelves section copy: dynamic / automatic / org-user nesting story; point agents at `p-helper` / `p-shelves` / `p-setup`.
- Remove or de-emphasize the interactive built-in shelf grid as the product promise (no “these six shelves are the product”).
- Do **not** require Capture desk default-shelf UI changes in this slice.

## Acceptance criteria (for p-qa)

- [x] AC1 Nested note write/read: `shelves/acme/preferences/foo.md` with `shelf: acme/preferences` appears in list/get/search (host + MCP).
- [x] AC2 Flat `shelves/preferences/bar.md` still lists and loads (dual-read forever).
- [x] AC3 Legacy top-level shelf dual-read still works.
- [x] AC4 Save-with-owner path documented; gh preferred then git in `p-shelves` (and any host helper tests with fixtures).
- [x] AC5 New pack / `ensure_pack_layout` creates `shelves/INDEX.md` and `skills/INDEX.md` when absent.
- [x] AC6 Bundled `p-shelves` and `p-setup` seed for missing slugs; `p-helper` references `p-shelves`.
- [x] AC7 `p-setup` skill text requires user permission before restructuring; describes Paiku layout outcomes.
- [x] AC8 Landing Shelves section no longer sells a fixed built-in shelf set as the primary model; copy stresses dynamic shelves + setup skills.
- [x] AC9 Capture desk still opens/saves notes (no intentional desk regression from landing-only edits).
- [x] AC10 Pack-format doc updated; agent-kb / AGENTS updated on ship (pipeline rule).

## Test plan sketch

- Host/store unit tests: nested scan, flat+nested dual-read, INDEX not a shelf, reserved dirs.
- MCP stdio smoke: upsert nested shelf id; list_shelves contains it; get by path.
- Skill file presence tests / seed tests for `p-shelves` / `p-setup`.
- Capture landing test: copy assertions (no fixed six-shelf product promise as primary CTA).
- Manual: choose messy folder → agent runs `p-setup` (permission → restructure) → Shelves UI shows owner/topic.

## Handoff

- Invoke **p-pm** with this path **in parallel** with the Terminal UX requirements (user locked ship order A).
- Drive **p-dev → p-qa** to usable PASS. Split sub-teams if needed: (1) pack-core/host/MCP + INDEX, (2) skills `p-shelves`/`p-setup`/`p-helper`, (3) landing copy.
- After PASS: update `docs/pack-format.md`, `AGENTS.md`, `docs/agent-kb/` (workflows / shelves) same turn.

## Product decisions (locked 2026-12-15)

| Topic | Decision |
|-------|----------|
| Nest path | `shelves/<owner>/<topic>/note.md`, id `owner/topic` |
| When create | On **save**, not Open Folder |
| Flat shelves | Dual-read **forever**; new writes prefer nested when owner known |
| Index | `shelves/INDEX.md` + `skills/INDEX.md` |
| Owner detect | Open Terminal Folder remote; **`gh` then `git`**; else once-chosen personal slug |
| Landing | Marketing only (5A) |
| p-setup | Plan → **user permission** → restructure to Paiku format + link skills |
| Ship | Parallel with Terminal UX slice |

---

### paiku-dev / p-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-15-paiku-nested-shelves-setup-skill-requirements.md`
- Changed: `apps/paiku-host/src/{store,owner_resolve,lib,skills,skill_links,pack/note}.rs`; `resources/default-skills/{p-shelves,p-setup,p-helper}`; `.cursor/skills/{p-shelves,p-setup,p-helper}`; `apps/desktop/src-tauri/src/store.rs`; `packages/pack-core/src/loadPack.ts` (+ README); `apps/capture` LandingPage + App.test; `docs/pack-format.md`, `docs/mcp-and-api.md`, `AGENTS.md`, `docs/agent-kb/{paiku-terminal,workflows}.md`
- Tests run: `cargo test --manifest-path apps/paiku-host/Cargo.toml --lib` (169 ok); `npm test -w @personal-os/pack-core` (18 ok) + build; `npm test -w @personal-os/context-mcp` (14 ok); `npm test -w @personal-os/capture -- --run src/App.test.tsx` (13 ok)
- Known gaps vs acceptance: none for automated AC; manual messy-folder → p-setup agent run not executed in this session (skill text + seed covered)
- Ready for: paiku-qa / p-qa

### paiku-qa / p-qa report
- Build under test: source tree + unit/MCP/landing tests (no native app rebuild — coordinated with Terminal PM; avoid `:8787` fight)
- Requirements: this file
- Acceptance criteria: **10 / 10** passed with evidence (host nested/flat/legacy tests; owner_resolve URL fixtures; ensure_pack_layout INDEX + 10 skills; skill body needles; landing copy assertions; Capture App.test desk unchanged; docs same-turn)
- Launch smoke: N/A (native binary not touched this slice)
- Automated: commands above — all green after pack-core rebuild for MCP
- Manual checks: skill text review for permission gate; nested path evidence from unit tests
- Regressions found: none
- paiku-pm parity needed?: yes — pack/skills/landing slice
- Verdict: **PASS**
- Next: hand to paiku-pm to finish gate

### p-pm completion gate
- Slice: Nested shelves + INDEX + p-shelves / p-setup + landing
- Surfaces touched: pack Store / pack-core / MCP loader, default skills, Capture landing marketing, pack-format + agent docs
- Acceptance: [x] all AC checked by p-qa with evidence
- Usability smoke: [x] pass — nested upsert/list/get/search via host tests; INDEX seeded; skills seed; landing copy; Capture desk tests still pass
- Maintenance notes (p-helper): [x] done — Personal OS note `Nested shelves + p-shelves/p-setup maintenance`
- Repo docs updated if required by project: [x] yes
- Gaps: Manual agent-driven p-setup against a messy folder deferred (skill + seed covered; not a P0 product binary gap). Terminal TermView/⌘P owned by parallel PM — untouched.
- Verdict: **PASS**

### paiku-pm parity gate
- Slice: Nested shelves / INDEX / p-shelves / p-setup / landing
- Features touched: Host Store dual-read nested; ensure_pack_layout INDEX; owner_resolve; default skills (+2); landing Shelves marketing; pack-format
- Checklist items verified: Host/pack dual-read + writes; Skills seed; Shelves explorer still trees `shelves/` (nested folders natural); Capture landing marketing only
- Usability smoke (touched surfaces): [x] pass — automated host/MCP/landing; no native rebuild this line
- UX checks: [x] single chrome n/a (untouched)  [x] no half-pane n/a  [x] cream parity n/a  [x] labels match (landing dynamic story)
- Agent docs updated same turn (`AGENTS.md` / `docs/agent-kb/`): [x] yes
- Anti-regressions clear: [x] yes (Terminal surfaces not patched)
- Gaps / follow-ups: manual p-setup messy-folder smoke (user-approved optional); existing packs only get new skills on missing-slug seed (by design)
- Completion: drove to PASS without idle handoff? [x] yes
- Verdict: **PASS**
