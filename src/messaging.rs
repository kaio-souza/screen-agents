//! Enviar mensagens para um agente, pelo canal disponível.

use crate::native::{self, NativeRequest};
use crate::server::Repaint;
use crate::world::{LogKind, Origin, World};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub fn send(world: Arc<Mutex<World>>, repaint: Repaint, session_id: &str, text: &str, permission_mode: &str) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("mensagem vazia".into());
    }
    let (origin, cwd, first) = {
        let w = world.lock().unwrap();
        let s = w.get(session_id).ok_or("sessão não encontrada")?;
        s.can_message().map_err(String::from)?;
        (s.origin.clone(), s.cwd.clone(), !s.native_started)
    };
    match origin {
        Origin::Native => native::send(
            world,
            repaint,
            NativeRequest {
                session_id: session_id.into(),
                cwd,
                prompt: text.into(),
                permission_mode: permission_mode.into(),
                first,
            },
        ),
        Origin::Tmux(pane) => {
            // G23: newline enviaria a mensagem antes da hora.
            let one = text.replace(['\r', '\n'], " ");
            let ok = Command::new("tmux").args(["send-keys", "-t", &pane, "-l", &one]).status();
            match ok {
                Ok(s) if s.success() => {}
                Ok(s) => return Err(format!("tmux falhou ({s})")),
                Err(e) => return Err(format!("não consegui rodar tmux: {e}")),
            }
            let _ = Command::new("tmux").args(["send-keys", "-t", &pane, "Enter"]).status();
            if let Some(s) = world.lock().unwrap().get_mut(session_id) {
                s.log(LogKind::Info, format!("enviado via tmux: {one}"));
            }
            repaint();
            Ok(())
        }
        Origin::Terminal => Err("sem canal para esta sessão".into()),
    }
}

/// G24: converte uma sessão de terminal em nativa (o usuário confirmou).
pub fn adopt_as_native(world: &Arc<Mutex<World>>, session_id: &str) {
    if let Some(s) = world.lock().unwrap().get_mut(session_id) {
        s.origin = Origin::Native;
        s.native_started = true; // próxima mensagem usa --resume
        s.log(LogKind::Info, "sessão adotada como nativa (claude --resume)");
    }
}
