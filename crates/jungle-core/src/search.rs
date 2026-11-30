//! Node-budgeted deterministic search: negamax + PVS + TT + quiescence.
//! No clock, no OS randomness: everything derives from `seed` + `budget`.

use crate::{eval, legal_moves, PositionKey, Piece, PlyMove, Side, CELLS};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn from_level(l: u8) -> Difficulty {
        match l {
            0 => Difficulty::Easy,
            1 => Difficulty::Medium,
            _ => Difficulty::Hard,
        }
    }
}

// ---- deterministic RNG (splitmix64) ----
#[derive(Clone)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_add(0x9E3779B97F4A7C15))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut z = self.0.wrapping_add(0x9E3779B97F4A7C15);
        self.0 = z;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn next_usize(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
}

pub fn move_tiebreak(seed: u32, mv: PlyMove) -> u64 {
    let mut h = seed as u64 ^ ((mv.src as u64) << 32) ^ ((mv.dst as u64) << 8) ^ 0x9E3779B97F4A7C15;
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D049BB133111EB);
    h ^ (h >> 31)
}

// ---- transposition table: deterministic open-addressed vector ----
#[derive(Clone, Copy)]
struct TtEntry {
    hash: u64,
    best_src: u8,
    best_dst: u8,
    score: i32,
    depth: u8,
    flag: u8, // 0 exact, 1 lower, 2 upper
    has: bool,
}
impl Default for TtEntry {
    fn default() -> Self {
        TtEntry {
            hash: 0,
            best_src: 0,
            best_dst: 0,
            score: 0,
            depth: 0,
            flag: 0,
            has: false,
        }
    }
}

struct Tt {
    table: Vec<TtEntry>,
    mask: usize,
}
impl Tt {
    fn new(bits: usize) -> Tt {
        let size = 1usize << bits;
        Tt {
            table: vec![TtEntry::default(); size],
            mask: size - 1,
        }
    }
    fn idx(&self, hash: u64) -> usize {
        (hash as usize) & self.mask
    }
    fn probe(&self, hash: u64) -> Option<TtEntry> {
        let e = self.table[self.idx(hash)];
        if e.has && e.hash == hash {
            Some(e)
        } else {
            None
        }
    }
    fn store(&mut self, hash: u64, best: Option<PlyMove>, score: i32, depth: u8, flag: u8) {
        let i = self.idx(hash);
        let cur = self.table[i];
        if !cur.has || cur.depth <= depth {
            self.table[i] = TtEntry {
                hash,
                best_src: best.map(|m| m.src).unwrap_or(0),
                best_dst: best.map(|m| m.dst).unwrap_or(0),
                score,
                depth,
                flag,
                has: true,
            };
        }
    }
}

pub fn position_hash(board: &[Option<Piece>; CELLS], side: Side) -> u64 {
    // FNV-1a over cells + side. Deterministic across runs.
    let mut h: u64 = 0xCBF29CE484222325;
    for i in 0..CELLS {
        let v: u64 = match board[i] {
            None => 0,
            Some(p) => 1 + p.kind as u64 + if p.owner == Side::Red { 0 } else { 8 },
        };
        h ^= v.wrapping_add(0x9E3779B97F4A7C15).wrapping_add(i as u64 * 31);
        h = h.wrapping_mul(0x100000001B3);
    }
    h ^= side as u64 + 0x9E37;
    h = h.wrapping_mul(0x100000001B3);
    h
}

#[cfg(feature = "web")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "web")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

struct Ctx {
    budget: u64,
    used: u64,
    aborted: bool,
    base_counts: HashMap<PositionKey, u32>,
    stack: Vec<PositionKey>,
    tt: Tt,
    killers: HashMap<(u8, PlyMove), i32>, // history heuristic (deterministic container ok: only reads)
    #[cfg(feature = "web")]
    deadline_ms: f64,
}

impl Ctx {
    fn visit(&mut self) -> bool {
        self.used += 1;
        if self.used > self.budget {
            self.aborted = true;
            return false;
        }
        #[cfg(feature = "web")]
        {
            if self.used & 2047 == 0 && self.deadline_ms.is_finite() {
                // Provided by the browser/worker (`performance.now`); the
                // component build never includes this import.
                if now() > self.deadline_ms {
                    self.aborted = true;
                    return false;
                }
            }
        }
        true
    }
}

fn order_moves(
    board: &[Option<Piece>; CELLS],
    side: Side,
    moves: &mut Vec<PlyMove>,
    tt_move: Option<PlyMove>,
    ctx: &Ctx,
) {
    let mut scored: Vec<(i32, u64, PlyMove)> = Vec::with_capacity(moves.len());
    for &m in moves.iter() {
        let mut s = 0i32;
        if Some(m) == tt_move {
            s += 1_000_000;
        }
        if let Some(def) = board[m.dst as usize] {
            // MVV-LVA-ish + trapped-victim bonus.
            let mut victim = eval::PIECE_VALUE[def.kind as usize];
            if crate::is_enemy_trap(def.owner, m.dst) {
                victim += 600;
            }
            let att = board[m.src as usize].unwrap();
            s += 10_000 + victim - eval::PIECE_VALUE[att.kind as usize] / 8;
        } else if m.dst == side.enemy_den() {
            s += 500_000;
        }
        // den approach
        let (dr, dc) = (m.dst / 7, m.dst % 7);
        let (er, ec) = (side.enemy_den() / 7, side.enemy_den() % 7);
        let dist = ((dr as i32 - er as i32).abs() + (dc as i32 - ec as i32).abs()) as i32;
        s += (12 - dist) * 4;
        if let Some(h) = ctx.killers.get(&(side as u8, m)) {
            s += (*h).clamp(-500, 500);
        }
        scored.push((s, move_tiebreak(0, m), m));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    moves.clear();
    for (_, _, m) in scored {
        moves.push(m);
    }
}

fn is_capture(board: &[Option<Piece>; CELLS], m: PlyMove) -> bool {
    board[m.dst as usize].is_some()
}

fn quiescence(
    board: &mut [Option<Piece>; CELLS],
    side: Side,
    mut alpha: i32,
    beta: i32,
    qdepth: u8,
    ply: u32,
    ctx: &mut Ctx,
) -> i32 {
    if !ctx.visit() {
        return alpha;
    }
    let stand = eval::evaluate(board, side);
    if std::env::var("JUNGLE_DBG").is_ok() {
        eprintln!("DBG q stand={stand} side={side:?} alpha={alpha} beta={beta} qdepth={qdepth}");
    }
    if stand >= beta {
        return beta;
    }
    if stand > alpha {
        alpha = stand;
    }
    if qdepth == 0 {
        return alpha;
    }
    let mut moves = legal_moves(board, side);
    moves.retain(|&m| is_capture(board, m) || m.dst == side.enemy_den());
    if moves.is_empty() {
        return alpha;
    }
    order_moves(board, side, &mut moves, None, ctx);
    for m in moves {
        // repetition guard on path
        let saved_src = board[m.src as usize];
        let saved_dst = board[m.dst as usize];
        let p = saved_src.unwrap();
        board[m.dst as usize] = Some(p);
        board[m.src as usize] = None;
        let key = PositionKey::of(board, side.opponent());
        let occ = ctx.base_counts.get(&key).copied().unwrap_or(0)
            + ctx.stack.iter().filter(|k| **k == key).count() as u32;
        let score = if occ >= 3 {
            0
        } else {
            ctx.stack.push(key);
            let s = -quiescence(board, side.opponent(), -beta, -alpha, qdepth - 1, ply + 1, ctx);
            ctx.stack.pop();
            s
        };
        board[m.src as usize] = saved_src;
        board[m.dst as usize] = saved_dst;
        if ctx.aborted {
            return alpha;
        }
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }
    alpha
}

fn negamax(
    board: &mut [Option<Piece>; CELLS],
    side: Side,
    depth: u8,
    mut alpha: i32,
    beta: i32,
    ply: u32,
    quiet: u32,
    ctx: &mut Ctx,
) -> i32 {
    if !ctx.visit() {
        return alpha;
    }
    // Repetition / no-capture draws on the path.
    let key = PositionKey::of(board, side);
    let occ = ctx.base_counts.get(&key).copied().unwrap_or(0)
        + ctx.stack.iter().filter(|k| **k == key).count() as u32;
    if occ >= 3 {
        return 0;
    }
    if quiet >= crate::NO_CAPTURE_LIMIT {
        return 0;
    }
    let hash = position_hash(board, side);
    let mut tt_move = None;
    if let Some(e) = ctx.tt.probe(hash) {
        if e.depth >= depth {
            match e.flag {
                0 => return e.score,
                1 => {
                    if e.score >= beta {
                        return e.score;
                    }
                }
                _ => {
                    if e.score <= alpha {
                        return e.score;
                    }
                }
            }
        }
        tt_move = Some(PlyMove {
            src: e.best_src,
            dst: e.best_dst,
        });
    }
    if depth == 0 {
        return quiescence(board, side, alpha, beta, 6, ply, ctx);
    }
    let mut moves = legal_moves(board, side);
    if moves.is_empty() {
        // No legal moves: loss for the side to move (elimination or immobilization).
        return -eval::WIN_SCORE + ply as i32;
    }
    order_moves(board, side, &mut moves, tt_move, ctx);
    let mut best = None;
    let mut best_score = i32::MIN / 2;
    let alpha0 = alpha;
    let mut first = true;
    for m in moves {
        let saved_src = board[m.src as usize];
        let saved_dst = board[m.dst as usize];
        let p = saved_src.unwrap();
        board[m.dst as usize] = Some(p);
        board[m.src as usize] = None;
        let nquiet = if saved_dst.is_some() { 0 } else { quiet + 1 };
        // Immediate den win.
        let score = if m.dst == side.enemy_den() {
            eval::WIN_SCORE - ply as i32
        } else {
            let k = PositionKey::of(board, side.opponent());
            ctx.stack.push(k);
            let s = if first {
                -negamax(board, side.opponent(), depth - 1, -beta, -alpha, ply + 1, nquiet, ctx)
            } else {
                // PVS null window.
                let z = -negamax(
                    board,
                    side.opponent(),
                    depth - 1,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    nquiet,
                    ctx,
                );
                if z > alpha && z < beta && !ctx.aborted {
                    -negamax(board, side.opponent(), depth - 1, -beta, -alpha, ply + 1, nquiet, ctx)
                } else {
                    z
                }
            };
            ctx.stack.pop();
            s
        };
        board[m.src as usize] = saved_src;
        board[m.dst as usize] = saved_dst;
        if ctx.aborted {
            return alpha;
        }
        if score > best_score {
            best_score = score;
            best = Some(m);
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            let e = ctx.killers.entry((side as u8, m)).or_insert(0);
            *e = (*e + depth as i32 * 8).min(500);
            break;
        }
        first = false;
    }
    let flag = if best_score <= alpha0 {
        2
    } else if best_score >= beta {
        1
    } else {
        0
    };
    ctx.tt.store(hash, best, best_score, depth, flag);
    best_score
}

/// Third-occurrence draws end the game immediately, so a root move that
/// recreates a position for the third time scores exactly 0 (a draw),
/// regardless of what the deeper line says. Ahead engines then naturally
/// avoid it (any positive alternative wins); behind engines seek it.
/// Terminal root moves (den / elimination / immobilization) end the game
/// first and are never draws.
fn apply_repetition_draws(
    board: &[Option<Piece>; CELLS],
    side: Side,
    base_counts: &HashMap<PositionKey, u32>,
    root_scores: &mut Vec<(PlyMove, i32)>,
) {
    for (m, s) in root_scores.iter_mut() {
        let mut b = *board;
        let Some(p) = b[m.src as usize] else {
            continue;
        };
        let captured = b[m.dst as usize].is_some();
        b[m.dst as usize] = Some(p);
        b[m.src as usize] = None;
        if m.dst == side.enemy_den() {
            continue; // den win, not a draw
        }
        if captured {
            continue; // fewer pieces: can never repeat a position
        }
        // Elimination / immobilization also end the game before any draw.
        let foe = side.opponent();
        if b.iter().all(|c| c.map(|q| q.owner != foe).unwrap_or(true)) {
            continue;
        }
        if legal_moves(&b, foe).is_empty() {
            continue;
        }
        let occ = base_counts
            .get(&PositionKey::of(&b, foe))
            .copied()
            .unwrap_or(0)
            + 1;
        if occ >= 3 {
            *s = 0;
        }
    }
}

/// Depth-limited root search returning per-move scores in the order of `legal`.
pub fn search_root_detailed(
    board: &[Option<Piece>; CELLS],
    side: Side,
    base_counts: &HashMap<PositionKey, u32>,
    base_quiet: u32,
    seed: u32,
    node_budget: u64,
    max_depth: u8,
) -> (Vec<(PlyMove, i32)>, u64) {
    search_root_inner(board, side, base_counts, base_quiet, seed, node_budget, max_depth, f64::INFINITY)
}

/// Clock-bounded variant for the standalone shell (web build only).
/// The Arena component never uses a clock and always calls the node-budgeted
/// entry point above.
#[cfg(feature = "web")]
pub fn search_root_timed(
    board: &[Option<Piece>; CELLS],
    side: Side,
    base_counts: &HashMap<PositionKey, u32>,
    base_quiet: u32,
    seed: u32,
    node_budget: u64,
    max_depth: u8,
    deadline_ms: f64,
) -> (Vec<(PlyMove, i32)>, u64) {
    search_root_inner(board, side, base_counts, base_quiet, seed, node_budget, max_depth, deadline_ms)
}

fn search_root_inner(
    board: &[Option<Piece>; CELLS],
    side: Side,
    base_counts: &HashMap<PositionKey, u32>,
    base_quiet: u32,
    seed: u32,
    node_budget: u64,
    max_depth: u8,
    #[cfg_attr(not(feature = "web"), allow(unused_variables))] deadline_ms: f64,
) -> (Vec<(PlyMove, i32)>, u64) {
    let legal = legal_moves(board, side);
    if legal.is_empty() {
        return (Vec::new(), 1);
    }
    let mut ctx = Ctx {
        budget: node_budget.max(1),
        used: 1, // the root position
        aborted: false,
        base_counts: base_counts.clone(),
        #[cfg(feature = "web")]
        deadline_ms,
        stack: vec![PositionKey::of(board, side)],
        tt: Tt::new(16),
        killers: HashMap::new(),
    };
    // Order root deterministically (seed tie-break via secondary key).
    let mut ordered = legal.clone();
    {
        let mut scored: Vec<(i32, u64, PlyMove)> = ordered
            .iter()
            .map(|&m| {
                let mut s = 0i32;
                if board[m.dst as usize].is_some() {
                    s += 10_000;
                }
                if m.dst == side.enemy_den() {
                    s += 500_000;
                }
                (s, move_tiebreak(seed, m), m)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        ordered.clear();
        for (_, _, m) in scored {
            ordered.push(m);
        }
    }
    let mut root_scores: Vec<(PlyMove, i32)> = ordered.iter().map(|&m| (m, 0)).collect();
    if ctx.used >= ctx.budget {
        // Budget 1: score nothing; fallback handled by caller.
        for (m, s) in root_scores.iter_mut() {
            *s = eval::evaluate_after(board, side, *m);
        }
        return (root_scores, ctx.used);
    }
    let mut depth = 1u8;
    // Deepest EXACT score per root move. Only exact scores are stored here:
    // a shallower exact score beats a deeper upper bound. Updated only by
    // fully completed iterations, so an abort never mixes partial results.
    let mut exact: HashMap<(u8, u8), i32> = HashMap::new();
    while depth <= max_depth && !ctx.aborted {
        // Depth 1 uses an independent full window per move (no alpha
        // propagation), so every legal move gets an exact score cheaply.
        // Deeper iterations propagate alpha for pruning and record only
        // provably exact scores (fail-soft bounds are kept for pruning but
        // never stored as move scores).
        let independent = depth == 1;
        let mut alpha = i32::MIN / 2;
        let beta = i32::MAX / 2;
        let mut failed = false;
        // Sort by previous iteration scores first (deterministic).
        ordered.sort_by_key(|m| {
            let s = root_scores.iter().find(|(x, _)| x == m).map(|(_, s)| *s).unwrap_or(0);
            std::cmp::Reverse(s)
        });
        let mut tmp_exact: HashMap<(u8, u8), i32> = HashMap::new();
        for &m in ordered.iter() {
            let mut b = *board;
            let p = b[m.src as usize].unwrap();
            let saved_dst = b[m.dst as usize];
            b[m.dst as usize] = Some(p);
            b[m.src as usize] = None;
            let nquiet = if saved_dst.is_some() { 0 } else { base_quiet + 1 };
            let alpha_used = if independent { i32::MIN / 2 } else { alpha };
            let score = if m.dst == side.enemy_den() {
                eval::WIN_SCORE
            } else {
                let k = PositionKey::of(&b, side.opponent());
                ctx.stack.push(k);
                let s = -negamax(&mut b, side.opponent(), depth - 1, -beta, -alpha_used, 1, nquiet, &mut ctx);
                ctx.stack.pop();
                s
            };
            if ctx.aborted {
                failed = true;
                break;
            }
            // Exact iff the search proved more than the window's lower edge
            // (or reached the upper edge): fail-soft bounds below that are
            // valid pruning information but not move scores.
            if score > alpha_used || score >= beta {
                tmp_exact.insert((m.src, m.dst), score);
            }
            if score > alpha {
                alpha = score;
            }
            let _ = beta;
        }
        if !failed {
            for (k, v) in tmp_exact {
                exact.insert(k, v);
            }
            for (m, s) in root_scores.iter_mut() {
                if let Some(v) = exact.get(&(m.src, m.dst)) {
                    *s = *v;
                }
            }
            // Re-sort root_scores by score desc, seed tiebreak asc for stability.
            root_scores.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then(move_tiebreak(seed, a.0).cmp(&move_tiebreak(seed, b.0)))
            });
            ordered = root_scores.iter().map(|(m, _)| *m).collect();
        } else {
            break;
        }
        // Early exit on proven result.
        if root_scores.first().map(|(_, s)| (*s).abs() >= eval::WIN_SCORE - 100) == Some(true) {
            break;
        }
        depth += 1;
        if depth > 40 {
            break;
        }
    }
    // Any legal move without an exact score (only possible when the budget
    // dies during depth 1) falls back to its static after-move value.
    for (m, s) in root_scores.iter_mut() {
        if !exact.contains_key(&(m.src, m.dst)) {
            *s = eval::evaluate_after(board, side, *m);
            exact.insert((m.src, m.dst), *s);
        }
    }
    // Immediate third-occurrence draws score 0 (ahead avoids, behind seeks).
    apply_repetition_draws(board, side, base_counts, &mut root_scores);
    root_scores.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(move_tiebreak(seed, a.0).cmp(&move_tiebreak(seed, b.0)))
    });
    (root_scores, ctx.used)
}

/// Choose the index into `legal` (the referee-supplied sorted list).
pub fn choose_move_index(
    board: &[Option<Piece>; CELLS],
    side: Side,
    base_counts: &HashMap<PositionKey, u32>,
    base_quiet: u32,
    legal: &[PlyMove],
    difficulty: Difficulty,
    seed: u32,
    node_budget: u32,
) -> usize {
    if legal.is_empty() {
        return 0;
    }
    if legal.len() == 1 {
        return 0;
    }
    let budget = node_budget.max(1) as u64;
    let max_depth = match difficulty {
        Difficulty::Hard => 40,
        Difficulty::Medium => 3,
        Difficulty::Easy => 1,
    };
    let (scored, _used) =
        search_root_detailed(board, side, base_counts, base_quiet, seed, budget, max_depth);
    if scored.is_empty() {
        // Search aborted immediately: deterministic seed fallback.
        let mut rng = Rng::new(seed as u64 * 7919 + budget);
        return rng.next_usize(legal.len());
    }
    // Map back to the supplied list (identical in practice).
    let pick: PlyMove = match difficulty {
        Difficulty::Hard => {
            // Best score; exact ties broken by seed hash (deterministic).
            let best_score = scored[0].1;
            let mut cands: Vec<PlyMove> = scored
                .iter()
                .filter(|(_, s)| *s == best_score)
                .map(|(m, _)| *m)
                .collect();
            cands.sort_by_key(|m| move_tiebreak(seed, *m));
            cands[0]
        }
        Difficulty::Medium => {
            let best = scored[0].1;
            let mut cands: Vec<PlyMove> = scored
                .iter()
                .filter(|(_, s)| *s >= best - 25)
                .take(3)
                .map(|(m, _)| *m)
                .collect();
            if cands.is_empty() {
                scored[0].0
            } else {
                cands.sort_by_key(|m| move_tiebreak(seed.wrapping_add(0x51ED), *m));
                cands[0]
            }
        }
        Difficulty::Easy => {
            let n = scored.len().min(5);
            let mut rng = Rng::new(seed as u64 * 104729 + budget + 0xEA57);
            scored[..n].to_vec();
            let i = rng.next_usize(n);
            // scored is sorted desc; pick i-th among top-n.
            scored[i].0
        }
    };
    legal.iter().position(|m| *m == pick).unwrap_or_else(|| {
        (move_tiebreak(seed, pick) as usize) % legal.len()
    })
}
