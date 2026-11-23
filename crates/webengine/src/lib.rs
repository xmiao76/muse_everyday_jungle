//! Standalone web engine: the shared Rust engine behind a tiny binary ABI
//! for the browser Web Worker (and main-thread fallback). The component
//! build never uses this crate — the JS clock import (`env.now_ms`) exists
//! only here, where Hard's one-second deadline lives.

use jungle_engine::ai::{choose_index, Level};
use jungle_engine::rules::*;

#[link(wasm_import_module = "env")]
extern "C" {
    fn now_ms() -> f64;
}

fn side(b: u8) -> Side {
    if b == 0 { Side::Red } else { Side::Blue }
}

struct Input {
    game: Game,
    seed: u32,
    budget: u32,
    deadline_ms: u32,
    level: Level,
}

fn parse(ptr: *const u8, len: usize) -> Option<Input> {
    let buf = unsafe { std::slice::from_raw_parts(ptr, len) };
    if buf.len() < 85 {
        return None;
    }
    let to_play = side(buf[0]);
    let first = side(buf[1]);
    let rd32 = |i: usize| u32::from_le_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
    let quiet = rd32(2);
    let seed = rd32(6);
    let budget = rd32(10);
    let deadline_ms = rd32(14);
    let level = match buf[18] {
        0 => Level::Easy,
        2 => Level::Hard,
        _ => Level::Medium,
    };
    let hist_len = u16::from_le_bytes([buf[20], buf[21]]) as usize;
    let mut board: Board = [None; 63];
    for i in 0..63 {
        let v = buf[22 + i];
        if v >= 1 && v <= 8 {
            board[i] = Some(Piece { owner: Side::Red, kind: Animal::from_rank(v)? });
        } else if v >= 9 && v <= 16 {
            board[i] = Some(Piece { owner: Side::Blue, kind: Animal::from_rank(v - 8)? });
        }
    }
    let mut history = Vec::with_capacity(hist_len);
    for i in 0..hist_len {
        let o = 85 + i * 2;
        if o + 1 >= buf.len() {
            break;
        }
        history.push(Move { src: buf[o], dst: buf[o + 1] });
    }
    let rev = history.len() as u32;
    let game = Game::from_snapshot(board, first, to_play, history, quiet, rev);
    Some(Input { game, seed, budget, deadline_ms, level })
}

fn pack_out(mut v: Vec<u8>) -> u64 {
    v.shrink_to_fit();
    let ptr = v.as_ptr() as u32;
    let len = v.len() as u32;
    std::mem::forget(v);
    ((ptr as u64) << 32) | (len as u64)
}

fn board_bytes(board: &Board) -> Vec<u8> {
    board
        .iter()
        .map(|c| match c {
            None => 0,
            Some(p) => {
                if p.owner == Side::Red { p.kind as u8 } else { 8 + p.kind as u8 }
            }
        })
        .collect()
}

#[no_mangle]
pub extern "C" fn jungle_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub extern "C" fn jungle_dealloc(ptr: *mut u8, len: usize) {
    unsafe {
        let _ = Vec::from_raw_parts(ptr, 0, len);
    }
}

#[no_mangle]
pub extern "C" fn jungle_legal(ptr: *const u8, len: usize) -> u64 {
    let Some(input) = parse(ptr, len) else { return 0 };
    let legal = legal_moves(&input.game.board, input.game.to_play);
    let mut out = Vec::with_capacity(legal.len() * 2);
    for m in legal {
        out.push(m.src);
        out.push(m.dst);
    }
    pack_out(out)
}

#[no_mangle]
pub extern "C" fn jungle_apply(ptr: *const u8, len: usize, src: u8, dst: u8) -> u64 {
    let Some(mut input) = parse(ptr, len) else { return 0 };
    input.game.apply(Move { src, dst });
    let g = &input.game;
    let mut out = board_bytes(&g.board);
    out.push(if g.to_play == Side::Red { 0 } else { 1 });
    out.extend_from_slice(&g.quiet.to_le_bytes());
    out.push(match g.status {
        Phase::Playing => 0,
        Phase::Won => 1,
        Phase::Drawn => 2,
        Phase::Forfeited => 3,
    });
    out.push(match g.winner {
        None => 0,
        Some(Side::Red) => 1,
        Some(Side::Blue) => 2,
    });
    out.push(match g.reason.as_str() {
        "den" => 1,
        "elimination" => 2,
        "immobilization" => 3,
        "repetition" => 4,
        "no-capture" => 5,
        _ => 0,
    });
    pack_out(out)
}

#[no_mangle]
pub extern "C" fn jungle_choose(ptr: *const u8, len: usize) -> u32 {
    let Some(input) = parse(ptr, len) else { return 0 };
    let legal = legal_moves(&input.game.board, input.game.to_play);
    if legal.is_empty() {
        return 0;
    }
    let start = unsafe { now_ms() };
    let deadline = input.deadline_ms;
    let time_up = move || deadline > 0 && (unsafe { now_ms() } - start) >= deadline as f64;
    choose_index(&input.game, &legal, input.level, input.seed, input.budget, &time_up) as u32
}
