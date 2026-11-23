//! Emerald Jungle Arena entrant: WebAssembly Component implementing
//! `jungle:arena/competitor@1.0.0`. Imports only `display`.

use std::cell::RefCell;

wit_bindgen::generate!({
    world: "competitor",
    path: "../../wit",
});

use exports::jungle::arena::game::{
    Guest, Level as WLevel, Metadata, Phase as WPhase, Settings, Side as WSide, Snapshot,
};
use jungle_engine::ai::{choose_index, Level};
use jungle_engine::rules::{
    Animal as EAnimal, Game, Move as EMove, Phase as EPhase, Piece as EPiece, Side as ESide,
};

struct Component;

const TITLE: &str = "Emerald Jungle";
const GAME_VERSION: &str = "1.0.0";
const MODEL: &str = "muse-wonder-1.0";
const CODE_AGENT: &str = "DeepSeek Harness";
const GITHUB_URL: &str = "https://github.com/xmiao76/muse_everyday_jungle";
const ENGINE_VERSION: &str = "emerald-engine 1.0.0";
const RUNTIME: &str = "Rust / WebAssembly Component (wasm32-unknown-unknown)";
const RULES_ID: &str = "desktop-jungle-v2";
const RULES_DIGEST: &str = "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57";

struct Instance {
    seat: ESide,
    level: Level,
    seed: u32,
    prev: Option<Game>,
    cur_rev: Option<u32>,
}

thread_local! {
    static STATE: RefCell<Instance> = RefCell::new(Instance {
        seat: ESide::Red,
        level: Level::Medium,
        seed: 1,
        prev: None,
        cur_rev: None,
    });
}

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

fn game_from_snapshot(state: &Snapshot) -> Game {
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
    g
}

impl Guest for Component {
    fn info() -> Metadata {
        Metadata {
            title: TITLE.into(),
            game_version: GAME_VERSION.into(),
            model: MODEL.into(),
            code_agent: CODE_AGENT.into(),
            github_url: GITHUB_URL.into(),
            engine_version: ENGINE_VERSION.into(),
            runtime: RUNTIME.into(),
            rules_id: RULES_ID.into(),
            rules_digest: RULES_DIGEST.into(),
        }
    }

    fn init(config: Settings) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.seat = conv_side(config.seat);
            s.level = match config.difficulty {
                WLevel::Easy => Level::Easy,
                WLevel::Medium => Level::Medium,
                WLevel::Hard => Level::Hard,
            };
            s.seed = config.seed;
            s.prev = None;
            s.cur_rev = None;
        });
    }

    fn choose_move(state: Snapshot, legal: Vec<exports::jungle::arena::game::PlyMove>, node_budget: u32) -> u32 {
        if legal.is_empty() {
            return 0;
        }
        let (level, seed) = STATE.with(|s| {
            let s = s.borrow();
            (s.level, s.seed)
        });
        let game = game_from_snapshot(&state);
        let legal_moves: Vec<EMove> = legal.iter().map(|m| EMove { src: m.src, dst: m.dst }).collect();
        // Deterministic: derived only from snapshot, seed, level and budget.
        let idx = choose_index(&game, &legal_moves, level, seed, node_budget, &|| false);
        (idx as u32).min((legal.len() - 1) as u32)
    }

    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let game = game_from_snapshot(&state);
        let prev = STATE.with(|s| {
            let mut s = s.borrow_mut();
            if s.cur_rev != Some(state.rev) {
                s.cur_rev = Some(state.rev);
            }
            // `prev` holds the last settled revision rendered by this instance;
            // settled frames (progress 1000) never consult it.
            s.prev.clone()
        });
        let frame = jungle_engine::render::render(&game, flipped, progress, prev.as_ref());
        // Remember this revision as the animation source for the next one.
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if progress >= 1000 || s.prev.is_none() {
                s.prev = Some(game);
            }
        });
        jungle::arena::display::present(448, 576, &frame);
    }
}

export!(Component);
