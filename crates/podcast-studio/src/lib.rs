//! Isolated Layer-5 DDD crate for the dockable **AI & Podcast Studio** panel inside FilmCraft.
//!
//! Architecture:
//! - `domain`: Pure value objects, tabs, presets, validation, and MCP JSON-RPC payload builders.
//! - `ports`: `StudioBackend` trait and `NoopWebBackend` (for `wasm32` and unit tests).
//! - `application`: `StudioController` managing draft inputs and non-blocking background jobs.
//! - `adapters` (native only): Strict loopback (`127.0.0.1`) MCP Streamable HTTP client & health probes.
//! - `ui`: `egui` panel view with 5 workflow tabs and stable automation IDs.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unimplemented,
        clippy::todo,
        clippy::unreachable,
    )
)]

pub mod domain;
pub mod ports;
pub mod application;
#[cfg(not(target_arch = "wasm32"))]
pub mod adapters;
pub mod ui;

pub use application::{StudioController, StudioUiAction};
pub use domain::{ServiceHealth, StudioTab};
