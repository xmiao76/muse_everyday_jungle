//! Headless strength harness: policy A vs policy B, colours swapped.
//! Usage: cargo run --release -p jungle-engine --example selfplay -- \
//!   --a-budget 20000 --b-budget 1000 --games 10 --seed 1000 --b-index0
//! A result line is printed per game plus a summary with a 95% Wilson CI
//! on A's score rate (win=1, draw=0.5).
use jungle_engine::ai::{choose_index_budget, Level};
use jungle_engine::rules::*;

fn arg(name: &str, default: u64) -> u64 {
    let args: Vec<String> = std::env::args().collect();
    for i in 0..args.len() {
        if args[i] == name {
            if let Some(v) = args.get(i + 1) {
                return v.parse().unwrap_or(default);
            }
        }
    }
    default
}
fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn main() {
    let a_budget = arg("--a-budget", 20_000) as u32;
    let b_budget = arg("--b-budget", 1_000) as u32;
    let games = arg("--games", 10);
    let seed0 = arg("--seed", 1000) as u32;
    let b_index0 = flag("--b-index0");
    let open_plies = arg("--open-plies", 0);
    let level = match arg("--level", 2) {
        0 => Level::Easy,
        1 => Level::Medium,
        _ => Level::Hard,
    };

    let (mut a_wins, mut draws, mut b_wins, mut total_plies) = (0u32, 0u32, 0u32, 0u64);
    for g in 0..games {
        let a_is_red = g % 2 == 0; // swap colours every game
        let mut game = Game::new(Side::Red);
        let seed = seed0.wrapping_add(g as u32 * 7919);
        let mut plies = 0;
        let mut rng = (seed as u64) ^ 0x5EED5EED;
        while game.status == Phase::Playing && plies < 2000 {
            let a_turn = (game.to_play == Side::Red) == a_is_red;
            let idx = if (plies as u64) < open_plies {
                // Seeded random opening plies diversify otherwise-identical lines.
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((rng >> 33) as usize) % game.legal().len().max(1)
            } else if a_turn {
                choose_index_budget(&game, level, seed, a_budget)
            } else if b_index0 {
                0
            } else {
                choose_index_budget(&game, level, seed, b_budget)
            };
            let m = game.legal()[idx];
            game.apply(m);
            plies += 1;
        }
        total_plies += plies as u64;
        let a_won = match game.winner {
            Some(w) => (w == Side::Red) == a_is_red,
            None => false,
        };
        let outcome = if game.status == Phase::Drawn {
            draws += 1;
            "draw"
        } else if a_won {
            a_wins += 1;
            "A-win"
        } else {
            b_wins += 1;
            "B-win"
        };
        println!(
            "game {}: A={} {} {} plies={} ({})",
            g + 1,
            if a_is_red { "red" } else { "blue" },
            outcome,
            game.reason,
            plies,
            (if game.status == Phase::Drawn { "drawn" } else { "won" })
        );
    }
    let n = games as f64;
    let score = (a_wins as f64 + 0.5 * draws as f64) / n;
    // Wilson 95% interval on the score rate
    let z = 1.96f64;
    let denom = 1.0 + z * z / n;
    let centre = (score + z * z / (2.0 * n)) / denom;
    let half = (z / denom) * ((score * (1.0 - score) / n) + z * z / (4.0 * n * n)).sqrt();
    println!(
        "SUMMARY A(budget {}) vs B({}): A-wins {} draws {} B-wins {} | A score {:.1}% (95% CI {:.1}%..{:.1}%) | avg plies {:.0}",
        a_budget,
        if b_index0 { "index0".to_string() } else { format!("budget {}", b_budget) },
        a_wins,
        draws,
        b_wins,
        score * 100.0,
        (centre - half).max(0.0) * 100.0,
        (centre + half).min(1.0) * 100.0,
        total_plies as f64 / n
    );
}
