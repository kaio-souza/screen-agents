//! Start together with the user's session, with no manual steps.
//!
//! Linux: `~/.config/autostart/screen-agents.desktop` (GNOME, KDE, XFCE…)
//! macOS: `~/Library/LaunchAgents/com.screen-agents.plist`
//! Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::path::PathBuf;

fn exe() -> Option<String> {
    std::env::current_exe()
        .ok()?
        .canonicalize()
        .ok()
        .map(|p| p.display().to_string())
}

#[cfg(target_os = "linux")]
fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart").join("screen-agents.desktop"))
}

#[cfg(target_os = "macos")]
fn file() -> Option<PathBuf> {
    dirs::home_dir().map(|d| d.join("Library/LaunchAgents/com.screen-agents.plist"))
}

#[cfg(target_os = "linux")]
fn content(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Screen Agents\nComment=Desktop pets for your Claude Code agents\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\nX-GNOME-Autostart-Delay=5\nNoDisplay=false\nTerminal=false\n"
    )
}

#[cfg(target_os = "macos")]
fn content(exe: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.screen-agents</string>
<key>ProgramArguments</key><array><string>{exe}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
    )
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn set(on: bool) -> Result<(), String> {
    let f = file().ok_or("config directory not found")?;
    if !on {
        let _ = std::fs::remove_file(&f);
        return Ok(());
    }
    let exe = exe().ok_or("could not locate the executable")?;
    let want = content(&exe);
    if std::fs::read_to_string(&f).ok().as_deref() == Some(want.as_str()) {
        return Ok(()); // already up to date
    }
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&f, want).map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
pub fn set(on: bool) -> Result<(), String> {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut cmd = std::process::Command::new("reg");
    if on {
        let exe = exe().ok_or("could not locate the executable")?;
        let exe = exe.trim_start_matches(r"\\?\").to_string();
        cmd.args([
            "add",
            KEY,
            "/v",
            "ScreenAgents",
            "/t",
            "REG_SZ",
            "/d",
            &format!("\"{exe}\""),
            "/f",
        ]);
    } else {
        cmd.args(["delete", KEY, "/v", "ScreenAgents", "/f"]);
    }
    cmd.output().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn set(_on: bool) -> Result<(), String> {
    Err("autostart is not supported on this platform".into())
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn entry_points_to_the_executable() {
        let c = content("/opt/screen agents/screen-agents");
        assert!(c.contains("/opt/screen agents/screen-agents"));
        #[cfg(target_os = "linux")]
        assert!(c.contains("Exec=\"/opt/screen agents/screen-agents\""));
        #[cfg(target_os = "macos")]
        assert!(c.contains("<key>RunAtLoad</key><true/>"));
    }
}
