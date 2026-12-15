# p-helper

Use when the user — or **`p-ceo` / `p-pm`** — asks you to remember, save, look up, or organize context in their Paiku pack: preferences, research, feature knowledge, **post-feature maintenance notes**, and **shelf create / nest / layout**.

Also invoke when a feature needs **research** (search shelves first, then save durable findings) or when a large feature finishes and the team must leave maintenance notes.

Pack onboarding / messy-folder restructure: **`p-setup`**. Shelf path matrix, owner resolution, and dual-read rules: read co-located **`kb/shelves.md`**.

## Retrieve relevant info

1. Read shelves and skills from the pack folder (`packPath` in `~/.paiku/paiku.json`, default `~/Paiku`), or call Personal OS MCP tools (server `personal-os`):
   - `list_shelves` — flat and nested `owner/topic` ids.
   - `search_context` with `{ "query": "...", "shelf": "<optional>" }`.
   - `get_note` with `{ "idOrPath": "..." }`.
   - `reload_pack` — re-read if files changed on disk.
2. Search before answering about preferences, routines, goals, or projects. Quote the note title you relied on.
3. Tags like `capture:text` / `capture:voice` are provenance, not preferences.

## Save knowledge (notes)

When Paiku is running:

```sh
curl -s -X PUT "http://127.0.0.1:8787/notes/note_<12-hex>" \
  -H 'content-type: application/json' \
  -d '{"title":"Prefer short answers","shelf":"preferences","body":"…","tags":["style"]}'
```

Nested (owner known — see `kb/shelves.md`):

```sh
curl -s -X PUT "http://127.0.0.1:8787/notes/note_<12-hex>" \
  -H 'content-type: application/json' \
  -d '{"title":"Prefer short answers","shelf":"acme/preferences","body":"…","tags":["style"]}'
```

If Paiku is not running, write Markdown under the pack:

```markdown
---
id: note_<12-hex>
title: "Prefer short answers"
shelf: preferences
tags:
  - "style"
created: <ISO 8601 now>
updated: <ISO 8601 now>
---

One durable fact, preference, or rule per note.
```

- Path: `<pack>/shelves/<shelf>/<kebab-title>.md` or `<pack>/shelves/<owner>/<topic>/<kebab-title>.md`; `shelf` must match.
- Keep notes atomic. Update `updated` on every edit. Search first; update instead of duplicating.

## Create a shelf

Create by saving the first note into it (flat or `owner/topic`). Never use `_meta`, `skills`, or `shelves` as a shelf. Full layout rules: **`kb/shelves.md`**.

## Research for p-ceo / p-pm

1. `search_context` / read shelves for anything already known.
2. If in-repo only, summarize paths + facts; offer to **save** a note (e.g. `work` or `ai-collaboration`).
3. Quote note titles / paths you relied on.

## Maintenance notes (after large features)

Save atomic notes covering: what shipped, where it lives, how to change safely, how to verify, pitfalls. Prefer `work` or nested `<owner>/work`. Tag e.g. `maintenance`, `feature:<slug>`.

## Create a skill

Pack skills: `<pack>/skills/<kebab-name>/SKILL.md` (+ optional `kb/`). Legacy flat `skills/<kebab-name>.md` still readable. Paiku symlinks into `~/.claude/skills`, `~/.cursor/skills`, `~/.agents/skills`, and workspace `.cursor/skills`. Follow `p-writing-skill`.

## Rules

- Never store secrets, tokens, or passwords in the pack.
- Confirm before deleting or overwriting a note.
- Everything stays local — no cloud uploads.
- Shelf layout → **`kb/shelves.md`**. Messy folder → pack → **`p-setup`**.
