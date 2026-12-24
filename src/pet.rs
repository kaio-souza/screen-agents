//! The pet's body: physics, brain (weighted intents) and animation choice.

use crate::world::AgentState;
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use rand::RngExt;
use std::collections::VecDeque;

const GRAVITY: f32 = 1800.0;
const TERMINAL: f32 = 1400.0;
const RESTITUTION: f32 = 0.4;
const FRICTION: f32 = 6.0;
pub const SLEEP_AFTER_S: f32 = 120.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Idle,
    Wander { target_x: f32, speed: f32 },
    Pace { dir: f32 },
    Sit,
    Sleep,
    Look,
    Act(&'static str), // think/typing/read/edit/wave/error: animation in place
    Jump,
    Celebrate,
    Greet { facing_right: bool },
    Exit { dir: f32 },
}

/// Bounds of the world the pet lives in (screen coordinates, in points).
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub width: f32,
    pub floor: f32,
}

pub struct Pet {
    pub session_id: String,
    /// Top-left corner of the sprite "box".
    pub pos: Pos2,
    pub vel: Vec2,
    pub size: f32,
    pub facing_right: bool,
    pub on_ground: bool,
    pub intent: Intent,
    intent_left: f32,
    pub anim: &'static str,
    pub anim_t: f32,
    /// Index of the body shade (sprites::SHADES).
    pub shade: usize,
    /// Random pick of the current animation's visual variant (see Sheet::resolve).
    pub variant: u32,
    pub dragging: bool,
    pub pinned: bool,
    drag_hist: VecDeque<(f64, Pos2)>,
    fall_start_y: f32,
    pub last_state: Option<AgentState>,
    pub idle_for: f32,
    pub greet_cooldown: f32,
    /// Range of `pos.x` this pet prefers (its slice of the screen), so a few
    /// pets spread out instead of piling up. `None` = the whole screen.
    pub home: Option<(f32, f32)>,
    /// Walked off screen while Leaving: can be removed.
    pub gone: bool,
    /// Landed from a real fall this frame (neighbors get startled).
    pub landed: bool,
    /// Subagents seen last frame (one finishing = the parent catches it).
    pub minis_seen: usize,
}

fn pick(items: &[(Intent, u32)]) -> &Intent {
    let total: u32 = items.iter().map(|i| i.1).sum();
    let mut r = rand::rng().random_range(0..total.max(1));
    for (it, w) in items {
        if r < *w {
            return it;
        }
        r -= w;
    }
    &items[0].0
}

impl Pet {
    pub fn new(session_id: &str, bounds: Bounds, size: f32) -> Self {
        let mut rng = rand::rng();
        let x = rng.random_range(0.0..(bounds.width - size).max(1.0));
        Self {
            session_id: session_id.into(),
            pos: pos2(x, -size), // spawns above the screen and falls
            vel: vec2(rng.random_range(-120.0..120.0), 0.0),
            size,
            facing_right: rng.random_bool(0.5),
            on_ground: false,
            intent: Intent::Idle,
            intent_left: 0.0,
            anim: "fall",
            anim_t: 0.0,
            variant: 0,
            shade: 0,
            dragging: false,
            pinned: false,
            drag_hist: VecDeque::new(),
            fall_start_y: -size,
            last_state: None,
            idle_for: 0.0,
            greet_cooldown: 5.0,
            gone: false,
            home: None,
            landed: false,
            minis_seen: 0,
        }
    }

    pub fn center(&self) -> Pos2 {
        self.pos + vec2(self.size / 2.0, self.size / 2.0)
    }

    fn set_anim(&mut self, a: &'static str) {
        if self.anim != a {
            self.anim = a;
            self.anim_t = 0.0;
            self.variant = rand::rng().random();
        }
    }

    pub fn set_intent(&mut self, i: Intent, secs: f32) {
        self.intent = i;
        self.intent_left = secs;
    }

    // ───── dragging ─────
    pub fn drag_to(&mut self, p: Pos2, t: f64) {
        self.dragging = true;
        self.on_ground = false;
        self.pos = p;
        self.drag_hist.push_back((t, p));
        while self.drag_hist.len() > 6 {
            self.drag_hist.pop_front();
        }
    }

    pub fn release(&mut self) {
        self.dragging = false;
        self.vel = Vec2::ZERO;
        if let (Some(a), Some(b)) = (self.drag_hist.front(), self.drag_hist.back()) {
            let dt = (b.0 - a.0) as f32;
            if dt > 0.005 {
                self.vel = ((b.1 - a.1) / dt).clamp(vec2(-2500.0, -2500.0), vec2(2500.0, 2500.0));
            }
        }
        self.drag_hist.clear();
        self.fall_start_y = self.pos.y;
        self.intent_left = 0.0;
    }

    /// Picks the next intent from the agent's state.
    fn brain(&mut self, state: AgentState, bounds: Bounds, sleep_enabled: bool) {
        let mut rng = rand::rng();
        let w = (bounds.width - self.size).max(1.0);
        let (lo, hi) = self.home.unwrap_or((0.0, w));
        let wander = |speed: f32| Intent::Wander {
            target_x: if hi > lo {
                rand::rng().random_range(lo..hi)
            } else {
                lo
            },
            speed,
        };
        let (intent, secs) = match state {
            // Sit down first, then doze off.
            AgentState::Idle if sleep_enabled && self.idle_for > SLEEP_AFTER_S => {
                if matches!(self.intent, Intent::Sit | Intent::Sleep) {
                    (Intent::Sleep, 30.0)
                } else {
                    (Intent::Sit, 1.5)
                }
            }
            AgentState::Idle | AgentState::Done => {
                let items = [
                    (wander(60.0), 5),
                    (Intent::Sit, 3),
                    (Intent::Look, 2),
                    (Intent::Idle, 2),
                ];
                (pick(&items).clone(), rng.random_range(3.0..7.0))
            }
            AgentState::Thinking => {
                let dir = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let items = [(Intent::Pace { dir }, 6), (Intent::Act("think"), 4)];
                (pick(&items).clone(), rng.random_range(1.5..3.5))
            }
            AgentState::Bash | AgentState::Working => (Intent::Act("typing"), 3.0),
            AgentState::Reading => {
                let items = [(Intent::Act("read"), 7), (wander(30.0), 3)];
                (pick(&items).clone(), rng.random_range(2.0..4.0))
            }
            AgentState::Editing => (Intent::Act("edit"), 3.0),
            AgentState::Delegating => {
                let items = [(Intent::Act("wave"), 3), (Intent::Act("think"), 7)];
                (pick(&items).clone(), 2.5)
            }
            AgentState::Waiting => {
                let items = [(Intent::Jump, 6), (Intent::Act("wave"), 4)];
                (pick(&items).clone(), 1.5)
            }
            AgentState::Error => (Intent::Act("error"), 4.0),
            AgentState::Leaving => {
                let dir = if self.center().x < bounds.width / 2.0 {
                    -1.0
                } else {
                    1.0
                };
                (Intent::Exit { dir }, 999.0)
            }
        };
        self.set_intent(intent, secs);
    }

    /// Advances the simulation. `celebrate_dur` is the celebrate animation length.
    pub fn tick(
        &mut self,
        dt: f32,
        state: AgentState,
        bounds: Bounds,
        sleep_enabled: bool,
        celebrate_dur: f32,
    ) {
        // Timers use real time (frames can be up to 0.5 s apart when nothing
        // moves); physics uses a clamped step so a stall doesn't teleport.
        let real = dt;
        let dt = dt.min(0.05);
        self.anim_t += real;
        self.greet_cooldown -= real;

        // Immediate reaction to state changes.
        if self.last_state != Some(state) {
            let prev = self.last_state;
            self.last_state = Some(state);
            self.idle_for = 0.0;
            self.intent_left = 0.0;
            if state == AgentState::Done && prev.is_some() {
                self.set_intent(Intent::Celebrate, celebrate_dur.max(0.5) + 0.3);
            } else if self.intent == Intent::Sleep && state != AgentState::Leaving {
                // Woken up by work: stretch before starting.
                self.set_intent(Intent::Act("wake"), 0.75);
            }
        }
        if state == AgentState::Idle {
            self.idle_for += real;
        }

        if self.dragging {
            self.set_anim("dragged");
            return;
        }

        // ───── physics ─────
        let floor_y = bounds.floor - self.size;
        let right = bounds.width - self.size;
        if !self.on_ground {
            self.vel.y = (self.vel.y + GRAVITY * dt).min(TERMINAL);
            self.pos += self.vel * dt;
            let leaving = matches!(self.intent, Intent::Exit { .. });
            if !leaving {
                if self.pos.x < 0.0 {
                    self.pos.x = 0.0;
                    self.vel.x = -self.vel.x * RESTITUTION;
                } else if self.pos.x > right {
                    self.pos.x = right;
                    self.vel.x = -self.vel.x * RESTITUTION;
                }
            }
            if self.pos.y >= floor_y {
                self.pos.y = floor_y;
                self.on_ground = true;
                let fell = floor_y - self.fall_start_y;
                self.vel.y = 0.0;
                self.landed = fell > 150.0;
                if fell > 400.0 && !matches!(self.intent, Intent::Celebrate | Intent::Jump) {
                    self.set_intent(Intent::Act("error"), 0.6); // dizzy from the fall
                }
            }
            if !self.on_ground {
                if self.vel.y > 200.0 || matches!(self.intent, Intent::Idle) && self.vel.y > 0.0 {
                    self.set_anim("fall");
                }
                return;
            }
        }
        // on the ground: friction on leftover sliding
        if self.vel.x.abs() > 1.0 {
            self.pos.x += self.vel.x * dt;
            self.vel.x *= (1.0 - FRICTION * dt).max(0.0);
            self.pos.x = self.pos.x.clamp(0.0, right.max(0.0));
        } else {
            self.vel.x = 0.0;
        }
        // floor moved (resolution / config): fall again or step up
        if (self.pos.y - floor_y).abs() > 0.5 {
            if self.pos.y < floor_y {
                self.on_ground = false;
                self.fall_start_y = self.pos.y;
            } else {
                self.pos.y = floor_y;
            }
        }

        // ───── brain ─────
        // Out of its slice (another pet took the spot, or the screen changed):
        // walk back before doing anything else.
        if let Some((lo, hi)) = self.home {
            let away = self.pos.x < lo - 2.0 || self.pos.x > hi + 2.0;
            let busy = matches!(
                self.intent,
                Intent::Wander { .. }
                    | Intent::Exit { .. }
                    | Intent::Celebrate
                    | Intent::Greet { .. }
            );
            if away
                && !busy
                && !self.pinned
                && self.on_ground
                && !matches!(state, AgentState::Leaving)
            {
                let target_x = if self.pos.x < lo {
                    lo + (hi - lo) * 0.3
                } else {
                    hi - (hi - lo) * 0.3
                };
                self.set_intent(
                    Intent::Wander {
                        target_x,
                        speed: 90.0,
                    },
                    8.0,
                );
            }
        }
        self.intent_left -= real;
        if self.intent_left <= 0.0 && !self.pinned {
            self.brain(state, bounds, sleep_enabled);
        }
        if self.pinned
            && !matches!(
                self.intent,
                Intent::Act(_) | Intent::Idle | Intent::Sit | Intent::Sleep
            )
        {
            self.set_intent(Intent::Idle, 1.0);
        }

        match self.intent.clone() {
            Intent::Idle => self.set_anim("idle"),
            Intent::Sit => self.set_anim("sit"),
            Intent::Sleep => self.set_anim("sleep"),
            Intent::Look => self.set_anim("look"),
            Intent::Act(a) => self.set_anim(a),
            Intent::Celebrate => self.set_anim("celebrate"),
            Intent::Greet { facing_right } => {
                self.facing_right = facing_right;
                self.set_anim("wave");
            }
            Intent::Jump => {
                self.set_anim("jump");
                if self.on_ground && rand::rng().random_bool((dt * 1.5).clamp(0.0, 1.0) as f64) {
                    self.vel.y = -420.0;
                    self.on_ground = false;
                    self.fall_start_y = self.pos.y;
                }
            }
            Intent::Wander { target_x, speed } => {
                let d = target_x - self.pos.x;
                if d.abs() < 3.0 {
                    self.set_intent(Intent::Idle, rand::rng().random_range(1.0..3.0));
                } else {
                    self.facing_right = d > 0.0;
                    self.pos.x += d.signum() * speed * dt;
                    self.set_anim("walk");
                }
            }
            Intent::Pace { dir } => {
                let nx = self.pos.x + dir * 40.0 * dt;
                let (lo, hi) = self.home.unwrap_or((0.0, right));
                if nx < lo.max(0.0) || nx > hi.min(right) {
                    self.intent = Intent::Pace { dir: -dir };
                } else {
                    self.pos.x = nx;
                }
                self.facing_right = dir > 0.0;
                self.set_anim("walk");
            }
            Intent::Exit { dir } => {
                self.facing_right = dir > 0.0;
                self.pos.x += dir * 120.0 * dt;
                self.set_anim("walk");
                if self.pos.x < -self.size * 1.5 || self.pos.x > bounds.width + self.size * 0.5 {
                    self.gone = true;
                }
            }
        }
        if !matches!(self.intent, Intent::Exit { .. }) {
            self.pos.x = self.pos.x.clamp(0.0, right.max(0.0));
        }
    }

    /// Can it stop to greet another pet?
    pub fn can_greet(&self) -> bool {
        self.on_ground
            && !self.dragging
            && !self.pinned
            && self.greet_cooldown <= 0.0
            && matches!(self.intent, Intent::Wander { .. } | Intent::Pace { .. })
    }

    /// Something landed next to it: hop with a start.
    pub fn startle(&mut self, other_x: f32) {
        if self.on_ground && !self.dragging && !matches!(self.intent, Intent::Exit { .. }) {
            self.facing_right = other_x > self.pos.x;
            self.set_intent(Intent::Act("startle"), 0.6);
            self.vel.y = -260.0;
            self.on_ground = false;
            self.fall_start_y = self.pos.y;
        }
    }

    /// A subagent finished and came back: a quick happy wave.
    pub fn catch_mini(&mut self) {
        if self.on_ground
            && !self.dragging
            && matches!(
                self.intent,
                Intent::Act(_) | Intent::Idle | Intent::Pace { .. }
            )
        {
            self.set_intent(
                Intent::Greet {
                    facing_right: self.facing_right,
                },
                0.8,
            );
        }
    }

    pub fn greet(&mut self, other_x: f32) {
        self.set_intent(
            Intent::Greet {
                facing_right: other_x > self.pos.x,
            },
            1.5,
        );
        self.greet_cooldown = 20.0;
    }

    /// Moving on screen (needs smooth frames), as opposed to animating in place.
    pub fn is_moving(&self) -> bool {
        !self.on_ground
            || self.dragging
            || self.vel.x.abs() > 1.0
            || matches!(
                self.intent,
                Intent::Wander { .. } | Intent::Pace { .. } | Intent::Exit { .. } | Intent::Jump
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const B: Bounds = Bounds {
        width: 1000.0,
        floor: 700.0,
    };

    #[test]
    fn falls_to_floor() {
        let mut p = Pet::new("s", B, 96.0);
        for _ in 0..200 {
            p.tick(1.0 / 30.0, AgentState::Bash, B, true, 0.6);
        }
        assert!(p.on_ground);
        assert_eq!(p.pos.y, B.floor - 96.0);
        assert_eq!(p.anim, "typing");
    }

    #[test]
    fn walks_back_and_stays_in_its_slice() {
        let mut p = Pet::new("s", B, 80.0);
        p.pos.x = 10.0;
        p.home = Some((900.0, 1100.0));
        let mut inside_after = None;
        for i in 0..30 * 120 {
            p.tick(1.0 / 30.0, AgentState::Idle, B, false, 0.6);
            let inside = p.pos.x >= 898.0 && p.pos.x <= 1102.0;
            if inside && inside_after.is_none() {
                inside_after = Some(i);
            }
            if inside_after.is_some() && p.on_ground {
                assert!(inside, "left its slice at x={}", p.pos.x);
            }
        }
        assert!(inside_after.is_some(), "never reached its slice");
    }

    #[test]
    fn stays_inside_walls() {
        let mut p = Pet::new("s", B, 96.0);
        p.vel = vec2(5000.0, 0.0);
        for _ in 0..600 {
            p.tick(1.0 / 30.0, AgentState::Idle, B, true, 0.6);
            assert!(p.pos.x >= 0.0 && p.pos.x <= B.width - 96.0);
        }
    }

    #[test]
    fn throw_gives_velocity() {
        let mut p = Pet::new("s", B, 96.0);
        p.drag_to(pos2(100.0, 100.0), 0.0);
        p.drag_to(pos2(200.0, 100.0), 0.1);
        p.release();
        assert!(p.vel.x > 500.0);
    }

    #[test]
    fn leaving_walks_off_screen() {
        let mut p = Pet::new("s", B, 96.0);
        for _ in 0..3000 {
            p.tick(1.0 / 30.0, AgentState::Leaving, B, true, 0.6);
            if p.gone {
                return;
            }
        }
        panic!("did not leave the screen");
    }

    #[test]
    fn sits_before_sleeping_and_stretches_on_wake() {
        let mut p = Pet::new("s", B, 96.0);
        let mut sat = false;
        for _ in 0..30 * 200 {
            p.tick(1.0 / 30.0, AgentState::Idle, B, true, 0.6);
            sat |= p.intent == Intent::Sit && p.idle_for > SLEEP_AFTER_S;
            if p.intent == Intent::Sleep {
                break;
            }
        }
        assert!(sat, "should sit down before sleeping");
        assert_eq!(p.intent, Intent::Sleep);
        p.tick(1.0 / 30.0, AgentState::Bash, B, true, 0.6);
        assert_eq!(p.anim, "wake");
    }

    #[test]
    fn celebrates_on_done() {
        let mut p = Pet::new("s", B, 96.0);
        for _ in 0..100 {
            p.tick(1.0 / 30.0, AgentState::Bash, B, true, 0.6);
        }
        p.tick(1.0 / 30.0, AgentState::Done, B, true, 0.6);
        p.tick(1.0 / 30.0, AgentState::Done, B, true, 0.6);
        assert_eq!(p.anim, "celebrate");
    }
}
