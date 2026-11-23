//! Emerald Jungle shared engine: rules, search and frame renderer for
//! the `desktop-jungle-v2` profile. Used unchanged by the standalone
//! Web Worker build and by the Arena WebAssembly component.

pub mod ai;
pub mod render;
pub mod rules;

pub use ai::{choose_index, Level};
pub use rules::{Animal, Game, Move, Phase, Piece, Side};
