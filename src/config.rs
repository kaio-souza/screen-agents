use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 47777;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Responder permissões pelo pet (senão o diálogo aparece no terminal).
    pub approve_via_pet: bool,
    /// Quanto tempo o hook de permissão espera pela decisão (máx. 90 s, ver G11).
    pub permission_timeout_s: u64,
    /// Escala dos sprites (frame 32 px × escala).
    pub scale: f32,
    /// Distância do chão até a base do monitor (barra de tarefas / dock).
    pub floor_margin: f32,
    /// Máximo de pets visíveis (G18).
    pub max_pets: usize,
    /// Pets dormem quando ociosos.
    pub sleep_enabled: bool,
    /// Abrir junto com a sessão do usuário.
    pub autostart: bool,
    /// Manter os hooks do Claude Code instalados automaticamente.
    pub manage_hooks: bool,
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
            autostart: true,
            manage_hooks: true,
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
