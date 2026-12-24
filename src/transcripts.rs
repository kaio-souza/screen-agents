//! Background reader for session transcripts (`transcript_path` in the hooks).
//! Runs off the UI thread and outside the world lock while doing file I/O.
//! - G4: Esc has no working hook, but appends "[Request interrupted by user…]".
//! - Token usage, summed from assistant messages, for the details window.
//!
//! Best-effort: the transcript format is not a public contract.

use crate::server::Repaint;
use crate::world::{Tokens, World};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const INTERRUPT: &str = "[Request interrupted by user";
/// Read at most this much per session per pass, so a huge first read is spread out.
const CHUNK: u64 = 4 * 1024 * 1024;

pub fn spawn(world: Arc<Mutex<World>>, repaint: Repaint) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if poll(&world) {
                repaint();
            }
        }
    });
}

struct Job {
    id: String,
    path: PathBuf,
    pos: u64,
    mark: u64,
    last_msg_id: String,
}

#[derive(Default)]
struct Found {
    end: u64,
    tokens: Tokens,
    last_msg_id: String,
    interrupted: bool,
}

/// One pass over every session. Returns true when something visible changed.
pub fn poll(world: &Mutex<World>) -> bool {
    let jobs: Vec<Job> = {
        let w = world.lock().unwrap();
        w.sessions
            .iter()
            .filter_map(|s| {
                Some(Job {
                    id: s.id.clone(),
                    path: s.transcript.clone()?,
                    pos: s.scan_pos,
                    mark: s.transcript_mark,
                    last_msg_id: s.last_msg_id.clone(),
                })
            })
            .collect()
    };
    let found: Vec<(String, Found)> = jobs
        .into_iter()
        .filter_map(|j| scan(&j.path, j.pos, j.mark, j.last_msg_id).map(|f| (j.id, f)))
        .collect();
    if found.is_empty() {
        return false;
    }
    let mut w = world.lock().unwrap();
    let mut changed = false;
    for (id, f) in found {
        let Some(s) = w.get_mut(&id) else { continue };
        s.scan_pos = f.end;
        s.last_msg_id = f.last_msg_id;
        if f.tokens != Tokens::default() {
            s.tokens.input += f.tokens.input;
            s.tokens.output += f.tokens.output;
            changed = true;
        }
        if f.interrupted && s.is_busy() {
            s.interrupted();
            changed = true;
        }
    }
    changed
}

/// Reads complete lines after `pos`. Interrupt markers count only after `mark`
/// (the transcript length at the last hook), so old ones are ignored.
fn scan(path: &Path, pos: u64, mark: u64, mut last_msg_id: String) -> Option<Found> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let pos = if len < pos { 0 } else { pos }; // rewritten/truncated
    if len == pos {
        return None;
    }
    f.seek(SeekFrom::Start(pos)).ok()?;
    let mut buf = Vec::new();
    f.take((len - pos).min(CHUNK)).read_to_end(&mut buf).ok()?;
    let cut = match buf.iter().rposition(|&b| b == b'\n') {
        Some(i) => i + 1,
        // One line longer than CHUNK: skip it rather than stall forever.
        None if buf.len() as u64 == CHUNK => buf.len(),
        None => return None,
    };
    let mut out = Found {
        end: pos + cut as u64,
        ..Default::default()
    };
    let mut off = pos;
    for line in buf[..cut].split(|&b| b == b'\n') {
        let start = off;
        off += line.len() as u64 + 1;
        if line.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(line);
        if start >= mark && text.contains(INTERRUPT) {
            out.interrupted = true;
        }
        if !text.contains("\"usage\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let msg = &v["message"];
        let Some(u) = msg.get("usage") else { continue };
        // A message is written once per content block, each with the same usage.
        let mid = msg["id"].as_str().unwrap_or_default();
        if !mid.is_empty() && mid == last_msg_id {
            continue;
        }
        last_msg_id = mid.to_string();
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        out.tokens.input +=
            n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens");
        out.tokens.output += n("output_tokens");
    }
    out.last_msg_id = last_msg_id;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::AgentState;
    use serde_json::json;
    use std::io::Write;

    fn ev(name: &str, path: &str) -> Value {
        json!({"hook_event_name": name, "session_id": "s1", "cwd": "/x/p", "transcript_path": path,
               "tool_name": "Bash", "tool_input": {"command": "sleep 9"}})
    }

    #[test]
    fn esc_idles_a_busy_pet_and_tokens_add_up() {
        let dir = std::env::temp_dir().join(format!("sa-tr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tp = dir.join("t.jsonl");
        let usage = |id: &str| {
            format!(
                "{{\"type\":\"assistant\",\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":10,\"cache_read_input_tokens\":90,\"output_tokens\":5}}}}}}\n"
            )
        };
        // An old interrupt, then one message written as two blocks.
        let old = "{\"type\":\"user\",\"text\":\"[Request interrupted by user] old\"}\n";
        std::fs::write(&tp, format!("{old}{}{}", usage("m1"), usage("m1"))).unwrap();
        let world = Mutex::new(World::default());
        let path = tp.to_str().unwrap();
        world
            .lock()
            .unwrap()
            .apply_hook(&ev("PreToolUse", path), None, true);

        assert!(poll(&world));
        {
            let w = world.lock().unwrap();
            let s = w.get("s1").unwrap();
            assert_eq!(
                s.state,
                AgentState::Bash,
                "markers before the last hook are ignored"
            );
            assert_eq!(
                s.tokens,
                Tokens {
                    input: 100,
                    output: 5
                }
            );
        }

        let mut f = std::fs::OpenOptions::new().append(true).open(&tp).unwrap();
        write!(f, "{}", usage("m2")).unwrap();
        writeln!(
            f,
            "{{\"type\":\"user\",\"text\":\"[Request interrupted by user for tool use]\"}}"
        )
        .unwrap();
        assert!(poll(&world));
        let w = world.lock().unwrap();
        let s = w.get("s1").unwrap();
        assert_eq!(s.state, AgentState::Idle);
        assert_eq!(
            s.tokens,
            Tokens {
                input: 200,
                output: 10
            }
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
