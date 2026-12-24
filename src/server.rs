//! Local HTTP server that receives the hook events forwarded by `screen-agents hook`.

use crate::config::Config;
use crate::world::{Decision, World};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_BODY: u64 = 2 * 1024 * 1024; // G30

pub type Repaint = Arc<dyn Fn() + Send + Sync>;

pub fn decision_json(d: Decision) -> Value {
    match d {
        Decision::Allow => {
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
        }
        Decision::Deny => json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "Denied by the user via Screen Agents"}}}),
        Decision::Terminal => json!({}),
    }
}

/// Starts the server on a thread. A bind error goes to `world.server_error` (G27).
pub fn spawn(world: Arc<Mutex<World>>, config: Arc<Mutex<Config>>, repaint: Repaint) {
    let addr = format!("127.0.0.1:{}", crate::config::port());
    let server = match tiny_http::Server::http(&addr) {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("could not listen on {addr}: {e} (another instance running?)");
            eprintln!("screen-agents: {msg}");
            crate::applog::line(&msg);
            world.lock().unwrap().server_error = Some(msg);
            return;
        }
    };
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let (w, c, r) = (world.clone(), config.clone(), repaint.clone());
            std::thread::spawn(move || handle(req, w, c, r));
        }
    });
}

fn respond(req: tiny_http::Request, status: u16, body: String) {
    let header = tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap();
    let _ = req.respond(
        tiny_http::Response::from_string(body)
            .with_status_code(status)
            .with_header(header),
    );
}

fn handle(
    mut req: tiny_http::Request,
    world: Arc<Mutex<World>>,
    config: Arc<Mutex<Config>>,
    repaint: Repaint,
) {
    let url = req.url().to_string();
    match (req.method(), url.as_str()) {
        (tiny_http::Method::Get, "/health") => {
            let w = world.lock().unwrap();
            let sessions: Vec<Value> = w
                .sessions
                .iter()
                .map(|s| json!({"id": s.id, "project": s.project, "state": s.state.label(), "origin": s.origin.label(), "log": s.log.len()}))
                .collect();
            let body =
                json!({"ok": true, "events": w.events_received, "sessions": sessions}).to_string();
            drop(w);
            return respond(req, 200, body);
        }
        (tiny_http::Method::Post, "/hook") => {}
        _ => return respond(req, 404, "{}".into()),
    }
    let tmux = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("X-Tmux-Pane"))
        .map(|h| h.value.as_str().trim().to_string())
        .filter(|v| v.starts_with('%')); // an unset variable arrives empty or literal
    let mut body = String::new();
    if req
        .as_reader()
        .take(MAX_BODY)
        .read_to_string(&mut body)
        .is_err()
    {
        return respond(req, 400, "{}".into());
    }
    let Ok(v) = serde_json::from_str::<Value>(&body) else {
        return respond(req, 200, "{}".into());
    };
    let (ask, timeout) = {
        let c = config.lock().unwrap();
        (c.approve_via_pet, c.permission_timeout_s)
    };
    let wait = world.lock().unwrap().apply_hook(&v, tmux, ask);
    repaint();
    let Some(wait) = wait else {
        return respond(req, 200, "{}".into());
    };
    let decision = wait
        .rx
        .recv_timeout(Duration::from_secs(timeout))
        .unwrap_or(Decision::Terminal);
    {
        let mut w = world.lock().unwrap();
        w.remove_pending(&wait.session_id, wait.perm_id);
        if let Some(s) = w.get_mut(&wait.session_id) {
            let txt = match decision {
                Decision::Allow => "allowed from the pet",
                Decision::Deny => "denied from the pet",
                Decision::Terminal => "decision sent to the terminal",
            };
            s.log(crate::world::LogKind::Info, txt);
        }
    }
    repaint();
    respond(req, 200, decision_json(decision).to_string());
}
