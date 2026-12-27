//! What the window decides without a window (AET-211). Pure values in and out,
//! with the clock and the sizes given by the caller.
//!
//! `tests/fixtures/graphics-buffer/window_vectors.txt` holds the answers of the
//! Swift window over a fixed grid, and `packet_vectors.txt` those of its reader
//! in C. Both sides have to give them bit by bit.
//! Nothing opens this window yet, so only the tests call it.
#![allow(dead_code)]
mod actions;
mod geometry;
mod input;
mod pacing;
mod packet;
#[cfg(feature = "rust-window")]
pub(super) mod shell;
mod state;
#[cfg(test)]
mod tests;
