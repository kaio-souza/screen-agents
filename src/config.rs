use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 47777;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Answer permissions from the pet (otherwise the terminal dialog is used).
    pub approve_via_pet: bool,
    /// How long the permission hook waits for a decision (max 90 s, see G11).
    pub permission_timeout_s: u64,
    /// Sprite scale (32 px frame × scale).
    pub scale: f32,
    /// Distance from the floor to the bottom of the monitor (taskbar / dock).
    pub floor_margin: f32,
    /// Maximum number of visible pets (G18).
    pub max_pets: usize,
    /// Pets fall asleep when idle.
    pub sleep_enabled: bool,
    /// Open together with the user's session.
    pub autostart: bool,
    /// Keep the Claude Code hooks installed automatically.
    pub manage_hooks: bool,
    /// Desktop notifications (waiting permissions, long tasks finishing).
    pub notifications: bool,
    /// Notify when a permission has waited this long (seconds).
    pub notify_after_s: u64,
    /// Play a sound when a task finishes or a permission is requested.
    pub sounds: bool,
    /// 0.0–1.0
    pub volume: f32,
    /// Global shortcut that hides/shows all pets ("" = none).
    pub hotkey: String,
    /// Look for a newer release on GitHub once a day.
    pub check_updates: bool,
    /// Skin folder name under <config>/screen-agents/skins ("" = default art).
    pub skin: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            approve_via_pet: true,
            permission_timeout_s: 60,
            scale: 2.5,
            floor_margin: 48.0,
            max_pets: 12,
            sleep_enabled: true,
            autostart: false,
            manage_hooks: true,
            notifications: true,
            notify_after_s: 20,
            sounds: false,
            volume: 0.5,
            hotkey: crate::hotkey::DEFAULT.into(),
            check_updates: true,
            skin: String::new(),
        }
    }
}

pub fn port() -> u16 {
    std::env::var("SCREEN_AGENTS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

pub fn hook_url() -> String {
    format!("http://127.0.0.1:{}/hook", port())
}

fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("screen-agents").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        let mut c: Config = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        c.sanitize();
        c
    }

    pub fn sanitize(&mut self) {
        self.permission_timeout_s = self.permission_timeout_s.clamp(5, 90);
        self.scale = (self.scale.clamp(1.0, 8.0) * 4.0).round() / 4.0;
        self.max_pets = self.max_pets.clamp(1, 50);
        self.floor_margin = self.floor_margin.clamp(0.0, 400.0);
        self.notify_after_s = self.notify_after_s.clamp(5, 600);
        self.volume = (self.volume.clamp(0.0, 1.0) * 20.0).round() / 20.0;
    }

    pub fn save(&self) {
        if let Some(p) = path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(s) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, s);
            }
        }
    }
}
