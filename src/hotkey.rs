//! Global shortcut that hides/shows every pet (for presentations or screen
//! sharing). Configurable in the panel; an empty string disables it.

use crate::server::Repaint;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub const DEFAULT: &str = "Ctrl+Alt+H";

pub struct Hotkey {
    manager: Option<GlobalHotKeyManager>,
    current: Option<(String, HotKey)>,
    presses: Arc<AtomicU32>,
}

impl Hotkey {
    /// Must run on the main thread (Windows/macOS deliver hotkeys to its event loop).
    pub fn new(repaint: Repaint) -> Self {
        let presses = Arc::new(AtomicU32::new(0));
        let p = presses.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state() == HotKeyState::Pressed {
                p.fetch_add(1, Ordering::Relaxed);
                repaint();
            }
        }));
        let manager = GlobalHotKeyManager::new()
            .map_err(|e| crate::applog::line(&format!("global shortcut unavailable: {e}")))
            .ok();
        Self {
            manager,
            current: None,
            presses,
        }
    }

    /// (Re)registers `spec` if it changed. Returns an error to show in the panel.
    pub fn set(&mut self, spec: &str) -> Result<(), String> {
        let spec = spec.trim();
        if self.current.as_ref().map(|c| c.0.as_str()) == Some(spec) {
            return Ok(());
        }
        let Some(m) = &self.manager else {
            return Err("global shortcuts are not available here".into());
        };
        if let Some((_, old)) = self.current.take() {
            let _ = m.unregister(old);
        }
        if spec.is_empty() {
            self.current = Some((
                String::new(),
                HotKey::new(None, global_hotkey::hotkey::Code::F24),
            ));
            return Ok(());
        }
        let hk: HotKey = spec
            .parse()
            .map_err(|e| format!("invalid shortcut \"{spec}\": {e}"))?;
        // Remember it even on failure, so we don't retry every frame.
        let r = m
            .register(hk)
            .map_err(|e| format!("could not register {spec}: {e}"));
        self.current = Some((spec.to_string(), hk));
        r
    }

    /// Number of presses since the last call.
    pub fn take_presses(&self) -> u32 {
        self.presses.swap(0, Ordering::Relaxed)
    }
}
