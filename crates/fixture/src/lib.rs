//! Fixture opponent for the local conformance host: always returns legal
//! index 0 and draws a channel-swapped (clearly distinguishable) board.

wit_bindgen::generate!({
    world: "competitor",
    path: "../../wit",
});

use exports::jungle::arena::game::{
    Guest, Metadata, Phase as WPhase, PlyMove, Settings, Side as WSide, Snapshot,
};
use jungle_engine::rules::{
    Animal as EAnimal, Game, Move as EMove, Phase as EPhase, Piece as EPiece, Side as ESide,
};

struct Fixture;

fn conv_side(s: WSide) -> ESide {
    match s {
        WSide::Red => ESide::Red,
        WSide::Blue => ESide::Blue,
    }
}
fn conv_animal(a: exports::jungle::arena::game::Animal) -> EAnimal {
    use exports::jungle::arena::game::Animal as A;
    match a {
        A::Rat => EAnimal::Rat,
        A::Cat => EAnimal::Cat,
        A::Dog => EAnimal::Dog,
        A::Wolf => EAnimal::Wolf,
        A::Leopard => EAnimal::Leopard,
        A::Tiger => EAnimal::Tiger,
        A::Lion => EAnimal::Lion,
        A::Elephant => EAnimal::Elephant,
    }
}

impl Guest for Fixture {
    fn info() -> Metadata {
        Metadata {
            title: "Fixture Opponent".into(),
            game_version: "1.0.0".into(),
            model: "muse-wonder-1.0".into(),
            code_agent: "DeepSeek Harness".into(),
            github_url: "https://github.com/xmiao76/muse_everyday_jungle".into(),
            engine_version: "fixture 1.0.0".into(),
            runtime: "Rust / WebAssembly Component (wasm32-unknown-unknown)".into(),
            rules_id: "desktop-jungle-v2".into(),
            rules_digest: "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57".into(),
        }
    }
    fn init(_config: Settings) {}
    fn choose_move(_state: Snapshot, _legal: Vec<PlyMove>, _node_budget: u32) -> u32 {
        0
    }
    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let mut board = [None; 63];
        for (i, cell) in state.board.iter().take(63).enumerate() {
            board[i] = cell.map(|p| EPiece { owner: conv_side(p.owner), kind: conv_animal(p.kind) });
        }
        let history: Vec<EMove> = state.history.iter().map(|m| EMove { src: m.src, dst: m.dst }).collect();
        let mut g = Game::from_snapshot(board, conv_side(state.first_side), conv_side(state.to_play), history, state.no_capture_plies, state.rev);
        g.status = match state.status {
            WPhase::Playing => EPhase::Playing,
            WPhase::Won => EPhase::Won,
            WPhase::Drawn => EPhase::Drawn,
            WPhase::Forfeited => EPhase::Forfeited,
        };
        g.winner = state.winner.map(conv_side);
        g.reason = state.reason.clone();
        let mut frame = jungle_engine::render::render(&g, flipped, progress, None);
        // Distinguishable: swap red/blue channels.
        for px in frame.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        jungle::arena::display::present(448, 576, &frame);
    }
}

export!(Fixture);
