# muse-spark-1.3-contributor · DeepSeek Harness

A polished, independently playable **Jungle (Dou Shou Qi)** game for the browser,
plus a single-file **Jungle Arena entrant** (`muse-spark-1-3-contributor-deepseek-harness-1.0.0.wasm`).
Built from one Rust core (rules + AI + software renderer) with a TypeScript web
shell. Spec: `jungle_prompt.md` (kept in this repo as the complete brief).

![Menu](screenshots/menu-live.png)
![Mid-game](screenshots/game-mid.png)

## Play now

- **Hosted site (verified live 2026-11-29, production):** https://muse-everyday-jungle.pages.dev
  (branch alias https://muse-spark-1-3.muse-everyday-jungle.pages.dev;
  preview deployment https://d93b1d45.muse-everyday-jungle.pages.dev).
  Open the URL and press *Enter the jungle* — no build needed.
- **No build:** double-click `release/index.html` (or open it via `file://`) and
  press *Enter the jungle*. No server, no network.

## Identity (also reported by `info()` and shown in-game)

| Field | Value |
|---|---|
| Title | muse-spark-1.3-contributor · DeepSeek Harness |
| Game version | 1.0.0 |
| Model | muse-spark-1.3-contributor |
| Code agent | DeepSeek Harness |
| Model platform | official |
| GitHub | https://github.com/muse-everyday/muse_everyday_jungle |
| Engine version / runtime | 1.0.0 · rust+wasm32-unknown-unknown / web |
| Rules | desktop-jungle-v2 · `a457bbc0…f3fdc57` |
| Release file | `release/muse-spark-1-3-contributor-deepseek-harness-1.0.0.wasm` (116,365 bytes) |
| SHA-256 (`.wasm`) | `7859fc7443d70e5e981f4f0c3b93b160fde720a7deeeda3b4afaa3b336fdc81e` |
| SHA-256 (`index.html`) | `0dc1ed5ed89bed9b919006aea23b1b57fb28ea8e874bee526f533f1f8d03a10f` |

`release/SHA256.txt` carries both hashes. The in-game *Arena entrant* card shows
the same values; the **Download Arena .wasm** button verifies the hash before
saving (and the E2E suite verifies byte-identity with the committed file).

## Controls

- **Modes:** Human vs AI (choose your side and who moves first) and AI vs AI.
- **Difficulties:** Easy / Medium / Hard. Hard plays at full strength with
  ~1 s of thought per move. Easy and Medium weaken play *on purpose and by a
  documented rule only*: Easy searches depth ≤ 1 and picks uniformly among the
  top 5 moves; Medium searches depth ≤ 3 and picks among moves within 25 cp of
  best using the game seed.
- **Input:** click/tap a piece to select (gold ring), then a glowing square —
  green dots are quiet moves, red rings are captures. Smooth slide, capture and
  result animations; move history in wire `[src,dst]` numbering; eval readout;
  synthesized move/capture/win sounds (WebAudio, mutable, unlocked on gesture).
- **Undo** steps back to your last turn and cancels a thinking AI (in AI vs AI
  it pauses and steps back one ply). **Flip** rotates your view only.
- **How to play** (in-game) covers both win conditions, no-legal-move loss,
  both draws (100 quiet plies; same position a third time), rank order and the
  rat↔elephant exception, swimming, jumps + rat blocking, traps, own-den ban.

## Rules implemented (desktop-jungle-v2)

7×9 board, unflipped square 0 top-left; flip maps `i → 62−i`; wire coords stay
unflipped. Red den 59, blue den 3; water
`[22,23,25,26,29,30,32,33,36,37,39,40]`; traps red `[52,58,60]`, blue `[2,4,10]`;
openings red `[48,50,54,44,46,56,62,42]`, blue `[14,12,8,18,16,6,0,20]`;
lions jump 2–3 water squares, tigers exactly 2, any rat on the path blocks;
rats-only swim, no captures across the water edge; elephant↔rat exception;
enemy-trap zeroing with pre-move comparison; terminal order
den → elimination → immobilization → repetition (3rd occurrence of all
63 squares + side to move) → no-capture (100 plies).

## Upload to the Arena

1. On this repo: press **Download Arena .wasm** on the menu (works offline from
   `release/index.html`).
2. Open the Jungle Arena Upload page (`/arena/upload/`), choose the file, wait
   for **every** admission stage to pass (size, header, identity, contract,
   transpilation, metadata, smoke test).
3. Pick **Play in left seat** / **Play in right seat** against any entrant —
   both boards render this game's art from the entrant itself.

## Architecture and runtime roles

```
crates/jungle-core   Rust: rules/movegen/adjudication, search+eval,
                     software renderer (448×576 RGBA8), component + web bindings
web/                 TypeScript shell: menus, canvas view (base pixels from the
                     same renderer), worker/main-thread search driver, audio
harness/             referee (independent JS rules), fixture opponent, browser
                     conformance host driving the release binary
wit/jungle.wit       the Arena contract, implemented verbatim
```

- **Game logic & strategy** live in `jungle-core` and are shared: the Arena
  component calls the node-budgeted search; the shell calls the same search
  through a clock-bounded entry point (`search_timed`) in the classic-Wasm
  build. Parity is tested, not assumed (`tests/parity.mjs`).
- **Component build:** Rust `wasm32-unknown-unknown` + `wit-bindgen`, wrapped
  with `wasm-tools component new`. Final artifact imports **only**
  `jungle:arena/display@1.0.0` — no clock (node budget only), no OS randomness
  (seed-derived RNG), no files/network (art generated procedurally at render
  time), no threads. Deterministic per (snapshot, legal, seed, budget);
  `render` never touches strategy state.
- **Standalone frontend:** Vite + Canvas 2D. The engine runs in a Web Worker
  created from inlined source; if workers are unavailable it falls back to the
  main thread (still fully playable; Hard may briefly block the UI there).
  All pixels of the settled board come from the shared renderer, so the Arena
  panel and the standalone board are recognizably the same game.
- **Single-file build:** `release/index.html` inlines CSS/JS/engine-Wasm and
  the exact release component bytes (verified by hash on download).

## Develop, test, release

Pinned: Rust 1.94.1 (+`wasm32-unknown-unknown`), `wit-bindgen` 0.36,
`wasm-tools` 1.263.0, Node 26, `@bytecodealliance/jco` 1.42.0 (admission
re-checked with the Arena's `jco-transpile@0.24.0` semantics: plain sync
Component Model features only), Vite 6, Playwright 1.65.

```sh
npm run dev          # local shell (prebuilds engine glue + generated sources)
npm test             # identity + admission checklist + cross-build parity + match behaviour
node tests/e2e.mjs   # scripted Human-vs-AI, controls, download hash, Hard timing (needs Playwright browsers)
node scripts/aivai-shot.mjs   # full AI-vs-AI game to a terminal + screenshots
node scripts/strength.mjs     # head-to-head report (docs/strength-1.0.0.md)
node scripts/verify-live.mjs  # live deployment check: startup, WASM MIME, move cycle, download hash
npm run harness      # browser conformance host on :8901 (release binary vs fixture/self)
npm run release      # one command: rules gate → component → web build →
                     # release/index.html + SHA256.txt → admission gate
npx wrangler pages deploy release --project-name muse-everyday-jungle
                     # deploy release/ to Cloudflare Pages (creates preview URL)
```

Identity lives in one module: `identity.json` holds the raw constants and
`scripts/identity.mjs` (Node) plus `crates/jungle-core/src/identity.rs` (Rust)
derive the title and the release filename from them, so `info()`, the menu,
the filename and this README can never disagree. Edit `identity.json` to
re-identity a release, then run `npm run release`.

## Evidence (this release)

- `tests/`: admission 7/7 against the committed binary; determinism, instance
  isolation, flip semantics; complete games as Red (won/red/den, rev 95),
  as Blue and self-play (referee results, no forfeits, every revision rendered
  by both boards, ≤ 12 ms/move at 20k nodes in Node).
- `screenshots/`: menu, mid-game, flipped, result + final board, How-to-play,
  harness match (both panes), Arena frames (opening both orientations, midgame,
  terminal).
- Strength: `docs/strength-1.0.0.md` — Hard beats Medium/Easy/fixture with
  den storms; 100k vs 20k neutral (same engine). Tactical unit tests in
  `crates/jungle-core/tests/` (mate-in-1, free/poisoned captures).
- Browser coverage: Chromium (Playwright headless, 2026-11-29) via the public
  URLs — menu ready, index 200 `text/html`, `.wasm` 200 `application/wasm` and
  byte-identical to release, scripted Human-vs-AI move cycle with AI reply,
  Download action byte-identical, no page errors (see `scripts/verify-live.mjs`;
  verified on both the branch alias and, after the `main` merge, the production
  apex — `screenshots/menu-live.png`, `screenshots/game-live.png`,
  `screenshots/menu-apex.png`, `screenshots/game-apex.png`). Earlier `file://`
  E2E likewise green with the engine in a Web Worker. Edge/Firefox/Safari
  pending (same single-file artifact; main-thread fallback covers workers that
  refuse blob workers).
- Arena upload: pending (milestones 1–5 are the acceptance path here).

## Repository layout

```
identity.json (single source) + scripts/identity.mjs
wit/jungle.wit  rules/desktop-jungle-v2.json  crates/jungle-core/
web/ (shell+worker)  harness/ (referee, fixture, host)  tests/  scripts/
docs/ (component-api, strength-1.0.0)  release/ (committed artifacts)
screenshots/  jungle_prompt.md
```

Cloudflare Pages project `muse-everyday-jungle` (account Xmiao76@gmail.com):
production deployment `d85adf48` from `main` (merge `62fc7c8`), verified live at
https://muse-everyday-jungle.pages.dev on 2026-11-29 — preview deployment
`d93b1d45` from branch `Muse-Spark-1.3` verified earlier the same day. Redeploy
after any release change with
`wrangler pages deploy release --project-name muse-everyday-jungle` from the
matching branch (or connect the repo via Cloudflare Git integration serving
`release/`).
