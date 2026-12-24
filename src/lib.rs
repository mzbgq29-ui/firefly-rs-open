//! Shared character simulation and graphics pipeline for native GL, OpenGL ES 3.0 and WebGL 2.
#[cfg(target_os = "android")]
mod android;
pub mod core;
pub mod renderer;
#[cfg(target_arch = "wasm32")]
mod web;
