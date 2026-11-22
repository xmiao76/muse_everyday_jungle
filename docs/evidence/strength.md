# Strength report — Muse Jungle 1.0.0

Engine: deterministic negamax alpha-beta with iterative deepening, Zobrist
transposition table (move ordering), capture quiescence, and a hand-tuned
evaluation (material, den approach, mobility, trap exposure, swimming rat).
Node budget counts every visited position. Difficulty weakening is documented
in the README: Easy = 250 nodes + seeded pick among near-best moves,
Medium = 5,000 nodes, Hard = full budget / 1 s standalone clock.

## Head-to-head vs frozen baseline (greedy 1-ply, `tests/baseline/`)

Command: `node scripts/selfplay.mjs 40 20000` (Medium, 20,000-node ceiling,
colours swapped every game, first 6 plies sampled per game so all 40 games
are distinct positions):

```
release (medium, alpha-beta) vs baseline (greedy 1-ply): W34 D2 L4 in 40 games at 20000 nodes
score 87.5%  Wilson 95% CI [73.9%, 94.5%]
elapsed 6.7s
```

Spot check without randomised openings (deterministic pair): 40/40 wins.

## Self-play sanity

- Rust test `ai::tests::full_selfplay_terminates`: AI-vs-AI at 1,500 nodes
  reaches a referee result.
- Conformance host: release vs itself (Medium, seed 20261120, 20,000 nodes)
  ended `won / red / den` in 27 plies; release as Blue and as Red against the
  fixture opponent ended in referee results with no forfeit.
- Standalone AI-vs-AI (browser, Medium): `won / red / den`, 27 plies.
- Standalone Hard response: 233–275 ms measured from request to chosen move
  (Chrome/Edge, this machine) — well inside the 1 s ceiling.
