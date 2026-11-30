# Release evidence — muse-wonder-1.0-contributor · DeepSeek Harness (release 1.5.0)

Date: 2026-11-22 (America/Los_Angeles). Machine: Windows, Rust 1.94.1,
wasm-tools 1.263.0, wasm-bindgen-cli 0.2.130, Node 26, @bytecodealliance/jco-transpile 0.24.0.

## Artifacts (see `release/SHA256.txt`)

- `release/muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm` — 125,303 bytes, component preamble `00 61 73 6d 0d 00 01 00`, sha256 `13a9da9a…e32e`
- `release/index.html` — sha256 `88fcae53…f9`
- `release/index.html` — single self-contained file (no sibling/network references)

## Checks run

| Check | Command | Result |
|---|---|---|
| Rules digest guard | `node scripts/build-release.mjs` step 0 | SHA-256 of `rules/desktop-jungle-v2.json` = `a457bbc0…dc57` ✔ |
| Rust unit tests | `cargo test --workspace` | 20 jungle-core tests pass (incl. identity slug/filename/title vectors: the brief filename + title examples for `official` and named providers, our 1.4.0 filename and simplified title, official/empty naming identically, slug edge cases) (23 portable cases, 9 adjudication rows incl. the 3 repetition rows, opening/handshake, AI determinism/budget/den-win/rat-vs-elephant, seek/avoid third-repetition, renderer, self-play termination) ✔ |
| JS referee tests | `node conformance/rules.test.mjs` | all portable + adjudication cases ✔ |
| Identity consistency | `node conformance/conformance.mjs` §6 | `info()` equals `identity.json` field-for-field (incl. `modelPlatform: official`); `title` equals the composed `<model> · <code-agent>` (`official` adds no segment) and contains no version; metadata `modelPlatform` still stores `official`; on-disk filename equals the identity-derived name; standalone `engine_info()` equals component `info()` (parity §2c) ✔ |
| Arena admission 1–7 | `node conformance/conformance.mjs` | size/header/identity/WIT contract (only `display` import, only `game` export)/jco transpile/metadata/smoke all pass ✔ |
| Match behaviour | same run | determinism across instances + interleaved renders; flip changes only view; settled frames byte-stable; full matches as Red, as Blue, and vs itself end in referee results (`den`), no forfeits, every revision rendered by both seats ✔ |
| Cross-build parity | `node tests/parity.mjs` | legal sets, applied handshake, repetition adjudication (drawn at ply 8), and Medium/seed-7 strategy choices identical between web engine and component ✔ |
| Strength | `node scripts/selfplay.mjs 40 20000` | W35 D1 L4 vs greedy baseline, 88.8%, Wilson 95% CI [75.4%, 95.3%] — `strength.md` ✔ (strategy unchanged in 1.2.0; result reproduced on the 1.2.0 binary) |
| Browser E2E | `node tests/e2e/run.mjs` (Chrome, then Edge) | `file://` load, menu/How-to-Play, scripted Human-vs-AI round (Hard AI 266–604 ms (Chrome/Edge; ceiling 1 s)), repetition position tracking across moves and undo, flip, undo to opening, Download byte-identical to release `.wasm`, full AI-vs-AI game `won/red/den` — PASS in Chrome and Edge, engine in Web Worker in both ✔ |

Browsers: Chrome ✔, Edge ✔ (both Web Worker mode). Firefox is not installed
on this machine and Safari is unavailable on Windows — recorded as not run;
the main-thread fallback path exists and is exercised automatically if a
Worker cannot start.

**Deployed 2026-11-29:** Cloudflare Pages project `muse-everyday-jungle`,
live at https://muse-everyday-jungle.pages.dev — verified after deploy:
HTTP 200, engine runs in a Web Worker, a scripted human move (42→35) got an
AI reply in the live page (headless Chrome), and the `.wasm` served live
 hashes to exactly the committed release SHA-256 above. The GitHub URL was
corrected in 1.5.0 to https://github.com/xmiao76/muse_everyday_jungle
(matches the git remote). Live Arena upload (milestone 6) remains a
manual follow-up (user decision at 1.0.0 scope); milestones 1–5 are the
acceptance path and all pass.

## Screenshots (reviewed; legend contrast and move-number duplication found and fixed)

- `00-loading.png` — loading screen with progress
- `01-menu.png` — main menu (model/code agent/engine/runtime, GitHub link, Arena panel with SHA-256)
- `02-how-to-play.png` — How to play
- `03-game-opening.png`, `04-game-after-move.png`, `05-game-flipped.png` — board, indicators, flip
- `06-ai-vs-ai-result.png` — result state with move history
- `arena-frame-unflipped.png`, `arena-frame-flipped.png`, `arena-frame-midgame.png`, `arena-frame-terminal.png` — frames drawn by the release component itself
