# muse-wonder-1.0-contributor · DeepSeek Harness

Rules release 1.1.0 plays **desktop-jungle-v2**, which adds the
third-repetition draw over 1.0.0 (`desktop-jungle-v1`, no repetition draw);
the two rulesets are not interchangeable, so 1.1.0 is a new Arena entrant.
Release 1.2.0 adds the `model-platform` metadata field and the identity-
derived release filename; game rules and strategy are unchanged from 1.1.0.
Release 1.3.0 composed the metadata `title` from the identity parts,
built in code and never hand-typed. Release 1.4.0 simplifies the naming:
no `Jungle` prefix, and the `official` platform (like an empty one) adds
no segment to either the title or the filename — so the title is
`<model> · <code-agent>` and the file `<model>-<code-agent>-<version>.wasm`.
The metadata `model-platform` still stores `official`. Each title change
starts a new Arena program line; earlier releases stay in git history.

## Identity & release filename

All identity surfaces — `info()`, the standalone menu, the release filename
and this README — derive from the one **`identity.json`** at the repo root
(Rust constants are generated from it by `crates/jungle-core/build.rs`;
`scripts/identity.mjs` is the same logic for Node; the web build injects it
into the page). The entrant is named
`<model>-<code-agent>[-<model-platform>]-<version>.wasm` (no prefix): each
segment lowercased, runs of characters outside `a-z0-9` collapsed to one
hyphen, edge hyphens trimmed, version dots kept; the platform segment
appears only when the platform is non-empty and not `official`. Ours (model
`muse-wonder-1.0-contributor`, code agent `DeepSeek Harness`, platform
`official`, version `1.2.0`) is the file linked above.

A Jungle (Dou Shou Qi) game you can play in a browser, plus a WebAssembly
entrant for the **Jungle Arena**. Race your animals across the rivers, dodge
the traps, and enter the rival den — the rat swims, the lion leaps, and even
the elephant fears the rat.

- **Play now, no build:** open [`release/index.html`](release/index.html) in a browser (even via `file://`). It is one self-contained file — engine, styles and the Arena binary are inlined, no server or network needed.
- **Arena entrant:** [`release/muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm`](release/muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm) — upload it on the Jungle Arena's Upload page, wait for every admission stage to pass, then pick **Play in left seat** or **Play in right seat**.
- **Live URL:** https://muse-everyday-jungle.pages.dev (Cloudflare Pages, verified 2026-11-29: HTTP 200, engine in Web Worker, scripted human+AI round played, live `.wasm` SHA-256 equals the committed release file)

| | |
|---|---|
| Title | muse-wonder-1.0-contributor · DeepSeek Harness (built from the identity parts; never contains the version) |
| Version | game 1.5.0 · engine 1.5.0 |
| Model platform | official |
| Model | muse-wonder-1.0-contributor |
| Code agent | DeepSeek Harness |
| Runtime | Rust `wasm32-unknown-unknown` + wit-bindgen (component); Rust + wasm-bindgen (standalone engine in a Web Worker, main-thread fallback) |
| Rules | `desktop-jungle-v2` · digest `a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57` |
| Source | https://github.com/xmiao76/muse_everyday_jungle |

Release hashes are in [`release/SHA256.txt`](release/SHA256.txt) and were
verified at build time:

```
13a9da9a00e70acc61ba88d9e698d3ee06d4514d35be9ee06929b1c281eeb32e  muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm
88fcae532504cb66759e7c7ea22d25f572ee799bb1c3022ece442caed15d63f9  index.html
```

## How to play

Win by entering the **opponent's den**, or by leaving the opponent with no
animals or no legal moves. The game is drawn when the same position (all 63
squares plus the side to move) occurs for the third time, or after 100 plies
without a capture. Terminal order: den, elimination, immobilization,
repetition, no-capture. The engine knows the repetition counts — it avoids
a third repetition when ahead and seeks it when behind. Animals
move one orthogonal square and capture equal or weaker ranks
(Rat 1 · Cat 2 · Dog 3 · Wolf 4 · Leopard 5 · Tiger 6 · Lion 7 · Elephant 8),
except the rat beats the elephant and the elephant cannot take the rat.
Only rats swim; captures never cross the water's edge; lions jump 2–3 water
squares and tigers exactly 2, blocked by any rat in the river. An animal on
an opponent's trap has rank zero. You may never enter your own den.

Controls: click a piece, then a highlighted square (gold dots are moves,
rings are captures). **Undo** takes back the last round against the AI,
**Flip board** rotates only the view, **Mute** silences the synthesized
sounds. Modes: Human vs AI and AI vs AI, Easy/Medium/Hard, with an explicit
first-mover choice. The full rules are also in the game's *How to play*.

Difficulty (documented weakening): **Easy** searches 250 nodes and picks,
seeded, among moves within 60 cp of best; **Medium** searches 5,000 nodes;
**Hard** plays at full strength — in the standalone game it searches against
a 1-second wall-clock deadline and returns the deepest completed move
(measured 233–275 ms/move in Chrome/Edge on the test machine).

## Architecture

One Rust core is shared by every build, so rules and strategy cannot drift:

```
identity.json               SINGLE identity source (model/code-agent/model-platform/...)
crates/jungle-core        rules (desktop-jungle-v2), alpha-beta AI, RGBA renderer;
                          build.rs generates its identity constants from identity.json
crates/jungle-arena       Arena component (wit-bindgen, imports only display)
crates/jungle-web-engine  standalone engine (wasm-bindgen) run in a Web Worker
crates/fixture-opponent   test opponent: legal index 0, distinct board
crates/baseline-opponent  frozen greedy 1-ply engine (strength reference)
apps/web                  standalone shell (menu/board/history/audio, Canvas)
conformance/              jco-based admission + full-match host, JS referee
wit/jungle.wit            the Arena contract, verbatim
rules/desktop-jungle-v2.json  canonical rules profile (digest-guarded)
```

The AI is a deterministic negamax alpha-beta search with iterative
deepening, a Zobrist transposition table, capture quiescence and a tuned
evaluation (material, den approach, mobility, trap exposure). Every visited
position counts against the node budget; the same seed, budget and position
always produce the same move, in the component and in the browser.

The Arena component draws its own board (448×576 RGBA, labels on every
piece, last-move highlight, terminal banner) — recognizably the same board
as the standalone game, which mirrors the same palette and geometry on
Canvas. All artwork is procedural and all sounds are synthesized; there are
no external assets.

## Build & test

Prerequisites: Rust 1.94.1 (`rust-toolchain.toml`, target
`wasm32-unknown-unknown`), Node 20+ with pnpm, `wasm-tools` 1.263.0
(`cargo install wasm-tools --locked`), `wasm-bindgen-cli` 0.2.130
(`cargo install wasm-bindgen-cli --locked`).

```sh
pnpm install
pnpm run release        # one command: tests, component, web engine, release/*
cargo test --workspace                    # rules/AI/renderer unit tests
node conformance/rules.test.mjs           # JS referee conformance cases
node conformance/conformance.mjs          # Arena admission 1–7 + full matches
node tests/parity.mjs                     # web engine vs component parity
node scripts/selfplay.mjs 40 20000        # strength vs greedy baseline
node scripts/render-frames.mjs            # Arena frame PNGs -> docs/evidence
node tests/e2e/run.mjs                    # browser E2E (system Chrome/Edge)
wasm-tools component wit release/muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm   # inspect world
```

Local development: build with `pnpm run release`, then open
`release/index.html` directly — no dev server is required (the release file
is the product). Test evidence, screenshots and the strength report live in
[`docs/evidence/`](docs/evidence/README.md).

## Release

`release/index.html` and `release/muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm` are
committed together; a fresh clone can play and upload with no build step.
Keep the identity-built title identical across releases (the Arena groups by it) and bump
`game-version` for each new entrant. Live Arena upload (milestone 6) is a
manual follow-up for this release.
