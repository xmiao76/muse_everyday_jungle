# Strength report — Muse Jungle 1.2.0 (desktop-jungle-v2; strategy unchanged from 1.1.0, result reproduced on the 1.4.0 binary)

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
release (medium, alpha-beta) vs baseline (greedy 1-ply): W35 D1 L4 in 40 games at 20000 nodes
score 88.8%  Wilson 95% CI [75.4%, 95.3%]
elapsed 7.6s
```

The search is repetition-aware under v2: unit tests verify it takes an
immediate third-repetition draw over a forced loss and a den win over a
repetition draw. Spot check without randomised openings (deterministic
pair): 40/40 wins under v1 rules.

## Self-play sanity

- Rust test `ai::tests::full_selfplay_terminates`: AI-vs-AI at 1,500 nodes
  reaches a referee result.
- Conformance host: release vs itself (Medium, seed 20261120, 20,000 nodes)
  ended `won / red / den` in 27 plies; release as Blue and as Red against the
  fixture opponent ended in referee results with no forfeit.
- Standalone AI-vs-AI (browser, Medium): `won / red / den`, 27 plies.
- Standalone Hard response: 233–275 ms measured from request to chosen move
  (Chrome/Edge, this machine) — well inside the 1 s ceiling.
