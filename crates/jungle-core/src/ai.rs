//! Deterministic negamax alpha-beta AI. Node budget counts every visited
//! position (roots, interior nodes, leaves, quiescence, repeat visits).
use crate::*;
use std::collections::HashMap;

pub const WIN: i32 = 100_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}
impl Level {
    pub fn effective_budget(self, budget: u32) -> u32 {
        match self {
            Level::Easy => budget.min(250),
            Level::Medium => budget.min(5_000),
            Level::Hard => budget,
        }
    }
    pub fn from_name(s: &str) -> Level {
        match s {
            "easy" => Level::Easy,
            "medium" => Level::Medium,
            _ => Level::Hard,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "easy",
            Level::Medium => "medium",
            Level::Hard => "hard",
        }
    }
}

pub fn piece_value(a: Animal) -> i32 {
    match a {
        Animal::Rat => 110,
        Animal::Cat => 175,
        Animal::Dog => 275,
        Animal::Wolf => 370,
        Animal::Leopard => 490,
        Animal::Tiger => 650,
        Animal::Lion => 730,
        Animal::Elephant => 880,
    }
}

fn manhattan(a: u8, b: u8) -> i32 {
    ((a / 7) as i32 - (b / 7) as i32).abs() + ((a % 7) as i32 - (b % 7) as i32).abs()
}

/// Lightweight mobility: count pseudo-destinations (ignores capture rank).
fn pseudo_mobility(board: &Board, side: Side) -> i32 {
    let mut n = 0;
    for src in 0u8..63 {
        let p = match board[src as usize] {
            Some(p) if p.owner == side => p,
            _ => continue,
        };
        let (r, c) = ((src / 7) as i32, (src % 7) as i32);
        for (dr, dc) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let (nr, nc) = (r + dr, c + dc);
            if !(0..9).contains(&nr) || !(0..7).contains(&nc) {
                continue;
            }
            let dst = (nr * 7 + nc) as u8;
            if is_water(dst) && !is_water(src) {
                if p.kind == Animal::Rat || p.kind == Animal::Lion || p.kind == Animal::Tiger {
                    n += 1;
                }
            } else if matches!(board[dst as usize], Some(q) if q.owner == side) {
                // friendly occupied: no
            } else if dst == den_of(side) {
            } else if is_water(dst) || !is_water(src) || p.kind == Animal::Rat {
                n += 1;
            }
        }
    }
    n
}

/// Static evaluation from `side`'s perspective.
pub fn evaluate(board: &Board, side: Side) -> i32 {
    let opp = side.opp();
    let mut score = 0i32;
    for sq in 0u8..63 {
        let p = match board[sq as usize] {
            Some(p) => p,
            None => continue,
        };
        let v = piece_value(p.kind);
        let mut term = v;
        // advance toward enemy den
        let target = den_of(p.owner.opp());
        let dist = manhattan(sq, target);
        term += (13 - dist) * 7;
        if dist == 1 {
            term += 90;
        } else if dist == 2 {
            term += 35;
        }
        // trapped on an enemy trap: vulnerable
        if let Some(owner) = trap_owner(sq) {
            if owner != p.owner {
                term -= v * 35 / 100;
            } else {
                term += 12; // luring on own trap surroundings
            }
        }
        if is_water(sq) {
            term += 25; // swimming rat is mobile / hard to catch
        }
        // defend own den approaches slightly
        let own_den = den_of(p.owner);
        if manhattan(sq, own_den) == 1 {
            term += 15;
        }
        if p.owner == side {
            score += term;
        } else {
            score -= term;
        }
    }
    score += (pseudo_mobility(board, side) - pseudo_mobility(board, opp)) * 4;
    // having a rat when opponent still has elephant is a small asset (and vice versa)
    score
}

pub fn apply_on_board(board: &Board, mv: (u8, u8)) -> (Board, bool) {
    let mut nb = *board;
    let captured = nb[mv.1 as usize].is_some();
    let piece = nb[mv.0 as usize].take();
    nb[mv.1 as usize] = piece;
    (nb, captured)
}

struct TTEntry {
    depth: i32,
    #[allow(dead_code)]
    score: i32,
    best: Option<(u8, u8)>,
}

struct Searcher {
    nodes: u32,
    budget: u32,
    aborted: bool,
    tt: HashMap<u64, TTEntry>,
    zob: [[[u64; 8]; 2]; 63],
    side_key: u64,
    /// Occurrences of positions in the real game plus the current search
    /// path (keyed by position hash). A move producing a position for the
    /// third time scores as a draw: the engine avoids it when ahead and
    /// seeks it when behind.
    rep: HashMap<u64, u32>,
}

impl Searcher {
    fn new(budget: u32, game_rep: &HashMap<(Board, Side), u32>) -> Searcher {
        let mut rng = Rng::new(0x4A55_4E47);
        let mut zob = [[[0u64; 8]; 2]; 63];
        for sq in 0..63 {
            for s in 0..2 {
                for a in 0..8 {
                    zob[sq][s][a] = rng.next_u64();
                }
            }
        }
        let mut s = Searcher {
            nodes: 0,
            budget: budget.max(1),
            aborted: false,
            tt: HashMap::new(),
            zob,
            side_key: rng.next_u64(),
            rep: HashMap::new(),
        };
        for ((b, side), count) in game_rep {
            *s.rep.entry(s.hash(b, *side)).or_insert(0) += *count;
        }
        s
    }
    /// Would moving to `nb` (with `opp` to move) produce a position for the
    /// third time without immobilizing the opponent? (Immobilization is a
    /// win and is checked before repetition, so it is excluded here.)
    fn is_third_draw(&self, nb: &Board, opp: Side) -> bool {
        self.rep.get(&self.hash(nb, opp)).copied().unwrap_or(0) + 1 >= REPETITION_LIMIT
            && !legal_moves(nb, opp).is_empty()
    }
    fn push_rep(&mut self, nb: &Board, opp: Side) {
        *self.rep.entry(self.hash(nb, opp)).or_insert(0) += 1;
    }
    fn pop_rep(&mut self, nb: &Board, opp: Side) {
        let h = self.hash(nb, opp);
        if let Some(v) = self.rep.get_mut(&h) {
            *v = v.saturating_sub(1);
        }
    }
    fn hash(&self, board: &Board, side: Side) -> u64 {
        let mut h = 0u64;
        for sq in 0..63usize {
            if let Some(p) = board[sq] {
                h ^= self.zob[sq][p.owner as usize][(p.kind.rank() - 1) as usize];
            }
        }
        if side == Side::Blue {
            h ^= self.side_key;
        }
        h
    }
    fn order_moves(&self, board: &Board, side: Side, moves: &mut Vec<(u8, u8)>, tt_best: Option<(u8, u8)>) {
        moves.sort_by(|&a, &b| {
            let sa = self.move_order_score(board, side, a, tt_best);
            let sb = self.move_order_score(board, side, b, tt_best);
            sb.cmp(&sa).then(a.cmp(&b))
        });
    }
    fn move_order_score(&self, board: &Board, side: Side, mv: (u8, u8), tt_best: Option<(u8, u8)>) -> i32 {
        let mut s = 0;
        if Some(mv) == tt_best {
            s += 100_000;
        }
        if mv.1 == den_of(side.opp()) {
            s += 50_000;
        }
        if let Some(def) = board[mv.1 as usize] {
            s += 10_000 + piece_value(def.kind) * 10 - piece_value(board[mv.0 as usize].map(|p| p.kind).unwrap_or(Animal::Rat));
        }
        s
    }

    fn quiesce(&mut self, board: &Board, side: Side, mut alpha: i32, beta: i32, ply: i32, quiet: u32, qdepth: i32) -> i32 {
        self.nodes += 1;
        if self.nodes >= self.budget {
            self.aborted = true;
            return 0;
        }
        let moves = legal_moves(board, side);
        if moves.is_empty() {
            return -WIN + ply;
        }
        if quiet >= 100 {
            return 0;
        }
        let stand = evaluate(board, side);
        if qdepth <= 0 {
            return stand;
        }
        if stand >= beta {
            return stand;
        }
        if stand > alpha {
            alpha = stand;
        }
        let mut caps: Vec<(u8, u8)> = moves.iter().cloned().filter(|&mv| board[mv.1 as usize].is_some() || mv.1 == den_of(side.opp())).collect();
        self.order_moves(board, side, &mut caps, None);
        for mv in caps {
            let (nb, captured) = apply_on_board(board, mv);
            let nq = if captured { 0 } else { quiet + 1 };
            let sc = if mv.1 == den_of(side.opp()) || count_pieces(&nb, side.opp()) == 0 {
                WIN - ply - 1
            } else if self.is_third_draw(&nb, side.opp()) {
                0 // third repetition draws, before the no-capture limit
            } else if nq >= 100 {
                0
            } else {
                self.push_rep(&nb, side.opp());
                let v = -self.quiesce(&nb, side.opp(), -beta, -alpha, ply + 1, nq, qdepth - 1);
                self.pop_rep(&nb, side.opp());
                v
            };
            if self.aborted {
                return 0;
            }
            if sc >= beta {
                return sc;
            }
            if sc > alpha {
                alpha = sc;
            }
        }
        alpha
    }

    fn negamax(&mut self, board: &Board, side: Side, depth: i32, mut alpha: i32, beta: i32, ply: i32, quiet: u32) -> i32 {
        self.nodes += 1;
        if self.nodes >= self.budget {
            self.aborted = true;
            return 0;
        }
        if quiet >= 100 {
            return 0;
        }
        if depth <= 0 {
            return self.quiesce(board, side, alpha, beta, ply, quiet, 6);
        }
        let key = self.hash(board, side);
        // TT is used only for move ordering: stored scores are alpha-beta
        // bounds, never returned as exact values.
        let tt_best = self.tt.get(&key).filter(|e| e.depth >= depth).map(|e| e.best).unwrap_or(None);
        let mut moves = legal_moves(board, side);
        if moves.is_empty() {
            return -WIN + ply;
        }
        self.order_moves(board, side, &mut moves, tt_best);
        let mut best = -WIN - 1000;
        let mut best_mv = moves[0];
        for mv in moves {
            let (nb, captured) = apply_on_board(board, mv);
            let nq = if captured { 0 } else { quiet + 1 };
            let sc = if mv.1 == den_of(side.opp()) || count_pieces(&nb, side.opp()) == 0 {
                WIN - ply - 1
            } else if self.is_third_draw(&nb, side.opp()) {
                0 // third repetition draws, before the no-capture limit
            } else if nq >= 100 {
                0
            } else {
                self.push_rep(&nb, side.opp());
                let v = -self.negamax(&nb, side.opp(), depth - 1, -beta, -alpha, ply + 1, nq);
                self.pop_rep(&nb, side.opp());
                v
            };
            if self.aborted {
                return 0;
            }
            if sc > best {
                best = sc;
                best_mv = mv;
            }
            if sc > alpha {
                alpha = sc;
            }
            if alpha >= beta {
                break;
            }
        }
        self.tt.insert(key, TTEntry { depth, score: best, best: Some(best_mv) });
        best
    }

    fn root(&mut self, board: &Board, side: Side, depth: i32, quiet: u32) -> Option<(Vec<((u8, u8), i32)>, i32)> {
        self.nodes += 1;
        if self.nodes >= self.budget {
            self.aborted = true;
            return None;
        }
        let mut moves = legal_moves(board, side);
        if moves.is_empty() {
            return None;
        }
        let key = self.hash(board, side);
        let tt_best = self.tt.get(&key).map(|e| e.best).unwrap_or(None);
        self.order_moves(board, side, &mut moves, tt_best);
        let mut ranked: Vec<((u8, u8), i32)> = Vec::new();
        let mut alpha = -WIN - 1000;
        let beta = WIN + 1000;
        for mv in moves {
            let (nb, captured) = apply_on_board(board, mv);
            let nq = if captured { 0 } else { quiet + 1 };
            let sc = if mv.1 == den_of(side.opp()) || count_pieces(&nb, side.opp()) == 0 {
                WIN - 1
            } else if self.is_third_draw(&nb, side.opp()) {
                0 // third repetition draws, before the no-capture limit
            } else if nq >= 100 {
                0
            } else if depth <= 1 {
                self.push_rep(&nb, side.opp());
                let v = -evaluate(&nb, side.opp());
                self.pop_rep(&nb, side.opp());
                v
            } else {
                // Full window per root move: ranked root scores stay exact,
                // which difficulty weakening (Easy) and tests rely on.
                self.push_rep(&nb, side.opp());
                let v = -self.negamax(&nb, side.opp(), depth - 1, -beta, beta, 1, nq);
                self.pop_rep(&nb, side.opp());
                v
            };
            if self.aborted {
                return None;
            }
            ranked.push((mv, sc));
            if sc > alpha {
                alpha = sc;
            }
        }
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        if let Some(&(bm, bs)) = ranked.first() {
            self.tt.insert(key, TTEntry { depth, score: bs, best: Some(bm) });
        }
        let best_score = ranked.first().map(|r| r.1).unwrap_or(0);
        Some((ranked, best_score))
    }
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub mv: (u8, u8),
    pub score: i32,
    pub nodes: u32,
    pub depth: i32,
    pub ranked: Vec<((u8, u8), i32)>,
}

/// Choose a move. Deterministic for a given (board, side, budget, level,
/// seed, quiet, repetition counts). `rep` counts every position that has
/// occurred in the game, including the current one; a move producing a
/// position for the third time is scored as a draw inside the search.
pub fn choose_move(
    board: &Board,
    side: Side,
    node_budget: u32,
    level: Level,
    seed: u32,
    quiet: u32,
    rep: &HashMap<(Board, Side), u32>,
) -> Option<SearchResult> {
    let moves = legal_moves(board, side);
    if moves.is_empty() {
        return None;
    }
    if moves.len() == 1 {
        return Some(SearchResult { mv: moves[0], score: 0, nodes: 1, depth: 0, ranked: vec![(moves[0], 0)] });
    }
    let budget = level.effective_budget(node_budget).max(1);
    let mut searcher = Searcher::new(budget, rep);
    let mut best_ranked: Vec<((u8, u8), i32)> = moves.iter().map(|&m| (m, 0)).collect();
    let mut best_score = 0;
    let mut completed_depth = 0;
    for depth in 1..=64 {
        searcher.aborted = false;
        match searcher.root(board, side, depth, quiet) {
            Some((ranked, sc)) => {
                best_ranked = ranked;
                best_score = sc;
                completed_depth = depth;
                if searcher.nodes >= budget {
                    break;
                }
                if best_score.abs() > WIN - 1000 {
                    break; // proven win/loss
                }
            }
            None => break,
        }
        if searcher.nodes >= budget {
            break;
        }
    }
    let nodes_used = searcher.nodes.min(budget);
    let mut chosen = best_ranked.first().map(|r| r.0).unwrap_or(moves[0]);
    if level == Level::Easy && best_ranked.len() > 1 {
        let best = best_ranked[0].1;
        let cands: Vec<(u8, u8)> = best_ranked.iter().filter(|r| best - r.1 <= 60).map(|r| r.0).collect();
        if cands.len() > 1 {
            let mut rng = Rng::new(seed ^ ((board_hash(board, side) >> 32) as u32) ^ seed.wrapping_mul(31));
            chosen = cands[rng.below(cands.len() as u64) as usize];
        }
    }
    Some(SearchResult { mv: chosen, score: best_score, nodes: nodes_used, depth: completed_depth, ranked: best_ranked })
}

fn board_hash(board: &Board, side: Side) -> u64 {
    let s = Searcher::new(1, &HashMap::new());
    s.hash(board, side)
}

/// No repetition history (e.g. a fresh synthetic position counts once).
pub fn rep_of(board: &Board, side: Side) -> HashMap<(Board, Side), u32> {
    crate::initial_pos_counts(*board, side)
}

/// Greedy 1-ply choice used by the frozen baseline opponent (strength reference).
pub fn choose_greedy(board: &Board, side: Side, seed: u32) -> Option<(u8, u8)> {
    let moves = legal_moves(board, side);
    if moves.is_empty() {
        return None;
    }
    let mut best: Option<((u8, u8), i32)> = None;
    for mv in moves {
        let (nb, captured) = apply_on_board(board, mv);
        let mut sc = -evaluate(&nb, side.opp());
        if mv.1 == den_of(side.opp()) {
            sc += WIN;
        }
        if captured {
            sc += 5;
        }
        let _ = seed;
        match best {
            Some((_, bs)) if sc <= bs => {}
            _ => best = Some((mv, sc)),
        }
    }
    best.map(|b| b.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_budget() {
        let b = opening_board();
        let a = choose_move(&b, Side::Red, 5000, Level::Hard, 42, 0, &rep_of(&b, Side::Red)).unwrap();
        let c = choose_move(&b, Side::Red, 5000, Level::Hard, 42, 0, &rep_of(&b, Side::Red)).unwrap();
        assert_eq!(a.mv, c.mv);
        assert!(a.nodes <= 5000, "nodes {} > budget", a.nodes);
        assert!(legal_moves(&b, Side::Red).contains(&a.mv));
    }

    #[test]
    fn takes_den_win() {
        let mut b: Board = [None; 63];
        b[2] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
        b[0] = Some(Piece { owner: Side::Blue, kind: Animal::Rat });
        b[60] = Some(Piece { owner: Side::Blue, kind: Animal::Dog });
        let r = choose_move(&b, Side::Red, 5000, Level::Hard, 1, 0, &rep_of(&b, Side::Red)).unwrap();
        assert_eq!(r.mv, (2, 3));
    }

    #[test]
    fn captures_hanging_elephant_with_rat() {
        let mut b: Board = [None; 63];
        b[42] = Some(Piece { owner: Side::Red, kind: Animal::Rat });
        b[43] = Some(Piece { owner: Side::Blue, kind: Animal::Elephant });
        b[6] = Some(Piece { owner: Side::Blue, kind: Animal::Dog });
        b[56] = Some(Piece { owner: Side::Red, kind: Animal::Dog });
        let r = choose_move(&b, Side::Red, 8000, Level::Hard, 1, 0, &rep_of(&b, Side::Red)).unwrap();
        assert_eq!(r.mv, (42, 43));
    }

    #[test]
    fn difficulty_caps() {
        assert_eq!(Level::Easy.effective_budget(20000), 250);
        assert_eq!(Level::Medium.effective_budget(20000), 5000);
        assert_eq!(Level::Hard.effective_budget(20000), 20000);
        assert_eq!(Level::Medium.effective_budget(1000), 1000);
    }

    #[test]
    fn seeks_third_repetition_when_losing() {
        // Red cat@42 to move; Blue cat@52 threatens 52->59 (Red's den) and
        // wins next ply against any Red move — except 42->43, whose resulting
        // position has already occurred twice, so it draws immediately.
        let mut b: Board = [None; 63];
        b[42] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
        b[52] = Some(Piece { owner: Side::Blue, kind: Animal::Cat });
        b[0] = Some(Piece { owner: Side::Blue, kind: Animal::Rat });
        let mut after = b;
        after[42] = None;
        after[43] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
        let mut rep = rep_of(&b, Side::Red);
        rep.insert((after, Side::Blue), 2);
        let r = choose_move(&b, Side::Red, 8000, Level::Hard, 1, 0, &rep).unwrap();
        assert_eq!(r.mv, (42, 43), "engine must take the repetition draw over a loss");
    }

    #[test]
    fn avoids_third_repetition_when_winning() {
        // Red cat@2 can win at once with 2->3 (Blue's den); 2->1 would instead
        // produce a position for the third time and only draw.
        let mut b: Board = [None; 63];
        b[2] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
        b[0] = Some(Piece { owner: Side::Blue, kind: Animal::Rat });
        b[20] = Some(Piece { owner: Side::Blue, kind: Animal::Dog });
        let mut after = b;
        after[2] = None;
        after[1] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
        let mut rep = rep_of(&b, Side::Red);
        rep.insert((after, Side::Blue), 2);
        let r = choose_move(&b, Side::Red, 8000, Level::Hard, 1, 0, &rep).unwrap();
        assert_eq!(r.mv, (2, 3), "engine must take the den win over a repetition draw");
    }

    #[test]
    fn full_selfplay_terminates() {
        // AI vs AI with node budgets must reach a referee result.
        let mut pos = Position::new_game(Side::Red);
        let mut seed = 7u32;
        while pos.status == Phase::Playing {
            assert!(pos.history.len() < 2000, "game did not terminate");
            let r = choose_move(&pos.board, pos.to_play, 1500, Level::Medium, seed, pos.no_capture_plies, &pos.pos_counts).unwrap();
            seed = seed.wrapping_add(1);
            assert!(pos.apply(r.mv), "illegal AI move {:?}", r.mv);
        }
        assert!(pos.status == Phase::Won || pos.status == Phase::Drawn);
    }
}
