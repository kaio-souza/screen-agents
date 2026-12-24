//! Domain model: Claude Code sessions and what each one is doing.

use crate::i18n::t;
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
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Bash => "running a command",
            Self::Reading => "reading",
            Self::Editing => "editing",
            Self::Working => "working",
            Self::Delegating => "delegating",
            Self::Waiting => "waiting for you",
            Self::Error => "error",
            Self::Done => "done",
            Self::Leaving => "leaving",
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
            Self::Native => "native".into(),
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
    /// The subagent's own state (drives the mini-pet).
    pub state: AgentState,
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
    /// Bubble text and when it was set.
    pub activity: String,
    pub activity_at: Instant,
    pub log: VecDeque<LogLine>,
    pub subagents: Vec<SubAgent>,
    pub pending: VecDeque<PendingPermission>,
    pub hidden: bool,
    pub native_busy: bool,
    pub native_started: bool,
    /// G4: the transcript, and how far we had read when the last hook arrived.
    /// Esc has no working hook, so we look for the interrupt marker it appends.
    pub transcript: Option<std::path::PathBuf>,
    pub transcript_mark: u64,
    pub transcript_checked: Instant,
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
        .unwrap_or_else(|| {
            if cwd.is_empty() {
                "?".into()
            } else {
                cwd.into()
            }
        })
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
            transcript: None,
            transcript_mark: 0,
            transcript_checked: now,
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
        self.log.push_back(LogLine {
            at: Instant::now(),
            kind,
            text: truncate(text.as_ref(), 4000),
        });
        while self.log.len() > LOG_MAX {
            self.log.pop_front();
        }
    }

    pub fn can_message(&self) -> Result<(), &'static str> {
        match &self.origin {
            Origin::Native if self.native_busy => Err("the agent is still answering"),
            Origin::Native | Origin::Tmux(_) => Ok(()),
            Origin::Terminal => {
                Err("plain terminal session: run Claude inside tmux, or use 'Continue as native'")
            }
        }
    }

    /// States that expire on their own (Error → Thinking, Done → Idle).
    pub fn tick(&mut self) {
        let age = self.state_since.elapsed();
        match self.state {
            AgentState::Error if age > Duration::from_secs(4) => {
                self.set_state(AgentState::Thinking)
            }
            AgentState::Done if age > Duration::from_secs(4) => self.set_state(AgentState::Idle),
            AgentState::Waiting if self.pending.is_empty() && age > Duration::from_secs(300) => {
                self.set_state(AgentState::Idle)
            }
            _ => {}
        }
        self.check_interrupt();
    }

    pub fn interrupted(&mut self) {
        self.log(LogKind::Info, "interrupted");
        self.set_state(AgentState::Idle);
        self.say(t("stopped"));
    }

    /// Remembers the transcript end, so only lines written after this event count.
    fn mark_transcript(&mut self, path: &str) {
        if !path.is_empty() {
            self.transcript = Some(path.into());
        }
        if let Some(p) = &self.transcript {
            self.transcript_mark = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        }
    }

    /// G4: a busy pet that went quiet may have been stopped with Esc. Reads only
    /// what was appended since the last hook, at most once a second.
    fn check_interrupt(&mut self) {
        // Esc also dismisses the terminal's own permission prompt (Waiting, no buttons).
        let busy = match self.state {
            AgentState::Idle | AgentState::Done | AgentState::Leaving => false,
            AgentState::Waiting => self.pending.is_empty(),
            _ => true,
        };
        if !busy
            || self.last_event.elapsed() < Duration::from_secs(1)
            || self.transcript_checked.elapsed() < Duration::from_secs(1)
        {
            return;
        }
        self.transcript_checked = Instant::now();
        let Some(p) = &self.transcript else { return };
        if let Some((text, end)) = read_tail(p, self.transcript_mark) {
            self.transcript_mark = end;
            if text.contains("[Request interrupted by user") {
                self.interrupted();
            }
        }
    }
}

/// Complete lines appended after `from` (capped at 256 KB), and the offset after them.
fn read_tail(p: &std::path::Path, from: u64) -> Option<(String, u64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    if len <= from {
        return None;
    }
    let start = from.max(len.saturating_sub(256 * 1024));
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.take(len - start).read_to_end(&mut buf).ok()?;
    let cut = buf.iter().rposition(|&b| b == b'\n')? + 1;
    buf.truncate(cut);
    Some((
        String::from_utf8_lossy(&buf).into_owned(),
        start + cut as u64,
    ))
}

/// Short summary of a tool call for the bubble.
pub fn tool_summary(tool: &str, input: &Value) -> String {
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("");
    let file = |k: &str| project_name(s(k));
    match tool {
        "Bash" => format!("$ {}", one_line(s("command"), 80)),
        "Read" | "NotebookRead" => format!("> reading {}", file("file_path")),
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            let f = if s("file_path").is_empty() {
                file("notebook_path")
            } else {
                file("file_path")
            };
            format!("* editing {f}")
        }
        "Write" => format!("* writing {}", file("file_path")),
        "Grep" => format!("> searching \"{}\"", one_line(s("pattern"), 40)),
        "Glob" => format!("> files {}", one_line(s("pattern"), 40)),
        "WebFetch" => format!("> web {}", one_line(s("url"), 50)),
        "WebSearch" => format!("> searching the web \"{}\"", one_line(s("query"), 40)),
        "Task" | "Agent" => format!("delegating: {}", one_line(s("description"), 50)),
        t if t.starts_with("mcp__") => {
            format!("{} ...", t.trim_start_matches("mcp__").replace("__", ":"))
        }
        t => format!("{t} ..."),
    }
}

pub fn tool_state(tool: &str) -> AgentState {
    match tool {
        "Bash" | "BashOutput" | "KillShell" => AgentState::Bash,
        "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" | "WebFetch" | "WebSearch" => {
            AgentState::Reading
        }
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
            // A terminal session that starts reporting tmux gets promoted (native never changes).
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

    /// Expires dead sessions (G3) and temporary states.
    pub fn tick(&mut self) {
        for s in &mut self.sessions {
            s.tick();
        }
        self.sessions.retain(|s| {
            let silent = s.last_event.elapsed();
            !(silent > Duration::from_secs(3 * 3600) && s.pending.is_empty() && !s.native_busy)
        });
    }

    /// Applies a hook event. Returns a `PermissionWait` when the caller must hold
    /// the HTTP response while waiting for the user's decision.
    pub fn apply_hook(
        &mut self,
        v: &Value,
        tmux_pane: Option<String>,
        ask_user: bool,
    ) -> Option<PermissionWait> {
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
        s.mark_transcript(&gs("transcript_path"));
        let model = gs("model");
        if !model.is_empty() {
            s.model = model;
        }

        // G2: subagent events update the mini-pet, not the parent.
        if !agent_id.is_empty()
            && event != "SubagentStart"
            && event != "SubagentStop"
            && event != "PermissionRequest"
        {
            let summary = if tool.is_empty() {
                event.clone()
            } else {
                tool_summary(&tool, &input)
            };
            if let Some(sa) = s.subagents.iter_mut().find(|a| a.id == agent_id) {
                sa.activity = summary;
                sa.state = match event.as_str() {
                    "PreToolUse" => tool_state(&tool),
                    "PostToolUseFailure" => AgentState::Error,
                    _ => AgentState::Thinking,
                };
            }
            if s.state != AgentState::Waiting {
                s.set_state(AgentState::Delegating);
            }
            return None;
        }

        match event.as_str() {
            "SessionStart" => {
                s.set_state(AgentState::Idle);
                s.log(LogKind::Info, format!("session started ({})", gs("source")));
                s.say(t("hi"));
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
                s.log(LogKind::Error, format!("{tool} failed: {e}"));
                s.set_state(AgentState::Error);
                s.say(format!("{tool} failed"));
            }
            "PermissionDenied" => {
                s.log(LogKind::Error, format!("permission denied: {tool}"));
                s.set_state(AgentState::Error);
                s.say(t("denied"));
            }
            "StopFailure" => {
                s.log(LogKind::Error, "the response failed");
                s.set_state(AgentState::Error);
                s.say(t("oops"));
            }
            "Interrupt" => s.interrupted(),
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
                    s.subagents.push(SubAgent {
                        id: agent_id,
                        agent_type: at.clone(),
                        activity: String::new(),
                        state: AgentState::Thinking,
                    });
                }
                s.log(LogKind::Info, format!("subagent started: {at}"));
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
                    s.say(t("done"));
                }
                s.subagents.clear();
                s.set_state(AgentState::Done);
            }
            "SessionEnd" => {
                s.log(LogKind::Info, format!("session ended ({})", gs("reason")));
                s.set_state(AgentState::Leaving);
                s.say(t("bye"));
            }
            "PermissionRequest" => {
                let mut summary = tool_summary(&tool, &input);
                // Request from a subagent: say which one.
                if !agent_id.is_empty() {
                    let who = s
                        .subagents
                        .iter()
                        .find(|a| a.id == agent_id)
                        .map(|a| a.agent_type.clone());
                    let who = who
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| "subagent".into());
                    summary = format!("[{who}] {summary}");
                }
                let detail = serde_json::to_string_pretty(&input).unwrap_or_default();
                s.log(LogKind::Tool, format!("asks permission: {summary}"));
                s.set_state(AgentState::Waiting);
                s.say(format!("{} {summary}", t("may_i")));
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
                return Some(PermissionWait {
                    session_id: sid,
                    perm_id: id,
                    rx,
                });
            }
            _ => {} // G6: unknown events are ignored
        }
        None
    }

    /// For manual testing: creates a pending request nobody is waiting on.
    pub fn add_fake_permission(&mut self, sid: &str, tool: &str, summary: &str) {
        self.next_perm_id += 1;
        let id = self.next_perm_id;
        let (tx, _rx) = mpsc::channel();
        if let Some(s) = self.get_mut(sid) {
            s.pending.push_back(PendingPermission {
                id,
                tool: tool.into(),
                summary: summary.into(),
                detail: summary.into(),
                tx,
            });
            s.set_state(AgentState::Waiting);
            s.say(format!("{} {summary}", t("may_i")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subagent_has_own_state_and_permission_names_it() {
        let mut w = World::default();
        w.apply_hook(&ev("SessionStart", json!({})), None, true);
        w.apply_hook(
            &ev(
                "SubagentStart",
                json!({"agent_id":"a1","agent_type":"Explore"}),
            ),
            None,
            true,
        );
        w.apply_hook(
            &ev(
                "PreToolUse",
                json!({"agent_id":"a1","tool_name":"Edit","tool_input":{"file_path":"/x/y.rs"}}),
            ),
            None,
            true,
        );
        assert_eq!(w.get("s1").unwrap().subagents[0].state, AgentState::Editing);
        w.apply_hook(
            &ev("PostToolUse", json!({"agent_id":"a1","tool_name":"Edit"})),
            None,
            true,
        );
        assert_eq!(
            w.get("s1").unwrap().subagents[0].state,
            AgentState::Thinking
        );
        let wait = w.apply_hook(
            &ev(
                "PermissionRequest",
                json!({"agent_id":"a1","tool_name":"Bash","tool_input":{"command":"ls"}}),
            ),
            None,
            true,
        );
        assert!(wait.is_some());
        assert!(
            w.get("s1").unwrap().pending[0]
                .summary
                .starts_with("[Explore] ")
        );
    }

    use serde_json::json;

    fn ev(name: &str, extra: Value) -> Value {
        let mut v = json!({"hook_event_name": name, "session_id": "s1", "cwd": "/home/x/proj"});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        v
    }

    #[test]
    fn esc_in_transcript_idles_a_busy_pet() {
        let dir = std::env::temp_dir().join(format!("sa-g4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tp = dir.join("t.jsonl");
        std::fs::write(
            &tp,
            "{\"type\":\"user\",\"text\":\"[Request interrupted by user] old\"}\n",
        )
        .unwrap();
        let mut w = World::default();
        let path = tp.to_str().unwrap();
        w.apply_hook(&ev("PreToolUse", json!({"tool_name":"Bash","tool_input":{"command":"sleep 9"},"transcript_path":path})), None, true);
        let back = Instant::now() - Duration::from_secs(2);
        let s = w.get_mut("s1").unwrap();
        (s.last_event, s.transcript_checked) = (back, back);
        s.tick();
        assert_eq!(
            s.state,
            AgentState::Bash,
            "markers written before the last hook are ignored"
        );
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(&tp).unwrap();
        writeln!(
            f,
            "{{\"type\":\"user\",\"text\":\"[Request interrupted by user for tool use]\"}}"
        )
        .unwrap();
        s.transcript_checked = back;
        s.tick();
        assert_eq!(s.state, AgentState::Idle);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn lifecycle() {
        let mut w = World::default();
        w.apply_hook(&ev("SessionStart", json!({"source":"startup"})), None, true);
        assert_eq!(w.get("s1").unwrap().project, "proj");
        w.apply_hook(
            &ev(
                "PreToolUse",
                json!({"tool_name":"Bash","tool_input":{"command":"ls -la"}}),
            ),
            None,
            true,
        );
        let s = w.get("s1").unwrap();
        assert_eq!(s.state, AgentState::Bash);
        assert_eq!(s.activity, "$ ls -la");
        w.apply_hook(
            &ev("Stop", json!({"last_assistant_message":"feito"})),
            None,
            true,
        );
        assert_eq!(w.get("s1").unwrap().state, AgentState::Done);
        w.apply_hook(&ev("SessionEnd", json!({"reason":"other"})), None, true);
        assert_eq!(w.get("s1").unwrap().state, AgentState::Leaving);
    }

    #[test]
    fn permission_roundtrip() {
        let mut w = World::default();
        let wait = w
            .apply_hook(
                &ev(
                    "PermissionRequest",
                    json!({"tool_name":"Bash","tool_input":{"command":"rm x"}}),
                ),
                None,
                true,
            )
            .unwrap();
        assert_eq!(w.get("s1").unwrap().pending.len(), 1);
        w.get("s1").unwrap().pending[0].answer(Decision::Allow);
        assert_eq!(wait.rx.recv().unwrap(), Decision::Allow);
        w.remove_pending("s1", wait.perm_id);
        assert!(w.get("s1").unwrap().pending.is_empty());
        // Off → does not hold the response.
        assert!(
            w.apply_hook(
                &ev("PermissionRequest", json!({"tool_name":"Bash"})),
                None,
                false
            )
            .is_none()
        );
    }

    #[test]
    fn subagent_events_do_not_hijack_parent() {
        let mut w = World::default();
        w.apply_hook(
            &ev(
                "SubagentStart",
                json!({"agent_id":"a1","agent_type":"Explore"}),
            ),
            None,
            true,
        );
        w.apply_hook(
            &ev(
                "PreToolUse",
                json!({"agent_id":"a1","tool_name":"Grep","tool_input":{"pattern":"foo"}}),
            ),
            None,
            true,
        );
        let s = w.get("s1").unwrap();
        assert_eq!(s.state, AgentState::Delegating);
        assert_eq!(s.subagents[0].activity, "> searching \"foo\"");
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
        w.apply_hook(
            &ev("PreToolUse", json!({"tool_name":"Read"})),
            Some("%3".into()),
            true,
        );
        assert_eq!(w.get("s1").unwrap().origin, Origin::Tmux("%3".into()));
    }
}
