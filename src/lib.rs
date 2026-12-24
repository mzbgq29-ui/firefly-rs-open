//! Shared character simulation and graphics pipeline for native GL and WebGL 2.
pub mod core;
pub mod renderer;
#[cfg(target_arch = "wasm32")]
mod web;
