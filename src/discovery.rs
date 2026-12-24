//! G8: descobre sessões abertas antes do app iniciar, pelos transcripts recentes.
//! Best-effort: o formato do transcript não é um contrato público.

use crate::world::{LogKind, Origin, World};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::time::{Duration, SystemTime};

pub fn scan(world: &mut World, max_age: Duration) -> usize {
    let Some(root) = crate::hooks_install::settings_path().and_then(|p| p.parent().map(|d| d.join("projects"))) else {
        return 0;
    };
    let Ok(projects) = std::fs::read_dir(root) else { return 0 };
    let now = SystemTime::now();
    let mut n = 0;
    for proj in projects.flatten() {
        let Ok(files) = std::fs::read_dir(proj.path()) else { continue };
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
            let Some(sid) = p.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
            if world.get(&sid).is_some() {
                continue;
            }
            let cwd = read_cwd(&p).unwrap_or_default();
            let s = world.ensure(&sid, &cwd, Origin::Terminal);
            s.log(LogKind::Info, "descoberta pelo transcript (estado real aparece no próximo evento)");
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
