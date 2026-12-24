//! G31: `--demo` cria sessões falsas e cicla eventos, sem precisar do Claude Code.

use crate::server::Repaint;
use crate::world::World;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ev(sid: &str, cwd: &str, name: &str, extra: Value) -> Value {
    let mut v = json!({"hook_event_name": name, "session_id": sid, "cwd": cwd});
    v.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
    v
}

pub fn spawn(world: Arc<Mutex<World>>, repaint: Repaint) {
    std::thread::spawn(move || {
        let agents = [
            ("demo-1", "/home/demo/api-server"),
            ("demo-2", "/home/demo/frontend"),
            ("demo-3", "/home/demo/docs"),
            ("demo-4", "/home/demo/infra"),
        ];
        let script: Vec<(&str, Value)> = vec![
            ("UserPromptSubmit", json!({"prompt": "conserte os testes que estão falhando"})),
            ("PreToolUse", json!({"tool_name": "Grep", "tool_input": {"pattern": "fn handle_request"}})),
            ("PostToolUse", json!({"tool_name": "Grep"})),
            ("PreToolUse", json!({"tool_name": "Read", "tool_input": {"file_path": "/x/src/server.rs"}})),
            ("PostToolUse", json!({"tool_name": "Read"})),
            ("PreToolUse", json!({"tool_name": "Edit", "tool_input": {"file_path": "/x/src/server.rs"}})),
            ("PostToolUse", json!({"tool_name": "Edit"})),
            ("PreToolUse", json!({"tool_name": "Bash", "tool_input": {"command": "cargo test --all"}})),
            ("PostToolUseFailure", json!({"tool_name": "Bash", "error": "2 testes falharam"})),
            ("PreToolUse", json!({"tool_name": "Task", "tool_input": {"description": "investigar falha"}})),
            ("SubagentStart", json!({"agent_id": "sub-1", "agent_type": "Explore"})),
            ("PreToolUse", json!({"agent_id": "sub-1", "tool_name": "Grep", "tool_input": {"pattern": "assert_eq"}})),
            ("SubagentStop", json!({"agent_id": "sub-1"})),
            ("Notification", json!({"notification_type": "permission_prompt", "message": "Claude precisa da sua permissão para usar Bash"})),
            ("PreToolUse", json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}})),
            ("Stop", json!({"last_assistant_message": "Pronto! Os testes passam de novo."})),
            ("Notification", json!({"notification_type": "idle_prompt", "message": "esperando"})),
        ];
        {
            let mut w = world.lock().unwrap();
            for (sid, cwd) in agents {
                w.apply_hook(&ev(sid, cwd, "SessionStart", json!({"source": "startup", "model": "demo"})), None, false);
            }
            w.add_fake_permission("demo-4", "Bash", "$ terraform apply");
        }
        repaint();
        let mut step = vec![0usize, 4, 8, 12];
        loop {
            std::thread::sleep(Duration::from_millis(2500));
            let mut w = world.lock().unwrap();
            for (i, (sid, cwd)) in agents.iter().enumerate().take(3) {
                let (name, extra) = &script[step[i] % script.len()];
                w.apply_hook(&ev(sid, cwd, name, extra.clone()), None, false);
                step[i] += 1;
            }
            // demo-4 fica esperando permissão até alguém responder.
            if w.get("demo-4").map(|s| s.pending.is_empty()).unwrap_or(false) {
                w.apply_hook(&ev("demo-4", "/home/demo/infra", "Stop", json!({"last_assistant_message": "ok, obrigado!"})), None, false);
                w.add_fake_permission("demo-4", "Bash", "$ terraform apply");
            }
            drop(w);
            repaint();
        }
    });
}
