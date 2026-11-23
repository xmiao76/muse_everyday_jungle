//! wasm-bindgen engine for the standalone web Worker. Shares jungle-core
//! with the Arena component, so rules/AI decisions are identical.
//! Board wire format: 63 chars, '.' empty; red uppercase, blue lowercase:
//! R rat, C cat, D dog, W wolf, P leopard, T tiger, L lion, E elephant.
use jungle_core::ai::Level;
use jungle_core::*;
use wasm_bindgen::prelude::*;

fn kind_char(a: Animal) -> char {
    match a {
        Animal::Rat => 'R',
        Animal::Cat => 'C',
        Animal::Dog => 'D',
        Animal::Wolf => 'W',
        Animal::Leopard => 'P',
        Animal::Tiger => 'T',
        Animal::Lion => 'L',
        Animal::Elephant => 'E',
    }
}
fn char_kind(ch: char) -> Option<(Side, Animal)> {
    let owner = if ch.is_ascii_uppercase() { Side::Red } else { Side::Blue };
    let kind = match ch.to_ascii_uppercase() {
        'R' => Animal::Rat,
        'C' => Animal::Cat,
        'D' => Animal::Dog,
        'W' => Animal::Wolf,
        'P' => Animal::Leopard,
        'T' => Animal::Tiger,
        'L' => Animal::Lion,
        'E' => Animal::Elephant,
        _ => return None,
    };
    Some((owner, kind))
}
pub fn parse_board(s: &str) -> Board {
    let mut b: Board = [None; 63];
    for (i, ch) in s.chars().take(63).enumerate() {
        if let Some((owner, kind)) = char_kind(ch) {
            b[i] = Some(Piece { owner, kind });
        }
    }
    b
}
pub fn encode_board(b: &Board) -> String {
    let mut s = String::with_capacity(63);
    for cell in b.iter() {
        match cell {
            None => s.push('.'),
            Some(p) => {
                let c = kind_char(p.kind);
                s.push(if p.owner == Side::Red { c } else { c.to_ascii_lowercase() });
            }
        }
    }
    s
}
fn parse_side(s: &str) -> Side {
    if s == "blue" { Side::Blue } else { Side::Red }
}

#[wasm_bindgen]
pub fn engine_info() -> String {
    // Identity comes only from jungle_core::identity (identity.json).
    use jungle_core::identity as id;
    format!(
        "{{\"title\":\"{}\",\"gameVersion\":\"{}\",\"model\":\"{}\",\"codeAgent\":\"{}\",\"modelPlatform\":\"{}\",\"githubUrl\":\"{}\",\"engineVersion\":\"{}\",\"runtime\":\"{}\",\"rulesId\":\"{}\",\"rulesDigest\":\"{}\"}}",
        id::game_title(), id::GAME_VERSION, id::MODEL, id::CODE_AGENT, id::MODEL_PLATFORM,
        id::GITHUB_URL, id::ENGINE_VERSION, id::RUNTIME, RULES_ID, RULES_DIGEST
    )
}

#[wasm_bindgen]
pub fn opening_board_str() -> String {
    encode_board(&opening_board())
}

#[wasm_bindgen]
pub fn legal_moves_str(board: &str, side: &str) -> String {
    let b = parse_board(board);
    legal_moves(&b, parse_side(side))
        .iter()
        .map(|m| format!("{},{}", m.0, m.1))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse the standalone shell's seen-positions list: entries separated by
/// ';', each a 63-char board string plus 'r'/'b' for the side to move. The
/// first entry is the game's starting position and the last is the current
/// position; together they give exact repetition counts.
pub fn parse_seen(seen: &str, fallback_board: &Board, fallback_side: Side) -> std::collections::HashMap<(Board, Side), u32> {
    let mut counts = std::collections::HashMap::new();
    for entry in seen.split(';') {
        let entry = entry.trim();
        if entry.len() < 64 {
            continue;
        }
        let (bstr, sstr) = entry.split_at(63);
        let side = if sstr.starts_with('b') { Side::Blue } else { Side::Red };
        *counts.entry((parse_board(bstr), side)).or_insert(0) += 1;
    }
    if counts.is_empty() {
        counts = initial_pos_counts(*fallback_board, fallback_side);
    }
    counts
}

/// Apply a move; returns JSON describing the new position. Repetition is
/// adjudicated from `seen` (all positions of the game so far).
#[wasm_bindgen]
pub fn apply_move_str(board: &str, side: &str, src: u8, dst: u8, quiet: u32, seen: &str) -> String {
    let b = parse_board(board);
    let mover = parse_side(side);
    let mut pos = Position::from_board(b, mover, quiet);
    pos.pos_counts = parse_seen(seen, &b, mover);
    if !pos.apply((src, dst)) {
        return "{\"ok\":false}".to_string();
    }
    let status = match pos.status {
        Phase::Playing => "playing",
        Phase::Won => "won",
        Phase::Drawn => "drawn",
        Phase::Forfeited => "forfeited",
    };
    let winner = pos.winner.map(|w| w.name()).unwrap_or("");
    format!(
        "{{\"ok\":true,\"board\":\"{}\",\"quiet\":{},\"status\":\"{}\",\"winner\":\"{}\",\"reason\":\"{}\",\"next\":\"{}\"}}",
        encode_board(&pos.board),
        pos.no_capture_plies,
        status,
        winner,
        pos.reason,
        pos.to_play.name()
    )
}

/// Choose a move by node budget, repetition-aware via `seen`.
/// Returns "src,dst,nodes,score,depth".
#[wasm_bindgen]
pub fn choose_move_str(board: &str, side: &str, budget: u32, level: &str, seed: u32, quiet: u32, seen: &str) -> String {
    let b = parse_board(board);
    let side = parse_side(side);
    let rep = parse_seen(seen, &b, side);
    match jungle_core::ai::choose_move(&b, side, budget, Level::from_name(level), seed, quiet, &rep) {
        Some(r) => format!("{},{},{},{},{}", r.mv.0, r.mv.1, r.nodes, r.score, r.depth),
        None => String::new(),
    }
}
