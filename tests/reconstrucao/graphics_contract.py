"""AET-241. Core and Zephyr policy without a window, GPU, or user preferences."""
import unittest

from .selecao import ROOT, pilot


def exercise(features):
    core = ROOT / "src/core"
    zephyr = ROOT / "src/subsystems/zephyr"
    pilot(FIXTURE + "\nmod core { pub mod contracts { pub mod graphics {\n"
          + (core / "contracts/graphics.rs").read_text()
          + "\n} } pub mod app { pub use crate::display; pub mod graphics {\n"
          + (core / "app/graphics.rs").read_text()
          + "\n} } }\nmod subsystems { pub mod zephyr { mod lifecycle {\n"
          + (zephyr / "lifecycle.rs").read_text()
          + "\n} mod runtime {\n" + (zephyr / "runtime.rs").read_text()
          + "\n} pub use runtime::*; } }\n" + CHECKS, features=features)


class GraphicsContract(unittest.TestCase):
    def test_default_presenter(self):
        exercise(())

    def test_rust_presenter(self):
        exercise(("rust-window",))


FIXTURE = r"""
pub mod display {
    use crate::core::contracts::graphics::GraphicsEngine;
    pub fn graphics_engine() -> std::io::Result<GraphicsEngine> {
        if std::env::var_os("USE_ZEPHYR").is_some() { Ok(GraphicsEngine::Zephyr) }
        else { Err(std::io::ErrorKind::InvalidData.into()) }
    }
}
mod platforms { pub mod memory_pressure {
    pub enum PressureLevel { Normal, Warning, Critical }
    impl PressureLevel {
        pub fn current() -> Option<Self> { Some(Self::Warning) }
    }
} }
"""

CHECKS = r"""
use crate::core::{app::graphics::*, contracts::graphics::*};
use crate::subsystems::zephyr::DEFAULT_RETENTION;
use std::{io::ErrorKind, process::Command};
fn main() {
    if let Some(case) = std::env::args().nth(1) {
        let presented = presenter_backend();
        match case.as_str() {
            "default" | "swift" => assert_eq!(presented.unwrap(), PresenterBackend::SwiftAppKit),
            "rust" if cfg!(feature = "rust-window") => assert_eq!(presented.unwrap(), PresenterBackend::RustAppKit),
            "rust" => assert_eq!(presented.unwrap_err().kind(), ErrorKind::Unsupported),
            _ => assert_eq!(presented.unwrap_err().kind(), ErrorKind::InvalidInput),
        }
        assert_eq!(configured_engine(), if case == "swift" { GraphicsEngine::Zephyr } else { GraphicsEngine::Legacy });
        let session = session_for_current_pressure(backend_for_angle_request(true));
        let desc = session.descriptor();
        assert_eq!(desc.backend, GraphicsBackend::AngleMetal);
        assert_eq!(desc.presenter, if case == "rust" && cfg!(feature = "rust-window") {
            PresenterBackend::RustAppKit
        } else { PresenterBackend::SwiftAppKit });
        assert_eq!(session.state(), LifecycleState::Dormant);
        assert_eq!(desc.budget.max_outstanding_buffers, 256);
        assert_eq!(desc.budget.shader_cache_bytes, 16 << 20);
        return;
    }
    for case in ["default", "swift", "rust", "Rust", "swift "] {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.env_clear().arg(case);
        if case != "default" { child.env("AETHER_PRESENTER", case); }
        if case == "swift" { child.env("USE_ZEPHYR", "1"); }
        assert!(child.status().unwrap().success());
    }
    assert_eq!(zephyr_angle_arg(), "--zephyr=2500,1500,250,8,65536");
    assert_eq!(backend_for_angle_request(false), GraphicsBackend::Software);
    for e in [GraphicsEngine::Legacy, GraphicsEngine::Zephyr] {
        assert_eq!(GraphicsEngine::parse(&format!(" {} ", e.as_str().to_uppercase())), Some(e));
    }
    assert_eq!(GraphicsEngine::parse("other"), None);
    for (level, ms) in [(MemoryPressure::Normal, 2500), (MemoryPressure::Warning, 1500),
                        (MemoryPressure::Critical, 250)] {
        assert_eq!(DEFAULT_RETENTION.idle_ms_for(level), ms);
    }
    for n in 0u8..=255 {
        assert_eq!(LifecycleState::from_u8(n).map(|v| v as u8), (n <= 5).then_some(n));
    }
    assert!(LifecycleState::Dormant.can_transition_to(LifecycleState::Initializing));
    assert!(!LifecycleState::Released.can_transition_to(LifecycleState::Active));
    assert!(GraphicsComponent::ShaderCache.is_optional_under_warning());
    let err: std::io::Error = TransitionError {
        from: LifecycleState::Released, to: LifecycleState::Active
    }.into();
    assert_eq!(err.kind(), ErrorKind::Other);
    assert_eq!(err.to_string(), "graphics lifecycle: Released to Active");
}
"""
