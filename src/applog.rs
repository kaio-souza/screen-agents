//! File log: start/stop, errors and panics. Helps figure out why the app
//! closed. Lives at `<cache>/screen-agents/screen-agents.log`
//! (Linux: ~/.cache/screen-agents/, macOS: ~/Library/Caches/screen-agents/,
//! Windows: %LOCALAPPDATA%\screen-agents\). Never records prompts or commands (G29).

use std::io::Write;
use std::path::PathBuf;

const MAX_BYTES: u64 = 512 * 1024;

pub fn path() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("screen-agents").join("screen-agents.log"))
}

pub fn line(msg: &str) {
    let Some(p) = path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
    {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

/// Starts a new run: truncates the file if it got large and records panics.
pub fn init() {
    if let Some(p) = path()
        && std::fs::metadata(&p)
            .map(|m| m.len() > MAX_BYTES)
            .unwrap_or(false)
    {
        let _ = std::fs::remove_file(&p);
    }
    line(&format!(
        "start v{} pid {}",
        env!("CARGO_PKG_VERSION"),
        std::process::id()
    ));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        line(&format!("PANIC: {info}\n{bt}"));
        default(info);
    }));
}
