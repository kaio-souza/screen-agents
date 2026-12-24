//! Modelo de domínio: sessões do Claude Code e o que cada uma está fazendo.

use serde_json::Value;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    Idle,
    Thinking,
    Bash,
    Reading,
    Editing,
    Working,
    Delegating,
    Waiting,
    Error,
    Done,
    Leaving,
}

impl AgentState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "ocioso",
            Self::Thinking => "pensando",
            Self::Bash => "rodando comando",
            Self::Reading => "lendo",
            Self::Editing => "editando",
            Self::Working => "trabalhando",
            Self::Delegating => "delegando",
            Self::Waiting => "esperando você",
            Self::Error => "erro",
            Self::Done => "terminou",
            Self::Leaving => "saindo",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Terminal,
    Tmux(String),
    Native,
}

impl Origin {
    pub fn label(&self) -> String {
        match self {
            Self::Terminal => "terminal".into(),
            Self::Tmux(p) => format!("tmux {p}"),
            Self::Native => "nativo".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
    Terminal,
}

pub struct PendingPermission {
    pub id: u64,
    pub tool: String,
    pub summary: String,
    pub detail: String,
    tx: Sender<Decision>,
}

impl PendingPermission {
    pub fn answer(&self, d: Decision) {
        let _ = self.tx.send(d);
    }
}

#[derive(Clone, Debug)]
pub struct SubAgent {
    pub id: String,
    pub agent_type: String,
    pub activity: String,
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub at: Instant,
    pub kind: LogKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    User,
    Assistant,
    Tool,
    Error,
    Info,
}

pub struct Session {
    pub id: String,
    pub cwd: String,
    pub project: String,
    pub model: String,
    pub origin: Origin,
    pub state: AgentState,
    pub state_since: Instant,
    pub last_event: Instant,
    /// Texto do balão e quando foi definido.
    pub activity: String,
    pub activity_at: Instant,
    pub log: VecDeque<LogLine>,
    pub subagents: Vec<SubAgent>,
    pub pending: VecDeque<PendingPermission>,
    pub hidden: bool,
    pub native_busy: bool,
    pub native_started: bool,
}

const LOG_MAX: usize = 200;

pub fn truncate(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n).collect();
        t.push('…');
        t
    }
}

fn one_line(s: &str, n: usize) -> String {
    truncate(&s.split_whitespace().collect::<Vec<_>>().join(" "), n)
}

pub fn project_name(cwd: &str) -> String {
    std::path::Path::new(cwd)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| if cwd.is_empty() { "?".into() } else { cwd.into() })
}

impl Session {
    pub fn new(id: &str, cwd: &str, origin: Origin) -> Self {
        let now = Instant::now();
        Self {
            id: id.into(),
            cwd: cwd.into(),
            project: project_name(cwd),
            model: String::new(),
            origin,
            state: AgentState::Idle,
            state_since: now,
            last_event: now,
            activity: String::new(),
            activity_at: now,
            log: VecDeque::new(),
            subagents: vec![],
            pending: VecDeque::new(),
            hidden: false,
            native_busy: false,
            native_started: false,
        }
    }

    pub fn set_state(&mut self, s: AgentState) {
        if self.state != s {
            self.state = s;
            self.state_since = Instant::now();
        }
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.activity = text.into();
        self.activity_at = Instant::now();
    }

    pub fn log(&mut self, kind: LogKind, text: impl AsRef<str>) {
        self.log.push_back(LogLine { at: Instant::now(), kind, text: truncate(text.as_ref(), 4000) });
        while self.log.len() > LOG_MAX {
            self.log.pop_front();
        }
    }

    pub fn can_message(&self) -> Result<(), &'static str> {
        match &self.origin {
            Origin::Native if self.native_busy => Err("o agente ainda está respondendo"),
            Origin::Native | Origin::Tmux(_) => Ok(()),
            Origin::Terminal => Err("sessão de terminal comum: rode o Claude dentro do tmux, ou use 'Continuar como nativo'"),
        }
    }

    /// Estados que expiram sozinhos (Error → Thinking, Done → Idle).
    pub fn tick(&mut self) {
        let age = self.state_since.elapsed();
        match self.state {
            AgentState::Error if age > Duration::from_secs(4) => self.set_state(AgentState::Thinking),
            AgentState::Done if age > Duration::from_secs(4) => self.set_state(AgentState::Idle),
            AgentState::Waiting if self.pending.is_empty() && age > Duration::from_secs(300) => {
                self.set_state(AgentState::Idle)
            }
            _ => {}
        }
    }
}

/// Resumo curto de uma chamada de ferramenta para o balão.
pub fn tool_summary(tool: &str, input: &Value) -> String {
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("");
    let file = |k: &str| project_name(s(k));
    match tool {
        "Bash" => format!("$ {}", one_line(s("command"), 80)),
        "Read" | "NotebookRead" => format!("> lendo {}", file("file_path")),
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            let f = if s("file_path").is_empty() { file("notebook_path") } else { file("file_path") };
            format!("* editando {f}")
        }
        "Write" => format!("* escrevendo {}", file("file_path")),
        "Grep" => format!("> procurando \"{}\"", one_line(s("pattern"), 40)),
        "Glob" => format!("> arquivos {}", one_line(s("pattern"), 40)),
        "WebFetch" => format!("> web {}", one_line(s("url"), 50)),
        "WebSearch" => format!("> pesquisando \"{}\"", one_line(s("query"), 40)),
        "Task" | "Agent" => format!("delegando: {}", one_line(s("description"), 50)),
        t if t.starts_with("mcp__") => format!("{} ...", t.trim_start_matches("mcp__").replace("__", ":")),
        t => format!("{t} ..."),
    }
}

pub fn tool_state(tool: &str) -> AgentState {
    match tool {
        "Bash" | "BashOutput" | "KillShell" => AgentState::Bash,
        "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" | "WebFetch" | "WebSearch" => AgentState::Reading,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => AgentState::Editing,
        "Task" | "Agent" => AgentState::Delegating,
        _ => AgentState::Working,
    }
}

#[derive(Default)]
pub struct World {
    pub sessions: Vec<Session>,
    pub events_received: u64,
    pub server_error: Option<String>,
    pub notice: Option<String>,
    next_perm_id: u64,
}

pub struct PermissionWait {
    pub session_id: String,
    pub perm_id: u64,
    pub rx: Receiver<Decision>,
}

impl World {
    pub fn get(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn ensure(&mut self, id: &str, cwd: &str, origin: Origin) -> &mut Session {
        if let Some(i) = self.sessions.iter().position(|s| s.id == id) {
            let s = &mut self.sessions[i];
            if s.cwd.is_empty() && !cwd.is_empty() {
                s.cwd = cwd.into();
                s.project = project_name(cwd);
            }
            // Uma sessão de terminal que passa a reportar tmux é promovida (nativa nunca muda).
            if let (Origin::Terminal, Origin::Tmux(_)) = (&s.origin, &origin) {
                s.origin = origin;
            }
            s
        } else {
            self.sessions.push(Session::new(id, cwd, origin));
            self.sessions.last_mut().unwrap()
        }
    }

    pub fn remove_pending(&mut self, session_id: &str, perm_id: u64) {
        if let Some(s) = self.get_mut(session_id) {
            s.pending.retain(|p| p.id != perm_id);
            if s.pending.is_empty() && s.state == AgentState::Waiting {
                s.set_state(AgentState::Thinking);
            }
        }
    }

    /// Expira sessões mortas (G3) e estados temporários.
    pub fn tick(&mut self) {
        for s in &mut self.sessions {
            s.tick();
        }
        self.sessions.retain(|s| {
            let silent = s.last_event.elapsed();
            !(silent > Duration::from_secs(3 * 3600) && s.pending.is_empty() && !s.native_busy)
        });
    }

    /// Aplica um evento de hook. Devolve um `PermissionWait` quando o chamador
    /// deve segurar a resposta HTTP esperando a decisão do usuário.
    pub fn apply_hook(&mut self, v: &Value, tmux_pane: Option<String>, ask_user: bool) -> Option<PermissionWait> {
        self.events_received += 1;
        let gs = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let event = gs("hook_event_name");
        let sid = gs("session_id");
        if sid.is_empty() {
            return None;
        }
        let cwd = gs("cwd");
        let origin = tmux_pane.map(Origin::Tmux).unwrap_or(Origin::Terminal);
        let agent_id = gs("agent_id");
        let tool = gs("tool_name");
        let input = v.get("tool_input").cloned().unwrap_or(Value::Null);

        let s = self.ensure(&sid, &cwd, origin);
        s.last_event = Instant::now();
        let model = gs("model");
        if !model.is_empty() {
            s.model = model;
        }

        // G2: eventos de subagente atualizam o mini-pet, não o pai.
        if !agent_id.is_empty() && event != "SubagentStart" && event != "SubagentStop" && event != "PermissionRequest" {
            let summary = if tool.is_empty() { event.clone() } else { tool_summary(&tool, &input) };
            if let Some(sa) = s.subagents.iter_mut().find(|a| a.id == agent_id) {
                sa.activity = summary;
            }
            if s.state != AgentState::Waiting {
                s.set_state(AgentState::Delegating);
            }
            return None;
        }

        match event.as_str() {
            "SessionStart" => {
                s.set_state(AgentState::Idle);
                s.log(LogKind::Info, format!("sessão iniciada ({})", gs("source")));
                s.say("oi!");
            }
            "UserPromptSubmit" => {
                let p = gs("prompt");
                s.log(LogKind::User, &p);
                s.set_state(AgentState::Thinking);
                s.say("...");
            }
            "PreToolUse" => {
                let sum = tool_summary(&tool, &input);
                s.log(LogKind::Tool, &sum);
                s.set_state(tool_state(&tool));
                s.say(sum);
            }
            "PostToolUse" => {
                if s.state != AgentState::Waiting {
                    s.set_state(AgentState::Thinking);
                }
            }
            "PostToolUseFailure" => {
                let e = gs("error");
                s.log(LogKind::Error, format!("{tool} falhou: {e}"));
                s.set_state(AgentState::Error);
                s.say(format!("{tool} falhou"));
            }
            "PermissionDenied" => {
                s.log(LogKind::Error, format!("permissão negada: {tool}"));
                s.set_state(AgentState::Error);
                s.say("permissão negada");
            }
            "StopFailure" => {
                s.log(LogKind::Error, "a resposta falhou");
                s.set_state(AgentState::Error);
                s.say("deu ruim :(");
            }
            "Interrupt" => {
                s.log(LogKind::Info, "interrompido");
                s.set_state(AgentState::Idle);
                s.say("parei.");
            }
            "Notification" => {
                let nt = gs("notification_type");
                let msg = gs("message");
                match nt.as_str() {
                    "permission_prompt" | "elicitation_dialog" | "agent_needs_input" => {
                        s.set_state(AgentState::Waiting);
                        if s.pending.is_empty() {
                            s.say(format!("! {}", one_line(&msg, 60)));
                        }
                    }
                    "idle_prompt" => s.set_state(AgentState::Idle),
                    _ => {}
                }
                if !msg.is_empty() {
                    s.log(LogKind::Info, msg);
                }
            }
            "SubagentStart" => {
                let at = gs("agent_type");
                if !s.subagents.iter().any(|a| a.id == agent_id) {
                    s.subagents.push(SubAgent { id: agent_id, agent_type: at.clone(), activity: String::new() });
                }
                s.log(LogKind::Info, format!("subagente iniciado: {at}"));
                s.set_state(AgentState::Delegating);
            }
            "SubagentStop" => {
                s.subagents.retain(|a| a.id != agent_id);
                if s.subagents.is_empty() && s.state == AgentState::Delegating {
                    s.set_state(AgentState::Thinking);
                }
            }
            "Stop" => {
                let m = gs("last_assistant_message");
                if !m.is_empty() {
                    s.log(LogKind::Assistant, &m);
                    s.say(one_line(&m, 90));
                } else {
                    s.say("pronto!");
                }
                s.subagents.clear();
                s.set_state(AgentState::Done);
            }
            "SessionEnd" => {
                s.log(LogKind::Info, format!("sessão encerrada ({})", gs("reason")));
                s.set_state(AgentState::Leaving);
                s.say("tchau!");
            }
            "PermissionRequest" => {
                let summary = tool_summary(&tool, &input);
                let detail = serde_json::to_string_pretty(&input).unwrap_or_default();
                s.log(LogKind::Tool, format!("pede permissão: {summary}"));
                s.set_state(AgentState::Waiting);
                s.say(format!("posso? {summary}"));
                if !ask_user {
                    return None;
                }
                self.next_perm_id += 1;
                let id = self.next_perm_id;
                let (tx, rx) = mpsc::channel();
                let s = self.get_mut(&sid).unwrap();
                s.pending.push_back(PendingPermission {
                    id,
                    tool: tool.clone(),
                    summary,
                    detail: truncate(&detail, 4000),
                    tx,
                });
                return Some(PermissionWait { session_id: sid, perm_id: id, rx });
            }
            _ => {} // G6: eventos desconhecidos são ignorados
        }
        None
    }

    /// Para testes manuais: cria uma pendência que ninguém está esperando.
    pub fn add_fake_permission(&mut self, sid: &str, tool: &str, summary: &str) {
        self.next_perm_id += 1;
        let id = self.next_perm_id;
        let (tx, _rx) = mpsc::channel();
        if let Some(s) = self.get_mut(sid) {
            s.pending.push_back(PendingPermission { id, tool: tool.into(), summary: summary.into(), detail: summary.into(), tx });
            s.set_state(AgentState::Waiting);
            s.say(format!("posso? {summary}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(name: &str, extra: Value) -> Value {
        let mut v = json!({"hook_event_name": name, "session_id": "s1", "cwd": "/home/x/proj"});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        v
    }

    #[test]
    fn lifecycle() {
        let mut w = World::default();
        w.apply_hook(&ev("SessionStart", json!({"source":"startup"})), None, true);
        assert_eq!(w.get("s1").unwrap().project, "proj");
        w.apply_hook(&ev("PreToolUse", json!({"tool_name":"Bash","tool_input":{"command":"ls -la"}})), None, true);
        let s = w.get("s1").unwrap();
        assert_eq!(s.state, AgentState::Bash);
        assert_eq!(s.activity, "$ ls -la");
        w.apply_hook(&ev("Stop", json!({"last_assistant_message":"feito"})), None, true);
        assert_eq!(w.get("s1").unwrap().state, AgentState::Done);
        w.apply_hook(&ev("SessionEnd", json!({"reason":"other"})), None, true);
        assert_eq!(w.get("s1").unwrap().state, AgentState::Leaving);
    }

    #[test]
    fn permission_roundtrip() {
        let mut w = World::default();
        let wait = w
            .apply_hook(&ev("PermissionRequest", json!({"tool_name":"Bash","tool_input":{"command":"rm x"}})), None, true)
            .unwrap();
        assert_eq!(w.get("s1").unwrap().pending.len(), 1);
        w.get("s1").unwrap().pending[0].answer(Decision::Allow);
        assert_eq!(wait.rx.recv().unwrap(), Decision::Allow);
        w.remove_pending("s1", wait.perm_id);
        assert!(w.get("s1").unwrap().pending.is_empty());
        // Desligado → não segura a resposta.
        assert!(w.apply_hook(&ev("PermissionRequest", json!({"tool_name":"Bash"})), None, false).is_none());
    }

    #[test]
    fn subagent_events_do_not_hijack_parent() {
        let mut w = World::default();
        w.apply_hook(&ev("SubagentStart", json!({"agent_id":"a1","agent_type":"Explore"})), None, true);
        w.apply_hook(&ev("PreToolUse", json!({"agent_id":"a1","tool_name":"Grep","tool_input":{"pattern":"foo"}})), None, true);
        let s = w.get("s1").unwrap();
        assert_eq!(s.state, AgentState::Delegating);
        assert_eq!(s.subagents[0].activity, "> procurando \"foo\"");
        w.apply_hook(&ev("SubagentStop", json!({"agent_id":"a1"})), None, true);
        assert!(w.get("s1").unwrap().subagents.is_empty());
    }

    #[test]
    fn tolerant_parsing() {
        let mut w = World::default();
        assert!(w.apply_hook(&json!({"weird": 1}), None, true).is_none());
        w.apply_hook(&ev("SomeFutureEvent", json!({})), None, true);
        assert_eq!(w.sessions.len(), 1);
    }

    #[test]
    fn tmux_origin_promotion() {
        let mut w = World::default();
        w.apply_hook(&ev("SessionStart", json!({})), None, true);
        w.apply_hook(&ev("PreToolUse", json!({"tool_name":"Read"})), Some("%3".into()), true);
        assert_eq!(w.get("s1").unwrap().origin, Origin::Tmux("%3".into()));
    }
}
