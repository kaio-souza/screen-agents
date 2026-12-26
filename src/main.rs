#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod alerts;
mod app;
mod applog;
mod autostart;
mod config;
mod cursor;
mod demo;
mod discovery;
mod hooks_install;
mod hotkey;
mod i18n;
mod messaging;
mod native;
mod pet;
mod server;
mod sprites;
mod transcripts;
mod tray;
mod updates;
#[cfg(windows)]
mod win_chrome;
mod world;

use std::sync::{Arc, Mutex};

const HELP: &str = "screen-agents — desktop pets for your Claude Code agents

USAGE:
  screen-agents [run] [--demo]    open the app (--demo: fake pets for testing)
  screen-agents gen-sprites [DIR] write the default spritesheet (default: ./assets)
  screen-agents hook [PORT]       (internal) forward a hook event to the app
  screen-agents hooks-snippet     print the hook configuration
  screen-agents install-hooks     merge the hooks into ~/.claude/settings.json (with backup)
  screen-agents uninstall-hooks   remove only the screen-agents hooks
  screen-agents uninstall         remove the hooks and the open-at-login entry

ENVIRONMENT:
  SCREEN_AGENTS_PORT       local port (default 47777)
  SCREEN_AGENTS_ASSETS     folder with spritesheet.png + animations.json
  SCREEN_AGENTS_CLAUDE     path to the claude executable
  SCREEN_AGENTS_WAYLAND=1  do not force XWayland on Linux
  SCREEN_AGENTS_PROFILE=1  print frame times";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("run");
    match cmd {
        "-h" | "--help" | "help" => println!("{HELP}"),
        "gen-sprites" => {
            let dir = args.get(1).cloned().unwrap_or_else(|| "assets".into());
            match sprites::write_assets(std::path::Path::new(&dir)) {
                Ok(()) => println!(
                    "sprites written to {dir}/ (spritesheet.png, spritesheet_guide.png, animations.json)"
                ),
                Err(e) => exit_err(&e),
            }
        }
        "hook" => hook_forward(args.get(1)),
        "hooks-snippet" => println!(
            "{}",
            serde_json::to_string_pretty(&hooks_install::snippet()).unwrap()
        ),
        "install-hooks" | "uninstall-hooks" => {
            let add = cmd == "install-hooks";
            match hooks_install::apply(add) {
                Ok(b) => {
                    let p = hooks_install::settings_path().unwrap();
                    println!(
                        "{} in {}",
                        if add {
                            "hooks installed"
                        } else {
                            "hooks removed"
                        },
                        p.display()
                    );
                    if let Some(b) = b {
                        println!("backup: {}", b.display());
                    }
                    if add {
                        println!(
                            "restart any open Claude Code sessions for the hooks to take effect."
                        );
                    }
                }
                Err(e) => exit_err(&e),
            }
        }
        "uninstall" => {
            if let Err(e) = hooks_install::apply(false) {
                exit_err(&e);
            }
            if let Err(e) = autostart::set(false) {
                exit_err(&format!("autostart: {e}"));
            }
            println!("hooks and open-at-login entry removed");
        }
        "run" | "--demo" => run(args.iter().any(|a| a == "--demo")),
        other => exit_err(&format!("unknown command: {other}\n\n{HELP}")),
    }
}

/// Called by Claude Code as a `command` hook: forwards the event (stdin) to the
/// app and prints the reply. App closed ⇒ exit 0 with no output (no error in Claude).
fn hook_forward(port_arg: Option<&String>) {
    use std::io::Read;
    let mut body = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut body);
    let port = port_arg
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(config::port);
    let tmux = std::env::var("TMUX_PANE").unwrap_or_default();
    if let Some(out) = forward(&body, port, &tmux) {
        print!("{out}");
    }
}

/// Sends `body` to the app on `port` and returns the reply JSON (if any).
pub fn forward(body: &[u8], port: u16, tmux: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::time::Duration;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    let tmux: String = tmux.chars().filter(|c| c.is_ascii_graphic()).collect();
    let head = format!(
        "POST /hook HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nX-Tmux-Pane: {tmux}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).ok()?;
    s.write_all(body).ok()?;
    let mut resp = Vec::new();
    let _ = s.read_to_end(&mut resp);
    let resp = String::from_utf8_lossy(&resp);
    let (_, b) = resp.split_once("\r\n\r\n")?;
    let b = b.trim();
    b.starts_with('{').then(|| b.to_string())
}

fn exit_err(e: &str) -> ! {
    eprintln!("screen-agents: {e}");
    std::process::exit(1)
}

fn run(demo: bool) {
    applog::init();
    // Wayland does not allow positioning windows: we use XWayland (see docs/07-platforms.md).
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("SCREEN_AGENTS_WAYLAND").as_deref() != Ok("1")
    {
        // SAFETY: no other threads exist yet.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
    let world = Arc::new(Mutex::new(world::World::default()));
    let config = Arc::new(Mutex::new(config::Config::load()));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Screen Agents")
            .with_app_id("screen-agents")
            .with_inner_size([460.0, 620.0])
            .with_transparent(true), // needed for the pets' transparent background
        // Every pet window swaps on the same thread: with vsync, N pets = N waits of
        // ~16 ms per frame (stutters when clicking/switching windows).
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let res = eframe::run_native(
        "Screen Agents",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, world, config, demo)))),
    );
    if let Err(e) = res {
        applog::line(&format!("failed to open the window: {e}"));
        exit_err(&format!("failed to open the window: {e}"));
    }
    applog::line("stop (window closed)");
}

#[cfg(test)]
mod tests {
    use super::forward;
    use std::io::{Read, Write};

    #[test]
    fn forward_is_silent_when_app_is_closed() {
        // free port: grab one and close it
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(forward(b"{}", port, ""), None);
    }

    #[test]
    fn forward_returns_app_response() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            // header and body arrive in separate writes: read until the body is in
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            while !req.ends_with(b"}") {
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "connection closed early");
                req.extend_from_slice(&buf[..n]);
            }
            let req = String::from_utf8_lossy(&req).to_string();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\n{\"ok\":true}  ")
                .unwrap();
            req
        });
        let out = forward(br#"{"hook_event_name":"Stop"}"#, port, "%3\r\nX: y");
        let req = t.join().unwrap();
        assert_eq!(out.as_deref(), Some(r#"{"ok":true}"#));
        assert!(req.starts_with("POST /hook"));
        assert!(req.contains("X-Tmux-Pane: %3X:y")); // no injected line break
        assert!(req.ends_with(r#"{"hook_event_name":"Stop"}"#));
    }
}
