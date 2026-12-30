//! The optional Rust presenter (AET-211). With `rust-window`, the AppKit shell
//! supplies the clock and sizes to the state machine and runs its actions.
//!
//! Test adapters replay `tests/fixtures/graphics-buffer/window_vectors.txt`
//! and `packet_vectors.txt` against the Swift window and C reader results.
//! The input vectors also exercise translations that the Rust shell does
//! not yet dispatch.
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
