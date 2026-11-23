# Testing & release evidence — Emerald Jungle 1.0.0

All runs on Windows 11, Rust 1.94.1, Node 26, wasm-tools 1.263.0,
@bytecodealliance/jco-transpile 0.24.0, Chrome and Edge (installed builds).
Recorded 2026-11-22 (America/Los_Angeles).

## Rules & engine (`cargo test -p jungle-engine`) — PASS

- `rules/desktop-jungle-v2.json` SHA-256 equals the canonical digest
  `a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57`
  (build gate in `scripts/build-release.mjs` as well).
- All 23 portable conformance cases from the brief.
- All adjudication rows: den-before-no-capture, elimination + quiet reset,
  immobilization, 99→100 boundary, capture reset, 7-ply "still playing",
  8-ply repetition at revision 8 with `to-play` Red, and repetition checked
  before the no-capture limit.
- Opening handshake: 24 legal moves per side, Red [0]=`42→35`, [23]=`62→61`,
  Blue-first [0]=`0→1`; revision-1 state after `42→35`.
- AI: deterministic under identical seed/budget, legal fallback at budget 0,
  a full Medium self-play game terminates with a legal reason.
- Renderer: 448×576×4 opaque frames, settled frames deterministic,
  flipped ≠ unflipped, rendering does not change move choice.
- 8 tests, all passing.

## Arena admission (`node tools/conformance/run.mjs`) — PASS, all stages

Release file `jungle-emerald-1.0.0.wasm` (106 186 bytes,
sha256 in `release/SHA256.txt`):

1. Size ≤ 24 MiB ✔ (104 KiB)
2. Component preamble `00 61 73 6d 0d 00 01 00` ✔
3. SHA-256 recorded ✔
4. `wasm-tools component wit`: imports only `jungle:arena/display@1.0.0`,
   exports only `jungle:arena/game@1.0.0` (info/init/choose-move/render) ✔
5. jco-transpile 0.24.0 transpile in ~0.4 s (limit 30 s) ✔
6. Metadata: rules-id/digest byte-exact, all fields non-empty and ≤ 160
   chars, `github-url = https://github.com/xmiao76/muse_everyday_jungle` ✔
7. Smoke: init (red, medium, seed 1) ✔; opening choose-move @1 000 nodes →
   index in 0..23 ✔; renders flipped/unflipped each present exactly one
   448×576 frame of 1 032 192 opaque bytes ✔

Match behaviour, same runner: deterministic choices across fresh/second
instances and interleaved renders; settled renders byte-identical twice;
flip changes the frame; full matches at medium / seed 20261120 / 20 000
nodes end in referee results with **no forfeit**:

| Match | Result |
|---|---|
| Emerald (Red) vs Fixture (Blue) | won / den, 71 plies, 146 board renders |
| Fixture (Red) vs Emerald (Blue) | won / den, 88 plies, 180 renders |
| Emerald vs Emerald | drawn / no-capture, 299 plies, 602 renders |

## Standalone browser tests — PASS (Chrome, Edge)

`node tests/browser.mjs chrome quick`, `node tests/browser.mjs msedge quick`
(page opened via `file://`, never a dev server):

- Loads to menu with complete identity block; **engine ran in the Web
  Worker in both browsers** (no main-thread fallback needed).
- Human-vs-AI: scripted `Elephant 42→35`, AI replies, move history, undo
  restores the opening, flip preserves state.
- Hard mode: AI reply observed ≤ ~460 ms after the request (limit 1 s),
  including the human move's commit.
- **Download Arena .wasm**: filename `jungle-emerald-1.0.0.wasm`, bytes
  hash-identical to `release/jungle-emerald-1.0.0.wasm`.
- Full AI-vs-AI game in Chrome completed (drawn / repetition, 42 plies at
  Easy): `node tests/browser.mjs chrome aivai` ✔
- Browser conformance host (`tools/conformance/host.html`, served over
  HTTP): Emerald (Red) vs Fixture (Blue) completed in Chrome —
  `RESULT: won / den / winner=red after 71 plies` (`tests/host-check.mjs`) ✔

Screenshots reviewed for every screen (menu, How to play, selection
indicators, mid-game, flipped board, AI-vs-AI result) and Arena frames
(opening both orientations, mid-game, mid-animation, terminal):
`docs/screenshots/`. Fixes made from that review: history list scrolling,
duplicated "Draw" wording, elephant silhouette, DEN label placement.

## Not run (recorded gaps)

- Firefox and Safari were not available on this machine; the page uses
  only standard Canvas/Worker/WebAudio APIs and the same test script runs
  under playwright-core channels when those browsers are installed.
- Cloudflare Pages deployment and the public Arena upload (Milestone 6)
  need the maintainer's accounts and were left as documented follow-ups in
  README.md; the local acceptance path (Milestones 1–5) is fully green.
- Strength methodology and numbers: `docs/strength-report.md`
  (20k nodes beats index-0 85% and the 1k budget 75% on random-opening
  colour-swapped sets; never loses a set).
