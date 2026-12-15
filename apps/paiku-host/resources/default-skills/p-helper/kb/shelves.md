# Shelf layout

Supporting detail for **`p-helper`**. Pack restructure: **`p-setup`**.

## Paths

| Kind | Shelf id | On-disk path |
| --- | --- | --- |
| Flat | `preferences` | `shelves/preferences/<note>.md` |
| Nested | `owner/topic` | `shelves/<owner>/<topic>/<note>.md` |
| Legacy | `preferences` | `<pack>/preferences/<note>.md` (dual-read forever) |

Frontmatter `shelf:` must match the shelf id. Reserved: `_meta`, `skills`, `shelves`. `INDEX.md` is a TOC, not a shelf.

Create owner/topic folders **when saving** a note — never only because a Terminal folder was opened. A shelf appears by saving the first note into it.

## Owner resolution (save-time)

Run against the **Open Terminal Folder** (workspace cwd):

1. Prefer **gh** (if on PATH):
   ```sh
   gh repo view --json owner --jq .owner.login
   ```
2. Else **git**:
   ```sh
   git remote get-url origin
   ```
   Parse GitHub owner from HTTPS (`https://github.com/OWNER/repo.git`) or SSH (`git@github.com:OWNER/repo.git`). Normalize: lowercase, strip trailing `.git`.
3. Else use a **once-chosen personal slug** in `<pack>/_meta/owner-slug.txt` (ask the user once; do not invent from the machine username silently).

New writes prefer nested `shelves/<owner>/<topic>/` when an owner is known; flat remains allowed.

## INDEX

After structural changes the user agreed to, refresh `shelves/INDEX.md` sections if helpful. Never delete flat shelves unilaterally — dual-read forever.
