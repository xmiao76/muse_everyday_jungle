//! Browser (classic Wasm) bindings via wasm-bindgen.
//! The shell keeps authoritative history and rebuilds exact state by replay,
//! so undo/restart restore counters and repetition counts precisely.

use crate::search::{choose_move_index, search_root_detailed, Difficulty};
use crate::{legal_moves, replay_counts, GameState, Phase, PlyMove, Side, CELLS};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance)]
    fn now() -> f64;
}

fn parse_side(s: &str) -> Side {
    match s {
        "blue" => Side::Blue,
        _ => Side::Red,
    }
}

fn side_str(s: Side) -> &'static str {
    match s {
        Side::Red => "red",
        Side::Blue => "blue",
    }
}

fn parse_board(json: &str) -> Result<[Option<crate::Piece>; CELLS], JsValue> {
    let v: Vec<Option<i32>> =
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    if v.len() != CELLS {
        return Err(JsValue::from_str("board must have 63 cells"));
    }
    let mut b: [Option<crate::Piece>; CELLS] = [None; CELLS];
    for (i, c) in v.iter().enumerate() {
        b[i] = match c {
            None => None,
            Some(n) => {
                let n = *n;
                if n < 0 || n > 15 {
                    return Err(JsValue::from_str("bad cell"));
                }
                let owner = if n >= 8 { Side::Blue } else { Side::Red };
                let kind = crate::Animal::from_rank((n % 8) as u8)
                    .ok_or_else(|| JsValue::from_str("bad kind"))?;
                Some(crate::Piece { owner, kind })
            }
        };
    }
    Ok(b)
}

fn parse_history(json: &str) -> Result<Vec<PlyMove>, JsValue> {
    let v: Vec<(u8, u8)> = serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(v.into_iter().map(|(src, dst)| PlyMove { src, dst }).collect())
}

fn parse_difficulty(s: &str) -> Difficulty {
    match s {
        "easy" => Difficulty::Easy,
        "medium" => Difficulty::Medium,
        _ => Difficulty::Hard,
    }
}

#[wasm_bindgen]
pub struct Engine {
    first: Side,
    history: Vec<PlyMove>,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(first: &str) -> Engine {
        Engine {
            first: parse_side(first),
            history: Vec::new(),
        }
    }

    fn state(&self) -> GameState {
        let mut st = GameState::new(self.first);
        for m in &self.history {
            let _ = st.apply(*m);
        }
        st
    }

    /// Full snapshot as JSON.
    pub fn snapshot(&self) -> String {
        let st = self.state();
        snapshot_json(&st)
    }

    /// Legal moves for the side to move as JSON [[src,dst],...].
    pub fn legal(&self) -> String {
        let st = self.state();
        let lm = st.legal();
        let v: Vec<(u8, u8)> = lm.into_iter().map(|m| (m.src, m.dst)).collect();
        serde_json::to_string(&v).unwrap()
    }

    /// Apply a move; returns the new snapshot JSON.
    pub fn apply(&mut self, src: u8, dst: u8) -> String {
        let mv = PlyMove { src, dst };
        // Validate against the live legal list so undo/restart stay exact.
        let st = self.state();
        if st.legal().contains(&mv) {
            self.history.push(mv);
        }
        self.snapshot()
    }

    /// Truncate history to `rev` plies (undo / restart support).
    pub fn undo_to(&mut self, rev: usize) -> String {
        self.history.truncate(rev);
        self.snapshot()
    }

    pub fn rev(&self) -> usize {
        self.history.len()
    }
}

fn snapshot_json(st: &GameState) -> String {
    let board: Vec<Option<i32>> = (0..CELLS)
        .map(|i| {
            st.board[i].map(|p| {
                (if p.owner == Side::Blue { 8 } else { 0 } + p.kind as i32) as i32
            })
        })
        .collect();
    let history: Vec<(u8, u8)> = st.history.iter().map(|m| (m.src, m.dst)).collect();
    let status = match st.status {
        Phase::Playing => "playing",
        Phase::Won => "won",
        Phase::Drawn => "drawn",
        Phase::Forfeited => "forfeited",
    };
    let winner = st.winner.map(side_str);
    serde_json::to_string(&serde_json::json!({
        "rev": st.rev,
        "board": board,
        "first_side": side_str(st.first_side),
        "to_play": side_str(st.to_play),
        "history": history,
        "no_capture_plies": st.no_capture_plies,
        "status": status,
        "winner": winner,
        "reason": st.reason,
    }))
    .unwrap()
}

/// One depth-capped search over an explicit position (used by the worker's
/// iterative-deepening time loop). Returns JSON
/// {src,dst,score,depth,nodes}.
#[wasm_bindgen]
pub fn search_depth(
    board_json: &str,
    to_play: &str,
    history_json: &str,
    first: &str,
    quiet: u32,
    difficulty: &str,
    seed: u32,
    max_depth: u8,
    node_cap: u32,
) -> Result<String, JsValue> {
    let board = parse_board(board_json)?;
    let side = parse_side(to_play);
    let history = parse_history(history_json)?;
    let first_side = parse_side(first);
    let counts = replay_counts(first_side, &history);
    let legal = legal_moves(&board, side);
    if legal.is_empty() {
        return Err(JsValue::from_str("no legal moves"));
    }
    let diff = parse_difficulty(difficulty);
    let (scored, used) = search_root_detailed(
        &board,
        side,
        &counts,
        quiet,
        seed,
        node_cap.max(1) as u64,
        max_depth,
    );
    if scored.is_empty() {
        // Budget exhausted instantly: deterministic fallback.
        let idx = (seed as usize) % legal.len();
        let m = legal[idx];
        return Ok(serde_json::to_string(&serde_json::json!({
            "src": m.src, "dst": m.dst, "score": 0,
            "depth": 0, "nodes": used, "fallback": true,
        }))
        .unwrap());
    }
    // Apply the difficulty's documented selection rule.
    let pick = match diff {
        Difficulty::Hard => scored[0].0,
        Difficulty::Medium => {
            let best = scored[0].1;
            scored
                .iter()
                .filter(|(_, s)| *s >= best - 25)
                .take(3)
                .min_by_key(|(m, _)| {
                    crate::search::move_tiebreak(seed.wrapping_add(0x51ED), *m)
                })
                .map(|(m, _)| *m)
                .unwrap_or(scored[0].0)
        }
        Difficulty::Easy => {
            use crate::search::Rng;
            let n = scored.len().min(5);
            let mut rng = Rng::new(seed as u64 * 104729 + node_cap as u64 + 0xEA57);
            scored[rng.next_usize(n)].0
        }
    };
    let score = scored.iter().find(|(m, _)| *m == pick).map(|(_, s)| *s).unwrap_or(0);
    let _ = choose_move_index; // (kept for parity tests via core API)
    Ok(serde_json::to_string(&serde_json::json!({
        "src": pick.src, "dst": pick.dst, "score": score,
        "depth": max_depth, "nodes": used, "fallback": false,
    }))
    .unwrap())
}

/// Clock-bounded search for the standalone shell: iterative deepening against
/// a wall-clock deadline (ms, same origin as `performance.now()`).
/// Returns JSON {src,dst,score,depth,nodes,elapsedMs,single,proven}.
/// The Arena component never calls this; it stays node-budgeted.
#[wasm_bindgen]
pub fn search_timed(
    board_json: &str,
    to_play: &str,
    history_json: &str,
    first: &str,
    quiet: u32,
    difficulty: &str,
    seed: u32,
    time_ms: f64,
) -> Result<String, JsValue> {
    let board = parse_board(board_json)?;
    let side = parse_side(to_play);
    let history = parse_history(history_json)?;
    let first_side = parse_side(first);
    let counts = replay_counts(first_side, &history);
    let legal = legal_moves(&board, side);
    if legal.is_empty() {
        return Err(JsValue::from_str("no legal moves"));
    }
    if legal.len() == 1 {
        let m = legal[0];
        return Ok(serde_json::to_string(&serde_json::json!({
            "src": m.src, "dst": m.dst, "score": 0,
            "depth": 0, "nodes": 1, "elapsedMs": 0,
            "single": true, "proven": false,
        }))
        .unwrap());
    }
    let diff = parse_difficulty(difficulty);
    let max_depth = match diff {
        Difficulty::Hard => 40,
        Difficulty::Medium => 3,
        Difficulty::Easy => 1,
    };
    let t0 = now();
    // Reserve a slice of the budget for messaging; search to ~92%.
    let deadline = t0 + time_ms * 0.92;
    let (scored, used) = crate::search::search_root_timed(
        &board,
        side,
        &counts,
        quiet,
        seed,
        u64::MAX / 2,
        max_depth,
        deadline,
    );
    let elapsed = now() - t0;
    if scored.is_empty() {
        let idx = (seed as usize) % legal.len();
        let m = legal[idx];
        return Ok(serde_json::to_string(&serde_json::json!({
            "src": m.src, "dst": m.dst, "score": 0,
            "depth": 0, "nodes": used, "elapsedMs": elapsed,
            "single": false, "proven": false,
        }))
        .unwrap());
    }
    let best_score = scored[0].1;
    let proven = best_score.abs() >= crate::eval::WIN_SCORE - 100;
    let pick = match diff {
        Difficulty::Hard => scored[0].0,
        Difficulty::Medium => {
            scored
                .iter()
                .filter(|(_, s)| *s >= best_score - 25)
                .take(3)
                .min_by_key(|(m, _)| {
                    crate::search::move_tiebreak(seed.wrapping_add(0x51ED), *m)
                })
                .map(|(m, _)| *m)
                .unwrap_or(scored[0].0)
        }
        Difficulty::Easy => {
            use crate::search::Rng;
            let n = scored.len().min(5);
            let mut rng = Rng::new(seed as u64 * 104729 + used + 0xEA57);
            scored[rng.next_usize(n)].0
        }
    };
    Ok(serde_json::to_string(&serde_json::json!({
        "src": pick.src, "dst": pick.dst, "score": best_score,
        "depth": max_depth, "nodes": used, "elapsedMs": elapsed,
        "single": false, "proven": proven,
    }))
    .unwrap())
}
/// Render a settled/animated frame; returns raw RGBA8 (1_032_192 bytes).
#[wasm_bindgen]
pub fn render_frame_js(
    board_json: &str,
    to_play: &str,
    history_json: &str,
    status: &str,
    winner: &str,
    reason: &str,
    flipped: bool,
    progress: u16,
) -> Result<Vec<u8>, JsValue> {
    let board = parse_board(board_json)?;
    let side = parse_side(to_play);
    let history = parse_history(history_json)?;
    let st = match status {
        "won" => Phase::Won,
        "drawn" => Phase::Drawn,
        "forfeited" => Phase::Forfeited,
        _ => Phase::Playing,
    };
    let win = match winner {
        "red" => Some(Side::Red),
        "blue" => Some(Side::Blue),
        _ => None,
    };
    Ok(crate::render::render_frame(
        &board, side, &history, st, win, reason, flipped, progress,
    ))
}

/// Opening legal-move check helper used by smoke tests.
#[wasm_bindgen]
pub fn opening_legal_count(first: &str) -> usize {
    GameState::new(parse_side(first)).legal().len()
}
