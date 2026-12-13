# Landing interactive desk — Requirements

**Date:** 2026-12-13
**Owner:** p-ceo
**Status:** Shipped. On `main`; GitHub Pages deploys the capture site from that branch.
**Related:** Design file `~/Downloads/code.html` (the chrome the native app already follows). Current desk is `apps/capture/src/components/LandingPage.tsx` (Interactive Desk tab). Native MCP screen is `apps/paiku-native/src/ui/connect.rs` plus the prompt and JSON from `apps/paiku-host/src/mcp_connect.rs`.

## Problem

The landing page can show an Interactive Desk, but that desk is a small mock: route pills, a flat file list, raw text lines, and a terminal with three preset scripts. The real app, and the design file it came from, is a window with a folder name, document tabs, a file tree, a preview, and a terminal. A visitor cannot tell that the desk is Paiku.

## Goals

- The Interactive Desk uses the same window chrome as the design file and the native app: traffic lights, the title Paiku, the folder name, then Terminal, Shelves, Skills, and MCP as document tabs.
- On Terminal, the visitor opens README.md and a few made-up code and Markdown files in the preview. The terminal column stays black and does not accept typing.
- On Shelves and Skills, clicking a Markdown file opens it in the preview.
- Skills lists the bundled skills and opens each one in that preview.
- MCP shows the same Connect screen as the app: the optional explanation, the agent setup prompt, and the Cursor JSON, each with a copy button.

## Non-goals

- A real shell, a PTY, or keyboard input in the terminal. A static black pane is the whole terminal.
- The full repository tree from the design file (`.codex`, `apps`, `docs`, and the rest). Only the files named below are listed.
- Multiple preview tabs, session tabs that spawn shells, or a plus button that creates a terminal.
- Changing the install command, the screenshot tab, the lower Shelves / Skills / MCP marketing sections, or the native app.
- A release tag in this slice.

## Users & flows

1. The visitor opens the landing page and chooses Interactive Desk (it stays one tab beside App Screenshot).
2. Terminal is selected. The tree shows README.md, two made-up source files, and one made-up Markdown file. Clicking one replaces the preview. The black terminal stays a prompt and a caret.
3. Shelves shows a few notes. Clicking one opens that note. Skills shows the bundled skills. Clicking one opens that skill. Neither route shows the terminal column.
4. MCP shows the Connect cards. Copy setup prompt and Copy Cursor JSON put that card’s text on the clipboard.

## Functional requirements

- FR1 **Chrome.** The desk is a window, not a pill bar. Top row: three traffic lights and the centered title Paiku. Next row: the folder name `paiku-app`, then document tabs Terminal, Shelves, Skills, MCP. The selected tab is filled and joins the strip under it. Unselected tabs are labels. Faces on the desk: Instrument Sans for chrome, Wix Madefor Display for Markdown headings, Spline Sans Mono for code and the terminal. Light chrome, matching the design file (`#FDF8F8` surfaces, `#1C1B1B` text, `#0051D5` accent).
- FR2 **Terminal files.** The tree lists `README.md`, `src/main.ts`, `src/desk.ts`, and `docs/notes.md`. README.md’s preview is the opening of the real repo `README.md` (title through the “What Paiku is” section), rendered as headings, a paragraph, and the table as readable rows, not a dump of `#` characters. The other three files are short made-up samples. Clicking a row selects it and opens it in the preview. One preview tab shows the file name. Closing that tab clears the preview.
- FR3 **Black terminal.** On Terminal only, a third column is a black pane (`#1C1B1B` background, light text) with one static prompt `paiku-app %` and a blue caret. It is not a text field. Clicks and keys do not change it. A session strip above the body shows one tab labeled Terminal. The plus is visible and does nothing.
- FR4 **Shelves.** The tree lists three notes: `preferences/how-i-work.md`, `routines/daily.md`, and `goals/now.md`. Each preview is a short Markdown note (heading plus one paragraph). Clicking opens it. No terminal column.
- FR5 **Skills.** The tree lists the bundled skills already named on the page: `p-ceo`, `p-grill`, `p-pm`, `p-dev`, `p-qa`, `p-helper`, `p-writing-skill`, `p-feature-skill`. Each preview is a heading with the skill name and the one-line description already used for that skill on the landing page. Clicking opens it. No terminal column.
- FR6 **MCP.** The MCP tab fills the window body with the app’s Connect content, not the current “server / tools” card. Heading MCP. The sentence: “Optional add-on. Agents can already read and write shelves and skills as files in your pack. MCP adds search and structured tools; Capture still syncs over localhost when Paiku is running.” Then two cards: Agent setup prompt, and Cursor MCP config (`mcpServers`). Copy setup prompt and Copy Cursor JSON copy that card’s text and show a short “Copied” confirmation. Embed the same prompt and JSON a default `~/Paiku` pack would show from `mcp_connect` (static strings; the page does not call the host). The lower marketing MCP section on the page stays as it is.
- FR7 **Screenshot tab.** App Screenshot still shows `paiku-window.jpg`. Switching tabs does not reset the install copy button.

## Acceptance criteria (for p-qa)

- [x] AC1 Interactive Desk shows traffic lights, the title Paiku, the folder name `paiku-app`, and the four document tabs. The selected tab is the filled one.
- [x] AC2 On Terminal, clicking `README.md`, `src/main.ts`, `src/desk.ts`, and `docs/notes.md` each shows that file in the preview. README.md shows the real opening, including “What Paiku is”, without a leading `#` left as a raw character on the heading.
- [x] AC3 The terminal column is black, shows `paiku-app %`, and does not change when clicked or when keys are pressed. Shelves and Skills do not show that column.
- [x] AC4 Shelves: clicking each of the three notes opens its heading in the preview.
- [x] AC5 Skills: clicking `p-ceo` and `p-dev` opens a preview whose heading is that skill name.
- [x] AC6 MCP shows the optional-add-on sentence, both cards, and both copy buttons. Copy setup prompt puts the prompt text on the clipboard.
- [x] AC7 App Screenshot still shows the window image. The install command is unchanged.

## Test plan sketch

- Component test or browser pass for tab switch, file select, and the black terminal not being an input.
- Browser: open the capture dev server, choose Interactive Desk, click each route and one file on each route, copy the setup prompt, then confirm App Screenshot still shows the image.
- `npm test -w @personal-os/capture` stays green. The capture desk footer still says “No telemetry”.

## Handoff

- Next: **p-pm** drives the landing change in `apps/capture` to a usable PASS. Verify the desk in the browser, not only by a screenshot of the first paint.
- Do not edit `apps/paiku-native` or `apps/paiku-host` except to read `mcp_connect` for the strings to embed.
- Do not commit, tag, or publish a release unless the user says ship.
- Design reference: `/Users/abhisheksingh/Downloads/code.html`. The terminal in that file is light. This slice keeps the terminal black, as the user asked.

### p-grill clear

- Goal: the Interactive Desk looks and clicks like the Paiku window.
- Non-goals: a live shell, the whole repo tree, a new release.
- Users / flow: open a file in the preview; Terminal stays a black picture; MCP copies the app’s setup text.
- Done when: AC1–AC7 pass in the browser.
- Constraints: landing only. Capture stays local-first and still says no telemetry.
- Open risks (non-blocking): a narrow window may scroll the three columns sideways.
