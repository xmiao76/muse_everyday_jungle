# Strength report — v1.0.0 (2026-11-22)

Engine: negamax + PVS + TT + quiescence, hand-tuned evaluation (material,
advancement, den geometry, mobility), deterministic seed tie-breaks.
Harness: `scripts/strength.mjs` drives the **release binary** through the
Arena interface (fresh instance per seat, 20,000/100,000-node budgets,
colour-swapped pairs). Wilson 95% confidence interval on the score
(win = 1, draw = 0.5).

```
===== STRENGTH REPORT =====
hard@20k vs medium@20k: 2W-2D-0L in 4 (score 0.75 95% CI [0.30, 0.95])
    seed 20261120 (straight): draw (repetition, rev 126)
    seed 20261120 (swapped): draw (no-capture, rev 100)
    seed 777001 (straight): hard@20k won (red, den, rev 173)
    seed 777001 (swapped): hard@20k won (blue, den, rev 70)
hard@20k vs easy@20k: 3W-1D-0L in 4 (score 0.875 95% CI [0.40, 0.99])
    seed 20261120 (straight): hard@20k won (red, den, rev 167)
    seed 20261120 (swapped): hard@20k won (blue, den, rev 118)
    seed 777001 (straight): hard@20k won (red, den, rev 107)
    seed 777001 (swapped): draw (repetition, rev 29)
hard@20k vs fixture: 2W-2D-0L in 4 (score 0.75 95% CI [0.30, 0.95])
    seed 20261120 (straight): draw (no-capture, rev 121)
    seed 20261120 (swapped): hard@20k won (blue, den, rev 32)
    seed 777001 (straight): draw (no-capture, rev 100)
    seed 777001 (swapped): hard@20k won (blue, den, rev 88)
hard@100k vs hard@20k: 1W-2D-1L in 4 (score 0.5 95% CI [0.15, 0.85])
    seed 20261120 (straight): hard@100k won (red, den, rev 103)
    seed 20261120 (swapped): hard@20k won (red, den, rev 41)
    seed 777001 (straight): draw (repetition, rev 167)
    seed 777001 (swapped): draw (no-capture, rev 100)
```

Reading: Hard consistently beats the deliberately weakened levels and the
index-0 fixture by storming the den; extra nodes (100k vs 20k) are neutral
within this small sample, as expected for the same engine. No losses in
12 games against weaker opposition. Timing: ~5–15 ms per move at 20k nodes
in Node (well under the 5 s Arena deadline; 500k nodes ≈ 1 s in-browser
headroom), ~130–200 ms per Hard move at 100k.

Weakening rules (the only deliberate strength reduction, shown in-game):
Easy caps search depth at 1 and picks uniformly among the top 5 moves;
Medium caps depth at 3 and picks among moves within 25 cp of best via seed.
Hard always plays the best move of its deepest completed search.
