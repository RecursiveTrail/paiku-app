# Pack format

The pack is the portable contract between capture, storage or sync mechanisms, and agent-facing readers. Version 1 is a directory named `personal-os` containing shelf directories, Markdown notes, and metadata.

## Layout

Canonical Paiku pack layout puts shelf notes under `shelves/` and agent skills under `skills/`:

```text
Paiku/
├── shelves/
│   ├── INDEX.md
│   ├── preferences/
│   │   └── prefer-short-answers.md
│   ├── acme/
│   │   └── preferences/
│   │       └── prefer-short-answers.md
│   └── ...
├── skills/
│   ├── INDEX.md
│   └── p-helper/
│       └── SKILL.md
└── _meta/
    ├── manifest.json
    ├── default-skills.json
    └── owner-slug.txt          # optional once-chosen personal owner
```

Notes may be **flat** (`shelves/<topic>/<note>.md`, shelf id `topic`) or **nested by owner** (`shelves/<owner>/<topic>/<note>.md`, shelf id `owner/topic`). New product writes prefer nested when an owner is known (Open Terminal Folder remote via `gh` then `git`, else a once-chosen personal slug in `_meta/owner-slug.txt`). Owner/topic folders are created **on save**, not merely because a Terminal folder was opened. `shelves/INDEX.md` and `skills/INDEX.md` are human/agent browse TOCs created on `ensure_pack_layout` when missing — they are **not** shelves or skills.

Legacy top-level shelf directories (for example `personal-os/preferences/prefer-short-answers.md`) remain readable as a backward-compatible version 1 layout:

```text
personal-os/
├── preferences/
│   └── prefer-short-answers.md
├── routines/
│   └── morning-routine.md
├── ai-collaboration/
│   └── confirm-before-push.md
├── goals/
│   └── ship-v1.md
├── work/
│   └── current-project-context.md
├── personal/
│   └── weekend-priorities.md
└── _meta/
    └── manifest.json
```

- **Paiku host / HTTP / `personal-os-mcp`:** Dual-reads forever the union of nested `shelves/<owner>/<topic>/*.md`, flat `shelves/<shelf>/*.md`, and legacy top-level `<shelf>/*.md` (ignoring `_meta`, `skills`, `shelves`, `INDEX.md`, and dot-prefixed directories). If the same note `id` appears in both legacy and `shelves/`, the `shelves/` entry wins. New notes written by the host or API land under `shelves/<shelf>/` (including nested ids such as `acme/preferences` → `shelves/acme/preferences/`).
- **Node loader (`@personal-os/pack-core` / Capture MCP path):** Dual-reads the same three layouts. Capture zip export/import may still emit legacy top-level paths for browser packs. Note paths use forward slashes and are relative to the pack root.

## Note contract

Every note is UTF-8 Markdown with YAML frontmatter followed by a prose body.

| Field | Type | Version 1 rule |
| --- | --- | --- |
| `id` | string | Required, non-empty, and stable for the note's lifetime. Capture generates `note_` plus 12 UUID-derived hex characters. IDs should be unique in a pack. |
| `title` | string | Required and non-empty. A short human- and agent-readable label. |
| `shelf` | string | Required and non-empty. Flat id (`preferences`) or nested `owner/topic` (exactly one `/`). Must match the note's parent directory for a valid pack. The current loader trusts this field and does not reject a mismatch. Reserved: `_meta`, `skills`, `shelves`; `INDEX` is not a shelf. |
| `tags` | string array | Optional when hand-authoring; missing becomes `[]`, and a scalar is normalized to a one-item array. Serialization always writes an array. |
| `created` | string | Required, non-empty ISO 8601 timestamp. |
| `updated` | string | Required, non-empty ISO 8601 timestamp; change it whenever note content or metadata changes. |

The in-memory `Note` also has `body` and `path`. They are derived from the Markdown content and filesystem location, not additional frontmatter fields.

### Complete example

```markdown
---
id: note_pref_short
title: "Prefer short answers"
shelf: preferences
tags:
  - "style"
created: 2026-09-04T10:00:00.000Z
updated: 2026-09-04T10:00:00.000Z
---

I prefer concise bullet answers over long essays.
```

Prefer atomic notes: put one durable preference, routine, goal, or collaboration rule in each file. Atomic notes produce focused search excerpts, can be updated without rewriting unrelated context, and give agents a precise unit to quote.

## Manifest contract

`_meta/manifest.json` has this version 1 shape:

```json
{
  "version": 1,
  "notes": [
    {
      "id": "note_pref_short",
      "path": "preferences/prefer-short-answers.md",
      "shelf": "preferences",
      "title": "Prefer short answers",
      "updated": "2026-09-04T10:00:00.000Z"
    }
  ]
}
```

`notes` is an array with one entry per note. Each entry repeats the note's `id`, pack-relative `path`, `shelf`, `title`, and `updated` value. Capture rebuilds this file during every export. The shipped Node loader scans directories and currently neither reads nor validates the manifest, but other consumers may rely on it as an inventory.

## Optional shelves file

`_meta/shelves.json` is optional shelf metadata written by capture's plugin export. It has this shape:

```json
{
  "version": 1,
  "shelves": [
    {
      "slug": "preferences",
      "name": "Preferences",
      "description": "How I like to work",
      "color": "#a1b2c3",
      "order": 0,
      "isDefault": true
    }
  ]
}
```

Each shelf has a `slug`, `name`, `description`, a `color` written as `#` plus six hex digits, an `order`, and `isDefault`. The Node loader does not read this file. Missing or invalid files are ignored by the server. Capture uses it on import to restore shelf names, descriptions, and colors. The pack `version` stays 1.

## Adding a custom shelf

1. Choose a lowercase, filesystem-safe **flat** name such as `reading-notes`, or a nested id `owner/topic` (exactly one `/`). Do not use `_meta`, `skills`, `shelves`, `INDEX`, a dot-prefixed segment, or more than one slash.
2. Create `<pack>/shelves/reading-notes/` or `<pack>/shelves/<owner>/<topic>/` (legacy top-level `<pack>/reading-notes/` also remains readable).
3. Place `.md` notes directly inside it and set each note's `shelf:` to the matching id.
4. Add matching entries to `_meta/manifest.json` if hand-authoring. Capture exports regenerate the manifest.
5. Validate by starting the context server and checking `list_shelves` or `GET /shelves`.

Agents should follow pack skill **`p-helper`** (save/retrieve + shelf layout / owner resolution via `gh` then `git` in `kb/shelves.md`) and **`p-setup`** (permissioned restructure). The loader supports custom shelves without code changes. The capture desk can also create a custom shelf in the browser. That shelf's slug is the note `shelf` value. Its description and color stay in browser storage and are exported only in the optional `_meta/shelves.json`, not in the notes. Adding a new built-in shelf still follows [development.md](development.md#add-a-default-shelf).

## Versioning and compatibility

The manifest `version` identifies the pack contract, not an application release.

- Keep `version: 1` for additive custom shelves, new notes, reordered manifest entries, new tags, changed bodies, or optional metadata that version 1 readers can safely ignore.
- Keep `version: 1` for the backward-compatible `shelves/` addition: nested `shelves/<owner>/<topic>/<note>.md` and flat `shelves/<shelf>/<note>.md` are preferred for new writes, while legacy top-level `<shelf>/<note>.md` remains dual-read forever by Paiku host/MCP/HTTP/pack-core without a breaking version bump. `INDEX.md` under `shelves/` and `skills/` is additive metadata.
- Keep `version: 1` for the backward-compatible `skills/` addition: folder skills (`skills/<slug>/SKILL.md`, plus optional co-located docs such as `kb/`) are preferred, while legacy flat `skills/<slug>.md` files remain readable without a breaking version bump.
- Keep stable IDs when renaming, moving, or editing a note; update `path`, `shelf`, `title`, and `updated` in the manifest as applicable.
- Bump the version only for a breaking contract change, such as removing or changing the meaning/type of a required field, changing path/layout rules, or requiring readers to interpret note bodies differently.
- Before introducing version 2, update types, parser/serializer, exporter, loader, fixtures, MCP behavior if affected, and this document. Decide explicitly whether readers reject, migrate, or support both versions.

Adding unknown JSON or frontmatter fields is structurally backward compatible with the shipped parser, which ignores them. Consumers outside this repository may be stricter, so document additions and test representative packs.
