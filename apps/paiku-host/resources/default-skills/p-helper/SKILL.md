# p-helper

Use when the user — or **`p-ceo` / `p-pm`** — asks you to remember, save, look up, or organize context in their Paiku / Personal OS pack: preferences, research, feature knowledge, and **post-feature maintenance notes**.

Also invoke when a feature/task needs **research** (search shelves first, then save durable findings) or when a **large feature** finishes and the team must leave notes so future change/maintenance is easy.

For **create / update / access shelf structure and nesting rules** (owner/topic paths, `gh` then `git` owner resolution, INDEX updates, dual-read), follow **`p-shelves`**. Users may use either skill to save knowledge; **shelf layout authority is `p-shelves`**. Pack onboarding / restructure: **`p-setup`**.

## Retrieve relevant info

1. Read shelves and skills directly from the pack folder (`packPath` in `~/.paiku/paiku.json`, default `~/Paiku`), or call the optional Personal OS MCP tools (server `personal-os`):
   - `list_shelves` — see what shelves exist (flat and nested `owner/topic`).
   - `search_context` with `{ "query": "...", "shelf": "<optional>" }` — find notes.
   - `get_note` with `{ "idOrPath": "..." }` — read the full note.
   - `reload_pack` — re-read the pack if files changed on disk.
2. Search before answering questions about the user's preferences, routines, goals, or projects. Quote the note title you relied on.
3. Tags like `capture:text` / `capture:voice` are provenance, not preferences.

## Save knowledge (notes)

Save through Paiku's local API when Paiku is running:

```sh
curl -s -X PUT "http://127.0.0.1:8787/notes/note_<12-hex>" \
  -H 'content-type: application/json' \
  -d '{"title":"Prefer short answers","shelf":"preferences","body":"…","tags":["style"]}'
```

Nested example (when an owner is known — see `p-shelves`):

```sh
curl -s -X PUT "http://127.0.0.1:8787/notes/note_<12-hex>" \
  -H 'content-type: application/json' \
  -d '{"title":"Prefer short answers","shelf":"acme/preferences","body":"…","tags":["style"]}'
```

If Paiku is not running, write a Markdown file directly into the pack (`packPath` in `~/.paiku/paiku.json`, default `~/Paiku`):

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

- File goes in `<pack>/shelves/<shelf>/<kebab-title>.md` (flat) or `<pack>/shelves/<owner>/<topic>/<kebab-title>.md` (nested); `shelf` must match.
- Keep notes atomic: one preference/routine/goal/rule per file. Update `updated` on every edit.
- Search first; update an existing note instead of creating a duplicate.
- Nesting / owner resolution: **`p-shelves`**.

## Research for p-ceo / p-pm

1. `search_context` / read shelves for anything already known about the topic.
2. If the answer is in-repo only, summarize paths + facts; offer to **save** a note (shelf e.g. `work` or `ai-collaboration`) so the next session does not re-discover it.
3. Quote note titles / paths you relied on.

## Maintenance notes (after large features)

When `p-ceo` or `p-pm` asks for lasting notes, save one atomic note (or a small set) covering:

- What shipped (one paragraph)
- Where it lives (paths / modules)
- How to change or extend safely
- How to verify (tests / smoke)
- Pitfalls / non-obvious constraints

Prefer shelf `work` (or nested `<owner>/work` per `p-shelves`). Tag e.g. `maintenance`, `feature:<slug>`.

## Create a shelf

Follow **`p-shelves`**. A shelf is a folder under `<pack>/shelves/…` (flat or `owner/topic`). Create it by saving the first note into it. Never use `_meta`, `skills`, or `shelves` as a shelf.

## Create a skill

Pack skills live as folders at `<pack>/skills/<kebab-name>/SKILL.md` (with optional co-located docs like `kb/`). Legacy flat `<pack>/skills/<kebab-name>.md` files are also supported for reading. Paiku symlinks pack skills into `~/.claude/skills`, `~/.cursor/skills`, `~/.agents/skills`, and the workspace `.cursor/skills`. Follow `p-writing-skill` for the body.

## Rules

- Never store secrets, tokens, or passwords in the pack.
- Confirm with the user before deleting or overwriting a note.
- Everything stays local — no cloud uploads.
- Shelf structure / nesting → **`p-shelves`**. Messy folder → pack → **`p-setup`**.
