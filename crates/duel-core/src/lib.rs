//! Rules for a tempo-based rapier duel, after Capo Ferro's measure, tempo and line.
//!
//! * [`rules`]: what each action does, resolved one beat at a time. Deterministic.
//! * [`pace`]: the clock. Decision windows, reaction windows, match score.
//! * [`ai`]: a computer opponent that only sees what a player would see.
//!
//! The rules take any number of fighters. Measure is worked out per pair and a sword
//! can only own a line against one opponent, so adding fighters needs no new rules.

pub mod ai;
pub mod pace;
pub mod rules;

pub use pace::{Match, Pace, Phase};
pub use rules::*;
