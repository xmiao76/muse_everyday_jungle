//! Fixture opponent: always returns legal index 0, draws a distinguishable
//! board (purple/teal checker, square pieces). Test use only — never released.
wit_bindgen::generate!({ path: "../../wit", world: "competitor" });

use exports::jungle::arena::game::{
    Animal as WAnimal, Guest, Metadata, Phase as WPhase, Settings, Side as WSide, Snapshot,
};
use jungle_core::render::Canvas;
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
            title: "Fixture Opponent".to_string(),
            game_version: "1.0.0".to_string(),
            model: "muse-wonder-1.0-contributor".to_string(),
            code_agent: "DeepSeek Harness".to_string(),
            model_platform: "".to_string(),
            github_url: "https://github.com/xmiao76/muse_everyday_jungle".to_string(),
            engine_version: "".to_string(),
            runtime: "Rust wasm32-unknown-unknown wit-bindgen".to_string(),
            rules_id: RULES_ID.to_string(),
            rules_digest: RULES_DIGEST.to_string(),
        }
    }
    fn init(_config: Settings) {}
    fn choose_move(_state: Snapshot, _legal: Vec<exports::jungle::arena::game::PlyMove>, _node_budget: u32) -> u32 {
        0
    }
    fn render(state: Snapshot, flipped: bool, _progress: u16) {
        let mut cv = Canvas::new();
        for disp in 0u8..63 {
            let sq = if flipped { 62 - disp } else { disp };
            let (x, y) = (((disp % 7) as i32) * 64, ((disp / 7) as i32) * 64);
            let col = if ((disp / 7 + disp % 7) % 2) == 0 { [88, 60, 140, 255] } else { [40, 150, 150, 255] };
            cv.rect(x, y, 64, 64, col);
            if is_water(sq) { cv.rect(x, y, 64, 64, [30, 90, 180, 255]); }
            if is_den(sq) { cv.rect(x + 10, y + 10, 44, 44, [20, 20, 20, 255]); }
            if is_trap(sq) { cv.ring(x + 32, y + 32, 14, 1, [255, 255, 0, 255]); }
        }
        for (i, cell) in state.board.iter().take(63).enumerate() {
            if let Some(p) = cell {
                let sq = i as u8;
                let disp = if flipped { 62 - sq } else { sq };
                let (x, y) = (((disp % 7) as i32) * 64, ((disp / 7) as i32) * 64);
                let owner = to_side(p.owner);
                let kind = to_animal(p.kind);
                let col = if owner == Side::Red { [255, 220, 0, 255] } else { [20, 20, 20, 255] };
                let txt = if owner == Side::Red { [20, 20, 20, 255] } else { [255, 220, 0, 255] };
                cv.rect(x + 10, y + 8, 44, 48, col);
                let label = kind.short().to_ascii_uppercase();
                let w = jungle_core::render::text_width(&label, 1) as i32;
                cv.text(x + 32 - w / 2, y + 40, &label, 1, txt);
                cv.text_centered(x + 32, y + 16, &label[..1], 2, txt);
            }
        }
        if state.status != WPhase::Playing {
            cv.rect(0, 260, 448, 50, [10, 10, 10, 255]);
            cv.text_centered(224, 278, "FIXTURE END", 2, [255, 255, 255, 255]);
        }
        jungle::arena::display::present(448, 576, &cv.px);
    }
}

export!(Component);
