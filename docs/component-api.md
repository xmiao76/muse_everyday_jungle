# Arena component — browser binding notes

The release component implements `wit/jungle.wit`
(`jungle:arena/competitor@1.0.0`) exactly: one import
`jungle:arena/display@1.0.0`, one export `jungle:arena/game@1.0.0`.
Transpile it with the pinned admission version:

```sh
npx --yes @bytecodealliance/jco-transpile@0.24.0 transpile \
  release/jungle-muse-spark-1-3-muse-spark-1-3-contributor-official-1.0.0.wasm -o vendor
```

The generated JavaScript uses **camelCase** names (standard `jco` browser
bindings). WIT `kebab-case` → JS `camelCase`:

| WIT | JS |
|---|---|
| `info()` | `game.info()` |
| `init(config)` | `game.init(config)` |
| `choose-move(state, legal, node-budget)` | `game.chooseMove(state, legal, nodeBudget)` |
| `render(state, flipped, progress)` | `game.render(state, flipped, progress)` |
| `display.present(width, height, rgba)` | `present(width, height, rgba)` (import — you provide it) |
| `game-version`, `code-agent`, `model-platform`, `github-url`, `engine-version`, `rules-id`, `rules-digest` | `gameVersion`, `codeAgent`, `modelPlatform`, `githubUrl`, `engineVersion`, `rulesId`, `rulesDigest` |
| `first-side`, `to-play`, `no-capture-plies` | `firstSide`, `toPlay`, `noCapturePlies` |
| `ply-move{src, dst}`, `piece{owner, kind}` | `{ src, dst }`, `{ owner, kind }` |

Enum values stay lowercase strings: sides `"red"`/`"blue"`, animals
`"rat"`…`"elephant"`, levels `"easy"`/`"medium"`/`"hard"`, phases
`"playing"`/`"won"`/`"drawn"`/`"forfeited"`. The board is a 63-element
array (row-major, `row*7+col`, top-left origin) of `{owner, kind} | null`.
`render` calls `present(448, 576, rgba)` exactly once with 1,032,192 bytes
(RGBA8, straight alpha, all pixels opaque).

Minimal match driver:

```js
import { game } from './vendor/entrant.js'; // + your display shim
const md = game.info();                      // metadata (rules-id/digest check)
game.init({ seat: 'red', difficulty: 'medium', seed: 20261120 });
// per turn of the referee's official snapshot:
const idx = game.chooseMove(snapshot, legalSortedBySrcDst, 20000);
game.render(snapshot, /*flipped=*/false, 1000); // -> present(448,576,rgba)
```

See `harness/host.mjs` for the full reference driver (fresh instance per
seat, both panes rendered every revision, resync by re-instantiation) and
`harness/fixture.mjs` for a minimal second implementation of the interface.
