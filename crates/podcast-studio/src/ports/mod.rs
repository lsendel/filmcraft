//! Ports (hexagonal architecture interfaces) for AI & Podcast Studio.

use crate::domain::{ServiceHealth, ToolCallSpec};
use serde_json::Value;

/// Port implemented by `LoopbackMcpBackend` on native desktop and `NoopWebBackend` on `wasm32`.
pub trait StudioBackend: Send + Sync {
    fn check_health(&self) -> ServiceHealth;
    fn call_tool(&self, spec: &ToolCallSpec) -> Result<Value, String>;
    fn media_dir(&self) -> Option<String>;
}

/// Safe no-op backend used on `wasm32-unknown-unknown` and in pure UI tests.
#[derive(Default)]
pub struct NoopWebBackend;

impl StudioBackend for NoopWebBackend {
    fn check_health(&self) -> ServiceHealth {
        ServiceHealth::default()
    }

    fn call_tool(&self, _spec: &ToolCallSpec) -> Result<Value, String> {
        Err("AI & Podcast Studio local bridge is available on desktop builds only.".into())
    }

    fn media_dir(&self) -> Option<String> {
        None
    }
}
