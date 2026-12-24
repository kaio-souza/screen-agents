//! UI loop: control panel, pet windows and the details window.

use crate::config::Config;
use crate::i18n::t as tr;
use crate::pet::{Bounds, Pet};
use crate::server::Repaint;
use crate::sprites::Sheet;
use crate::world::{AgentState, Decision, LogKind, Origin, World};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const BUBBLE_W: f32 = 250.0;
const BUBBLE_INFO_H: f32 = 62.0;
const BUBBLE_PERM_H: f32 = 104.0;
const BUBBLE_SECS: f32 = 4.0;

struct NewAgentForm {
    cwd: String,
    prompt: String,
    mode: usize,
}

/// What the UI needs from a session for one frame (copied out of the lock).
struct View {
    id: String,
    project: String,
    state: AgentState,
    bubble: Option<String>,
    perm: Option<(u64, String, usize)>,
    /// State of each subagent (one mini-pet each).
    minis: Vec<AgentState>,
    color: Color32,
}

pub struct App {
    world: Arc<Mutex<World>>,
    config: Arc<Mutex<Config>>,
    repaint: Repaint,
    sheet: Sheet,
    /// One texture per body shade (sprites::SHADES).
    textures: Vec<TextureHandle>,
    pets: Vec<Pet>,
    hovered: HashMap<String, f64>,
    drag_grab: HashMap<String, Vec2>,
    /// Frames since each pet's bubble appeared.
    bubble_frames: HashMap<String, u32>,
    last_frame: Option<std::time::Instant>,
    selected: Option<String>,
    message: String,
    confirm_adopt: bool,
    form: NewAgentForm,
    status: String,
    hooks_installed: bool,
    last_t: f64,
    last_level: f64,
    #[cfg(windows)]
    chrome_pets: usize,
    monitor: Vec2,
    alerts: crate::alerts::Alerts,
    hotkey: crate::hotkey::Hotkey,
    hotkey_error: Option<String>,
    /// All pets hidden with the global shortcut.
    all_hidden: bool,
    latest: crate::updates::Latest,
    /// Skin the textures were built from.
    skin: String,
    tray: crate::tray::Tray,
}

/// First run (or moved binary): installs/updates the hooks and autostart on
/// its own so no command is needed. Returns a notice for the panel.
fn startup_setup(cfg: &Config) -> Option<String> {
    let mut msgs = vec![];
    if cfg.manage_hooks && !crate::hooks_install::is_current() {
        match crate::hooks_install::apply(true) {
            Ok(_) => msgs.push("Claude Code hooks installed. Open (or restart) a Claude Code session to see your pet.".to_string()),
            Err(e) => msgs.push(format!("Could not install the hooks: {e}")),
        }
    }
    if cfg.autostart
        && let Err(e) = crate::autostart::set(true)
    {
        msgs.push(format!("autostart: {e}"));
    }
    for m in &msgs {
        crate::applog::line(m);
    }
    (!msgs.is_empty()).then(|| msgs.join("\n"))
}

/// Sprite sheet plus one texture per body shade (sprites::SHADES).
fn load_art(ctx: &egui::Context, skin: &str) -> (Sheet, Vec<TextureHandle>) {
    let sheet = crate::sprites::load_skin(skin);
    let textures = crate::sprites::SHADES
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let rgba = crate::sprites::shaded(&sheet.rgba, *k);
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw(),
            );
            ctx.load_texture(format!("spritesheet-{i}"), img, TextureOptions::NEAREST) // G15
        })
        .collect();
    (sheet, textures)
}

/// Opens a folder in the system file manager.
fn open_folder(p: &std::path::Path) {
    let _ = std::fs::create_dir_all(p);
    #[cfg(target_os = "linux")]
    let cmd = "xdg-open";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(windows)]
    let cmd = "explorer";
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

/// Mini-pet animation for the subagent's state.
fn mini_anim(st: AgentState) -> &'static str {
    match st {
        AgentState::Reading => "read",
        AgentState::Editing => "edit",
        AgentState::Bash | AgentState::Working => "typing",
        AgentState::Error => "error",
        AgentState::Thinking | AgentState::Delegating => "think",
        _ => "idle",
    }
}

/// Color that identifies the pet in the panel: its body shade (or the project
/// color when the art uses tint).
fn pet_color(pets: &[Pet], id: &str, cwd: &str, tint: bool) -> Color32 {
    if tint {
        return project_color(cwd);
    }
    let shade = pets
        .iter()
        .find(|p| p.session_id == id)
        .map(|p| p.shade)
        .unwrap_or(0);
    let [r, g, b] = crate::sprites::body_color(shade);
    Color32::from_rgb(r, g, b)
}

pub fn project_color(cwd: &str) -> Color32 {
    let mut h: u32 = 2166136261;
    for b in cwd.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let hue = (h % 360) as f32 / 360.0;
    egui::ecolor::Hsva::new(hue, 0.45, 1.0, 1.0).into()
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        world: Arc<Mutex<World>>,
        config: Arc<Mutex<Config>>,
        demo: bool,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        let repaint: Repaint = Arc::new(move || ctx.request_repaint());
        crate::server::spawn(world.clone(), config.clone(), repaint.clone());
        crate::transcripts::spawn(world.clone(), repaint.clone());
        {
            let mut w = world.lock().unwrap();
            let n = crate::discovery::scan(&mut w, std::time::Duration::from_secs(600));
            if n > 0 {
                w.notice = Some(format!("{n} recent session(s) found via transcripts"));
            }
        }
        if demo {
            crate::demo::spawn(world.clone(), repaint.clone());
        }
        let startup = startup_setup(&config.lock().unwrap());
        if let Some(msg) = startup {
            let mut w = world.lock().unwrap();
            w.notice = Some(match w.notice.take() {
                Some(n) => format!("{msg}\n{n}"),
                None => msg,
            });
        }
        let skin = config.lock().unwrap().skin.clone();
        let (sheet, textures) = load_art(&cc.egui_ctx, &skin);
        let tray = {
            // Tray icon: the first idle frame of the art, cropped from the sheet.
            let a = sheet.anim("idle");
            let (fw, fh) = (sheet.meta.frame_w, sheet.meta.frame_h);
            let frame = image::imageops::crop_imm(&sheet.rgba, 0, a.row * fh, fw, fh).to_image();
            let icon =
                image::imageops::resize(&frame, 64, 64, image::imageops::FilterType::Nearest);
            crate::tray::Tray::new(icon.into_raw(), 64, repaint.clone())
        };
        let hotkey_repaint = repaint.clone();
        let latest = crate::updates::Latest::default();
        if config.lock().unwrap().check_updates {
            crate::updates::spawn(latest.clone(), repaint.clone());
        }
        let home = dirs::home_dir()
            .map(|h| h.display().to_string())
            .unwrap_or_default();
        Self {
            world,
            config,
            repaint,
            status: format!("sprites: {}", sheet.source),
            sheet,
            textures,
            pets: vec![],
            hovered: HashMap::new(),
            drag_grab: HashMap::new(),
            bubble_frames: HashMap::new(),
            last_frame: None,
            selected: None,
            message: String::new(),
            confirm_adopt: false,
            form: NewAgentForm {
                cwd: home,
                prompt: String::new(),
                mode: 0,
            },
            hooks_installed: crate::hooks_install::is_installed(),
            last_t: 0.0,
            last_level: 0.0,
            #[cfg(windows)]
            chrome_pets: 0,
            monitor: vec2(1920.0, 1080.0),
            alerts: Default::default(),
            hotkey: crate::hotkey::Hotkey::new(hotkey_repaint),
            hotkey_error: None,
            all_hidden: false,
            latest,
            skin,
            tray,
        }
    }

    fn bounds(&self, cfg: &Config) -> Bounds {
        Bounds {
            width: self.monitor.x,
            floor: self.monitor.y - cfg.floor_margin,
        }
    }

    fn answer(&self, sid: &str, perm_id: u64, d: Decision) {
        let w = self.world.lock().unwrap();
        if let Some(p) = w
            .get(sid)
            .and_then(|s| s.pending.iter().find(|p| p.id == perm_id))
        {
            p.answer(d);
        }
    }

    /// Syncs pets with sessions and builds this frame's views.
    fn sync(&mut self, cfg: &Config) -> Vec<View> {
        let size = (self.sheet.meta.frame_w as f32 * cfg.scale).round();
        let bounds = self.bounds(cfg);
        let mut w = self.world.lock().unwrap();
        w.tick();
        self.alerts.update(&w.sessions, cfg);
        // Pets that finished leaving take their session with them.
        let gone: Vec<String> = self
            .pets
            .iter()
            .filter(|p| p.gone)
            .map(|p| p.session_id.clone())
            .collect();
        w.sessions.retain(|s| !gone.contains(&s.id));
        let visible: Vec<&crate::world::Session> = w
            .sessions
            .iter()
            .filter(|s| !s.hidden)
            .take(cfg.max_pets)
            .collect();
        self.pets
            .retain(|p| visible.iter().any(|s| s.id == p.session_id));
        for s in &visible {
            if !self.pets.iter().any(|p| p.session_id == s.id) {
                // Least-used shade among current pets (so several don't blend together).
                let n = crate::sprites::SHADES.len();
                let shade = (0..n)
                    .min_by_key(|i| (self.pets.iter().filter(|p| p.shade == *i).count(), *i))
                    .unwrap_or(0);
                let mut pet = Pet::new(&s.id, bounds, size);
                pet.shade = shade;
                self.pets.push(pet);
            }
        }
        for p in &mut self.pets {
            if (p.size - size).abs() > 0.1 {
                p.pos.y += p.size - size;
                p.size = size;
            }
        }
        visible
            .iter()
            .map(|s| {
                let fresh = s.activity_at.elapsed().as_secs_f32() < BUBBLE_SECS * 2.0;
                let perm = s
                    .pending
                    .front()
                    .map(|p| (p.id, p.summary.clone(), s.pending.len()));
                let bubble = if perm.is_some() {
                    None
                } else if self.hovered.contains_key(&s.id) {
                    let sub = s
                        .subagents
                        .first()
                        .map(|a| format!("\n+ {}: {}", a.agent_type, a.activity))
                        .unwrap_or_default();
                    let act = if s.activity.is_empty() {
                        String::new()
                    } else {
                        format!("\n{}", s.activity)
                    };
                    let mut stats = String::new();
                    if let Some(b) = s.busy_since {
                        stats += &format!(" · {}", fmt_duration(b.elapsed().as_secs()));
                    }
                    if s.tokens.input + s.tokens.output > 0 {
                        stats += &format!(" · {} tok", fmt_count(s.tokens.input + s.tokens.output));
                    }
                    Some(format!(
                        "{} — {}{stats}{}{}",
                        s.project,
                        s.state.label(),
                        act,
                        sub
                    ))
                } else if s.activity.is_empty() {
                    None
                } else if s.state == AgentState::Waiting {
                    // needs something
                    Some(s.activity.clone())
                } else if fresh && matches!(s.state, AgentState::Done | AgentState::Error) {
                    // finished with an answer (or failed)
                    Some(s.activity.clone())
                } else {
                    None
                };
                View {
                    id: s.id.clone(),
                    project: s.project.clone(),
                    state: s.state,
                    bubble,
                    perm,
                    minis: s.subagents.iter().map(|a| a.state).collect(),
                    color: project_color(&s.cwd),
                }
            })
            .collect()
    }

    fn simulate(&mut self, views: &[View], dt: f32, cfg: &Config) {
        let bounds = self.bounds(cfg);
        self.assign_homes(views, bounds);
        let celebrate = self.sheet.anim_duration("celebrate");
        for p in &mut self.pets {
            if let Some(v) = views.iter().find(|v| v.id == p.session_id) {
                p.tick(dt, v.state, bounds, cfg.sleep_enabled, celebrate);
                if v.minis.len() < p.minis_seen {
                    p.catch_mini();
                }
                p.minis_seen = v.minis.len();
            }
        }
        // A pet dropped from high up startles its neighbors.
        for i in 0..self.pets.len() {
            if !std::mem::take(&mut self.pets[i].landed) {
                continue;
            }
            let (x, s) = (self.pets[i].pos.x, self.pets[i].size);
            for j in 0..self.pets.len() {
                if j != i && (self.pets[j].pos.x - x).abs() < s * 1.5 {
                    self.pets[j].startle(x);
                }
            }
        }
        // Pets greeting each other.
        let n = self.pets.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.pets[i], &self.pets[j]);
                if a.can_greet() && b.can_greet() && (a.pos.x - b.pos.x).abs() < 40.0 + a.size * 0.5
                {
                    let (ax, bx) = (a.pos.x, b.pos.x);
                    self.pets[i].greet(bx);
                    self.pets[j].greet(ax);
                }
            }
        }
    }

    /// Splits the screen into one slice per pet (ordered by current position, so
    /// dragging a pet past another just swaps their slices). With few pets each
    /// center stays half a bubble away from its slice edges, so neither sprites
    /// nor bubbles overlap; with many, slices shrink and pets just keep apart.
    fn assign_homes(&mut self, views: &[View], bounds: Bounds) {
        let mut order: Vec<usize> = (0..self.pets.len())
            .filter(|&i| {
                let p = &self.pets[i];
                views
                    .iter()
                    .any(|v| v.id == p.session_id && v.state != AgentState::Leaving)
            })
            .collect();
        order.sort_by(|&a, &b| self.pets[a].pos.x.total_cmp(&self.pets[b].pos.x));
        let n = order.len().max(1) as f32;
        let slice = bounds.width / n;
        for (k, &i) in order.iter().enumerate() {
            let s = self.pets[i].size;
            let pad = (BUBBLE_W / 2.0).min((slice / 2.0 - s * 0.75).max(s / 2.0));
            let (c_lo, c_hi) = (k as f32 * slice + pad, (k as f32 + 1.0) * slice - pad);
            let (lo, hi) = if c_hi > c_lo {
                (c_lo, c_hi)
            } else {
                let c = (k as f32 + 0.5) * slice;
                (c, c)
            };
            let max_x = (bounds.width - s).max(0.0);
            self.pets[i].home = Some((
                (lo - s / 2.0).clamp(0.0, max_x),
                (hi - s / 2.0).clamp(0.0, max_x),
            ));
        }
    }

    fn pet_window(&mut self, ctx: &egui::Context, idx: usize, v: &View, t: f64) {
        let tint = if self.sheet.meta.tint {
            v.color
        } else {
            Color32::WHITE
        };
        let ppp = ctx.pixels_per_point();
        let s = self.pets[idx].size;
        let mini = s * 0.5;
        let mini_cols = v.minis.len().min(4).div_ceil(2) as f32;
        // The pet window has a fixed size (it only changes with subagents): resizing
        // transparent windows on XWayland shows a black frame and the WM sometimes
        // ignores the move. The bubble lives in its own window.
        let w = (s + 2.0 * mini_cols * mini).ceil();
        let h = s.ceil();

        // Drag using the global pointer (see cursor.rs).
        let grab = self.drag_grab.get(&v.id).copied();
        let mut new_grab = grab;
        if let Some(off) = grab {
            match crate::cursor::query(ppp) {
                Some(ptr) if ptr.primary_down => self.pets[idx].drag_to(ptr.pos - off, t),
                Some(_) => {
                    // released (even if the event went to another window)
                    self.pets[idx].release();
                    new_grab = None;
                }
                None => {}
            }
        }

        let pet = &self.pets[idx];
        let max_x = (self.monitor.x - w).max(0.0);
        let win_pos = pos2(
            (pet.pos.x + s / 2.0 - w / 2.0).clamp(0.0, max_x).round(),
            pet.pos.y.max(0.0).round(),
        );
        let sprite_x = (pet.pos.x - win_pos.x).clamp(0.0, w - s);

        let base = ViewportBuilder::default()
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false) // G16
            .with_has_shadow(false);
        let builder = base
            .clone()
            .with_title(format!("screen-agent {}", v.project))
            .with_inner_size([w, h])
            .with_position(win_pos);
        let vid = ViewportId::from_hash_of(("pet", &v.id));

        // Re-apply always-on-top periodically (some WMs drop it).
        if t - self.last_level > 5.0 {
            ctx.send_viewport_cmd_to(
                vid,
                ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop),
            );
        }

        let sheet = &self.sheet;
        let tex = self.textures[self.pets[idx].shade.min(self.textures.len() - 1)].id();
        let mut action: Option<PetAction> = None;
        let mut hovered = false;
        let pet = &mut self.pets[idx];
        let sprite_center_x = win_pos.x + sprite_x + s / 2.0;

        ctx.show_viewport_immediate(vid, builder, |ui, _class| {
            let painter = ui.painter();
            let sprite = Rect::from_min_size(pos2(sprite_x, h - s), vec2(s, s));

            // Sprite.
            let (row, f) = sheet.frame_at(sheet.resolve(pet.anim, pet.variant), pet.anim_t);
            let (iw, ih) = (sheet.rgba.width() as f32, sheet.rgba.height() as f32);
            let (fw, fh) = (sheet.meta.frame_w as f32, sheet.meta.frame_h as f32);
            let (mut u0, mut u1) = (f as f32 * fw / iw, (f as f32 + 1.0) * fw / iw);
            if !pet.facing_right {
                std::mem::swap(&mut u0, &mut u1);
            }
            let uv = Rect::from_min_max(
                pos2(u0, row as f32 * fh / ih),
                pos2(u1, (row as f32 + 1.0) * fh / ih),
            );
            painter.image(tex, sprite, uv, tint);

            // Mini-pets (subagents), each animated for its own state.
            for (i, st) in v.minis.iter().take(4).enumerate() {
                let (mrow, mf) = sheet.frame_at(mini_anim(*st), pet.anim_t + 0.3 * i as f32);
                let muv = Rect::from_min_max(
                    pos2(mf as f32 * fw / iw, mrow as f32 * fh / ih),
                    pos2((mf as f32 + 1.0) * fw / iw, (mrow as f32 + 1.0) * fh / ih),
                );
                let slot = (i / 2 + 1) as f32;
                let x = if i % 2 == 0 {
                    sprite.min.x - slot * mini
                } else {
                    sprite.max.x + (slot - 1.0) * mini
                };
                let r = Rect::from_min_size(pos2(x, h - mini), vec2(mini, mini));
                painter.image(tex, r, muv, tint.gamma_multiply(0.9));
            }
            if v.minis.len() > 4 {
                painter.text(
                    pos2(sprite.max.x, h - mini - 2.0),
                    Align2::LEFT_BOTTOM,
                    format!("+{}", v.minis.len() - 4),
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }

            // Sprite interaction.
            let resp = ui.interact(
                sprite,
                ui.scope_id().with(("pet-sprite", &v.id)),
                Sense::click_and_drag(),
            );
            hovered = resp.hovered();
            if resp.drag_started() && new_grab.is_none() {
                if let Some(ptr) = crate::cursor::query(ppp) {
                    new_grab = Some(ptr.pos - pet.pos);
                } else if let (Some(l), Some(r)) =
                    ui.input(|i| (i.pointer.latest_pos(), i.viewport().inner_rect))
                {
                    new_grab = Some(r.min + l.to_vec2() - pet.pos);
                }
            }
            // Without X11 (Windows/macOS): follow the pointer through local events.
            if resp.dragged()
                && crate::cursor::query(ppp).is_none()
                && let (Some(l), Some(r), Some(off)) = (
                    ui.input(|i| i.pointer.latest_pos()),
                    ui.input(|i| i.viewport().inner_rect),
                    new_grab,
                )
            {
                pet.drag_to(r.min + l.to_vec2() - off, t);
            }
            if resp.drag_stopped() && pet.dragging {
                pet.release();
                new_grab = None;
            }
            if resp.clicked() {
                action = Some(PetAction::Select);
            }
            if resp.secondary_clicked() {
                action = Some(PetAction::TogglePin);
            }
            if hovered {
                ui.ctx().set_cursor_icon(if pet.dragging {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
        });

        // Bubble (its own window, above the pet; hidden while dragging).
        let has_bubble = (v.bubble.is_some() || v.perm.is_some()) && !self.pets[idx].dragging;
        let frames = self.bubble_frames.entry(v.id.clone()).or_insert(0);
        if has_bubble {
            *frames = frames.saturating_add(1);
            let bh = if v.perm.is_some() {
                BUBBLE_PERM_H
            } else {
                BUBBLE_INFO_H
            };
            let bw = BUBBLE_W;
            let bx = (sprite_center_x - bw / 2.0)
                .clamp(0.0, (self.monitor.x - bw).max(0.0))
                .round();
            let by = (win_pos.y - bh).max(0.0).round();
            // Created invisible and shown only once drawn (no black frame).
            let bbuilder = base
                .with_title(format!("screen-agent-bubble {}", v.project))
                .with_inner_size([bw, bh])
                .with_position(pos2(bx, by))
                .with_visible(*frames > 2);
            let bid = ViewportId::from_hash_of(("bubble", &v.id));
            let tail = sprite_center_x - bx;
            let mut over_bubble = false;
            ctx.show_viewport_immediate(bid, bbuilder, |ui, _| {
                over_bubble = ui.input(|i| i.pointer.has_pointer());
                let painter = ui.painter();
                let br = Rect::from_min_size(pos2(2.0, 2.0), vec2(bw - 4.0, bh - 10.0));
                draw_bubble(painter, br, tail);
                let text = v.perm.as_ref().map(|(_, s, n)| {
                    if *n > 1 {
                        format!("{} {s}  (+{})", tr("may_i"), n - 1)
                    } else {
                        format!("{} {s}", tr("may_i"))
                    }
                });
                let text = text.or_else(|| v.bubble.clone()).unwrap_or_default();
                let galley = painter.layout(
                    text,
                    FontId::proportional(12.5),
                    Color32::from_rgb(30, 30, 40),
                    br.width() - 16.0,
                );
                let clip = Rect::from_min_size(
                    br.min + vec2(8.0, 6.0),
                    vec2(
                        br.width() - 16.0,
                        if v.perm.is_some() {
                            48.0
                        } else {
                            br.height() - 12.0
                        },
                    ),
                );
                painter
                    .with_clip_rect(clip)
                    .galley(clip.min, galley, Color32::BLACK);
                if let Some((pid, _, _)) = &v.perm {
                    let y = br.max.y - 30.0;
                    let b = (br.width() - 24.0) / 3.0;
                    let mk = |i: f32| {
                        Rect::from_min_size(pos2(br.min.x + 6.0 + i * (b + 6.0), y), vec2(b, 24.0))
                    };
                    if ui
                        .put(
                            mk(0.0),
                            egui::Button::new(tr("allow")).fill(Color32::from_rgb(70, 160, 90)),
                        )
                        .clicked()
                    {
                        action = Some(PetAction::Answer(*pid, Decision::Allow));
                    }
                    if ui
                        .put(
                            mk(1.0),
                            egui::Button::new(tr("deny")).fill(Color32::from_rgb(190, 70, 70)),
                        )
                        .clicked()
                    {
                        action = Some(PetAction::Answer(*pid, Decision::Deny));
                    }
                    if ui.put(mk(2.0), egui::Button::new(tr("terminal"))).clicked() {
                        action = Some(PetAction::Answer(*pid, Decision::Terminal));
                    }
                }
            });
            hovered |= over_bubble;
        } else {
            *frames = 0;
        }

        match new_grab {
            Some(g) => self.drag_grab.insert(v.id.clone(), g),
            None => self.drag_grab.remove(&v.id),
        };
        // Hover with a small grace period (moving from the pet to the bubble keeps it open).
        if hovered {
            self.hovered.insert(v.id.clone(), t);
        } else if self.hovered.get(&v.id).is_some_and(|&last| t - last > 0.3) {
            self.hovered.remove(&v.id);
        }
        match action {
            Some(PetAction::Select) => {
                self.selected = Some(v.id.clone());
                self.confirm_adopt = false;
                ctx.send_viewport_cmd_to(details_id(), ViewportCommand::Focus);
            }
            Some(PetAction::TogglePin) => {
                let p = &mut self.pets[idx];
                p.pinned = !p.pinned;
                let msg = if p.pinned {
                    tr("pinned")
                } else {
                    tr("unpinned")
                };
                if let Some(s) = self.world.lock().unwrap().get_mut(&v.id) {
                    s.say(msg);
                }
            }
            Some(PetAction::Answer(pid, d)) => self.answer(&v.id, pid, d),
            None => {}
        }
    }

    fn control_panel(&mut self, ui: &mut egui::Ui) {
        let mut cfg = self.config.lock().unwrap().clone();
        let before = format!("{cfg:?}");
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Screen Agents");
            {
                let w = self.world.lock().unwrap();
                match &w.server_error {
                    Some(e) => ui.colored_label(Color32::RED, format!("Server: {e}")),
                    None => ui.label(format!("Server: {} • {} event(s) received", crate::config::hook_url(), w.events_received)),
                };
                if let Some(n) = &w.notice {
                    ui.label(n);
                }
            }
            ui.horizontal(|ui| {
                ui.label(if self.hooks_installed { "Hooks: installed" } else { "Hooks: not installed" });
                let label = if self.hooks_installed { "Remove hooks" } else { "Install hooks" };
                if ui.button(label).clicked() {
                    let add = !self.hooks_installed;
                    cfg.manage_hooks = add; // removed by hand ⇒ do not reinstall automatically
                    self.status = match crate::hooks_install::apply(add) {
                        Ok(b) => format!(
                            "{} (backup: {}). Restart your Claude Code sessions for this to take effect.",
                            if add { "Hooks installed" } else { "Hooks removed" },
                            b.map(|p| p.display().to_string()).unwrap_or("none".into())
                        ),
                        Err(e) => format!("Error: {e}"),
                    };
                    self.hooks_installed = crate::hooks_install::is_installed();
                }
            });
            ui.separator();

            if let Some(tag) = self.latest.lock().unwrap().clone() {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::LIGHT_GREEN, format!("New version {tag} available"));
                    ui.hyperlink_to("download", crate::updates::RELEASES);
                });
            }
            if self.all_hidden && ui.button("Show pets (hidden by the shortcut)").clicked() {
                self.all_hidden = false;
            }
            ui.collapsing("Settings", |ui| {
                ui.checkbox(&mut cfg.approve_via_pet, "Approve permissions from the pet");
                ui.add(egui::Slider::new(&mut cfg.permission_timeout_s, 5..=90).text("permission timeout (s)"));
                ui.add(egui::Slider::new(&mut cfg.scale, 1.0..=6.0).step_by(0.25).text("scale"));
                if ui.checkbox(&mut cfg.autostart, "Open at login").changed()
                    && let Err(e) = crate::autostart::set(cfg.autostart) {
                        self.status = format!("autostart: {e}");
                    }
                ui.add(egui::Slider::new(&mut cfg.floor_margin, 0.0..=200.0).text("floor margin (px)"));
                ui.add(egui::Slider::new(&mut cfg.max_pets, 1..=30).text("max pets"));
                ui.checkbox(&mut cfg.sleep_enabled, "Pets sleep when idle");
                ui.horizontal(|ui| {
                    ui.label("Hide/show all pets:");
                    ui.add(egui::TextEdit::singleline(&mut cfg.hotkey).desired_width(120.0).hint_text("e.g. Ctrl+Alt+H"));
                });
                if let Some(e) = &self.hotkey_error {
                    ui.colored_label(Color32::YELLOW, e);
                }
                ui.horizontal(|ui| {
                    let label = if cfg.skin.is_empty() { "default".to_string() } else { cfg.skin.clone() };
                    egui::ComboBox::from_label("skin").selected_text(label).show_ui(ui, |ui| {
                        ui.selectable_value(&mut cfg.skin, String::new(), "default");
                        for name in crate::sprites::list_skins() {
                            ui.selectable_value(&mut cfg.skin, name.clone(), name);
                        }
                    });
                    if ui.small_button("open skins folder").clicked()
                        && let Some(d) = crate::sprites::skins_dir()
                    {
                        open_folder(&d);
                    }
                });
                ui.checkbox(&mut cfg.check_updates, "Check for new versions (daily)");
                ui.checkbox(&mut cfg.notifications, "Desktop notifications");
                ui.add_enabled(
                    cfg.notifications,
                    egui::Slider::new(&mut cfg.notify_after_s, 5..=300).text("notify after waiting (s)"),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut cfg.sounds, "Sounds");
                    ui.add_enabled(cfg.sounds, egui::Slider::new(&mut cfg.volume, 0.0..=1.0).text("volume"));
                    if ui.add_enabled(cfg.sounds, egui::Button::new("Test")).clicked() {
                        crate::alerts::play(crate::alerts::Sound::Done, cfg.volume);
                    }
                });
            });

            ui.collapsing("New agent (native)", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Folder:");
                    ui.text_edit_singleline(&mut self.form.cwd);
                });
                ui.label("Prompt:");
                ui.add(egui::TextEdit::multiline(&mut self.form.prompt).desired_rows(3).desired_width(f32::INFINITY));
                egui::ComboBox::from_label("permission mode")
                    .selected_text(crate::native::PERMISSION_MODES[self.form.mode])
                    .show_ui(ui, |ui| {
                        for (i, m) in crate::native::PERMISSION_MODES.iter().enumerate() {
                            ui.selectable_value(&mut self.form.mode, i, *m);
                        }
                    });
                if crate::native::PERMISSION_MODES[self.form.mode] == "bypassPermissions" {
                    ui.colored_label(Color32::YELLOW, "Warning: the agent runs everything without asking.");
                }
                let ok = !self.form.prompt.trim().is_empty() && std::path::Path::new(&self.form.cwd).is_dir();
                if ui.add_enabled(ok, egui::Button::new("Create agent")).clicked() {
                    let id = uuid::Uuid::new_v4().to_string();
                    let req = crate::native::NativeRequest {
                        session_id: id.clone(),
                        cwd: self.form.cwd.clone(),
                        prompt: self.form.prompt.trim().to_string(),
                        permission_mode: crate::native::PERMISSION_MODES[self.form.mode].into(),
                        first: true,
                    };
                    self.status = match crate::native::send(self.world.clone(), self.repaint.clone(), req) {
                        Ok(()) => {
                            self.form.prompt.clear();
                            self.selected = Some(id);
                            "Agent created.".into()
                        }
                        Err(e) => format!("Error: {e}"),
                    };
                }
            });
            ui.separator();

            ui.label("Sessions:");
            let mut select = None;
            let mut toggle_hidden = None;
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                let w = self.world.lock().unwrap();
                if w.sessions.is_empty() {
                    ui.weak("No sessions yet. Open a Claude Code session, or create a native agent.");
                }
                for s in &w.sessions {
                    let dot = pet_color(&self.pets, &s.id, &s.cwd, self.sheet.meta.tint);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, dot);
                        let txt = format!("{} — {} [{}]{}", s.project, s.state.label(), s.origin.label(), if s.pending.is_empty() { "" } else { " (!)" });
                        if ui.selectable_label(self.selected.as_deref() == Some(&s.id), txt).clicked() {
                            select = Some(s.id.clone());
                        }
                        if ui.small_button(if s.hidden { "show" } else { "hide" }).clicked() {
                            toggle_hidden = Some(s.id.clone());
                        }
                    });
                }
            });
            if let Some(id) = select {
                self.selected = Some(id);
                self.confirm_adopt = false;
            }
            if let Some(id) = toggle_hidden
                && let Some(s) = self.world.lock().unwrap().get_mut(&id) {
                    s.hidden = !s.hidden;
                }
            ui.separator();
            ui.weak(&self.status);
            ui.weak("Tip: drag the pets, click for details, right-click to pin.");
        });
        cfg.sanitize();
        if format!("{cfg:?}") != before {
            cfg.save();
            *self.config.lock().unwrap() = cfg;
        }
    }

    fn details_window(&mut self, ctx: &egui::Context) {
        let Some(sid) = self.selected.clone() else {
            return;
        };
        if self.world.lock().unwrap().get(&sid).is_none() {
            self.selected = None;
            return;
        }
        let builder = ViewportBuilder::default()
            .with_title("Screen Agents — details")
            .with_inner_size([540.0, 660.0]);
        let mut close = false;
        let mut answer = None;
        let mut send = false;
        let mut adopt = false;
        let mut toggle_pin = false;
        let pinned = self
            .pets
            .iter()
            .find(|p| p.session_id == sid)
            .map(|p| p.pinned)
            .unwrap_or(false);
        let dot = {
            let w = self.world.lock().unwrap();
            let cwd = w.get(&sid).map(|s| s.cwd.clone()).unwrap_or_default();
            pet_color(&self.pets, &sid, &cwd, self.sheet.meta.tint)
        };
        let mode = crate::native::PERMISSION_MODES[self.form.mode];
        let message = &mut self.message;
        let confirm_adopt = &mut self.confirm_adopt;
        let world = self.world.clone();

        ctx.show_viewport_immediate(details_id(), builder, |ui, _| {
            if ui.input(|i| i.viewport().close_requested()) {
                close = true;
            }
            egui::CentralPanel::default().show(ui, |ui| {
                let w = world.lock().unwrap();
                let Some(s) = w.get(&sid) else { return };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 7.0, dot);
                    ui.heading(&s.project);
                    ui.label(format!("— {}", s.state.label()));
                });
                egui::Grid::new("info").num_columns(2).show(ui, |ui| {
                    ui.label("Folder");
                    ui.label(&s.cwd);
                    ui.end_row();
                    ui.label("Session");
                    ui.label(&s.id);
                    ui.end_row();
                    ui.label("Origin");
                    ui.label(s.origin.label());
                    ui.end_row();
                    if let Some(b) = s.busy_since {
                        ui.label("Working for");
                        ui.label(fmt_duration(b.elapsed().as_secs()));
                        ui.end_row();
                    }
                    if s.tokens.input + s.tokens.output > 0 {
                        ui.label("Tokens");
                        ui.label(format!(
                            "{} in (incl. cache) · {} out",
                            fmt_count(s.tokens.input),
                            fmt_count(s.tokens.output)
                        ));
                        ui.end_row();
                    }
                    if !s.model.is_empty() {
                        ui.label("Model");
                        ui.label(&s.model);
                        ui.end_row();
                    }
                    if !s.subagents.is_empty() {
                        ui.label("Subagents");
                        ui.label(s.subagents.iter().map(|a| format!("{}: {}", a.agent_type, a.activity)).collect::<Vec<_>>().join("\n"));
                        ui.end_row();
                    }
                });
                if ui.checkbox(&mut pinned.clone(), "Pin the pet in place").changed() {
                    toggle_pin = true;
                }

                for p in &s.pending {
                    ui.separator();
                    ui.colored_label(Color32::YELLOW, format!("Pending permission: {}", p.tool));
                    egui::ScrollArea::vertical().id_salt(("perm", p.id)).max_height(120.0).show(ui, |ui| {
                        ui.monospace(&p.detail);
                    });
                    ui.horizontal(|ui| {
                        if ui.button(tr("allow")).clicked() {
                            answer = Some((p.id, Decision::Allow));
                        }
                        if ui.button(tr("deny")).clicked() {
                            answer = Some((p.id, Decision::Deny));
                        }
                        if ui.button("Decide in the terminal").clicked() {
                            answer = Some((p.id, Decision::Terminal));
                        }
                    });
                }
                ui.separator();
                ui.label("History");
                egui::ScrollArea::vertical().stick_to_bottom(true).max_height(ui.available_height() - 130.0).show(ui, |ui| {
                    for l in &s.log {
                        let (who, col) = match l.kind {
                            LogKind::User => ("you", Color32::from_rgb(120, 180, 255)),
                            LogKind::Assistant => ("claude", Color32::from_rgb(230, 160, 110)),
                            LogKind::Tool => ("tool", Color32::GRAY),
                            LogKind::Error => ("error", Color32::from_rgb(240, 90, 90)),
                            LogKind::Info => ("info", Color32::DARK_GRAY),
                        };
                        let ago = l.at.elapsed().as_secs();
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(col, format!("[{}] {who}:", fmt_ago(ago)));
                            ui.label(&l.text);
                        });
                    }
                });
                ui.separator();
                match s.can_message() {
                    Ok(()) => {
                        ui.add(egui::TextEdit::multiline(message).desired_rows(2).desired_width(f32::INFINITY).hint_text("message to the agent (Ctrl+Enter sends)"));
                        let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter));
                        let via = match &s.origin {
                            Origin::Tmux(p) => format!("via tmux {p}"),
                            _ => format!("via claude --resume ({mode})"),
                        };
                        ui.horizontal(|ui| {
                            if ui.button("Send").clicked() || ctrl_enter {
                                send = true;
                            }
                            ui.weak(via);
                        });
                    }
                    Err(why) => {
                        ui.weak(format!("Messages unavailable: {why}"));
                        if s.origin == Origin::Terminal {
                            ui.checkbox(confirm_adopt, "I understand: the session is NO longer open in the terminal (otherwise the copies diverge)");
                            if ui.add_enabled(*confirm_adopt, egui::Button::new("Continue as native")).clicked() {
                                adopt = true;
                            }
                        }
                    }
                }
            });
        });

        if close {
            self.selected = None;
        }
        if let Some((pid, d)) = answer {
            self.answer(&sid, pid, d);
        }
        if toggle_pin && let Some(p) = self.pets.iter_mut().find(|p| p.session_id == sid) {
            p.pinned = !p.pinned;
        }
        if adopt {
            crate::messaging::adopt_as_native(&self.world, &sid);
            self.confirm_adopt = false;
        }
        if send {
            let text = std::mem::take(&mut self.message);
            if let Err(e) =
                crate::messaging::send(self.world.clone(), self.repaint.clone(), &sid, &text, mode)
            {
                self.message = text;
                if let Some(s) = self.world.lock().unwrap().get_mut(&sid) {
                    s.log(LogKind::Error, format!("not sent: {e}"));
                }
            }
        }
    }
}

impl App {
    /// Seconds until the next visible change: 1/30 s while anything moves,
    /// otherwise the nearest animation frame boundary (at most 0.5 s, so
    /// timers in the pet's brain still fire on time).
    fn next_redraw(&self, views: &[View]) -> f32 {
        const FAST: f32 = 1.0 / 30.0;
        let mut wait: f32 = 0.5;
        for p in &self.pets {
            if p.is_moving() {
                return FAST;
            }
            let mut frame_wait = |name: &str, t: f32| {
                let a = self.sheet.anim(name);
                let fps = a.fps.max(0.1);
                let i = (t * fps).floor();
                if a.looping || (i as u32) + 1 < a.frames {
                    wait = wait.min(((i + 1.0) / fps - t).max(0.0));
                }
            };
            frame_wait(self.sheet.resolve(p.anim, p.variant), p.anim_t);
            if let Some(v) = views.iter().find(|v| v.id == p.session_id) {
                for (i, st) in v.minis.iter().take(4).enumerate() {
                    frame_wait(mini_anim(*st), p.anim_t + 0.3 * i as f32);
                }
            }
        }
        wait.max(FAST)
    }
}

enum PetAction {
    Select,
    TogglePin,
    Answer(u64, Decision),
}

fn details_id() -> ViewportId {
    ViewportId::from_hash_of("details")
}

fn fmt_ago(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}min", s / 60),
        _ => format!("{}h", s / 3600),
    }
}

pub fn fmt_duration(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m{:02}s", s / 60, s % 60),
        _ => format!("{}h{:02}m", s / 3600, s % 3600 / 60),
    }
}

/// 950 → "950", 12_345 → "12.3k", 4_200_000 → "4.2M".
fn fmt_count(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

fn draw_bubble(p: &egui::Painter, r: Rect, tail_x: f32) {
    let fill = Color32::from_rgb(252, 252, 255);
    let stroke = Stroke::new(1.5, Color32::from_rgb(40, 40, 60));
    let tx = tail_x.clamp(r.min.x + 14.0, r.max.x - 14.0);
    let tail = vec![
        pos2(tx - 7.0, r.max.y - 1.0),
        pos2(tx + 7.0, r.max.y - 1.0),
        pos2(tx, r.max.y + 8.0),
    ];
    p.add(egui::Shape::convex_polygon(tail.clone(), fill, stroke));
    p.rect(
        r,
        CornerRadius::same(8),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    p.line_segment(
        [tail[0] + vec2(1.5, -1.0), tail[1] + vec2(-1.5, -1.0)],
        Stroke::new(2.0, fill),
    );
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // transparent pet windows
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Limiter: every moved pet window produces events that request a repaint,
        // which would push the loop to hundreds of fps. Sleep until the next frame.
        let dragging = self.pets.iter().any(|p| p.dragging);
        let cap = if dragging { 60.0 } else { 30.0 };
        if let Some(last) = self.last_frame {
            let min = std::time::Duration::from_secs_f32(1.0 / cap);
            if let Some(rest) = min.checked_sub(last.elapsed()) {
                std::thread::sleep(rest);
            }
        }
        self.last_frame = Some(std::time::Instant::now());
        let frame_start = std::time::Instant::now();
        let t = ctx.input(|i| i.time);
        let dt = if self.last_t == 0.0 {
            1.0 / 30.0
        } else {
            (t - self.last_t) as f32
        };
        self.last_t = t;
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size)
            && m.x > 100.0
            && m.y > 100.0
        {
            self.monitor = m; // G21: follow resolution changes
        }
        let cfg = self.config.lock().unwrap().clone();

        self.hotkey_error = self.hotkey.set(&cfg.hotkey).err();
        if cfg.skin != self.skin {
            (self.sheet, self.textures) = load_art(&ctx, &cfg.skin);
            self.status = format!("sprites: {}", self.sheet.source);
            self.skin = cfg.skin.clone();
        }
        if self.hotkey.take_presses() % 2 == 1 {
            self.all_hidden = !self.all_hidden;
        }
        for cmd in self.tray.take() {
            match cmd {
                crate::tray::Cmd::ShowPanel => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                crate::tray::Cmd::TogglePets => self.all_hidden = !self.all_hidden,
                crate::tray::Cmd::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        let views = self.sync(&cfg);
        if self.bubble_frames.len() > views.len() {
            self.bubble_frames
                .retain(|id, _| views.iter().any(|v| &v.id == id));
            self.hovered
                .retain(|id, _| views.iter().any(|v| &v.id == id));
        }
        self.simulate(&views, dt, &cfg);
        self.control_panel(ui);
        let shown = if self.all_hidden { 0 } else { views.len() };
        for (i, v) in views.iter().take(shown).enumerate() {
            if let Some(idx) = self.pets.iter().position(|p| p.session_id == v.id) {
                debug_assert!(i < views.len());
                self.pet_window(&ctx, idx, v, t);
            }
        }
        #[cfg(windows)]
        if t - self.last_level > 5.0 || self.pets.len() != self.chrome_pets {
            self.chrome_pets = self.pets.len();
            crate::win_chrome::strip_pet_chrome();
        }
        if t - self.last_level > 5.0 {
            self.last_level = t;
        }
        self.details_window(&ctx);

        if std::env::var_os("SCREEN_AGENTS_PROFILE").is_some() {
            eprintln!(
                "frame {:.1} ms, dt {:.1} ms, pets {}",
                frame_start.elapsed().as_secs_f64() * 1e3,
                dt * 1e3,
                self.pets.len()
            );
        }
        // G22: redraw only when some sprite changes frame (or moves); input and
        // hook events request their own repaints.
        let wait = self.next_redraw(&views);
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait));
    }
}
