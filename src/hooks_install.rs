//! Generates and merges the hook configuration into `~/.claude/settings.json` (G28).

use serde_json::{Map, Value, json};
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

/// Marker that identifies our `command` hooks.
const MARK: &str = " #screen-agents";

fn exe_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "screen-agents".into())
}

/// Installed command. The port is part of the command itself: the hook runs in
/// Claude Code's environment, which cannot see the app's `SCREEN_AGENTS_PORT`.
pub fn hook_command() -> String {
    format!("\"{}\" hook {}{MARK}", exe_path(), crate::config::port())
}

/// A `command` hook (not `http`): if the app is not running the forwarder
/// exits quietly instead of Claude Code showing "connection refused".
fn our_group(event: &str, _url: &str) -> Value {
    let timeout = if event == "PermissionRequest" { 120 } else { 3 }; // G11
    json!({ "hooks": [{
        "type": "command",
        "command": hook_command(),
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
                if h.get("command")
                    .and_then(Value::as_str)
                    .map(|c| c.ends_with(MARK))
                    .unwrap_or(false)
                {
                    return true;
                }
                // legacy format (http hook) — replaced on reinstall
                h.get("url")
                    .and_then(Value::as_str)
                    .map(|u| {
                        u.starts_with("http://127.0.0.1:")
                            && u.ends_with("/hook")
                            && h.get("allowedEnvVars").is_some()
                    })
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Removes our groups and, if `add`, inserts the current ones. Pure (testable).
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

/// Installed and pointing at this executable (the binary may have moved).
pub fn is_current() -> bool {
    let Some(p) = settings_path() else {
        return false;
    };
    let Ok(s) = std::fs::read_to_string(p) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&s) else {
        return false;
    };
    has_current(&v, &hook_command())
}

/// Every event has exactly the `want` command (pure, testable).
fn has_current(v: &Value, want: &str) -> bool {
    EVENTS.iter().all(|e| {
        v.pointer(&format!("/hooks/{e}"))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .any(|g| g.pointer("/hooks/0/command").and_then(Value::as_str) == Some(want))
            })
            .unwrap_or(false)
    })
}

pub fn is_installed() -> bool {
    let Some(p) = settings_path() else {
        return false;
    };
    let Ok(s) = std::fs::read_to_string(p) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&s) else {
        return false;
    };
    v.pointer("/hooks/PreToolUse")
        .and_then(Value::as_array)
        .map(|a| a.iter().any(is_ours))
        .unwrap_or(false)
}

/// Writes with a backup. Returns the backup path (if a file existed).
pub fn apply(add: bool) -> Result<Option<PathBuf>, String> {
    let path = settings_path().ok_or("home directory not found")?;
    let (current, backup) = match std::fs::read_to_string(&path) {
        Ok(s) => {
            let v: Value = serde_json::from_str(&s)
                .map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let b = path.with_file_name(format!("settings.json.bak-{ts}"));
            std::fs::write(&b, &s).map_err(|e| format!("backup failed: {e}"))?;
            (v, Some(b))
        }
        Err(_) => (json!({}), None),
    };
    let new = merge(current, add);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&new).unwrap() + "\n")
        .map_err(|e| e.to_string())?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_command_has_port_and_mark() {
        let c = hook_command();
        assert!(c.ends_with(MARK));
        assert_eq!(c.matches(" hook ").count(), 1, "{c}");
        // entries installed by older versions are still recognized as ours
        let old = json!({ "hooks": [{ "type": "command", "command": "\"/x/screen-agents\" hook #screen-agents" }] });
        assert!(is_ours(&old));
        assert!(c.contains(&format!(" hook {}", crate::config::port())));
        let g = our_group("Stop", "");
        assert!(is_ours(&g));
    }

    #[test]
    fn current_detection_and_legacy_http_cleanup() {
        let want = hook_command();
        let installed = merge(json!({}), true);
        assert!(has_current(&installed, &want));
        assert!(!has_current(
            &installed,
            "\"/somewhere/else\" hook 1 #screen-agents"
        ));
        assert!(!has_current(&json!({}), &want));
        // a legacy http entry is recognized as ours and replaced
        let legacy = json!({ "hooks": { "Stop": [{ "hooks": [{
            "type": "http", "url": "http://127.0.0.1:47777/hook", "allowedEnvVars": ["TMUX_PANE"] }] }] } });
        let upgraded = merge(legacy, true);
        assert_eq!(upgraded["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(upgraded["hooks"]["Stop"][0]["hooks"][0]["type"], "command");
    }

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
