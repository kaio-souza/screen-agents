//! Spritesheet: load it from `assets/` or generate the procedural mascot.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Anim {
    pub row: u32,
    pub frames: u32,
    pub fps: f32,
    #[serde(rename = "loop")]
    pub looping: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetMeta {
    pub frame_w: u32,
    pub frame_h: u32,
    #[serde(default = "yes")]
    pub tint: bool,
    pub animations: BTreeMap<String, Anim>,
}
fn yes() -> bool {
    true
}

pub struct Sheet {
    pub meta: SheetMeta,
    pub rgba: image::RgbaImage,
    pub source: String,
}

impl Sheet {
    pub fn anim(&self, name: &str) -> &Anim {
        self.meta
            .animations
            .get(name)
            .or_else(|| self.meta.animations.get("idle"))
            .or_else(|| self.meta.animations.values().next())
            .expect("spritesheet has no animations")
    }

    /// Current frame of an animation after `t` seconds.
    pub fn frame_at(&self, name: &str, t: f32) -> (u32, u32) {
        let a = self.anim(name);
        let n = a.frames.max(1);
        let i = (t * a.fps.max(0.1)) as u32;
        let f = if a.looping { i % n } else { i.min(n - 1) };
        (a.row, f)
    }

    /// Animation name to use: `name` or one of its `name@N` variants,
    /// picked by `seed`.
    pub fn resolve<'a>(&'a self, name: &'a str, seed: u32) -> &'a str {
        let prefix = format!("{name}@");
        let n = 1 + self
            .meta
            .animations
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .count() as u32;
        match seed % n {
            0 => name,
            i => self
                .meta
                .animations
                .keys()
                .filter(|k| k.starts_with(&prefix))
                .nth(i as usize - 1)
                .map(String::as_str)
                .unwrap_or(name),
        }
    }

    pub fn anim_duration(&self, name: &str) -> f32 {
        let a = self.anim(name);
        a.frames as f32 / a.fps.max(0.1)
    }
}

/// Search order: $SCREEN_AGENTS_ASSETS, <config>/screen-agents/assets
/// (e.g. ~/.config/screen-agents/assets — works after `cargo install`),
/// ./assets, <exe>/assets, <exe>/../../assets (cargo run).
pub fn asset_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Ok(p) = std::env::var("SCREEN_AGENTS_ASSETS") {
        v.push(PathBuf::from(p));
    }
    if let Some(d) = user_assets_dir() {
        v.push(d);
    }
    v.push(PathBuf::from("assets"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(d) = exe.parent()
    {
        v.push(d.join("assets"));
        v.push(d.join("../../assets"));
        v.push(d.join("../share/screen-agents/assets")); // .deb: /usr/bin → /usr/share
        v.push(d.join("../Resources/assets")); // macOS .app
    }
    v
}

/// Folder for custom art that works with any install method.
pub fn user_assets_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("screen-agents").join("assets"))
}

/// Folder with one sub-folder per skin (each with spritesheet.png + animations.json).
pub fn skins_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("screen-agents").join("skins"))
}

/// Names of the installed skins, sorted.
pub fn list_skins() -> Vec<String> {
    let Some(dir) = skins_dir() else {
        return vec![];
    };
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("spritesheet.png").exists())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    v.sort();
    v
}

/// The named skin, falling back to the usual search when it's empty or broken.
pub fn load_skin(name: &str) -> Sheet {
    if !name.is_empty()
        && let Some(dir) = skins_dir().map(|d| d.join(name))
    {
        match load_from(&dir) {
            Ok(s) => return s,
            Err(e) => crate::applog::line(&format!("skin {name}: {e}")),
        }
    }
    load()
}

pub fn load() -> Sheet {
    for dir in asset_dirs() {
        match load_from(&dir) {
            Ok(s) => return s,
            Err(e) if dir.join("spritesheet.png").exists() => {
                eprintln!("screen-agents: assets in {}: {e}", dir.display())
            }
            Err(_) => {}
        }
    }
    let (rgba, meta) = generate();
    Sheet {
        meta,
        rgba,
        source: "built-in (generated in memory)".into(),
    }
}

fn load_from(dir: &Path) -> Result<Sheet, String> {
    let meta: SheetMeta = serde_json::from_str(
        &std::fs::read_to_string(dir.join("animations.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("invalid animations.json: {e}"))?;
    let rgba = image::open(dir.join("spritesheet.png"))
        .map_err(|e| e.to_string())?
        .to_rgba8();
    for (name, a) in &meta.animations {
        if (a.row + 1) * meta.frame_h > rgba.height() || a.frames * meta.frame_w > rgba.width() {
            return Err(format!("animation '{name}' is outside the image bounds"));
        }
    }
    for need in ANIMS.iter().map(|a| a.0).filter(|n| !n.contains('@')) {
        if !meta.animations.contains_key(need) {
            eprintln!("screen-agents: animation '{need}' missing, using 'idle'");
        }
    }
    Ok(Sheet {
        meta,
        rgba,
        source: dir.display().to_string(),
    })
}

// ───────────────────────── procedural generator ─────────────────────────

/// (name, frames, fps, loop) — the order defines the row.
/// `name@N` is a variant of `name`: the app picks one at random on every animation change.
pub const ANIMS: &[(&str, u32, f32, bool)] = &[
    ("idle", 4, 4.0, true),
    ("idle@2", 6, 5.0, true),
    ("idle@3", 6, 4.0, true),
    ("idle@4", 8, 6.0, true),
    ("walk", 6, 10.0, true),
    ("sit", 2, 2.0, true),
    ("sleep", 4, 2.0, true),
    ("sleep@2", 4, 2.0, true),
    ("sleep@3", 6, 2.0, true),
    ("fall", 2, 8.0, true),
    ("dragged", 4, 10.0, true),
    ("think", 4, 4.0, true),
    ("think@2", 8, 5.0, true),
    ("think@3", 6, 4.0, true),
    ("typing", 4, 12.0, true),
    ("typing@2", 6, 8.0, true),
    ("typing@3", 4, 8.0, true),
    ("typing@4", 6, 8.0, true),
    ("typing@5", 4, 14.0, true),
    ("read", 4, 4.0, true),
    ("read@2", 4, 4.0, true),
    ("read@3", 6, 3.0, true),
    ("edit", 4, 8.0, true),
    ("edit@2", 4, 8.0, true),
    ("edit@3", 6, 8.0, true),
    ("wave", 4, 8.0, true),
    ("wave@2", 4, 8.0, true),
    ("jump", 4, 8.0, true),
    ("celebrate", 6, 10.0, false),
    ("celebrate@2", 6, 10.0, false),
    ("celebrate@3", 6, 10.0, false),
    ("error", 4, 6.0, true),
    ("error@2", 4, 5.0, true),
    ("look", 4, 3.0, false),
    // transitions (no variants: always this one)
    ("wake", 6, 8.0, false),
    ("startle", 3, 10.0, false),
];

const FW: u32 = 32;
const FH: u32 = 32;
const COLS: u32 = 8;

type C = [u8; 4];
// Mascot: coral-orange block, black eyes, little arms and four little legs.
const BODY: C = [222, 120, 88, 255];
const SHADE: C = [186, 88, 60, 255];
const LIGHT: C = [240, 146, 112, 255];
const EYE: C = [20, 18, 22, 255];
const WHITE: C = [250, 248, 240, 255];
const CREAM: C = [244, 230, 200, 255];
const BLACK: C = [34, 32, 38, 255];
const GRAY: C = [120, 120, 130, 255];
const LGRAY: C = [200, 204, 212, 255];
const NAVY: C = [34, 58, 120, 255];
const BLUE: C = [70, 110, 190, 255];
const SKY: C = [130, 160, 215, 255];
const BROWN: C = [110, 70, 50, 255];
const DBROWN: C = [70, 44, 32, 255];
const WOOD: C = [150, 96, 52, 255];
const YELLOW: C = [250, 205, 80, 255];
const RED: C = [225, 60, 70, 255];
const PINK: C = [240, 120, 160, 255];
const GREEN: C = [90, 180, 100, 255];
const SMOKE: C = [150, 150, 150, 200];
const CLOUD: C = [110, 116, 130, 255];
const GOLD: C = [214, 160, 40, 255];
const BULB: C = [255, 236, 120, 255];

struct Canvas<'a> {
    img: &'a mut image::RgbaImage,
    ox: i32,
    oy: i32,
}

impl Canvas<'_> {
    fn px(&mut self, x: i32, y: i32, c: C) {
        if (0..FW as i32).contains(&x) && (0..FH as i32).contains(&y) {
            self.img
                .put_pixel((self.ox + x) as u32, (self.oy + y) as u32, image::Rgba(c));
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: C) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.px(xx, yy, c);
            }
        }
    }
    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: C) {
        for y in 0..FH as i32 {
            for x in 0..FW as i32 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.px(x, y, c);
                }
            }
        }
    }
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: C) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.px(
                (x0 as f32 + (x1 - x0) as f32 * t).round() as i32,
                (y0 as f32 + (y1 - y0) as f32 * t).round() as i32,
                c,
            );
        }
    }
    /// 3×5 glyph from 5 rows of bits.
    fn glyph(&mut self, x: i32, y: i32, rows: [u8; 5], c: C) {
        for (j, r) in rows.iter().enumerate() {
            for i in 0..3 {
                if r & (0b100 >> i) != 0 {
                    self.px(x + i, y + j as i32, c);
                }
            }
        }
    }
}

const G_Z: [u8; 5] = [0b111, 0b001, 0b010, 0b100, 0b111];
const G_EXCL: [u8; 5] = [0b010, 0b010, 0b010, 0b000, 0b010];
const G_Q: [u8; 5] = [0b111, 0b001, 0b011, 0b000, 0b010];
const G_NOTE: [u8; 5] = [0b011, 0b010, 0b010, 0b110, 0b110];

#[derive(Clone, Copy, PartialEq)]
enum Eyes {
    Open,
    Closed,
    Happy,
    Wide,
    Up,
    Left,
    Right,
    Wink,
    X,
}

#[derive(Clone, Copy, PartialEq)]
enum Arms {
    Side,
    Up,
    /// only the right arm raised (y relative to the body)
    RightAt(i32),
    None,
}

/// Body geometry (relative to the 32×32 frame, floor at y=31).
const BW: i32 = 18;
const BH: i32 = 12;
const BX: i32 = 7;

/// Mascot body. `dy` shifts everything; `legs` = leg phase (0 standing,
/// 1/2 steps, 3 tucked); returns the top of the body (for hats).
fn clawd(c: &mut Canvas, dy: i32, eyes: Eyes, arms: Arms, legs: u8) -> i32 {
    let top = 31 - 3 - BH + dy;
    let bot = top + BH;
    // legs
    let lx = [BX + 1, BX + 4, BX + BW - 6, BX + BW - 3];
    for (i, x) in lx.iter().enumerate() {
        let lift = match legs {
            1 => (i % 2 == 0) as i32,
            2 => (i % 2 == 1) as i32,
            3 => 2,
            _ => 0,
        };
        let h = 3 - lift;
        if h > 0 {
            c.rect(*x, bot, 2, h, SHADE);
        }
    }
    // body
    c.rect(BX, top, BW, BH, BODY);
    c.rect(BX, top, 1, BH, SHADE);
    c.rect(BX, bot - 1, BW, 1, SHADE);
    c.rect(BX + 1, top, BW - 2, 1, LIGHT);
    // arms
    let ay = top + 6;
    match arms {
        Arms::Side => {
            c.rect(BX - 3, ay, 3, 2, BODY);
            c.rect(BX - 3, ay + 1, 3, 1, SHADE);
            c.rect(BX + BW, ay, 3, 2, BODY);
            c.rect(BX + BW, ay + 1, 3, 1, SHADE);
        }
        Arms::Up => {
            c.rect(BX - 2, ay - 5, 2, 6, BODY);
            c.rect(BX - 2, ay - 5, 1, 6, SHADE);
            c.rect(BX + BW, ay - 5, 2, 6, BODY);
        }
        Arms::RightAt(r) => {
            c.rect(BX - 3, ay, 3, 2, BODY);
            c.rect(BX - 3, ay + 1, 3, 1, SHADE);
            let y = top + r;
            c.rect(BX + BW, y.min(ay), 2, (ay - y).abs() + 2, BODY);
        }
        Arms::None => {}
    }
    // eyes
    let (ex1, ex2, ey) = (BX + 4, BX + BW - 5, top + 4);
    let pair = |c: &mut Canvas, dx: i32, dy: i32, w: i32, h: i32| {
        c.rect(ex1 + dx, ey + dy, w, h, EYE);
        c.rect(ex2 + dx, ey + dy, w, h, EYE);
    };
    match eyes {
        Eyes::Open => pair(c, 0, 0, 1, 2),
        Eyes::Wide => pair(c, 0, -1, 2, 3),
        Eyes::Up => pair(c, 0, -1, 1, 2),
        Eyes::Left => pair(c, -1, 0, 1, 2),
        Eyes::Right => pair(c, 1, 0, 1, 2),
        Eyes::Closed => {
            c.rect(ex1 - 1, ey + 1, 3, 1, EYE);
            c.rect(ex2 - 1, ey + 1, 3, 1, EYE);
        }
        Eyes::Happy => {
            for x in [ex1, ex2] {
                c.px(x - 1, ey + 1, EYE);
                c.px(x, ey, EYE);
                c.px(x + 1, ey + 1, EYE);
            }
        }
        Eyes::Wink => {
            c.rect(ex1, ey, 1, 2, EYE);
            c.rect(ex2 - 1, ey + 1, 3, 1, EYE);
        }
        Eyes::X => {
            for x in [ex1, ex2] {
                c.px(x - 1, ey - 1, EYE);
                c.px(x + 1, ey - 1, EYE);
                c.px(x, ey, EYE);
                c.px(x - 1, ey + 1, EYE);
                c.px(x + 1, ey + 1, EYE);
            }
        }
    }
    top
}

// ── accessories ──

fn laptop(c: &mut Canvas, x: i32, f: i32) {
    c.rect(x, 21, 11, 8, BLACK);
    c.rect(x + 1, 22, 9, 6, [46, 44, 52, 255]);
    c.rect(x - 2, 29, 14, 2, GRAY);
    // blinking "logo"
    c.px(x + 4, 24, WHITE);
    c.px(x + 5 + (f % 2), 25, WHITE);
}

fn mug(c: &mut Canvas, x: i32, y: i32, f: i32) {
    c.rect(x, y, 5, 5, CREAM);
    c.rect(x, y, 5, 1, DBROWN);
    c.rect(x + 5, y + 1, 1, 3, CREAM);
    c.rect(x, y + 4, 5, 1, [210, 190, 160, 255]);
    // steam
    for i in 0..3 {
        let yy = y - 2 - i * 2 - (f % 2);
        c.px(x + 1 + (i + f) % 3, yy, [230, 210, 180, 200]);
    }
}

fn magnifier(c: &mut Canvas, x: i32, y: i32) {
    c.ellipse(x as f32 + 2.5, y as f32 + 2.5, 3.2, 3.2, BLACK);
    c.ellipse(x as f32 + 2.5, y as f32 + 2.5, 2.2, 2.2, LGRAY);
    c.px(x + 1, y + 1, WHITE);
    c.line(x + 1, y + 6, x - 1, y + 9, BLACK);
}

fn sparkle(c: &mut Canvas, x: i32, y: i32, col: C) {
    c.px(x, y, col);
    c.px(x - 1, y, col);
    c.px(x + 1, y, col);
    c.px(x, y - 1, col);
    c.px(x, y + 1, col);
}

fn draw_frame(c: &mut Canvas, anim: &str, f: u32) {
    let fi = f as i32;
    let bob = |n: i32| if fi % 2 == 1 { n } else { 0 };
    match anim {
        "idle" => {
            clawd(
                c,
                if f == 2 { 1 } else { 0 },
                if f == 3 { Eyes::Closed } else { Eyes::Open },
                Arms::Side,
                0,
            );
        }
        // coffee, with a sip
        "idle@2" => {
            let sip = f == 3 || f == 4;
            clawd(
                c,
                0,
                if sip { Eyes::Closed } else { Eyes::Happy },
                Arms::RightAt(if sip { 3 } else { 6 }),
                0,
            );
            mug(c, 26, if sip { 14 } else { 17 }, fi);
        }
        "walk" => {
            let ph = [1, 0, 2, 2, 0, 1][f as usize % 6];
            clawd(c, -bob(1), Eyes::Right, Arms::Side, ph);
        }
        "sit" => {
            clawd(c, 3, Eyes::Open, Arms::Side, 3);
            if f == 1 {
                c.px(BX + 4, 31 - 3 - BH + 3 + 4, EYE);
            }
        }
        "sleep" => {
            clawd(c, 3, Eyes::Closed, Arms::None, 3);
            let zy = 10 - fi * 2;
            c.glyph(25, zy.max(1), G_Z, SKY);
            if f >= 2 {
                c.glyph(28, (zy - 4).max(0), G_Z, LGRAY);
            }
        }
        // nightcap and pillow
        "sleep@2" => {
            c.rect(2, 27, 28, 4, WHITE);
            c.rect(2, 30, 28, 1, LGRAY);
            let top = clawd(c, 2 + bob(0), Eyes::Closed, Arms::None, 3);
            c.rect(BX - 1, top - 2, BW + 2, 3, WHITE);
            c.rect(BX + 2, top - 6, BW - 3, 4, BLUE);
            c.rect(BX + 8, top - 9, 8, 3, BLUE);
            c.rect(BX + 14, top - 8, 4, 3, BLUE);
            c.rect(BX + BW, top - 5, 3, 3, WHITE);
            c.px(BX + 5, top - 4, WHITE);
            c.px(BX + 11, top - 7, WHITE);
            let zy = 8 - fi * 2;
            c.glyph(1, zy.max(0), G_Z, SKY);
        }
        "fall" => {
            clawd(c, 0, Eyes::Wide, Arms::Up, (bob(1) + 1) as u8);
        }
        "dragged" => {
            clawd(c, -2, Eyes::Wide, Arms::Up, [1, 0, 2, 0][f as usize % 4]);
        }
        "think" => {
            clawd(c, 0, Eyes::Up, Arms::Side, 0);
            for i in 0..=(fi.min(2)) {
                c.rect(20 + i * 4, 4, 2, 2, GRAY);
            }
        }
        // wizard hat + sparkling wand
        "think@2" => {
            let top = clawd(
                c,
                0,
                if f == 6 { Eyes::Wink } else { Eyes::Open },
                Arms::RightAt(3),
                0,
            );
            c.rect(BX - 2, top - 1, BW + 4, 2, NAVY);
            c.rect(BX + 3, top - 5, BW - 6, 4, BLUE);
            c.rect(BX + 3, top - 2, BW - 6, 1, CREAM);
            c.rect(BX + 6, top - 9, 6, 4, BLUE);
            c.rect(BX + 8, top - 12, 3, 3, BLUE);
            c.rect(BX + 6, top - 13, 3, 2, NAVY);
            c.line(BX + BW + 1, top + 4, BX + BW + 4, top - 2, BROWN);
            let pts = [(29, 6), (27, 3), (31, 9), (26, 8), (30, 2), (28, 5)];
            for (i, (x, y)) in pts.iter().enumerate() {
                if (i as i32 + fi) % 3 == 0 {
                    sparkle(c, *x, *y, YELLOW);
                } else if (i as i32 + fi) % 3 == 1 {
                    c.px(*x, *y, YELLOW);
                }
            }
        }
        "typing" => {
            clawd(c, bob(1), Eyes::Right, Arms::RightAt(7 - bob(1)), 0);
            laptop(c, 20, fi);
        }
        // headphones + music notes
        "typing@3" => {
            let top = clawd(c, bob(1), Eyes::Closed, Arms::RightAt(7), 0);
            c.rect(BX - 1, top - 2, BW + 2, 2, NAVY);
            c.rect(BX - 2, top + 2, 3, 5, NAVY);
            c.rect(BX + BW - 1, top + 2, 3, 5, NAVY);
            c.rect(BX - 1, top + 3, 1, 3, BLUE);
            laptop(c, 20, fi);
            c.glyph(3 + fi, 6 - fi, G_NOTE, YELLOW);
            if f >= 2 {
                c.glyph(25, 2 + fi - 2, G_NOTE, YELLOW);
            }
        }
        // code coming out of the laptop
        "typing@4" => {
            clawd(
                c,
                bob(1),
                if f == 5 { Eyes::Happy } else { Eyes::Right },
                Arms::RightAt(7 - bob(1)),
                0,
            );
            laptop(c, 20, fi);
            // rising "</>"
            let y = 16 - fi * 2;
            if fi < 5 {
                let col = [GREEN, GREEN, SKY, SKY, LGRAY][f as usize];
                c.px(20, y + 1, col);
                c.px(21, y, col);
                c.px(21, y + 2, col);
                c.px(23, y + 2, col);
                c.px(24, y + 1, col);
                c.px(24, y, col);
                c.px(26, y + 1, col);
                c.px(25, y, col);
                c.px(25, y + 2, col);
            }
            if f == 5 {
                c.glyph(24, 6, G_EXCL, GREEN);
            }
        }
        // laptop + coffee
        "typing@2" => {
            let sip = f == 4;
            clawd(
                c,
                0,
                if sip { Eyes::Closed } else { Eyes::Happy },
                Arms::RightAt(7),
                0,
            );
            laptop(c, 20, fi);
            mug(c, 1, if sip { 14 } else { 18 }, fi);
        }
        "read" => {
            clawd(c, 0, Eyes::Right, Arms::RightAt(5), 0);
            let (mx, my) = [(22, 14), (24, 13), (25, 14), (23, 15)][f as usize % 4];
            magnifier(c, mx, my);
        }
        // detective
        "read@2" => {
            let top = clawd(c, 0, Eyes::Wink, Arms::RightAt(5), 0);
            c.rect(BX - 1, top - 1, BW + 2, 2, DBROWN);
            c.rect(BX + 2, top - 5, BW - 4, 4, BROWN);
            c.rect(BX + 4, top - 6, BW - 8, 1, BROWN);
            c.rect(BX + 4, top - 8, 1, 2, BLACK);
            c.rect(BX + BW - 5, top - 8, 1, 2, BLACK);
            let (mx, my) = [(22, 14), (24, 12), (25, 14), (23, 15)][f as usize % 4];
            magnifier(c, mx, my);
        }
        "edit" => {
            clawd(
                c,
                0,
                Eyes::Right,
                Arms::RightAt(if f == 2 { 7 } else { 3 }),
                0,
            );
            let (hx, hy) = [(27, 9), (28, 11), (29, 19), (28, 11)][f as usize % 4];
            c.line(BX + BW + 1, hy + 6, hx, hy + 1, WOOD);
            c.rect(hx - 2, hy - 2, 5, 3, GRAY);
            if f == 2 {
                sparkle(c, 30, 24, YELLOW);
            }
        }
        // pencil on paper
        "edit@2" => {
            clawd(c, 0, Eyes::Right, Arms::RightAt(7), 0);
            c.rect(21, 25, 10, 6, WHITE);
            c.rect(21, 30, 10, 1, LGRAY);
            for i in 0..=fi.min(3) {
                c.rect(23, 26 + i, 2 + i * 2, 1, GRAY);
            }
            let px = 24 + fi * 2;
            c.line(px, 26 + fi.min(3), px + 3, 20 + fi.min(3), YELLOW);
            c.px(px, 26 + fi.min(3), BLACK);
            c.px(px + 3, 20 + fi.min(3), PINK);
        }
        "wave" => {
            clawd(
                c,
                0,
                Eyes::Happy,
                Arms::RightAt([0, 2, 0, 2][f as usize % 4]),
                0,
            );
        }
        "jump" => {
            let dy = [0, -4, -6, -2][f as usize % 4];
            clawd(c, dy, Eyes::Wide, Arms::Up, if f == 0 { 0 } else { 3 });
            c.glyph(15, 0, G_EXCL, RED);
        }
        "celebrate" => {
            let dy = [0, -3, -6, -6, -3, 0][f as usize % 6];
            clawd(c, dy, Eyes::Happy, Arms::Up, if dy < 0 { 3 } else { 0 });
            let conf = [
                (3, 3, RED),
                (27, 5, YELLOW),
                (8, 1, SKY),
                (22, 2, PINK),
                (14, 4, GREEN),
                (30, 1, RED),
            ];
            for (i, (x, y, col)) in conf.iter().enumerate() {
                if (i as u32) < f + 1 {
                    c.rect(*x, y + fi, 2, 2, *col);
                }
            }
        }
        // party hat + little stars
        "celebrate@2" => {
            let dy = [0, -2, -4, -4, -2, 0][f as usize % 6];
            let top = clawd(c, dy, Eyes::Happy, Arms::Up, if dy < 0 { 3 } else { 0 });
            for i in 0..6 {
                let w = 7 - i;
                c.rect(
                    BX + 9 - w / 2,
                    top - 1 - i,
                    w.max(1),
                    1,
                    if i % 2 == 0 { PINK } else { YELLOW },
                );
            }
            c.px(BX + 9, top - 8, WHITE);
            for (i, (x, y)) in [(2, 6), (29, 4), (4, 14), (28, 13)].iter().enumerate() {
                if (i as i32 + fi) % 2 == 0 {
                    sparkle(c, *x, *y, YELLOW);
                }
            }
        }
        "error" => {
            clawd(c, 2, Eyes::X, Arms::None, 3);
            let puff = [(6, 6), (24, 4), (14, 3), (26, 9)][f as usize % 4];
            c.ellipse(puff.0 as f32, puff.1 as f32, 3.0, 2.0, SMOKE);
            c.ellipse(puff.0 as f32 + 4.0, puff.1 as f32 + 1.0, 2.0, 2.0, SMOKE);
            c.glyph(26, 12, G_Q, RED);
        }
        "look" => {
            clawd(
                c,
                0,
                [Eyes::Left, Eyes::Open, Eyes::Right, Eyes::Open][f as usize % 4],
                Arms::Side,
                0,
            );
        }
        // stretch and yawn (also the wake-up transition)
        "idle@3" | "wake" => {
            let up = (1..=3).contains(&f);
            clawd(
                c,
                if up { -1 } else { 0 },
                if up { Eyes::Closed } else { Eyes::Open },
                if up { Arms::Up } else { Arms::Side },
                0,
            );
            if f == 2 || f == 3 {
                let top = 31 - 3 - BH - 1;
                c.rect(BX + 8, top + 8, 3, 2 + (f as i32 - 1).min(1), EYE);
            }
        }
        // bubblegum bubble that grows and pops
        "idle@4" => {
            let top = clawd(
                c,
                0,
                if f == 7 { Eyes::Wide } else { Eyes::Open },
                Arms::Side,
                0,
            );
            let (mx, my) = (BX + 9, top + 9);
            if f < 7 {
                let r = 1.0 + fi as f32 * 0.9;
                c.ellipse(mx as f32 + 0.5, my as f32 + 0.5 - r * 0.2, r, r * 0.9, PINK);
                c.px(mx - (r * 0.4) as i32, my - (r * 0.6) as i32, WHITE);
            } else {
                for (dx, dy) in [(-4, -2), (4, -1), (-2, 3), (3, 3), (0, -4)] {
                    c.px(mx + dx, my + dy, PINK);
                }
            }
        }
        // snot bubble that swells and shrinks
        "sleep@3" => {
            let top = clawd(c, 3, Eyes::Closed, Arms::None, 3);
            let r = [1.0, 1.6, 2.4, 3.0, 2.4, 1.6][f as usize % 6];
            c.ellipse(
                (BX + 13) as f32,
                (top + 8) as f32,
                r,
                r,
                [190, 220, 240, 200],
            );
            c.px(BX + 12, top + 7 - (r as i32) / 2, WHITE);
            c.glyph(2, 6 - (fi % 3), G_Z, SKY);
        }
        // light bulb that flickers on
        "think@3" => {
            let lit = f >= 3;
            let top = clawd(
                c,
                if f == 3 { -1 } else { 0 },
                if lit { Eyes::Wide } else { Eyes::Up },
                if lit { Arms::RightAt(2) } else { Arms::Side },
                0,
            );
            let (bx, by) = (BX + 7, top - 9);
            let glass = if lit || f == 1 { BULB } else { LGRAY };
            c.ellipse(bx as f32 + 2.5, by as f32 + 2.5, 2.8, 2.8, glass);
            c.rect(bx + 1, by + 5, 3, 2, GRAY);
            if lit {
                c.px(bx + 1, by + 1, WHITE);
                let ray = if fi % 2 == 0 { YELLOW } else { BULB };
                for (dx, dy) in [(-3, 2), (7, 2), (2, -3), (-2, -2), (6, -2)] {
                    c.px(bx + dx, by + dy, ray);
                }
            }
        }
        // typing very fast, sweating
        "typing@5" => {
            let top = clawd(c, bob(1), Eyes::Wide, Arms::RightAt(6 + bob(2)), 0);
            laptop(c, 20, fi);
            let drop = 1 + fi;
            c.px(BX - 1, top + drop, SKY);
            c.px(BX - 1, top + drop + 1, SKY);
            if f >= 2 {
                c.px(BX + 2, top - 3 + fi, SKY);
            }
            if fi % 2 == 0 {
                c.px(31, 20, WHITE);
                c.px(30, 18, WHITE);
            }
        }
        // reading a book and turning pages
        "read@3" => {
            clawd(
                c,
                0,
                if f == 5 { Eyes::Happy } else { Eyes::Right },
                Arms::RightAt(6),
                0,
            );
            c.rect(20, 16, 11, 8, BLUE);
            c.rect(21, 17, 4, 6, WHITE);
            c.rect(26, 17, 4, 6, WHITE);
            for i in 0..3 {
                c.rect(22, 18 + i * 2, 2, 1, GRAY);
                c.rect(27, 18 + i * 2, 2, 1, GRAY);
            }
            if f == 3 || f == 4 {
                // the page lifting over the spine
                let h = if f == 3 { 6 } else { 4 };
                c.rect(25, 23 - h, 2, h, CREAM);
            }
        }
        // paintbrush leaving colored strokes
        "edit@3" => {
            clawd(c, 0, Eyes::Right, Arms::RightAt(4 + (fi % 2) * 2), 0);
            let cols = [RED, YELLOW, GREEN, SKY, PINK, BLUE];
            for i in 0..=fi.min(5) {
                c.rect(21 + i, 28 - (i % 2), 1, 3, cols[i as usize]);
            }
            let (hx, hy) = (21 + fi.min(5), 26 - (fi % 2));
            c.line(BX + BW + 1, 18, hx + 1, hy - 1, WOOD);
            c.rect(hx, hy - 1, 2, 2, cols[f as usize % 6]);
        }
        // waving with both arms
        "wave@2" => {
            let up = f.is_multiple_of(2);
            clawd(
                c,
                if up { -1 } else { 0 },
                Eyes::Happy,
                if up { Arms::Up } else { Arms::Side },
                if up { 0 } else { 1 },
            );
            if up {
                sparkle(c, 2, 6, YELLOW);
                sparkle(c, 29, 6, YELLOW);
            }
        }
        // holding up a trophy
        "celebrate@3" => {
            let dy = [0, -2, -3, -3, -2, 0][f as usize % 6];
            let top = clawd(c, dy, Eyes::Happy, Arms::Up, 0);
            let tx = BX + 6;
            let ty = top - 9;
            c.rect(tx, ty, 7, 4, GOLD);
            c.rect(tx + 1, ty, 5, 1, YELLOW);
            c.px(tx - 1, ty + 1, GOLD);
            c.px(tx + 7, ty + 1, GOLD);
            c.rect(tx + 3, ty + 4, 1, 2, GOLD);
            c.rect(tx + 1, ty + 6, 5, 2, GOLD);
            if fi % 2 == 1 {
                sparkle(c, tx - 3, ty - 1, WHITE);
                sparkle(c, tx + 9, ty + 2, WHITE);
            }
        }
        // a little rain cloud over the head
        "error@2" => {
            let top = clawd(c, 1, Eyes::Closed, Arms::None, 0);
            let cy = (top - 7) as f32;
            c.ellipse(13.0, cy, 4.0, 2.5, CLOUD);
            c.ellipse(18.0, cy - 1.0, 4.0, 3.0, CLOUD);
            c.ellipse(22.0, cy + 0.5, 3.0, 2.0, CLOUD);
            for (i, x) in [11, 15, 19, 23].iter().enumerate() {
                let y = top - 4 + ((fi + i as i32 * 2) % 4);
                c.px(*x, y, SKY);
                c.px(*x, y + 1, SKY);
            }
        }
        // something landed next to it
        "startle" => {
            let dy = [0, -3, -1][f as usize % 3];
            clawd(c, dy, Eyes::Wide, Arms::Up, if dy < 0 { 3 } else { 0 });
            c.glyph(24, 2, G_EXCL, YELLOW);
            c.glyph(5, 4, G_EXCL, YELLOW);
        }
        _ => {
            clawd(c, 0, Eyes::Open, Arms::Side, 0);
        }
    }
}

pub fn generate() -> (image::RgbaImage, SheetMeta) {
    let mut img = image::RgbaImage::new(FW * COLS, FH * ANIMS.len() as u32);
    let mut animations = BTreeMap::new();
    for (row, (name, frames, fps, looping)) in ANIMS.iter().enumerate() {
        for f in 0..*frames {
            let mut c = Canvas {
                img: &mut img,
                ox: (f * FW) as i32,
                oy: (row as u32 * FH) as i32,
            };
            draw_frame(&mut c, name, f);
        }
        animations.insert(
            name.to_string(),
            Anim {
                row: row as u32,
                frames: *frames,
                fps: *fps,
                looping: *looping,
            },
        );
    }
    (
        img,
        SheetMeta {
            frame_w: FW,
            frame_h: FH,
            tint: false,
            animations,
        },
    )
}

/// Copy with colored bands per row and a grid, to draw on top of.
pub fn guide(img: &image::RgbaImage) -> image::RgbaImage {
    let mut g = image::RgbaImage::new(img.width(), img.height());
    let bands = [[255, 220, 220, 255], [220, 235, 255, 255]];
    for (x, y, p) in g.enumerate_pixels_mut() {
        let row = y / FH;
        let col = x / FW;
        let mut base = bands[(row % 2) as usize];
        if let Some((_, frames, _, _)) = ANIMS.get(row as usize)
            && col >= *frames
        {
            base = [90, 90, 90, 255]; // unused frame
        }
        if x % FW == 0 || y % FH == 0 {
            base = [120, 120, 160, 255];
        }
        let s = img.get_pixel(x, y).0;
        let a = s[3] as u32;
        *p = image::Rgba([
            ((s[0] as u32 * a + base[0] as u32 * (255 - a)) / 255) as u8,
            ((s[1] as u32 * a + base[1] as u32 * (255 - a)) / 255) as u8,
            ((s[2] as u32 * a + base[2] as u32 * (255 - a)) / 255) as u8,
            255,
        ]);
    }
    g
}

/// Body shades to tell several pets apart: 0 = original, negative values
/// darken, positive ones lighten. The order is the assignment order.
pub const SHADES: [f32; 5] = [0.0, -0.25, 0.28, -0.42, 0.48];

/// Mascot body color for `shade` (so the panel matches the pet).
pub fn body_color(shade: usize) -> [u8; 3] {
    let k = SHADES[shade.min(SHADES.len() - 1)];
    let f = |v: u8| {
        let v = v as f32;
        (if k > 0.0 {
            v + (255.0 - v) * k
        } else {
            v * (1.0 + k)
        })
        .round() as u8
    };
    [f(BODY[0]), f(BODY[1]), f(BODY[2])]
}

/// Orange body pixel (accessories — wood, coffee, hats… — are left alone).
fn is_body(p: [u8; 4]) -> bool {
    let [r, g, b, a] = p;
    a > 0 && r >= 170 && (70..=170).contains(&g) && b < g
}

/// Copy of the spritesheet with the body lightened (k > 0) or darkened (k < 0).
pub fn shaded(img: &image::RgbaImage, k: f32) -> image::RgbaImage {
    let mut out = img.clone();
    if k == 0.0 {
        return out;
    }
    for p in out.pixels_mut() {
        if is_body(p.0) {
            for ch in p.0.iter_mut().take(3) {
                let v = *ch as f32;
                *ch = if k > 0.0 {
                    v + (255.0 - v) * k
                } else {
                    v * (1.0 + k)
                }
                .round() as u8;
            }
        }
    }
    out
}

/// App icon: the first idle frame, scaled up without smoothing.
pub fn icon(sheet: &Sheet, size: u32) -> image::RgbaImage {
    let a = sheet.anim("idle");
    let (fw, fh) = (sheet.meta.frame_w, sheet.meta.frame_h);
    let frame = image::imageops::crop_imm(&sheet.rgba, 0, a.row * fh, fw, fh).to_image();
    image::imageops::resize(&frame, size, size, image::imageops::FilterType::Nearest)
}

pub fn write_assets(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (img, meta) = generate();
    let sheet = Sheet {
        meta: meta.clone(),
        rgba: img.clone(),
        source: String::new(),
    };
    // For installers (.deb, .app); not read by the app itself.
    let pk = Path::new("packaging");
    if pk.is_dir() {
        let _ = icon(&sheet, 64).save(pk.join("linux").join("screen-agents.png"));
        let _ = icon(&sheet, 512).save(pk.join("macos").join("icon.png"));
    }
    img.save(dir.join("spritesheet.png"))
        .map_err(|e| e.to_string())?;
    guide(&img)
        .save(dir.join("spritesheet_guide.png"))
        .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("animations.json"),
        serde_json::to_string_pretty(&meta).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_are_resolved_by_seed() {
        let (rgba, meta) = generate();
        let s = Sheet {
            meta,
            rgba,
            source: String::new(),
        };
        // typing + typing@2..@5
        let picks: std::collections::BTreeSet<&str> =
            (0..10).map(|i| s.resolve("typing", i)).collect();
        assert_eq!(picks.len(), 5);
        assert!(
            picks
                .iter()
                .all(|p| *p == "typing" || p.starts_with("typing@"))
        );
        // no variants ⇒ always the name itself
        assert!((0..5).all(|i| s.resolve("walk", i) == "walk"));
        // a variant never "leaks" into another name with the same prefix
        assert!((0..5).all(|i| !s.resolve("sit", i).starts_with("sleep")));
    }

    #[test]
    fn shades_only_touch_the_body() {
        let mut img = image::RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba(BODY));
        img.put_pixel(1, 0, image::Rgba(YELLOW));
        let dark = shaded(&img, -0.4);
        let light = shaded(&img, 0.4);
        assert!(dark.get_pixel(0, 0).0[0] < BODY[0]);
        assert!(light.get_pixel(0, 0).0[1] > BODY[1]);
        assert_eq!(dark.get_pixel(1, 0).0, YELLOW);
        assert_eq!(light.get_pixel(1, 0).0, YELLOW);
        assert_eq!(shaded(&img, 0.0), img);
        assert_eq!(body_color(0), [BODY[0], BODY[1], BODY[2]]);
        // shades differ from each other
        let cols: std::collections::BTreeSet<[u8; 3]> = (0..SHADES.len()).map(body_color).collect();
        assert_eq!(cols.len(), SHADES.len());
    }

    #[test]
    fn generated_sheet_is_consistent() {
        let (img, meta) = generate();
        assert_eq!(img.width(), 256);
        assert_eq!(meta.animations.len(), ANIMS.len());
        // Every used frame has at least one opaque pixel.
        for a in meta.animations.values() {
            for f in 0..a.frames {
                let opaque = (0..FH)
                    .any(|y| (0..FW).any(|x| img.get_pixel(f * FW + x, a.row * FH + y).0[3] > 0));
                assert!(opaque, "empty frame on row {}", a.row);
            }
        }
    }
    #[test]
    fn non_loop_holds_last_frame() {
        let (rgba, meta) = generate();
        let s = Sheet {
            meta,
            rgba,
            source: String::new(),
        };
        assert_eq!(s.frame_at("celebrate", 100.0).1, 5);
        assert_eq!(s.frame_at("inexistente", 0.0).0, s.anim("idle").row);
    }
}
