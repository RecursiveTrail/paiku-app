# p-setup

Use when onboarding a messy Markdown folder into a Paiku pack, repairing layout, writing indexes, or fixing skill links — **easy pack setup** with explicit user permission.

## Outcomes

A usable pack looks like:

```text
<pack>/
  shelves/           # flat and/or nested owner/topic notes
  shelves/INDEX.md
  skills/<slug>/SKILL.md
  skills/INDEX.md
  _meta/
```

Shelf nesting / owner resolution (`gh` then `git`): follow **`p-helper`** and its **`kb/shelves.md`**. Skill linking matches Paiku banners (Claude / Cursor / Agents skill dirs).

## Steps

1. **Inspect** the chosen pack folder (and optional workspace) for unstructured `.md`, flat notes, skill-like folders, legacy top-level shelves.
2. **Propose a plan** only — list moves/renames into `shelves/<owner>/<topic>/` or `shelves/<topic>/`, `skills/<slug>/SKILL.md`, INDEX updates, and link commands. Do not mutate yet.
3. **Ask the user for permission** before creating, moving, renaming, or deleting any file. If they refuse, stop. If they approve part of the plan, do only that part.
4. **Execute** the approved plan (or emit copyable shell commands when you cannot write).
5. **Finish**: ensure `shelves/INDEX.md` + `skills/INDEX.md` exist; run / suggest skill auto-link repair consistent with Paiku’s Skills banner; remind them Install Agent Hooks is separate.

## Rules

- Always plan → **user permission** → mutate. Never silent file moves.
- Do not replace Install Agent Hooks or the pack chooser UI.
- Prefer nested shelves when an owner is known; keep existing flat notes readable.
- Never store secrets in the pack.
