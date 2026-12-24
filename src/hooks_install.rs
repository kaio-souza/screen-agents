//! Gera e mescla a configuração de hooks em `~/.claude/settings.json` (G28).

use serde_json::{json, Map, Value};
use std::path::PathBuf;

pub const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PermissionDenied",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

pub fn settings_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CLAUDE_CONFIG_DIR") {
        return Some(PathBuf::from(p).join("settings.json"));
    }
    dirs::home_dir().map(|h| h.join(".claude").join("settings.json"))
}

/// Marca que identifica nossos hooks `command`.
const MARK: &str = " hook #screen-agents";

fn exe_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "screen-agents".into())
}

/// Hook `command` (e não `http`): se o app não estiver rodando, o forwarder
/// sai em silêncio em vez de o Claude Code mostrar "connection refused".
fn our_group(event: &str, _url: &str) -> Value {
    let timeout = if event == "PermissionRequest" { 120 } else { 3 }; // G11
    json!({ "hooks": [{
        "type": "command",
        "command": format!("\"{}\"{MARK}", exe_path()),
        "timeout": timeout
    }]})
}

pub fn snippet() -> Value {
    let url = crate::config::hook_url();
    let mut hooks = Map::new();
    for e in EVENTS {
        hooks.insert(e.to_string(), json!([our_group(e, &url)]));
    }
    json!({ "hooks": hooks })
}

fn is_ours(group: &Value) -> bool {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .map(|hs| {
            hs.iter().any(|h| {
                if h.get("command").and_then(Value::as_str).map(|c| c.ends_with(MARK)).unwrap_or(false) {
                    return true;
                }
                // formato antigo (hook http) — removido ao reinstalar
                h.get("url")
                    .and_then(Value::as_str)
                    .map(|u| u.starts_with("http://127.0.0.1:") && u.ends_with("/hook") && h.get("allowedEnvVars").is_some())
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Remove nossos grupos e, se `add`, insere os atuais. Função pura (testável).
pub fn merge(mut settings: Value, add: bool) -> Value {
    if !settings.is_object() {
        settings = json!({});
    }
    let url = crate::config::hook_url();
    let root = settings.as_object_mut().unwrap();
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    let hooks = hooks.as_object_mut().unwrap();
    for (_, groups) in hooks.iter_mut() {
        if let Some(a) = groups.as_array_mut() {
            a.retain(|g| !is_ours(g));
        }
    }
    if add {
        for e in EVENTS {
            let a = hooks.entry(e.to_string()).or_insert_with(|| json!([]));
            if let Some(a) = a.as_array_mut() {
                a.push(our_group(e, &url));
            }
        }
    }
    hooks.retain(|_, g| g.as_array().map(|a| !a.is_empty()).unwrap_or(true));
    if hooks.is_empty() {
        root.remove("hooks");
    }
    settings
}

/// Instalado e apontando para este executável (o binário pode ter sido movido).
pub fn is_current() -> bool {
    let Some(p) = settings_path() else { return false };
    let Ok(s) = std::fs::read_to_string(p) else { return false };
    let Ok(v) = serde_json::from_str::<Value>(&s) else { return false };
    let want = format!("\"{}\"{MARK}", exe_path());
    EVENTS.iter().all(|e| {
        v.pointer(&format!("/hooks/{e}"))
            .and_then(Value::as_array)
            .map(|a| a.iter().any(|g| g.pointer("/hooks/0/command").and_then(Value::as_str) == Some(want.as_str())))
            .unwrap_or(false)
    })
}

pub fn is_installed() -> bool {
    let Some(p) = settings_path() else { return false };
    let Ok(s) = std::fs::read_to_string(p) else { return false };
    let Ok(v) = serde_json::from_str::<Value>(&s) else { return false };
    v.pointer("/hooks/PreToolUse").and_then(Value::as_array).map(|a| a.iter().any(is_ours)).unwrap_or(false)
}

/// Escreve com backup. Retorna o caminho do backup (se havia arquivo).
pub fn apply(add: bool) -> Result<Option<PathBuf>, String> {
    let path = settings_path().ok_or("não encontrei a pasta home")?;
    let (current, backup) = match std::fs::read_to_string(&path) {
        Ok(s) => {
            let v: Value = serde_json::from_str(&s).map_err(|e| format!("{} não é JSON válido: {e}", path.display()))?;
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let b = path.with_file_name(format!("settings.json.bak-{ts}"));
            std::fs::write(&b, &s).map_err(|e| format!("backup falhou: {e}"))?;
            (v, Some(b))
        }
        Err(_) => (json!({}), None),
    };
    let new = merge(current, add);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&new).unwrap() + "\n").map_err(|e| e.to_string())?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_is_idempotent_and_preserves_user_hooks() {
        let user = json!({
            "model": "opus",
            "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "echo hi" }] }] }
        });
        let once = merge(user.clone(), true);
        let twice = merge(once.clone(), true);
        assert_eq!(once, twice);
        assert_eq!(once["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
        assert_eq!(once["model"], "opus");
        let removed = merge(twice, false);
        assert_eq!(removed, user);
    }

    #[test]
    fn uninstall_cleans_empty() {
        let v = merge(json!({}), true);
        assert_eq!(merge(v, false), json!({}));
    }
}
