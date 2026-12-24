//! G8: discovers sessions opened before the app started, from recent transcripts.
//! Best-effort: the transcript format is not a public contract.

use crate::world::{LogKind, Origin, World};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::time::{Duration, SystemTime};

pub fn scan(world: &mut World, max_age: Duration) -> usize {
    let Some(root) =
        crate::hooks_install::settings_path().and_then(|p| p.parent().map(|d| d.join("projects")))
    else {
        return 0;
    };
    let Ok(projects) = std::fs::read_dir(root) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut n = 0;
    for proj in projects.flatten() {
        let Ok(files) = std::fs::read_dir(proj.path()) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let fresh = f
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .map(|age| age < max_age)
                .unwrap_or(false);
            if !fresh {
                continue;
            }
            let Some(sid) = p.file_stem().and_then(|s| s.to_str()).map(String::from) else {
                continue;
            };
            if world.get(&sid).is_some() {
                continue;
            }
            let cwd = read_cwd(&p).unwrap_or_default();
            let s = world.ensure(&sid, &cwd, Origin::Terminal);
            s.transcript_mark = f.metadata().map(|m| m.len()).unwrap_or(0);
            s.transcript = Some(p.clone());
            s.log(
                LogKind::Info,
                "found via transcript (real state shows up on the next event)",
            );
            n += 1;
        }
    }
    n
}

fn read_cwd(p: &std::path::Path) -> Option<String> {
    let f = std::fs::File::open(p).ok()?;
    BufReader::new(f)
        .lines()
        .take(50)
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
        .find_map(|v| v.get("cwd").and_then(Value::as_str).map(String::from))
}
