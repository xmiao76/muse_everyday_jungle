//! Muse Jungle — Arena competitor component (jungle:arena/competitor@1.0.0).
//! Imports only jungle:arena/display; exports jungle:arena/game.
use std::cell::RefCell;

wit_bindgen::generate!({
    path: "../../wit",
    world: "competitor",
});

use exports::jungle::arena::game::{
    Animal as WAnimal, Guest, Level as WLevel, Metadata, Phase as WPhase, Settings, Side as WSide,
    Snapshot,
};
use jungle_core::ai::Level;
use jungle_core::*;

struct Cfg {
    seat: Side,
    level: Level,
    seed: u32,
}
thread_local! {
    static CFG: RefCell<Cfg> = RefCell::new(Cfg { seat: Side::Red, level: Level::Medium, seed: 1 });
}

fn to_side(s: WSide) -> Side {
    match s {
        WSide::Red => Side::Red,
        WSide::Blue => Side::Blue,
    }
}
fn to_animal(a: WAnimal) -> Animal {
    match a {
        WAnimal::Rat => Animal::Rat,
        WAnimal::Cat => Animal::Cat,
        WAnimal::Dog => Animal::Dog,
        WAnimal::Wolf => Animal::Wolf,
        WAnimal::Leopard => Animal::Leopard,
        WAnimal::Tiger => Animal::Tiger,
        WAnimal::Lion => Animal::Lion,
        WAnimal::Elephant => Animal::Elephant,
    }
}
fn to_level(l: WLevel) -> Level {
    match l {
        WLevel::Easy => Level::Easy,
        WLevel::Medium => Level::Medium,
        WLevel::Hard => Level::Hard,
    }
}

/// Repetition counts for this snapshot, rebuilt by replaying the game from
/// the opening (`first-side` + complete `history`, as the Arena supplies).
/// If the replay does not land exactly on the snapshot (should not happen in
/// a real match), fall back to counting only the current position once.
fn rep_counts_of(state: &Snapshot, board: &Board, side: Side) -> std::collections::HashMap<(Board, Side), u32> {
    let mut pos = Position::new_game(to_side(state.first_side));
    let mut ok = true;
    for m in &state.history {
        if !pos.apply((m.src, m.dst)) {
            ok = false;
            break;
        }
    }
    if ok && pos.board == *board && pos.to_play == side {
        pos.pos_counts
    } else {
        initial_pos_counts(*board, side)
    }
}

fn board_of(state: &Snapshot) -> Board {
    let mut b: Board = [None; 63];
    for (i, cell) in state.board.iter().take(63).enumerate() {
        if let Some(p) = cell {
            b[i] = Some(Piece { owner: to_side(p.owner), kind: to_animal(p.kind) });
        }
    }
    b
}

struct Component;

impl Guest for Component {
    fn info() -> Metadata {
        // Identity comes only from jungle_core::identity (identity.json).
        Metadata {
            title: jungle_core::identity::TITLE.to_string(),
            game_version: jungle_core::identity::GAME_VERSION.to_string(),
            model: jungle_core::identity::MODEL.to_string(),
            code_agent: jungle_core::identity::CODE_AGENT.to_string(),
            model_platform: jungle_core::identity::MODEL_PLATFORM.to_string(),
            github_url: jungle_core::identity::GITHUB_URL.to_string(),
            engine_version: jungle_core::identity::ENGINE_VERSION.to_string(),
            runtime: jungle_core::identity::RUNTIME.to_string(),
            rules_id: RULES_ID.to_string(),
            rules_digest: RULES_DIGEST.to_string(),
        }
    }

    fn init(config: Settings) {
        CFG.with(|c| {
            *c.borrow_mut() = Cfg {
                seat: to_side(config.seat),
                level: to_level(config.difficulty),
                seed: config.seed,
            };
        });
    }

    fn choose_move(state: Snapshot, legal: Vec<exports::jungle::arena::game::PlyMove>, node_budget: u32) -> u32 {
        if legal.is_empty() {
            return 0;
        }
        let (level, seed) = CFG.with(|c| {
            let c = c.borrow();
            (c.level, c.seed)
        });
        let board = board_of(&state);
        let side = to_side(state.to_play);
        let rep = rep_counts_of(&state, &board, side);
        // Prefer the engine's choice; the returned index is always into the
        // exact list supplied by the referee.
        if let Some(result) = jungle_core::ai::choose_move(
            &board,
            side,
            node_budget,
            level,
            seed,
            state.no_capture_plies,
            &rep,
        ) {
            for (i, m) in legal.iter().enumerate() {
                if m.src == result.mv.0 && m.dst == result.mv.1 {
                    return i as u32;
                }
            }
        }
        // Legal fallback at budget exhaustion / any mismatch.
        let ours = legal_moves(&board, side);
        if let Some(first) = ours.first() {
            for (i, m) in legal.iter().enumerate() {
                if m.src == first.0 && m.dst == first.1 {
                    return i as u32;
                }
            }
        }
        0
    }

    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let board = board_of(&state);
        let status = match state.status {
            WPhase::Playing => Phase::Playing,
            WPhase::Won => Phase::Won,
            WPhase::Drawn => Phase::Drawn,
            WPhase::Forfeited => Phase::Forfeited,
        };
        let info = jungle_core::render::FrameInfo {
            board,
            last_move: state.history.last().map(|m| (m.src, m.dst)),
            status,
            winner: state.winner.map(to_side),
            reason: state.reason.clone(),
        };
        let frame = jungle_core::render::render_frame(&info, flipped, progress);
        jungle::arena::display::present(448, 576, &frame);
    }
}

export!(Component);
