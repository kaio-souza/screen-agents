//! Agentes nativos: o app executa `claude -p` com saída `stream-json`.

use crate::server::Repaint;
use crate::world::{tool_state, tool_summary, AgentState, LogKind, Origin, World};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

pub const PERMISSION_MODES: &[&str] = &["default", "acceptEdits", "plan", "bypassPermissions"];

/// G25: `claude` pode não estar no PATH de apps gráficos.
pub fn find_claude() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SCREEN_AGENTS_CLAUDE") {
        return Some(PathBuf::from(p));
    }
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd", "claude"] } else { &["claude"] };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join(".local/bin"));
        dirs.push(h.join(".claude/local"));
        dirs.push(h.join(".npm-global/bin"));
    }
    dirs.push("/usr/local/bin".into());
    dirs.push("/opt/homebrew/bin".into());
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

pub struct NativeRequest {
    pub session_id: String,
    pub cwd: String,
    pub prompt: String,
    pub permission_mode: String,
    /// true = primeira mensagem (`--session-id`); false = continuar (`--resume`).
    pub first: bool,
}

/// Cria (se preciso) a sessão nativa e envia uma mensagem em background.
pub fn send(world: Arc<Mutex<World>>, repaint: Repaint, req: NativeRequest) -> Result<(), String> {
    let claude = find_claude().ok_or("não encontrei o executável `claude` (defina SCREEN_AGENTS_CLAUDE)")?;
    {
        let mut w = world.lock().unwrap();
        let s = w.ensure(&req.session_id, &req.cwd, Origin::Native);
        if s.native_busy {
            return Err("o agente ainda está respondendo".into()); // G26
        }
        s.origin = Origin::Native;
        s.native_busy = true;
        s.native_started = true;
        s.log(LogKind::User, &req.prompt);
        s.set_state(AgentState::Thinking);
        s.say("...");
        s.last_event = std::time::Instant::now();
    }
    repaint();

    let mut cmd = Command::new(claude);
    cmd.arg("-p").arg(&req.prompt);
    if req.first {
        cmd.args(["--session-id", &req.session_id]);
    } else {
        cmd.args(["--resume", &req.session_id]);
    }
    cmd.args(["--output-format", "stream-json", "--verbose", "--permission-mode", &req.permission_mode])
        .current_dir(&req.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let sid = req.session_id.clone();
    std::thread::spawn(move || {
        let result = cmd.spawn();
        let mut child = match result {
            Ok(c) => c,
            Err(e) => return finish(&world, &repaint, &sid, Err(format!("falha ao iniciar claude: {e}"))),
        };
        let stdout = child.stdout.take().unwrap();
        let mut final_result: Option<Result<String, String>> = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(r) = handle_stream(&world, &sid, &v) {
                final_result = Some(r);
            }
            repaint();
        }
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            use std::io::Read;
            let _ = e.read_to_string(&mut err);
        }
        let status = child.wait();
        let res = match final_result {
            Some(r) => r,
            None if status.as_ref().map(|s| s.success()).unwrap_or(false) => Ok(String::new()),
            None => Err(format!("claude saiu com erro: {}", crate::world::truncate(&err, 300))),
        };
        finish(&world, &repaint, &sid, res);
    });
    Ok(())
}

fn handle_stream(world: &Arc<Mutex<World>>, sid: &str, v: &Value) -> Option<Result<String, String>> {
    let mut w = world.lock().unwrap();
    let s = w.get_mut(sid)?;
    s.last_event = std::time::Instant::now();
    match v.get("type").and_then(Value::as_str) {
        Some("assistant") => {
            let content = v.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default();
            for c in content {
                match c.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        let t = c.get("text").and_then(Value::as_str).unwrap_or("");
                        if !t.trim().is_empty() {
                            s.log(LogKind::Assistant, t);
                            s.say(crate::world::truncate(&t.split_whitespace().collect::<Vec<_>>().join(" "), 90));
                        }
                    }
                    Some("tool_use") => {
                        let name = c.get("name").and_then(Value::as_str).unwrap_or("?");
                        let input = c.get("input").cloned().unwrap_or(Value::Null);
                        // Se os hooks estão instalados eles já registram; aqui garantimos o estado.
                        if s.state != AgentState::Waiting {
                            s.set_state(tool_state(name));
                        }
                        s.say(tool_summary(name, &input));
                    }
                    _ => {}
                }
            }
            None
        }
        Some("result") => {
            let text = v.get("result").and_then(Value::as_str).unwrap_or("").to_string();
            if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
                Some(Err(text))
            } else {
                Some(Ok(text))
            }
        }
        _ => None,
    }
}

fn finish(world: &Arc<Mutex<World>>, repaint: &Repaint, sid: &str, res: Result<String, String>) {
    if let Some(s) = world.lock().unwrap().get_mut(sid) {
        s.native_busy = false;
        match res {
            Ok(text) => {
                if !text.trim().is_empty() && s.log.back().map(|l| l.text.trim() != text.trim()).unwrap_or(true) {
                    s.log(LogKind::Assistant, &text);
                }
                s.set_state(AgentState::Done);
                if s.activity.is_empty() || s.activity == "..." {
                    s.say("pronto!");
                }
            }
            Err(e) => {
                s.log(LogKind::Error, &e);
                s.set_state(AgentState::Error);
                s.say("deu ruim :(");
            }
        }
    }
    repaint();
}
