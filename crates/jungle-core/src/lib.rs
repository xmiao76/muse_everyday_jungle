//! Jungle (Dou Shou Qi) — desktop-jungle-v2 rules, AI and renderer.
//! Shared verbatim by the standalone web engine and the Arena component.

pub mod ai;
pub mod identity;
pub mod render;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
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
    pub fn name(self) -> &'static str {
        match self {
            Side::Red => "red",
            Side::Blue => "blue",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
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
    pub fn rank(self) -> i32 {
        self as i32
    }
    pub fn short(self) -> &'static str {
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
    pub fn all_low_to_high() -> [Animal; 8] {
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
    pub fn from_rank(r: i32) -> Option<Animal> {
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub owner: Side,
    pub kind: Animal,
}

pub type Board = [Option<Piece>; 63];

pub const WATER: [u8; 12] = [22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40];
pub const RED_DEN: u8 = 59;
pub const BLUE_DEN: u8 = 3;
pub const RED_TRAPS: [u8; 3] = [52, 58, 60];
pub const BLUE_TRAPS: [u8; 3] = [2, 4, 10];
pub const RULES_ID: &str = "desktop-jungle-v2";
pub const RULES_DIGEST: &str = "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57";
/// Occurrences of one position (board + side to move) that end the game.
pub const REPETITION_LIMIT: u32 = 3;

pub fn den_of(side: Side) -> u8 {
    match side {
        Side::Red => RED_DEN,
        Side::Blue => BLUE_DEN,
    }
}
pub fn is_water(sq: u8) -> bool {
    WATER.contains(&sq)
}
/// Owner of the trap on `sq`, if any. A piece standing on a trap owned by
/// its opponent has effective rank zero.
pub fn trap_owner(sq: u8) -> Option<Side> {
    if RED_TRAPS.contains(&sq) {
        Some(Side::Red)
    } else if BLUE_TRAPS.contains(&sq) {
        Some(Side::Blue)
    } else {
        None
    }
}
pub fn is_trap(sq: u8) -> bool {
    trap_owner(sq).is_some()
}
pub fn is_den(sq: u8) -> bool {
    sq == RED_DEN || sq == BLUE_DEN
}

pub fn opening_board() -> Board {
    let mut b: Board = [None; 63];
    let red = [48u8, 50, 54, 44, 46, 56, 62, 42];
    let blue = [14u8, 12, 8, 18, 16, 6, 0, 20];
    for (i, a) in Animal::all_low_to_high().iter().enumerate() {
        b[red[i] as usize] = Some(Piece { owner: Side::Red, kind: *a });
        b[blue[i] as usize] = Some(Piece { owner: Side::Blue, kind: *a });
    }
    b
}

fn eff_rank(board: &Board, sq: u8) -> i32 {
    let p = match board[sq as usize] {
        Some(p) => p,
        None => return 0,
    };
    match trap_owner(sq) {
        Some(owner) if owner != p.owner => 0,
        _ => p.kind.rank(),
    }
}

/// Can the piece on `src` capture the (enemy) piece on `dst`? Pre-move ranks.
pub fn can_capture(board: &Board, src: u8, dst: u8) -> bool {
    let atk = match board[src as usize] {
        Some(p) => p,
        None => return false,
    };
    let def = match board[dst as usize] {
        Some(p) => p,
        None => return false,
    };
    if atk.owner == def.owner {
        return false;
    }
    let ea = eff_rank(board, src);
    let ed = eff_rank(board, dst);
    if ed == 0 {
        return true; // any attacker can capture a trapped defender
    }
    if ea == 0 {
        return false; // trapped attacker cannot capture untrapped defender
    }
    if atk.kind == Animal::Rat && def.kind == Animal::Elephant {
        return true;
    }
    if atk.kind == Animal::Elephant && def.kind == Animal::Rat {
        return false;
    }
    ea >= ed
}

fn dest_ok(board: &Board, side: Side, src: u8, dst: u8) -> bool {
    if dst == den_of(side) {
        return false; // own den forbidden
    }
    match board[dst as usize] {
        None => true,
        Some(p) => {
            if p.owner == side {
                false
            } else {
                // captures never cross the water/land boundary
                if is_water(src) != is_water(dst) {
                    return false;
                }
                can_capture(board, src, dst)
            }
        }
    }
}

const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// All legal moves for `side`, sorted numerically by (src, dst).
pub fn legal_moves(board: &Board, side: Side) -> Vec<(u8, u8)> {
    let mut out: Vec<(u8, u8)> = Vec::with_capacity(32);
    for src in 0u8..63 {
        let piece = match board[src as usize] {
            Some(p) if p.owner == side => p,
            _ => continue,
        };
        let r = (src / 7) as i32;
        let c = (src % 7) as i32;
        let src_water = is_water(src);
        for (dr, dc) in DIRS {
            let nr = r + dr;
            let nc = c + dc;
            if !(0..9).contains(&nr) || !(0..7).contains(&nc) {
                continue;
            }
            let dst = (nr * 7 + nc) as u8;
            if is_water(dst) && !src_water {
                // entering water
                match piece.kind {
                    Animal::Rat => {
                        // empty only: occupied across boundary cannot be captured
                        if board[dst as usize].is_none() {
                            out.push((src, dst));
                        }
                    }
                    Animal::Lion | Animal::Tiger => {
                        // jump over continuous water to first land square
                        let mut traversed: Vec<u8> = Vec::new();
                        let mut cr = nr;
                        let mut cc = nc;
                        let landing: Option<u8> = loop {
                            let sq = (cr * 7 + cc) as u8;
                            if is_water(sq) {
                                traversed.push(sq);
                                cr += dr;
                                cc += dc;
                                if !(0..9).contains(&cr) || !(0..7).contains(&cc) {
                                    break None;
                                }
                            } else {
                                break Some(sq);
                            }
                        };
                        if let Some(land) = landing {
                            let allowed: &[usize] = match piece.kind {
                                Animal::Lion => &[2, 3],
                                _ => &[2],
                            };
                            let blocked = traversed
                                .iter()
                                .any(|&sq| matches!(board[sq as usize], Some(p) if p.kind == Animal::Rat));
                            if allowed.contains(&traversed.len())
                                && !blocked
                                && dest_ok(board, side, src, land)
                            {
                                out.push((src, land));
                            }
                        }
                    }
                    _ => {}
                }
            } else if src_water && !is_water(dst) {
                // rat leaving water: empty land only
                if board[dst as usize].is_none() && dst != den_of(side) {
                    out.push((src, dst));
                }
            } else {
                // same terrain (land-land or water-water)
                if dest_ok(board, side, src, dst) {
                    out.push((src, dst));
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub fn is_legal(board: &Board, side: Side, mv: (u8, u8)) -> bool {
    legal_moves(board, side).contains(&mv)
}

pub fn count_pieces(board: &Board, side: Side) -> usize {
    board.iter().flatten().filter(|p| p.owner == side).count()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Playing,
    Won,
    Drawn,
    Forfeited,
}

#[derive(Clone, Debug)]
pub struct Position {
    pub board: Board,
    pub first_side: Side,
    pub to_play: Side,
    pub history: Vec<(u8, u8)>,
    pub no_capture_plies: u32,
    pub rev: u32,
    pub status: Phase,
    pub winner: Option<Side>,
    pub reason: String,
    /// Occurrence count of every position (all 63 squares + side to move)
    /// seen in this game, starting with the initial position. A committed
    /// move producing a position for the third time draws (repetition).
    pub pos_counts: std::collections::HashMap<(Board, Side), u32>,
}

/// Count the starting position of a game / synthetic position once.
pub fn initial_pos_counts(board: Board, to_play: Side) -> std::collections::HashMap<(Board, Side), u32> {
    let mut m = std::collections::HashMap::new();
    m.insert((board, to_play), 1);
    m
}

impl Position {
    pub fn new_game(first: Side) -> Position {
        let board = opening_board();
        Position {
            board,
            first_side: first,
            to_play: first,
            history: Vec::new(),
            no_capture_plies: 0,
            rev: 0,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            pos_counts: initial_pos_counts(board, first),
        }
    }
    /// A synthetic position: its given board counts as the first occurrence.
    pub fn from_board(board: Board, to_play: Side, no_capture_plies: u32) -> Position {
        Position {
            board,
            first_side: to_play,
            to_play,
            history: Vec::new(),
            no_capture_plies,
            rev: 0,
            status: Phase::Playing,
            winner: None,
            reason: String::new(),
            pos_counts: initial_pos_counts(board, to_play),
        }
    }
    /// How many times `board` with `side` to move has occurred in this game.
    pub fn occurrences(&self, board: &Board, side: Side) -> u32 {
        self.pos_counts.get(&(*board, side)).copied().unwrap_or(0)
    }
    /// Apply a legal move for `to_play`. Returns false if illegal / game over.
    pub fn apply(&mut self, mv: (u8, u8)) -> bool {
        if self.status != Phase::Playing {
            return false;
        }
        let mover = self.to_play;
        if !is_legal(&self.board, mover, mv) {
            return false;
        }
        let captured = self.board[mv.1 as usize].is_some();
        let piece = self.board[mv.0 as usize].take();
        self.board[mv.1 as usize] = piece;
        self.history.push(mv);
        self.rev += 1;
        self.no_capture_plies = if captured { 0 } else { self.no_capture_plies + 1 };
        let opp = mover.opp();
        self.to_play = opp; // even in terminal snapshot
        // Record the produced position (board + side to move) before adjudication.
        let produced_count = {
            let entry = self.pos_counts.entry((self.board, opp)).or_insert(0);
            *entry += 1;
            *entry
        };
        // terminal order: den, elimination, immobilization, repetition, no-capture
        if mv.1 == den_of(opp) {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "den".to_string();
        } else if count_pieces(&self.board, opp) == 0 {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "elimination".to_string();
        } else if legal_moves(&self.board, opp).is_empty() {
            self.status = Phase::Won;
            self.winner = Some(mover);
            self.reason = "immobilization".to_string();
        } else if produced_count >= REPETITION_LIMIT {
            self.status = Phase::Drawn;
            self.winner = None;
            self.reason = "repetition".to_string();
        } else if self.no_capture_plies >= 100 {
            self.status = Phase::Drawn;
            self.winner = None;
            self.reason = "no-capture".to_string();
        } else {
            self.status = Phase::Playing;
            self.winner = None;
            self.reason = String::new();
        }
        true
    }
}

/// Deterministic RNG (SplitMix64).
#[derive(Clone, Debug)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng((seed as u64) ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next_u64() % n
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board_from(spec: &[(&str, &str, u8)]) -> Board {
        let mut b: Board = [None; 63];
        for (side, animal, sq) in spec {
            let owner = if *side == "red" { Side::Red } else { Side::Blue };
            let kind = match *animal {
                "rat" => Animal::Rat,
                "cat" => Animal::Cat,
                "dog" => Animal::Dog,
                "wolf" => Animal::Wolf,
                "leopard" => Animal::Leopard,
                "tiger" => Animal::Tiger,
                "lion" => Animal::Lion,
                "elephant" => Animal::Elephant,
                _ => panic!("animal"),
            };
            b[*sq as usize] = Some(Piece { owner, kind });
        }
        b
    }
    fn parse(spec: &str) -> Board {
        // "21:red:lion,0:blue:rat"
        let mut b: Board = [None; 63];
        if spec.is_empty() {
            return b;
        }
        for part in spec.split(',') {
            let v: Vec<&str> = part.split(':').collect();
            let sq: u8 = v[0].parse().unwrap();
            let owner = if v[1] == "red" { Side::Red } else { Side::Blue };
            let kind = match v[2] {
                "rat" => Animal::Rat,
                "cat" => Animal::Cat,
                "dog" => Animal::Dog,
                "wolf" => Animal::Wolf,
                "leopard" => Animal::Leopard,
                "tiger" => Animal::Tiger,
                "lion" => Animal::Lion,
                "elephant" => Animal::Elephant,
                _ => panic!("animal"),
            };
            b[sq as usize] = Some(Piece { owner, kind });
        }
        b
    }

    #[test]
    fn portable_conformance() {
        let cases: &[(&str, &str, (u8, u8), bool)] = &[
            ("lion-short", "21:red:lion,0:blue:rat", (21, 24), true),
            ("lion-long", "15:red:lion,0:blue:rat", (15, 43), true),
            ("tiger-short", "21:red:tiger,0:blue:rat", (21, 24), true),
            ("tiger-long", "15:red:tiger,0:blue:rat", (15, 43), false),
            ("jump-own-rat", "15:red:lion,29:red:rat,0:blue:cat", (15, 43), false),
            ("jump-enemy-rat", "21:red:tiger,23:blue:rat", (21, 24), false),
            ("jump-capture", "21:red:tiger,24:blue:dog", (21, 24), true),
            ("jump-stronger", "21:red:tiger,24:blue:elephant", (21, 24), false),
            ("rat-swims", "21:red:rat,0:blue:cat", (21, 22), true),
            ("cat-cannot-swim", "21:red:cat,0:blue:rat", (21, 22), false),
            ("water-to-land", "22:red:rat,21:blue:elephant", (22, 21), false),
            ("land-to-water", "21:red:rat,22:blue:rat", (21, 22), false),
            ("water-capture", "22:red:rat,23:blue:rat", (22, 23), true),
            ("rat-elephant", "42:red:rat,43:blue:elephant", (42, 43), true),
            ("elephant-rat", "42:red:elephant,43:blue:rat", (42, 43), false),
            ("equal-rank", "42:red:dog,43:blue:dog", (42, 43), true),
            ("trapped-elephant", "51:red:cat,52:blue:elephant", (51, 52), true),
            ("trapped-rat", "51:red:elephant,52:blue:rat", (51, 52), true),
            ("trapped-attacker", "10:red:tiger,11:blue:cat", (10, 11), false),
            ("leave-trap-empty", "10:red:tiger,0:blue:cat", (10, 11), true),
            ("own-den", "58:red:cat,0:blue:rat", (58, 59), false),
            ("enemy-den", "2:red:cat,0:blue:rat", (2, 3), true),
            ("friendly-occupied", "42:red:cat,43:red:elephant,0:blue:rat", (42, 43), false),
        ];
        for (name, spec, mv, expected) in cases {
            let b = parse(spec);
            let got = is_legal(&b, Side::Red, *mv);
            assert_eq!(got, *expected, "case {name}");
        }
    }

    #[test]
    fn opening_moves() {
        let b = opening_board();
        let red = legal_moves(&b, Side::Red);
        assert_eq!(red.len(), 24);
        assert_eq!(red[0], (42, 35));
        assert_eq!(red[23], (62, 61));
        let blue = legal_moves(&b, Side::Blue);
        assert_eq!(blue.len(), 24);
        assert_eq!(blue[0], (0, 1));
    }

    #[test]
    fn handshake_revision1() {
        let mut pos = Position::new_game(Side::Red);
        assert!(pos.apply((42, 35)));
        assert_eq!(pos.rev, 1);
        assert!(pos.board[42].is_none());
        assert_eq!(pos.board[35], Some(Piece { owner: Side::Red, kind: Animal::Elephant }));
        assert_eq!(pos.no_capture_plies, 1);
        assert_eq!(pos.history, vec![(42, 35)]);
        assert_eq!(pos.to_play, Side::Blue);
        assert_eq!(pos.status, Phase::Playing);
    }

    #[test]
    fn adjudication_rows() {
        // den (quiet 99 -> 100 but den wins first)
        let mut p = Position::from_board(board_from(&[("red", "cat", 2), ("blue", "rat", 0)]), Side::Red, 99);
        assert!(p.apply((2, 3)));
        assert_eq!((p.no_capture_plies, p.status, p.winner, p.reason.as_str()), (100, Phase::Won, Some(Side::Red), "den"));
        // elimination (capture resets)
        let mut p2 = Position::from_board(board_from(&[("red", "rat", 42), ("blue", "elephant", 43)]), Side::Red, 99);
        assert!(p2.apply((42, 43)));
        assert_eq!((p2.no_capture_plies, p2.status, p2.reason.as_str()), (0, Phase::Won, "elimination"));
        // immobilization beats no-capture draw
        let mut p3 = Position::from_board(board_from(&[("red", "dog", 2), ("red", "cat", 7), ("blue", "rat", 0)]), Side::Red, 99);
        assert!(p3.apply((2, 1)));
        assert_eq!((p3.no_capture_plies, p3.status, p3.winner, p3.reason.as_str()), (100, Phase::Won, Some(Side::Red), "immobilization"));
        // still playing 98 -> 99
        let mut p4 = Position::from_board(board_from(&[("red", "cat", 42), ("blue", "dog", 6)]), Side::Red, 98);
        assert!(p4.apply((42, 43)));
        assert_eq!((p4.no_capture_plies, p4.status, p4.reason.as_str()), (99, Phase::Playing, ""));
        // drawn 99 -> 100
        let mut p5 = Position::from_board(board_from(&[("red", "cat", 42), ("blue", "dog", 6)]), Side::Red, 99);
        assert!(p5.apply((42, 43)));
        assert_eq!((p5.no_capture_plies, p5.status, p5.reason.as_str()), (100, Phase::Drawn, "no-capture"));
        // capture at 99 resets, still playing
        let mut p6 = Position::from_board(board_from(&[("red", "wolf", 42), ("blue", "cat", 43), ("blue", "dog", 6)]), Side::Red, 99);
        assert!(p6.apply((42, 43)));
        assert_eq!((p6.no_capture_plies, p6.status, p6.reason.as_str()), (0, Phase::Playing, ""));
    }

    #[test]
    fn repetition_rows() {
        let seq: [(u8, u8); 8] = [(42, 43), (6, 5), (43, 42), (5, 6), (42, 43), (6, 5), (43, 42), (5, 6)];
        // seven plies: no position has occurred three times yet
        let mut p = Position::from_board(board_from(&[("red", "cat", 42), ("blue", "dog", 6)]), Side::Red, 0);
        for mv in &seq[..7] {
            assert!(p.apply(*mv), "ply {mv:?} must be legal");
        }
        assert_eq!((p.no_capture_plies, p.status, p.reason.as_str()), (7, Phase::Playing, ""));
        assert_eq!(p.rev, 7);
        // eighth ply recreates the starting position (Red to move) a third time
        assert!(p.apply(seq[7]));
        assert_eq!((p.no_capture_plies, p.status, p.winner, p.reason.as_str()), (8, Phase::Drawn, None, "repetition"));
        assert_eq!(p.rev, 8);
        assert_eq!(p.to_play, Side::Red);
        assert_eq!(p.occurrences(&p.board, Side::Red), 3);
        // repetition is checked before the 100-ply no-capture limit
        let mut q = Position::from_board(board_from(&[("red", "cat", 42), ("blue", "dog", 6)]), Side::Red, 92);
        for mv in &seq {
            assert!(q.apply(*mv));
        }
        assert_eq!((q.no_capture_plies, q.status, q.reason.as_str()), (100, Phase::Drawn, "repetition"));
    }

    #[test]
    fn capture_cannot_repeat_position() {
        // A capture reduces the piece count, so the produced position is new.
        let mut p = Position::from_board(board_from(&[("red", "wolf", 42), ("blue", "cat", 43), ("blue", "dog", 6)]), Side::Red, 0);
        assert!(p.apply((42, 43)));
        assert_eq!(p.occurrences(&p.board, Side::Blue), 1);
        assert_eq!(p.status, Phase::Playing);
    }

}
