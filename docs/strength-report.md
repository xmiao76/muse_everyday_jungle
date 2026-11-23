# Strength report — Emerald Jungle 1.0.0

Engine: deterministic negamax alpha-beta (iterative deepening, transposition
table, capture quiescence, MVV-style ordering), material + den-approach +
trap/river evaluation, repetition-aware root scoring. All measurements use
node budgets (never the wall clock), so they are reproducible.

Harness: `cargo run --release -p jungle-engine --example selfplay`.
Colour-swapped sets. Two measurement styles are reported:

1. **Fixed-opening sets** (deterministic lines; each colour pairing replays
   the same game, so N is small) — the exact lines the conformance runner
   also plays against the component binary.
2. **Random-opening sets** (`--open-plies 6`: the first 6 plies are seeded
   random legal moves, then both engines play) — the meaningful sample for
   score rates and Wilson 95% confidence intervals.

## Results (2026-11-22, this machine)

| Match (A vs B, Hard) | Set | A wins | Draws | B wins | A score | 95% CI |
|---|---|---|---|---|---|---|
| Emerald 20k nodes vs fixture policy (legal index 0) | random-opening ×10 | 7 | 3 | 0 | 85.0% | 54.1% – 96.5% |
| Emerald 20k vs Emerald 1k | random-opening ×10 | 7 | 1 | 2 | 75.0% | 44.2% – 91.9% |
| Emerald 20k vs Emerald 5k | random-opening ×10 | 3 | 7 | 0 | 65.0% | 35.4% – 86.3% |
| Emerald 20k vs fixture policy | fixed ×10 | 10 | 0 | 0 | 100% | 72.2% – 100% |
| Emerald 20k vs Emerald 1k | fixed ×10 | 10 | 0 | 0 | 100% | 72.2% – 100% |
| Emerald 20k vs Emerald 5k | fixed ×10 | 5 | 5 | 0 | 75.0% | 44.2% – 91.9% |
| Emerald 5k vs Emerald 20k | fixed ×10 | 0 | 5 | 5 | 25.0% | 8.1% – 55.8% |

Arena-format verification (exact release binary, JS referee, medium /
seed 20261120 / 20 000 nodes, via `node tools/conformance/run.mjs`):

| Match | Result |
|---|---|
| Emerald (Red) vs Fixture (Blue) | won / den, 71 plies |
| Fixture (Red) vs Emerald (Blue) | won / den (Emerald), 88 plies |
| Emerald vs Emerald | drawn / no-capture, 299 plies |

## Reading

- The 20 000-node search is monotonically stronger than smaller budgets in
  every pairing (never lost a set; budget ablation 5k→20k swings the score
  from 25% to 75% on identical lines).
- Emerald beats the fixture/index-0 policy decisively from both seats,
  always by entering the den.
- Known drawish tendency at equal strength: when behind or equal, the engine
  will take repetition / no-capture draws (three of the random-opening draws
  vs index-0 were quick repetitions the *opponent's* shuffling forced). This
  is legal, point-preserving play, and the top improvement candidate for
  1.1.0 is a progress/contempt term measured with this same harness:
  a change ships only if it wins its colour-swapped set.
- There is no previous Emerald release; 1.0.0 is the baseline. Future
  releases must run this harness against 1.0.0 (both colours, random-opening
  sets ≥ 20 games) and record the table here before shipping.
