#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod cursor;
mod demo;
mod discovery;
mod hooks_install;
mod messaging;
mod native;
mod pet;
mod server;
mod sprites;
mod world;

use std::sync::{Arc, Mutex};

const HELP: &str = "screen-agents — bichinhos na tela para seus agentes do Claude Code

USO:
  screen-agents [run] [--demo]   abre o app (--demo: pets falsos para testar)
  screen-agents gen-sprites [DIR] gera o spritesheet placeholder (padrão: ./assets)
  screen-agents hook             (uso interno) encaminha um evento de hook ao app
  screen-agents hooks-snippet    imprime a configuração de hooks
  screen-agents install-hooks    mescla os hooks em ~/.claude/settings.json (com backup)
  screen-agents uninstall-hooks  remove apenas os hooks do screen-agents

VARIÁVEIS:
  SCREEN_AGENTS_PORT     porta local (padrão 47777)
  SCREEN_AGENTS_ASSETS   pasta com spritesheet.png + animations.json
  SCREEN_AGENTS_CLAUDE   caminho do executável claude
  SCREEN_AGENTS_WAYLAND=1  não forçar XWayland no Linux";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("run");
    match cmd {
        "-h" | "--help" | "help" => println!("{HELP}"),
        "gen-sprites" => {
            let dir = args.get(1).cloned().unwrap_or_else(|| "assets".into());
            match sprites::write_assets(std::path::Path::new(&dir)) {
                Ok(()) => println!("sprites gerados em {dir}/ (spritesheet.png, spritesheet_guide.png, animations.json)"),
                Err(e) => exit_err(&e),
            }
        }
        "hook" => hook_forward(),
        "hooks-snippet" => println!("{}", serde_json::to_string_pretty(&hooks_install::snippet()).unwrap()),
        "install-hooks" | "uninstall-hooks" => {
            let add = cmd == "install-hooks";
            match hooks_install::apply(add) {
                Ok(b) => {
                    let p = hooks_install::settings_path().unwrap();
                    println!("{} em {}", if add { "hooks instalados" } else { "hooks removidos" }, p.display());
                    if let Some(b) = b {
                        println!("backup: {}", b.display());
                    }
                    if add {
                        println!("reinicie as sessões do Claude Code abertas para os hooks valerem.");
                    }
                }
                Err(e) => exit_err(&e),
            }
        }
        "run" | "--demo" => run(args.iter().any(|a| a == "--demo")),
        other => exit_err(&format!("comando desconhecido: {other}\n\n{HELP}")),
    }
}

/// Chamado pelo Claude Code como hook `command`: repassa o evento (stdin) ao app
/// e imprime a resposta. App fechado ⇒ sai 0 sem saída (sem erro no Claude).
fn hook_forward() {
    use std::io::{Read, Write};
    use std::time::Duration;
    let mut body = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut body);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], config::port()));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else { return };
    let tmux = std::env::var("TMUX_PANE").unwrap_or_default();
    let head = format!(
        "POST /hook HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nX-Tmux-Pane: {tmux}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if s.write_all(head.as_bytes()).and_then(|_| s.write_all(&body)).is_err() {
        return;
    }
    let mut resp = Vec::new();
    let _ = s.read_to_end(&mut resp);
    let resp = String::from_utf8_lossy(&resp);
    if let Some((_, b)) = resp.split_once("\r\n\r\n") {
        let b = b.trim();
        if b.starts_with('{') {
            print!("{b}");
        }
    }
}

fn exit_err(e: &str) -> ! {
    eprintln!("screen-agents: {e}");
    std::process::exit(1)
}

fn run(demo: bool) {
    // Wayland não permite posicionar janelas: usamos XWayland (ver docs/07-plataformas.md).
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var("SCREEN_AGENTS_WAYLAND").as_deref() != Ok("1") {
        // SAFETY: ainda não há outras threads.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
    let world = Arc::new(Mutex::new(world::World::default()));
    let config = Arc::new(Mutex::new(config::Config::load()));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Screen Agents")
            .with_app_id("screen-agents")
            .with_inner_size([460.0, 620.0])
            .with_transparent(true), // necessário para os pets terem fundo transparente
        // Cada janela de pet faz swap no mesmo thread: com vsync, N pets = N esperas de
        // ~16 ms por frame (travadas ao clicar/trocar de janela).
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    let res = eframe::run_native(
        "Screen Agents",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, world, config, demo)))),
    );
    if let Err(e) = res {
        exit_err(&format!("falha ao abrir a janela: {e}"));
    }
}
