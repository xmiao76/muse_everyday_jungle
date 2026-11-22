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
    format!(
        "{{\"title\":\"Muse Jungle\",\"gameVersion\":\"1.0.0\",\"model\":\"muse-wonder-1.0-contributor\",\"codeAgent\":\"DeepSeek Harness\",\"githubUrl\":\"https://github.com/qiyu0/muse-everyday-jungle\",\"engineVersion\":\"1.0.0\",\"runtime\":\"Rust wasm32-unknown-unknown wit-bindgen\",\"rulesId\":\"{}\",\"rulesDigest\":\"{}\"}}",
        RULES_ID, RULES_DIGEST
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

/// Apply a move; returns JSON describing the new position.
#[wasm_bindgen]
pub fn apply_move_str(board: &str, side: &str, src: u8, dst: u8, quiet: u32) -> String {
    let b = parse_board(board);
    let mover = parse_side(side);
    let mut pos = Position {
        board: b,
        first_side: mover,
        to_play: mover,
        history: Vec::new(),
        no_capture_plies: quiet,
        rev: 0,
        status: Phase::Playing,
        winner: None,
        reason: String::new(),
    };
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

/// Choose a move by node budget. Returns "src,dst,nodes,score,depth".
#[wasm_bindgen]
pub fn choose_move_str(board: &str, side: &str, budget: u32, level: &str, seed: u32, quiet: u32) -> String {
    let b = parse_board(board);
    match jungle_core::ai::choose_move(&b, parse_side(side), budget, Level::from_name(level), seed, quiet) {
        Some(r) => format!("{},{},{},{},{}", r.mv.0, r.mv.1, r.nodes, r.score, r.depth),
        None => String::new(),
    }
}
