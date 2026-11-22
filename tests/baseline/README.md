# Frozen baseline (strength reference)

`crates/baseline-opponent` is a greedy 1-ply engine implementing the same
`jungle:arena/competitor@1.0.0` WIT. It is the "previous version" reference
for head-to-head strength testing of the 1.0.0 release (there is no earlier
Muse Jungle release). It is built to `build/baseline-opponent.wasm` by the
release script and is never shipped as an entrant.

Run: `node scripts/selfplay.mjs 40 20000` — colours swap every game, the
first 6 plies are sampled per game so each game is distinct, and the report
records W/D/L with a Wilson 95% confidence interval. Current result:
see `docs/evidence/strength.md`.
