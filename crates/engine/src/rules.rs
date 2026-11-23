//! Jungle (Dou Shou Qi) rules for profile `desktop-jungle-v2`.
//! Board: 7 columns x 9 rows, square = row*7+col, origin top-left.

use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Red,
    Blue,
}
impl Side {
    pub fn opp(self) -> Side {
        match self {
            Side::Red => Side::Blue,
            Side::Blue => Side::Red,
        }
    }
    pub fn idx(self) -> usize {
        match self {
            Side::Red => 0,
            Side::Blue => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Animal {
    Rat = 1,
    Cat = 2,
    Dog = 3,
    Wolf = 4,
    Leopard = 5,
    Tiger = 6,
    Lion = 7,
    Elephant = 8,
}
impl Animal {
    pub fn from_rank(r: u8) -> Option<Animal> {
        Some(match r {
            1 => Animal::Rat,
            2 => Animal::Cat,
            3 => Animal::Dog,
            4 => Animal::Wolf,
            5 => Animal::Leopard,
            6 => Animal::Tiger,
            7 => Animal::Lion,
            8 => Animal::Elephant,
            _ => return None,
        })
    }
    pub fn rank(self) -> i32 {
        self as i32
    }
    pub fn name(self) -> &'static str {
        match self {
            Animal::Rat => "Rat",
            Animal::Cat => "Cat",
            Animal::Dog => "Dog",
            Animal::Wolf => "Wolf",
            Animal::Leopard => "Leopard",
            Animal::Tiger => "Tiger",
            Animal::Lion => "Lion",
            Animal::Elephant => "Elephant",
        }
    }
    pub const ALL: [Animal; 8] = [
        Animal::Rat,
        Animal::Cat,
        Animal::Dog,
        Animal::Wolf,
        Animal::Leopard,
        Animal::Tiger,
        Animal::Lion,
        Animal::Elephant,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Piece {
    pub owner: Side,
    pub kind: Animal,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Move {
    pub src: u8,
    pub dst: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Playing,
    Won,
    Drawn,
    Forfeited,
}

pub type Board = [Option<Piece>; 63];

pub const WATER: [usize; 12] = [22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40];
pub const DEN: [usize; 2] = [59, 3]; // by Side::idx (red, blue)
pub const TRAPS: [[usize; 3]; 2] = [[52, 58, 60], [2, 4, 10]]; // owned by side idx
pub const OPENING: [[usize; 8]; 2] = [
    [48, 50, 54, 44, 46, 56, 62, 42], // red, ascending rank
    [14, 12, 8, 18, 16, 6, 0, 20],    // blue, ascending rank
];
pub const NO_CAPTURE_LIMIT: u32 = 100;

pub fn is_water(sq: usize) -> bool {
    WATER.contains(&sq)
}
pub fn den_of(side: Side) -> usize {
    DEN[side.idx()]
}
/// True when `sq` is a trap owned by `side`'s opponent (weakens `side` pieces there).
pub fn on_enemy_trap(sq: usize, side: Side) -> bool {
    TRAPS[side.opp().idx()].contains(&sq)
}

pub fn opening_board() -> Board {
    let mut b: Board = [None; 63];
    for (si, side) in [Side::Red, Side::Blue].iter().enumerate() {
        for (ai, animal) in Animal::ALL.iter().enumerate() {
            b[OPENING[si][ai]] = Some(Piece { owner: *side, kind: *animal });
        }
    }
    b
}

fn can_capture_land(att: Piece, att_sq: usize, def: Piece, def_sq: usize) -> bool {
    let def_eff_zero = on_enemy_trap(def_sq, def.owner);
    if def_eff_zero {
        return true; // any attacker can capture a trapped defender
    }
    let att_eff_zero = on_enemy_trap(att_sq, att.owner);
    if att_eff_zero {
        return false; // trapped attacker cannot capture an untrapped defender
    }
    match (att.kind, def.kind) {
        (Animal::Rat, Animal::Elephant) => true,
        (Animal::Elephant, Animal::Rat) => false,
        _ => att.kind.rank() >= def.kind.rank(),
    }
}

/// All legal moves for `side`, sorted numerically by (src, dst).
pub fn legal_moves(board: &Board, side: Side) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(32);
    let own_den = den_of(side);
    for src in 0..63usize {
        let piece = match board[src] {
            Some(p) if p.owner == side => p,
            _ => continue,
        };
        let (r, c) = ((src / 7) as i32, (src % 7) as i32);
        // Orthogonal steps
        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nr, nc) = (r + dr, c + dc);
            if !(0..9).contains(&nr) || !(0..7).contains(&nc) {
                continue;
            }
            let dst = (nr * 7 + nc) as usize;
            if dst == own_den {
                continue;
            }
            if let Some(t) = board[dst] {
                if t.owner == side {
                    continue;
                }
            }
            let dst_water = is_water(dst);
            let src_water = is_water(src);
            if dst_water {
                if piece.kind != Animal::Rat {
                    continue;
                }
                match board[dst] {
                    Some(t) => {
                        // Capture only water->water, rat vs rat.
                        if !(src_water && t.kind == Animal::Rat) {
                            continue;
                        }
                    }
                    None => {}
                }
            } else if src_water {
                // Leaving water: cannot capture across the boundary.
                if board[dst].is_some() {
                    continue;
                }
            } else {
                // Land -> land
                if let Some(t) = board[dst] {
                    if !can_capture_land(piece, src, t, dst) {
                        continue;
                    }
                }
            }
            out.push(Move { src: src as u8, dst: dst as u8 });
        }
        // River jumps (lion / tiger starting on land)
        if (piece.kind == Animal::Lion || piece.kind == Animal::Tiger) && !is_water(src) {
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (ar, ac) = (r + dr, c + dc);
                if !(0..9).contains(&ar) || !(0..7).contains(&ac) {
                    continue;
                }
                let adj = (ar * 7 + ac) as usize;
                if !is_water(adj) {
                    continue;
                }
                let mut path: Vec<usize> = Vec::new();
                let (mut lr, mut lc) = (ar, ac);
                while (0..9).contains(&lr) && (0..7).contains(&lc) && is_water((lr * 7 + lc) as usize) {
                    path.push((lr * 7 + lc) as usize);
                    lr += dr;
                    lc += dc;
                }
                if !(0..9).contains(&lr) || !(0..7).contains(&lc) {
                    continue;
                }
                let landing = (lr * 7 + lc) as usize;
                let len_ok = match piece.kind {
                    Animal::Lion => path.len() == 2 || path.len() == 3,
                    _ => path.len() == 2, // tiger: exactly two
                };
                if !len_ok {
                    continue;
                }
                if path.iter().any(|&s| matches!(board[s], Some(p) if p.kind == Animal::Rat)) {
                    continue; // any rat blocks the jump
                }
                if landing == own_den {
                    continue;
                }
                match board[landing] {
                    Some(t) if t.owner == side => continue,
                    Some(t) => {
                        if !can_capture_land(piece, src, t, landing) {
                            continue;
                        }
                    }
                    None => {}
                }
                out.push(Move { src: src as u8, dst: landing as u8 });
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub fn board_key(board: &Board, to_play: Side) -> ([u8; 63], u8) {
    let mut k = [0u8; 63];
    for (i, cell) in board.iter().enumerate() {
        k[i] = match cell {
            None => 0,
            Some(p) => {
                let base = if p.owner == Side::Red { 0 } else { 8 };
                base + p.kind as u8
            }
        };
    }
    (k, to_play.idx() as u8)
}

/// Count positions (board + side to move) from the opening through `history`.
pub fn replay_counts(first: Side, history: &[Move]) -> HashMap<([u8; 63], u8), u32> {
    let mut counts = HashMap::new();
    let mut board = opening_board();
    let mut side = first;
    *counts.entry(board_key(&board, side)).or_insert(0) += 1;
    for m in history {
        if let Some(p) = board[m.src as usize].take() {
            board[m.dst as usize] = Some(p);
        }
        side = side.opp();
        *counts.entry(board_key(&board, side)).or_insert(0) += 1;
    }
    counts
}

#[derive(Clone)]
pub struct Game {
    pub board: Board,
    pub first: Side,
    pub to_play: Side,
    pub history: Vec<Move>,
    pub quiet: u32,
    pub rev: u32,
    pub status: Phase,
    pub winner: Option<Side>,
    pub reason: String,
    pub counts: HashMap<([u8; 63], u8), u32>,
}

impl Game {
    pub fn new(first: Side) -> Game {
        let board = opening_board();
        let mut counts = HashMap::new();
        *counts.entry(board_key(&board, first)).or_insert(0) += 1;
        Game {
            board,
            first,
            to_play: first,
            history: Vec::new(),
            quiet: 0,
            rev: 0,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            counts,
        }
    }

    /// Synthetic position: given board is occurrence #1, empty history.
    pub fn synthetic(board: Board, to_play: Side, quiet: u32) -> Game {
        let mut counts = HashMap::new();
        *counts.entry(board_key(&board, to_play)).or_insert(0) += 1;
        Game {
            board,
            first: to_play,
            to_play,
            history: Vec::new(),
            quiet,
            rev: 0,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            counts,
        }
    }

    /// Rebuild from a wire snapshot (Arena path): replay history for counts.
    pub fn from_snapshot(
        board: Board,
        first: Side,
        to_play: Side,
        history: Vec<Move>,
        quiet: u32,
        rev: u32,
    ) -> Game {
        let counts = replay_counts(first, &history);
        Game {
            board,
            first,
            to_play,
            history,
            quiet,
            rev,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            counts,
        }
    }

    pub fn legal(&self) -> Vec<Move> {
        legal_moves(&self.board, self.to_play)
    }

    pub fn piece_count(&self, side: Side) -> usize {
        self.board.iter().filter(|c| matches!(c, Some(p) if p.owner == side)).count()
    }

    /// Apply a legal move and adjudicate in the canonical terminal order.
    pub fn apply(&mut self, m: Move) {
        debug_assert!(self.status == Phase::Playing);
        let mover = self.to_play;
        let enemy = mover.opp();
        let captured = self.board[m.dst as usize].is_some();
        let piece = self.board[m.src as usize].take().expect("move from empty square");
        self.board[m.dst as usize] = Some(piece);
        self.quiet = if captured { 0 } else { self.quiet + 1 };
        self.history.push(m);
        self.rev += 1;
        self.to_play = enemy; // opponent even in the terminal snapshot

        let key = board_key(&self.board, enemy);
        let occurrences = {
            let e = self.counts.entry(key).or_insert(0);
            *e += 1;
            *e
        };

        if m.dst as usize == den_of(enemy) {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "den".into();
        } else if self.piece_count(enemy) == 0 {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "elimination".into();
        } else if legal_moves(&self.board, enemy).is_empty() {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "immobilization".into();
        } else if occurrences >= 3 {
            self.status = Phase::Drawn;
            self.winner = None;
            self.reason = "repetition".into();
        } else if self.quiet >= NO_CAPTURE_LIMIT {
            self.status = Phase::Drawn;
            self.winner = None;
            self.reason = "no-capture".into();
        }
    }
}
