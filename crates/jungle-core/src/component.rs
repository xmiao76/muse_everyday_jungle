//! Arena component adapter: implements `jungle:arena/game@1.0.0` with only
//! the `jungle:arena/display@1.0.0` import. Deterministic, single-threaded,
//! no clock / RNG / FS / network.

use crate::replay_counts;
use crate::search::{choose_move_index, Difficulty};
use std::cell::RefCell;

wit_bindgen::generate!({
    world: "competitor",
    path: "../../wit",
});

use exports::jungle::arena::game::{
    Animal as WAnimal, Guest as GameGuest, Level as WLevel, Metadata as WMetadata,
    Phase as WPhase, PlyMove as WPlyMove, Settings as WSettings, Side as WSide,
    Snapshot as WSnapshot,
};

const TITLE: &str = "Muse Everyday Jungle";
const GAME_VERSION: &str = "1.0.0";
const MODEL: &str = "muse-spark-1.3";
const CODE_AGENT: &str = "muse-spark-1.3-contributor";
const ENGINE_VERSION: &str = "1.0.0";
const RUNTIME: &str = "rust+wasm32-unknown-unknown";
// Override at build time: JUNGLE_GITHUB_URL="https://github.com/<owner>/<repo>"
const GITHUB_URL: &str = match option_env!("JUNGLE_GITHUB_URL") {
    Some(u) => u,
    None => "https://github.com/muse-everyday/muse_everyday_jungle",
};

fn cvt_side(s: WSide) -> crate::Side {
    match s {
        WSide::Red => crate::Side::Red,
        WSide::Blue => crate::Side::Blue,
    }
}

fn cvt_animal(a: WAnimal) -> crate::Animal {
    match a {
        WAnimal::Rat => crate::Animal::Rat,
        WAnimal::Cat => crate::Animal::Cat,
        WAnimal::Dog => crate::Animal::Dog,
        WAnimal::Wolf => crate::Animal::Wolf,
        WAnimal::Leopard => crate::Animal::Leopard,
        WAnimal::Tiger => crate::Animal::Tiger,
        WAnimal::Lion => crate::Animal::Lion,
        WAnimal::Elephant => crate::Animal::Elephant,
    }
}

struct Instance {
    difficulty: Difficulty,
    seed: u32,
}

thread_local! {
    static INSTANCE: RefCell<Option<Instance>> = const { RefCell::new(None) };
}

fn with_instance<T>(f: impl FnOnce(&Instance) -> T) -> T {
    INSTANCE.with(|c| {
        let b = c.borrow();
        match b.as_ref() {
            Some(i) => f(i),
            None => {
                let d = Instance {
                    difficulty: Difficulty::Medium,
                    seed: 1,
                };
                f(&d)
            }
        }
    })
}

pub struct Entrant;

impl GameGuest for Entrant {
    fn info() -> WMetadata {
        WMetadata {
            title: TITLE.to_string(),
            game_version: GAME_VERSION.to_string(),
            model: MODEL.to_string(),
            code_agent: CODE_AGENT.to_string(),
            github_url: GITHUB_URL.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            runtime: RUNTIME.to_string(),
            rules_id: crate::RULES_ID.to_string(),
            rules_digest: crate::RULES_DIGEST.to_string(),
        }
    }

    fn init(config: WSettings) {
        let difficulty = match config.difficulty {
            WLevel::Easy => Difficulty::Easy,
            WLevel::Medium => Difficulty::Medium,
            WLevel::Hard => Difficulty::Hard,
        };
        INSTANCE.with(|c| {
            *c.borrow_mut() = Some(Instance {
                difficulty,
                seed: config.seed,
            });
        });
    }

    fn choose_move(state: WSnapshot, legal: Vec<WPlyMove>, node_budget: u32) -> u32 {
        if legal.is_empty() {
            return 0;
        }
        if state.board.len() != crate::CELLS {
            return 0;
        }
        let mut board: [Option<crate::Piece>; crate::CELLS] = [None; crate::CELLS];
        for (i, cell) in state.board.iter().enumerate() {
            board[i] = cell.as_ref().map(|p| crate::Piece {
                owner: cvt_side(p.owner),
                kind: cvt_animal(p.kind),
            });
        }
        let side = cvt_side(state.to_play);
        let first_side = cvt_side(state.first_side);
        let history: Vec<crate::PlyMove> = state
            .history
            .iter()
            .map(|m| crate::PlyMove {
                src: m.src,
                dst: m.dst,
            })
            .collect();
        let counts = replay_counts(first_side, &history);
        let legal_core: Vec<crate::PlyMove> = legal
            .iter()
            .map(|m| crate::PlyMove {
                src: m.src,
                dst: m.dst,
            })
            .collect();
        let (difficulty, seed) = with_instance(|i| (i.difficulty, i.seed));
        let idx = choose_move_index(
            &board,
            side,
            &counts,
            state.no_capture_plies,
            &legal_core,
            difficulty,
            seed,
            node_budget,
        );
        (idx.min(legal.len().saturating_sub(1))) as u32
    }

    fn render(state: WSnapshot, flipped: bool, progress: u16) {
        let mut board: [Option<crate::Piece>; crate::CELLS] = [None; crate::CELLS];
        for (i, cell) in state.board.iter().enumerate().take(crate::CELLS) {
            board[i] = cell.as_ref().map(|p| crate::Piece {
                owner: cvt_side(p.owner),
                kind: cvt_animal(p.kind),
            });
        }
        let to_play = cvt_side(state.to_play);
        let history: Vec<crate::PlyMove> = state
            .history
            .iter()
            .map(|m| crate::PlyMove {
                src: m.src,
                dst: m.dst,
            })
            .collect();
        let (status, winner) = match state.status {
            WPhase::Playing => (crate::Phase::Playing, None),
            WPhase::Won => (
                crate::Phase::Won,
                state.winner.as_ref().map(|s| cvt_side(*s)),
            ),
            WPhase::Drawn => (crate::Phase::Drawn, None),
            WPhase::Forfeited => (
                crate::Phase::Forfeited,
                state.winner.as_ref().map(|s| cvt_side(*s)),
            ),
        };
        let rgba = crate::render::render_frame(
            &board,
            to_play,
            &history,
            status,
            winner,
            &state.reason,
            flipped,
            progress,
        );
        jungle::arena::display::present(448, 576, &rgba);
    }
}

export!(Entrant);
