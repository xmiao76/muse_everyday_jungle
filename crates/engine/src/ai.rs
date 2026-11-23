//! Deterministic alpha-beta search. The node budget is the only bound in
//! the Arena component; the standalone shell may add a wall-clock deadline
//! via the `time_up` callback (never used by the component).

use crate::rules::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

const WIN: i32 = 100_000;
const VAL: [i32; 9] = [0, 150, 220, 320, 430, 560, 720, 860, 950]; // by rank

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

pub fn position_hash(board: &Board, side: Side) -> u64 {
    let mut h = splitmix(0x4A554E474C45 ^ (side.idx() as u64));
    for (i, cell) in board.iter().enumerate() {
        if let Some(p) = cell {
            let k = ((p.owner.idx() * 8 + (p.kind as usize - 1)) as u64) ^ ((i as u64) << 4);
            h = splitmix(h ^ k.wrapping_add(i as u64));
        }
    }
    h
}

/// Static evaluation from `side`'s perspective (side to move at the node is
/// handled by negamax sign conventions; here `persp` is fixed).
pub fn evaluate(board: &Board, persp: Side) -> i32 {
    let mut score = 0i32;
    let enemy_den = den_of(persp.opp());
    let (er, ec) = ((enemy_den / 7) as i32, (enemy_den % 7) as i32);
    for sq in 0..63usize {
        let p = match board[sq] {
            Some(p) => p,
            None => continue,
        };
        let (r, c) = ((sq / 7) as i32, (sq % 7) as i32);
        let mut v = VAL[p.kind as usize];
        // Advancement toward the enemy den.
        let dist = (r - er).abs() + (c - ec).abs();
        v += (12 - dist) * 6;
        // Swimmers and jumpers gain from river proximity / position.
        if p.kind == Animal::Rat && is_water(sq) {
            v += 35;
        }
        if on_enemy_trap(sq, p.owner) {
            v -= VAL[p.kind as usize] / 3; // vulnerable while trapped
        }
        // A piece able to enter the enemy den next-ish is dangerous.
        if dist == 1 {
            v += 60;
        }
        if p.owner == persp {
            score += v;
        } else {
            score -= v;
        }
    }
    score
}

struct Searcher<'a> {
    nodes: u64,
    budget: u64,
    tt: HashMap<u64, (i32, i32, Option<Move>)>, // hash -> (depth, score, best)
    base_counts: &'a HashMap<([u8; 63], u8), u32>,
    path: Vec<([u8; 63], u8)>,
    time_up: &'a (dyn Fn() -> bool + 'a),
    stopped: bool,
}

impl<'a> Searcher<'a> {
    fn terminal_after_move(&self, board: &Board, mover: Side, dst: usize, quiet: u32) -> Option<i32> {
        // Score from `mover`'s perspective.
        let enemy = mover.opp();
        if dst == den_of(enemy) {
            return Some(WIN);
        }
        if board.iter().all(|c| !matches!(c, Some(p) if p.owner == enemy)) {
            return Some(WIN);
        }
        if legal_moves(board, enemy).is_empty() {
            return Some(WIN);
        }
        let key = board_key(board, enemy);
        if self.base_counts.get(&key).copied().unwrap_or(0) >= 2 || self.path.contains(&key) {
            return Some(0); // third repetition (or in-search repeat) = draw
        }
        if quiet >= NO_CAPTURE_LIMIT {
            return Some(0);
        }
        None
    }

    fn ordered(&mut self, board: &Board, side: Side, moves: &mut Vec<Move>, tt_move: Option<Move>) {
        moves.sort_by_key(|m| {
            let mut s = 0i32;
            if Some(*m) == tt_move {
                s -= 1_000_000;
            }
            if let Some(t) = board[m.dst as usize] {
                s -= VAL[t.kind as usize] * 10 - VAL[board[m.src as usize].unwrap().kind as usize] / 10;
            }
            if m.dst as usize == den_of(side.opp()) {
                s -= 500_000;
            }
            s
        });
    }

    fn search(&mut self, board: &Board, side: Side, quiet: u32, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        if self.stopped {
            return 0;
        }
        self.nodes += 1; // every visited position counts, incl. roots/leaves/revisits
        if self.nodes >= self.budget || ((self.nodes & 2047) == 0 && (self.time_up)()) {
            self.stopped = true;
            return 0;
        }
        if depth <= 0 {
            return self.quiesce(board, side, quiet, alpha, beta, ply, 0);
        }
        let hash = position_hash(board, side);
        let tt_move = self.tt.get(&hash).and_then(|e| e.2);
        let mut moves = legal_moves(board, side);
        if moves.is_empty() {
            return -WIN + ply; // immobilized: side to move loses
        }
        self.ordered(board, side, &mut moves, tt_move);
        let mut best = -WIN - 1000;
        let mut best_move = None;
        for m in &moves {
            let mut nb = *board;
            let captured = nb[m.dst as usize].is_some();
            let pc = nb[m.src as usize].take().unwrap();
            nb[m.dst as usize] = Some(pc);
            let nq = if captured { 0 } else { quiet + 1 };
            let score = if let Some(t) = self.terminal_after_move(&nb, side, m.dst as usize, nq) {
                t - ply
            } else {
                let key = board_key(&nb, side.opp());
                self.path.push(key);
                let s = -self.search(&nb, side.opp(), nq, depth - 1, -beta, -alpha, ply + 1);
                self.path.pop();
                if self.stopped {
                    return 0;
                }
                s
            };
            if score > best {
                best = score;
                best_move = Some(*m);
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
        }
        if !self.stopped {
            self.tt.insert(hash, (depth, best, best_move));
        }
        best
    }

    fn quiesce(&mut self, board: &Board, side: Side, quiet: u32, mut alpha: i32, beta: i32, ply: i32, qd: i32) -> i32 {
        self.nodes += 1;
        if self.nodes >= self.budget || ((self.nodes & 2047) == 0 && (self.time_up)()) {
            self.stopped = true;
            return 0;
        }
        let stand = evaluate(board, side);
        if qd >= 6 {
            return stand;
        }
        if stand >= beta {
            return stand;
        }
        if stand > alpha {
            alpha = stand;
        }
        let mut moves: Vec<Move> = legal_moves(board, side)
            .into_iter()
            .filter(|m| board[m.dst as usize].is_some() || m.dst as usize == den_of(side.opp()))
            .collect();
        self.ordered(board, side, &mut moves, None);
        for m in &moves {
            let mut nb = *board;
            let captured = nb[m.dst as usize].is_some();
            let pc = nb[m.src as usize].take().unwrap();
            nb[m.dst as usize] = Some(pc);
            let nq = if captured { 0 } else { quiet + 1 };
            let score = if let Some(t) = self.terminal_after_move(&nb, side, m.dst as usize, nq) {
                t - ply
            } else {
                -self.quiesce(&nb, side.opp(), nq, -beta, -alpha, ply + 1, qd + 1)
            };
            if self.stopped {
                return 0;
            }
            if score >= beta {
                return score;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }
}

/// Choose an index into `legal` (which must be the sorted legal list).
/// Deterministic for a given (state, legal, seed, level, node-budget).
/// `time_up` is only consulted when the caller supplies a deadline
/// (standalone Hard); the Arena passes a never-true callback.
pub fn choose_index(
    game: &Game,
    legal: &[Move],
    level: Level,
    seed: u32,
    node_budget: u32,
    time_up: &dyn Fn() -> bool,
) -> usize {
    if legal.is_empty() {
        return 0;
    }
    if legal.len() == 1 {
        return 0;
    }
    let (cap, max_depth): (u64, i32) = match level {
        Level::Easy => ((node_budget as u64).min(1_500), 2),
        Level::Medium => ((node_budget as u64).min(20_000), 64),
        Level::Hard => (node_budget as u64, 64),
    };
    let budget = cap.max(1);
    let side = game.to_play;
    let rng_state = splitmix(seed as u64 ^ position_hash(&game.board, side) ^ 0xE17E);

    let mut searcher = Searcher {
        nodes: 0,
        budget,
        tt: HashMap::new(),
        base_counts: &game.counts,
        path: vec![board_key(&game.board, side)],
        time_up,
        stopped: false,
    };

    // Root search with iterative deepening; keep the deepest completed result.
    let mut best_move = legal[0];
    let mut proved: Option<i32> = None;
    for depth in 1..=max_depth {
        searcher.stopped = false;
        let mut alpha = -WIN - 1000;
        let beta = WIN + 1000;
        let mut cur_best = best_move;
        let mut cur_score = -WIN - 1000;
        let mut completed = true;
        // Order root moves: previous best first, then captures.
        let mut root_moves = legal.to_vec();
        searcher.ordered(&game.board, side, &mut root_moves, Some(best_move));
        for (i, m) in root_moves.iter().enumerate() {
            let mut nb = game.board;
            let captured = nb[m.dst as usize].is_some();
            let pc = nb[m.src as usize].take().unwrap();
            nb[m.dst as usize] = Some(pc);
            let nq = if captured { 0 } else { game.quiet + 1 };
            let mut score = if let Some(t) = searcher.terminal_after_move(&nb, side, m.dst as usize, nq) {
                t
            } else {
                let key = board_key(&nb, side.opp());
                searcher.path.push(key);
                let s = -searcher.search(&nb, side.opp(), nq, depth - 1, -beta, -alpha, 1);
                searcher.path.pop();
                s
            };
            if searcher.stopped {
                completed = false;
                break;
            }
            if level == Level::Easy {
                // Documented weakening: seeded evaluation noise at Easy.
                let noise = ((splitmix(rng_state ^ ((i as u64) << 8) ^ depth as u64) % 161) as i32) - 80;
                score += noise;
            }
            if score > cur_score {
                cur_score = score;
                cur_best = *m;
            }
            if score > alpha {
                alpha = score;
            }
        }
        if completed {
            best_move = cur_best;
            if cur_score.abs() >= WIN - 100 {
                proved = Some(cur_score);
                break; // proven win/loss cannot change with more search
            }
            if searcher.nodes >= budget {
                break;
            }
        } else {
            break;
        }
    }
    let _ = proved;
    legal.iter().position(|m| *m == best_move).unwrap_or(0)
}

/// Convenience for headless self-play / tests.
pub fn choose_index_budget(game: &Game, level: Level, seed: u32, node_budget: u32) -> usize {
    let legal = game.legal();
    choose_index(game, &legal, level, seed, node_budget, &|| false)
}
