//! Muse Everyday Jungle — shared rules, search, evaluation and renderer.
//! Implements the `desktop-jungle-v2` profile verbatim.

pub mod eval;
pub mod font;
pub mod identity;
pub mod render;
pub mod search;

#[cfg(feature = "component")]
pub mod component;

#[cfg(feature = "web")]
pub mod web;

pub const COLS: usize = 7;
pub const ROWS: usize = 9;
pub const CELLS: usize = 63;
pub const NO_CAPTURE_LIMIT: u32 = 100;

pub const RULES_ID: &str = "desktop-jungle-v2";
pub const RULES_DIGEST: &str =
    "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57";

pub const WATER: [bool; 63] = {
    let mut w = [false; 63];
    let list = [22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40];
    let mut i = 0;
    while i < list.len() {
        w[list[i] as usize] = true;
        i += 1;
    }
    w
};

pub const RED_TRAPS: [u8; 3] = [52, 58, 60];
pub const BLUE_TRAPS: [u8; 3] = [2, 4, 10];
pub const RED_DEN: u8 = 59;
pub const BLUE_DEN: u8 = 3;

pub const RED_OPENING: [u8; 8] = [48, 50, 54, 44, 46, 56, 62, 42];
pub const BLUE_OPENING: [u8; 8] = [14, 12, 8, 18, 16, 6, 0, 20];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    Red,
    Blue,
}

impl Side {
    pub fn opponent(self) -> Side {
        match self {
            Side::Red => Side::Blue,
            Side::Blue => Side::Red,
        }
    }
    pub fn own_den(self) -> u8 {
        match self {
            Side::Red => RED_DEN,
            Side::Blue => BLUE_DEN,
        }
    }
    pub fn enemy_den(self) -> u8 {
        match self {
            Side::Red => BLUE_DEN,
            Side::Blue => RED_DEN,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Animal {
    Rat = 0,
    Cat = 1,
    Dog = 2,
    Wolf = 3,
    Leopard = 4,
    Tiger = 5,
    Lion = 6,
    Elephant = 7,
}

impl Animal {
    pub fn from_rank(r: u8) -> Option<Animal> {
        match r {
            0 => Some(Animal::Rat),
            1 => Some(Animal::Cat),
            2 => Some(Animal::Dog),
            3 => Some(Animal::Wolf),
            4 => Some(Animal::Leopard),
            5 => Some(Animal::Tiger),
            6 => Some(Animal::Lion),
            7 => Some(Animal::Elephant),
            _ => None,
        }
    }
    pub fn rank(self) -> u8 {
        self as u8 + 1
    }
    pub fn name(self) -> &'static str {
        match self {
            Animal::Rat => "RAT",
            Animal::Cat => "CAT",
            Animal::Dog => "DOG",
            Animal::Wolf => "WOLF",
            Animal::Leopard => "LEOPARD",
            Animal::Tiger => "TIGER",
            Animal::Lion => "LION",
            Animal::Elephant => "ELEPHANT",
        }
    }
    pub fn all() -> [Animal; 8] {
        [
            Animal::Rat,
            Animal::Cat,
            Animal::Dog,
            Animal::Wolf,
            Animal::Leopard,
            Animal::Tiger,
            Animal::Lion,
            Animal::Elephant,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub owner: Side,
    pub kind: Animal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct PlyMove {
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

#[derive(Clone, Debug)]
pub struct GameState {
    pub board: [Option<Piece>; CELLS],
    pub first_side: Side,
    pub to_play: Side,
    pub history: Vec<PlyMove>,
    pub no_capture_plies: u32,
    pub status: Phase,
    pub winner: Option<Side>,
    pub reason: String,
    pub rev: u32,
    /// Position occurrence counts (board + side-to-move), including the initial position.
    pos_counts: std::collections::HashMap<PositionKey, u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PositionKey {
    pub cells: [u8; CELLS],
    pub to_play_red: bool,
}

impl PositionKey {
    pub fn of(board: &[Option<Piece>; CELLS], to_play: Side) -> PositionKey {
        let mut cells = [0u8; CELLS];
        for i in 0..CELLS {
            cells[i] = match board[i] {
                None => 0,
                Some(p) => {
                    let side_bit = match p.owner {
                        Side::Red => 0,
                        Side::Blue => 8,
                    };
                    side_bit + (p.kind as u8) + 1
                }
            };
        }
        PositionKey {
            cells,
            to_play_red: to_play == Side::Red,
        }
    }
}

pub fn is_water(sq: u8) -> bool {
    WATER[sq as usize]
}

pub fn is_trap_of(sq: u8, owner: Side) -> bool {
    let traps = match owner {
        Side::Red => RED_TRAPS,
        Side::Blue => BLUE_TRAPS,
    };
    traps.contains(&sq)
}

pub fn is_enemy_trap(piece_owner: Side, sq: u8) -> bool {
    is_trap_of(sq, piece_owner.opponent())
}

/// Effective rank: 0 on enemy trap, else 1..8.
pub fn effective_rank(p: Piece, sq: u8) -> u8 {
    if is_enemy_trap(p.owner, sq) {
        0
    } else {
        p.kind.rank()
    }
}

pub fn can_capture(att: Piece, att_sq: u8, def: Piece, def_sq: u8) -> bool {
    let def_eff = effective_rank(def, def_sq);
    if def_eff == 0 {
        // Any attacker captures a trapped defender.
        return true;
    }
    let att_eff = effective_rank(att, att_sq);
    if att_eff == 0 {
        // Trapped attacker cannot capture an untrapped defender.
        return false;
    }
    // Normal rules.
    if att.kind == Animal::Rat && def.kind == Animal::Elephant {
        return true;
    }
    if att.kind == Animal::Elephant && def.kind == Animal::Rat {
        return false;
    }
    att_eff >= def_eff
}

fn rc(sq: u8) -> (i8, i8) {
    ((sq / 7) as i8, (sq % 7) as i8)
}

fn at_rc(r: i8, c: i8) -> Option<u8> {
    if r < 0 || r >= ROWS as i8 || c < 0 || c >= COLS as i8 {
        None
    } else {
        Some((r as u8) * 7 + (c as u8))
    }
}

/// Generate all legal moves for `side`, sorted numerically by (src, dst).
pub fn legal_moves(board: &[Option<Piece>; CELLS], side: Side) -> Vec<PlyMove> {
    let mut out = Vec::new();
    for src in 0..CELLS as u8 {
        let piece = match board[src as usize] {
            Some(p) if p.owner == side => p,
            _ => continue,
        };
        let (r, c) = rc(src);
        const DIRS: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        for (dr, dc) in DIRS {
            let Some(nsq) = at_rc(r + dr, c + dc) else {
                continue;
            };
            if nsq == side.own_den() {
                continue;
            }
            let dest = board[nsq as usize];
            if let Some(d) = dest {
                if d.owner == side {
                    continue;
                }
            }
            let src_water = is_water(src);
            let dst_water = is_water(nsq);
            if piece.kind == Animal::Rat {
                if !src_water && !dst_water {
                    // ordinary land move
                    if let Some(d) = dest {
                        if can_capture(piece, src, d, nsq) {
                            out.push(PlyMove { src, dst: nsq });
                        }
                    } else {
                        out.push(PlyMove { src, dst: nsq });
                    }
                } else if src_water && dst_water {
                    // swimming: empty or enemy rat only
                    match dest {
                        None => out.push(PlyMove { src, dst: nsq }),
                        Some(d) => {
                            if d.kind == Animal::Rat && can_capture(piece, src, d, nsq) {
                                out.push(PlyMove { src, dst: nsq });
                            }
                        }
                    }
                } else {
                    // crossing the water boundary: only onto empty squares
                    if dest.is_none() {
                        out.push(PlyMove { src, dst: nsq });
                    }
                }
            } else if piece.kind == Animal::Lion || piece.kind == Animal::Tiger {
                if !src_water && dst_water {
                    // attempt river jump
                    if let Some(landing) = jump_landing(board, src, dr, dc, piece.kind) {
                        if landing == side.own_den() {
                            continue;
                        }
                        match board[landing as usize] {
                            Some(d) if d.owner == side => {}
                            Some(d) => {
                                if can_capture(piece, src, d, landing) {
                                    out.push(PlyMove { src, dst: landing });
                                }
                            }
                            None => out.push(PlyMove { src, dst: landing }),
                        }
                    }
                    // the adjacent water square itself is never a destination
                } else if src_water || dst_water {
                    continue; // non-rats never occupy water
                } else {
                    match dest {
                        Some(d) => {
                            if can_capture(piece, src, d, nsq) {
                                out.push(PlyMove { src, dst: nsq });
                            }
                        }
                        None => out.push(PlyMove { src, dst: nsq }),
                    }
                }
            } else {
                // cat/dog/wolf/leopard/elephant: land only
                if src_water || dst_water {
                    continue;
                }
                match dest {
                    Some(d) => {
                        if can_capture(piece, src, d, nsq) {
                            out.push(PlyMove { src, dst: nsq });
                        }
                    }
                    None => out.push(PlyMove { src, dst: nsq }),
                }
            }
        }
    }
    out.sort_by_key(|m| ((m.src as u16) << 8) | m.dst as u16);
    out
}

/// Compute the jump landing square for a lion/tiger starting on land at `src`
/// heading (dr,dc) over a continuous water run. Returns None when blocked or
/// the run length is illegal for the species.
pub fn jump_landing(
    board: &[Option<Piece>; CELLS],
    src: u8,
    dr: i8,
    dc: i8,
    kind: Animal,
) -> Option<u8> {
    let (r, c) = rc(src);
    let mut k: i8 = 1;
    let mut water_count = 0u8;
    loop {
        let Some(sq) = at_rc(r + dr * k, c + dc * k) else {
            return None;
        };
        if is_water(sq) {
            // any rat on traversed water blocks the jump
            if let Some(p) = board[sq as usize] {
                if p.kind == Animal::Rat {
                    return None;
                } else {
                    // Only rats can be in water; anything else also blocks.
                    return None;
                }
            }
            water_count += 1;
            k += 1;
        } else {
            // first land beyond the run
            if water_count == 0 {
                return None;
            }
            let ok = match kind {
                Animal::Lion => water_count == 2 || water_count == 3,
                Animal::Tiger => water_count == 2,
                _ => false,
            };
            if !ok {
                return None;
            }
            return Some(sq);
        }
    }
}

pub fn opening_board() -> [Option<Piece>; CELLS] {
    let mut b: [Option<Piece>; CELLS] = [None; CELLS];
    for (i, sq) in RED_OPENING.iter().enumerate() {
        let kind = Animal::from_rank(i as u8).unwrap();
        b[*sq as usize] = Some(Piece {
            owner: Side::Red,
            kind,
        });
    }
    for (i, sq) in BLUE_OPENING.iter().enumerate() {
        let kind = Animal::from_rank(i as u8).unwrap();
        b[*sq as usize] = Some(Piece {
            owner: Side::Blue,
            kind,
        });
    }
    b
}

impl GameState {
    pub fn new(first_side: Side) -> GameState {
        let board = opening_board();
        let mut pos_counts = std::collections::HashMap::new();
        pos_counts.insert(PositionKey::of(&board, first_side), 1);
        GameState {
            board,
            first_side,
            to_play: first_side,
            history: Vec::new(),
            no_capture_plies: 0,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            rev: 0,
            pos_counts,
        }
    }

    /// Synthetic position: arbitrary board, Red to move, given quiet counter.
    /// Repetition counting starts at this position (occurrence 1).
    pub fn synthetic(board: [Option<Piece>; CELLS], quiet: u32) -> GameState {
        let mut pos_counts = std::collections::HashMap::new();
        pos_counts.insert(PositionKey::of(&board, Side::Red), 1);
        GameState {
            board,
            first_side: Side::Red,
            to_play: Side::Red,
            history: Vec::new(),
            no_capture_plies: quiet,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            rev: 0,
            pos_counts,
        }
    }

    pub fn legal(&self) -> Vec<PlyMove> {
        if self.status != Phase::Playing {
            return Vec::new();
        }
        legal_moves(&self.board, self.to_play)
    }

    pub fn piece_count(&self, side: Side) -> usize {
        self.board
            .iter()
            .filter(|p| matches!(p, Some(q) if q.owner == side))
            .count()
    }

    /// Apply a legal move. Returns false if the move was not legal.
    pub fn apply(&mut self, mv: PlyMove) -> bool {
        if self.status != Phase::Playing {
            return false;
        }
        let mover = self.to_play;
        let piece = match self.board[mv.src as usize] {
            Some(p) if p.owner == mover => p,
            _ => return false,
        };
        // Validate against the legal list (cheap and safe).
        let legals = legal_moves(&self.board, mover);
        if !legals.contains(&mv) {
            return false;
        }
        let captured = self.board[mv.dst as usize].is_some();
        self.board[mv.dst as usize] = Some(piece);
        self.board[mv.src as usize] = None;
        self.history.push(mv);
        self.rev += 1;
        if captured {
            self.no_capture_plies = 0;
        } else {
            self.no_capture_plies += 1;
        }
        let opponent = mover.opponent();
        // Terminal checks in canonical order.
        if mv.dst == mover.enemy_den() {
            self.finish(Phase::Won, Some(mover), "den");
        } else if self.piece_count(opponent) == 0 {
            self.finish(Phase::Won, Some(mover), "elimination");
        } else if legal_moves(&self.board, opponent).is_empty() {
            self.finish(Phase::Won, Some(mover), "immobilization");
        } else {
            // Repetition: count the new position (board + side to move = opponent).
            let key = PositionKey::of(&self.board, opponent);
            let n = self.pos_counts.get(&key).copied().unwrap_or(0) + 1;
            self.pos_counts.insert(key, n);
            if n >= 3 {
                // A capture leaves fewer pieces so it can never repeat; the
                // count logic already handles that (a capture position is new).
                self.finish(Phase::Drawn, None, "repetition");
            } else if self.no_capture_plies >= NO_CAPTURE_LIMIT {
                self.finish(Phase::Drawn, None, "no-capture");
            }
        }
        if self.status == Phase::Playing {
            self.to_play = opponent;
        } else {
            // For every committed legal move set to-play to the opponent,
            // including in the terminal snapshot.
            self.to_play = opponent;
        }
        true
    }

    fn finish(&mut self, status: Phase, winner: Option<Side>, reason: &str) {
        self.status = status;
        self.winner = winner;
        self.reason = reason.to_string();
    }
}

/// Rebuild position-occurrence counts by replaying `history` from the
/// canonical opening with `first_side` to move first. Used by the entrant to
/// evaluate repetition from an official snapshot.
pub fn replay_counts(
    first_side: Side,
    history: &[PlyMove],
) -> std::collections::HashMap<PositionKey, u32> {
    let mut map = std::collections::HashMap::new();
    let mut st = GameState::new(first_side);
    // GameState::new already counted the opening; replay commits on a clone
    // that skips terminal bookkeeping subtleties by direct board simulation.
    map.insert(PositionKey::of(&st.board, st.to_play), 1);
    for mv in history {
        let mover = st.to_play;
        if let Some(p) = st.board[mv.src as usize] {
            if p.owner == mover {
                let captured = st.board[mv.dst as usize].is_some();
                st.board[mv.dst as usize] = Some(p);
                st.board[mv.src as usize] = None;
                st.to_play = mover.opponent();
                let _ = captured;
                let key = PositionKey::of(&st.board, st.to_play);
                *map.entry(key).or_insert(0) += 1;
            }
        }
    }
    let _ = st;
    map
}

pub fn flip_square(sq: u8) -> u8 {
    62 - sq
}

#[cfg(test)]
mod smoke {
    use super::*;
    #[test]
    fn handshake_shape() {
        let st = GameState::new(Side::Red);
        let lm = st.legal();
        assert_eq!(lm.len(), 24);
        assert_eq!(
            lm[0],
            PlyMove { src: 42, dst: 35 },
            "red index 0 must be 42->35"
        );
        assert_eq!(
            lm[23],
            PlyMove { src: 62, dst: 61 },
            "red index 23 must be 62->61"
        );
        let stb = GameState::new(Side::Blue);
        let lm2 = stb.legal();
        assert_eq!(lm2.len(), 24);
        assert_eq!(lm2[0], PlyMove { src: 0, dst: 1 });
    }
}
