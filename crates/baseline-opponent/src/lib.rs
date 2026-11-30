//! Baseline opponent: greedy 1-ply engine (frozen strength reference for
//! head-to-head reports). Implements the same WIT; test use only.
wit_bindgen::generate!({ path: "../../wit", world: "competitor" });

use exports::jungle::arena::game::{
    Animal as WAnimal, Guest, Metadata, Phase as WPhase, Settings, Side as WSide, Snapshot,
};
use jungle_core::*;

struct Component;

fn to_side(s: WSide) -> Side {
    match s { WSide::Red => Side::Red, WSide::Blue => Side::Blue }
}
fn to_animal(a: WAnimal) -> Animal {
    match a {
        WAnimal::Rat => Animal::Rat, WAnimal::Cat => Animal::Cat, WAnimal::Dog => Animal::Dog,
        WAnimal::Wolf => Animal::Wolf, WAnimal::Leopard => Animal::Leopard, WAnimal::Tiger => Animal::Tiger,
        WAnimal::Lion => Animal::Lion, WAnimal::Elephant => Animal::Elephant,
    }
}

impl Guest for Component {
    fn info() -> Metadata {
        Metadata {
            title: "Muse Jungle Baseline".to_string(),
            game_version: "0.1.0-baseline".to_string(),
            model: "muse-wonder-1.0-contributor".to_string(),
            code_agent: "DeepSeek Harness".to_string(),
            model_platform: "".to_string(),
            github_url: "https://github.com/xmiao76/muse_everyday_jungle".to_string(),
            engine_version: "0.1.0".to_string(),
            runtime: "Rust wasm32-unknown-unknown wit-bindgen".to_string(),
            rules_id: RULES_ID.to_string(),
            rules_digest: RULES_DIGEST.to_string(),
        }
    }
    fn init(_config: Settings) {}
    fn choose_move(state: Snapshot, legal: Vec<exports::jungle::arena::game::PlyMove>, _node_budget: u32) -> u32 {
        let mut b: Board = [None; 63];
        for (i, cell) in state.board.iter().take(63).enumerate() {
            if let Some(p) = cell {
                b[i] = Some(Piece { owner: to_side(p.owner), kind: to_animal(p.kind) });
            }
        }
        let side = to_side(state.to_play);
        if let Some(mv) = jungle_core::ai::choose_greedy(&b, side, 1) {
            for (i, m) in legal.iter().enumerate() {
                if m.src == mv.0 && m.dst == mv.1 {
                    return i as u32;
                }
            }
        }
        0
    }
    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let mut b: Board = [None; 63];
        for (i, cell) in state.board.iter().take(63).enumerate() {
            if let Some(p) = cell {
                b[i] = Some(Piece { owner: to_side(p.owner), kind: to_animal(p.kind) });
            }
        }
        let status = match state.status {
            WPhase::Playing => Phase::Playing, WPhase::Won => Phase::Won,
            WPhase::Drawn => Phase::Drawn, WPhase::Forfeited => Phase::Forfeited,
        };
        let info = jungle_core::render::FrameInfo {
            board: b,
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
