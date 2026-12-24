//! Checks GitHub once a day for a newer release and tells the panel.
//! Only the public "latest release" endpoint is called; nothing is sent.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://api.github.com/repos/kaio-souza/screen-agents/releases/latest";
pub const RELEASES: &str = "https://github.com/kaio-souza/screen-agents/releases/latest";
const EVERY: Duration = Duration::from_secs(24 * 3600);

/// Newer version tag found, if any (e.g. "v0.0.3").
pub type Latest = Arc<Mutex<Option<String>>>;

pub fn spawn(latest: Latest, repaint: crate::server::Repaint) {
    std::thread::spawn(move || {
        loop {
            if due() {
                match fetch() {
                    Ok(tag) => {
                        stamp();
                        if newer(&tag, env!("CARGO_PKG_VERSION")) {
                            *latest.lock().unwrap() = Some(tag);
                            repaint();
                        }
                    }
                    Err(e) => crate::applog::line(&format!("update check failed: {e}")),
                }
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

fn stamp_path() -> Option<std::path::PathBuf> {
    dirs::cache_dir().map(|d| d.join("screen-agents").join("last-update-check"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn due() -> bool {
    let last = stamp_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    now().saturating_sub(last) >= EVERY.as_secs()
}

fn stamp() {
    if let Some(p) = stamp_path() {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, now().to_string());
    }
}

fn fetch() -> Result<String, String> {
    // ring as the TLS backend (aws-lc needs CMake/NASM on Windows). Plain TLS to
    // a public API: no need for the post-quantum key exchange ring lacks.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let v: serde_json::Value = ureq::get(API)
        .header(
            "User-Agent",
            concat!("screen-agents/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    v["tag_name"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "no tag_name".into())
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(['.', '-', '+'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

/// "v0.1.0" vs "0.0.9" → true. Pre-release suffixes are ignored.
pub fn newer(tag: &str, current: &str) -> bool {
    parse(tag) > parse(current)
}

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions() {
        use super::newer;
        assert!(newer("v0.0.2", "0.0.1"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(!newer("v0.0.1", "0.0.1"));
        assert!(!newer("v0.0.1", "0.1.0"));
    }

    /// Hits the network: `cargo test -- --ignored live`
    #[test]
    #[ignore]
    fn live_fetch() {
        let tag = super::fetch().unwrap();
        assert!(tag.starts_with('v'), "{tag}");
    }
}
