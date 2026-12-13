# Paiku launch user count — Requirements

**Date:** 2026-12-13
**Owner:** p-ceo
**Status:** Shipped in 0.4.29. AC1–AC6 passed. AC7 is the owner’s live Realtime check.
**Related:** Recursive Trail site GA4 (`RecursiveTrail.github.io`, measurement via gtag, property stream `G-70KQ857ZNR`). Native app is `apps/paiku-native`. Capture desk copy in `apps/capture/src/App.tsx` still says “No telemetry” and stays that way.

## Problem

There is no way to see how many people open the Paiku Mac app. The marketing site already reports visitors in Google Analytics. The app does not, and it must not start reporting anything except that count.

## Goals

- In a **new GA4 data stream** the owner creates on the same Google Analytics property as recursivetrail.com, the Users number for a date range is the number of distinct Macs that launched installed Paiku.app at least once in that range.
- The app sends one silent ping per process start when the network is up.
- The ping carries an anonymous install id and nothing about the person, the pack, or the terminal.

## Non-goals

- The Tauri app (`apps/desktop`) and the capture website. The capture desk footer stays “No telemetry”.
- Feature events, screen views, version, OS, paths, filenames, pack contents, terminal text, or session length.
- A consent dialog, a Preferences toggle, or a retry queue.
- Another ping while the app stays open past midnight. The count is launches, not time-in-app.
- Any event besides the one launch ping. The user asked to ship this slice as 0.4.29.
- Inventing a measurement ID or API secret. Until the owner pastes both, the app sends nothing.

## Users & flows

1. The owner creates a **Web** data stream in the existing GA4 property (GA has no macOS stream type) and a Measurement Protocol API secret for that stream, then puts both values in the app config named below.
2. A person opens installed Paiku.app. The app generates a random id the first time, stores it on that Mac, and sends one HTTPS event. Later launches of the same install reuse the id, so that Mac stays one user.
3. The owner opens that stream in GA and reads Users for the date range. Realtime can show the event within minutes. Standard reports can lag.

## Functional requirements

- FR1 **Install id.** On first ping attempt, generate a UUID and store it in `~/.paiku/install-id` (the file’s entire contents are the UUID). Reuse it. Do not derive it from the username, hardware serial, or pack. If the file cannot be read or created, skip the ping. Do not mint a new id on every launch when the write fails.
- FR2 **One event per process.** After the app is up, send at most one Measurement Protocol request. Not per window, tab, or route. Do not wait for it before showing the window.
- FR3 **Payload.** `POST https://www.google-analytics.com/mp/collect?measurement_id=…&api_secret=…` with JSON `{ "client_id": "<uuid>", "events": [{ "name": "paiku_open", "params": { "engagement_time_msec": 1 } }] }`. `engagement_time_msec` is only there so GA treats the launch as an active user. No other params, no `user_id`, no user properties.
- FR4 **Config.** Measurement ID and API secret are two constants in `apps/paiku-native` (one small module). Empty or whitespace means send nothing. Do not log the secret. The secret will be inside the binary and the repo once the owner pastes it; that is accepted for this count. Do not add a second credential.
- FR5 **Failure.** Timeout around 3 seconds. Offline, timeout, or any HTTP error: drop the ping. No retry, no queue, no dialog, no status-bar error.
- FR6 **Who does not ping.** Unit tests must not hit the network. Skip the ping when `PAIKU_DEV_SMOKE` is set (any of the existing `PAIKU_DEV_SMOKE_*` variables) so smoke runs do not add users. A normal launch of `/Applications/Paiku.app` does ping, including the owner’s machine.
- FR7 **Docs.** When the behavior lands, add one sentence to `AGENTS.md` and `docs/agent-kb/paiku-terminal.md`: Paiku.app sends one anonymous launch ping to the owner’s GA4 stream and does not send pack or terminal contents. Name this ping as the exception to the local-first “no telemetry” rule. Do not change the capture desk line.

## Acceptance criteria (for p-qa)

- [x] AC1 A pure builder, given a measurement ID, secret, and client id, produces the POST URL and the JSON body in FR3 and no other fields.
- [x] AC2 An empty measurement ID or an empty secret produces no request.
- [x] AC3 A missing `~/.paiku/install-id` is created once; a second read returns the same UUID. A failed write does not return a fresh id for sending.
- [x] AC4 The launch path calls the sender at most once, off the UI path, and does not call it when a `PAIKU_DEV_SMOKE_*` variable is set.
- [x] AC5 Tests do not contact `google-analytics.com`.
- [x] AC6 Capture desk copy still contains “No telemetry”.
- [ ] AC7 Live Users in the new stream. Credentials are in the native module. Not checked: Paiku was not launched. The owner must quit and reopen the installed app, then look at that stream’s Realtime for `paiku_open`. Do not mark this passed without a real event.

## Test plan sketch

- Unit-test the builder, the empty-config skip, and the install-id file against a temp `HOME`.
- Do not launch Paiku. Do not bind `127.0.0.1:8787`. Do not kill a running Paiku.
- After tests, install with `CARGO_TARGET_DIR` under `$TMPDIR`, `DEVELOPER_DIR` for Xcode, `COPYFILE_DISABLE=1 ./scripts/bundle-paiku-native.sh`, copy to `/Applications/Paiku.app`, `xattr -cr`, ad-hoc `codesign`, `codesign --verify --deep --strict`.
- Live check (owner, after credentials exist): quit, reopen the installed app, confirm one `paiku_open` on that stream’s Realtime, and confirm a second launch does not create a second user.

## Handoff

- Next: **p-pm** drives **paiku-dev** then **paiku-qa**. Usable PASS is AC1–AC6 with the app installed. AC7 stays an explicit owner defer until the two values are pasted. Do not invent them.
- Do not commit, tag, or publish a release unless the user says ship.
- Do not revert uncommitted work already in the tree (terminal themes, Markdown preview, editor find, click-to-caret, select-and-delete). Do not stage `.codex/`, `.cursor/`, or `fixtures/personal-os/`.
- Do not launch a second Paiku and do not kill the running one.

### p-grill clear

- Goal: date-range user count for the Mac app, in its own GA4 stream on the Recursive Trail property.
- Non-goals: anything except that count; no Tauri, no capture-site ping, no prompt.
- Users / flow: one silent ping per app start; repeat launches of one install are one user.
- Done when: AC1–AC6 pass and the installed app will ping once credentials exist. AC7 is the owner’s live check.
- Constraints: local-first pack and terminal stay on the machine. This ping is the only exception.
- Open risks (non-blocking): the API secret is extractable from the app, so the count can be forged. Standard GA reports lag behind Realtime. A Mac that keeps Paiku open across days counts on the day it was launched.

### paiku-dev implementation note
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-launch-user-count-requirements.md`
- Changed: `apps/paiku-native/src/launch_ping.rs` (new; measurement id `G-27JP58FFRN` and the API secret), `apps/paiku-native/src/main.rs`, `apps/paiku-native/src/app.rs` (one call after `makeKeyAndOrderFront`, skipped when any env name starts with `PAIKU_DEV_SMOKE`), `AGENTS.md`, `docs/agent-kb/paiku-terminal.md`. Capture desk and `apps/desktop` untouched. Version stays 0.4.28.
- Tests run: `CARGO_TARGET_DIR=$TMPDIR/paiku-native-target-027 DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer cargo test --offline --manifest-path apps/paiku-native/Cargo.toml --bin paiku-native launch_ping` — 10 passed, 0 failed. Tests use a temp directory, not the real `HOME`. The HTTP client is not called under `cfg(test)`.
- Known gaps vs acceptance: AC7 not run. Paiku was not launched.
- Ready for: paiku-qa

### paiku-qa report
- Build under test: 0.4.28, `/Applications/Paiku.app` (`Contents/MacOS/Paiku`), copied from `dist/Paiku.app`. `codesign --verify --deep --strict` passed.
- Requirements: `docs/superpowers/specs/2026-12-13-paiku-launch-user-count-requirements.md`
- Acceptance criteria: 6 passed / 7 total. AC7 unchecked.
- Launch smoke: not run. This slice forbids launching Paiku, killing a running Paiku, and binding `127.0.0.1:8787`.
- Automated: the `cargo test --offline … launch_ping` command above — 10 passed, 0 failed. Pre-existing crate warnings only.
- Manual checks:
  - AC1: builder test asserts the exact collect URL and the exact `paiku_open` JSON, with no `user_id` or user properties.
  - AC2: empty and whitespace measurement id or secret return no request. The builder takes both as arguments.
  - AC3: temp-home tests create the UUID file once, reuse it, and return nothing when the directory cannot be created or the file cannot be read. A bad existing file is not replaced.
  - AC4: `bootstrap` calls `send_launch_ping_once` once, after `makeKeyAndOrderFront`, on a background thread. The call is skipped when `should_attempt_ping` sees a `PAIKU_DEV_SMOKE*` name. A second claim does not send.
  - AC5: unit tests do not construct the collect client. `cargo test --offline` did not need the network.
  - AC6: `apps/capture/src/App.tsx` still contains `No telemetry`.
  - Installed binary contains the owner measurement id, `paiku_open`, and `google-analytics.com/mp/collect`. It does not contain website id `G-70KQ857ZNR`.
- Regressions found: none checked in a running app (launch forbidden). No terminal, preview, or desktop files were edited for this ping.
- paiku-pm parity needed?: yes — gate PASS for this slice. AC7 is the named owner defer.
- Verdict: PASS for AC1–AC6 with the app installed. AC7 not passed.
- Next: owner quits Paiku if it is open, reopens `/Applications/Paiku.app`, and looks at stream `G-27JP58FFRN` Realtime for one `paiku_open`. A second launch of the same install should not create a second user.
