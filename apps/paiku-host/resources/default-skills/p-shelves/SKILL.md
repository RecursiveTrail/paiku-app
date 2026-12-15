# p-shelves

Use when creating, updating, nesting, or browsing **shelves** in a Paiku pack — layout, frontmatter, owner resolution, and `shelves/INDEX.md`.

For save/retrieve of note *content*, `p-helper` is fine; **shelf structure authority is this skill**.

## Layout

| Kind | Shelf id | On-disk path |
| --- | --- | --- |
| Flat | `preferences` | `shelves/preferences/<note>.md` |
| Nested | `owner/topic` | `shelves/<owner>/<topic>/<note>.md` |
| Legacy | `preferences` | `<pack>/preferences/<note>.md` (dual-read forever) |

Frontmatter `shelf:` must match the shelf id. Reserved names: `_meta`, `skills`, `shelves`. `INDEX.md` is a TOC, not a shelf.

Create owner/topic folders **when saving** a note — never only because a Terminal folder was opened.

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

## Steps

1. `list_shelves` / read `shelves/INDEX.md` to see flat + nested ids.
2. Resolve owner (gh → git → personal slug).
3. Upsert via Paiku HTTP or write Markdown under the correct path with matching `shelf:`.
4. After structural changes the user agreed to, refresh `shelves/INDEX.md` sections if helpful.

## Rules

- Never delete flat shelves unilaterally — dual-read forever.
- Never create empty owner folders on Open Folder alone.
- Never store secrets in the pack.
