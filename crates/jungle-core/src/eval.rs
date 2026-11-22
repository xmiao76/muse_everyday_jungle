//! Static evaluation for Jungle v2.
//! Material + mobility + den/trap geometry + swim/jump threats.
//! Scores are centipawn-ish integers from the side-to-move's perspective
//! via `evaluate(board, side)`.

use crate::{is_enemy_trap, is_water, Animal, Piece, PlyMove, Side, CELLS};

pub const PIECE_VALUE: [i32; 8] = [100, 140, 180, 230, 280, 340, 400, 460];
pub const WIN_SCORE: i32 = 1_000_000;

fn manhattan(a: u8, b: u8) -> i32 {
    let (ar, ac) = (a / 7, a % 7);
    let (br, bc) = (b / 7, b % 7);
    ((ar as i32 - br as i32).abs() + (ac as i32 - bc as i32).abs()) as i32
}

/// Evaluate from `side`'s perspective.
pub fn evaluate(board: &[Option<Piece>; CELLS], side: Side) -> i32 {
    let mut score = 0i32;
    for sq in 0..CELLS as u8 {
        let Some(p) = board[sq as usize] else {
            continue;
        };
        // Geometry is always relative to the PIECE owner's dens, so both
        // armies are judged by the same rule: advance toward the den you
        // attack, keep cover near the den you defend.
        let enemy_den = p.owner.enemy_den();
        let own_den = p.owner.own_den();
        let mut v = PIECE_VALUE[p.kind as usize];
        if is_enemy_trap(p.owner, sq) {
            // Trapped: nearly worthless but still blocks.
            v = v / 7 + 4;
        }
        // Advancement toward the enemy den.
        let d_enemy = manhattan(sq, enemy_den);
        let adv = (12 - d_enemy) * 6;
        let d_own = manhattan(sq, own_den);
        let mut pos = adv;
        if d_own <= 2 {
            pos += 10;
        }
        // Rats like water-adjacency; swimming rats get a small bonus.
        if p.kind == Animal::Rat && is_water(sq) {
            pos += 18;
        }
        // Central control for strong pieces.
        let (r, c) = (sq / 7, sq % 7);
        if p.kind == Animal::Lion || p.kind == Animal::Tiger || p.kind == Animal::Elephant
        {
            if (2..=6).contains(&r) && (1..=5).contains(&c) {
                pos += 8;
            }
        }
        // Enemy-den threat: one step away from winning.
        if manhattan(sq, enemy_den) == 1 && !is_water(sq) {
            pos += 150;
        }
        if p.owner == side {
            score += v + pos;
        } else {
            score -= v + pos;
        }
    }
    // Mobility term (cheap: count of pseudo-moves capped).
    let mob_us = crate::legal_moves(board, side).len().min(40) as i32;
    let mob_them = crate::legal_moves(board, side.opponent()).len().min(40) as i32;
    score += (mob_us - mob_them) * 3;
    score
}

/// Static score of the position after `mv` is played (used when the node
/// budget is exhausted before any search completes).
pub fn evaluate_after(board: &[Option<Piece>; CELLS], side: Side, mv: PlyMove) -> i32 {
    let mut b = *board;
    if let Some(p) = b[mv.src as usize] {
        b[mv.dst as usize] = Some(p);
        b[mv.src as usize] = None;
        if mv.dst == side.enemy_den() {
            return WIN_SCORE;
        }
        evaluate(&b, side)
    } else {
        evaluate(board, side)
    }
}
