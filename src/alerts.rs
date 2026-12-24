//! Desktop notifications and sounds for things that need the user.
//! - A permission waiting longer than `notify_after_s` → notification.
//! - A long task (≥ 60 s) finishing → notification.
//! - Optional sounds: a chime when a task finishes, a ping on a new permission.

use crate::config::Config;
use crate::world::{AgentState, Session};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LONG_TASK: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Seen {
    state: Option<AgentState>,
    busy_since: Option<Instant>,
    waiting_since: Option<Instant>,
    notified_wait: bool,
}

#[derive(Default)]
pub struct Alerts {
    seen: HashMap<String, Seen>,
}

impl Alerts {
    /// Call once per frame with the current sessions.
    pub fn update(&mut self, sessions: &[Session], cfg: &Config) {
        self.seen
            .retain(|id, _| sessions.iter().any(|s| &s.id == id));
        for s in sessions {
            let e = self.seen.entry(s.id.clone()).or_default();
            let first = e.state.is_none();
            let prev = e.state.replace(s.state);
            if first {
                e.busy_since = s.busy_since;
                continue;
            }
            // Finished.
            if s.state == AgentState::Done && prev != Some(AgentState::Done) {
                if cfg.sounds {
                    play(Sound::Done, cfg.volume);
                }
                if let Some(b) = e.busy_since
                    && cfg.notifications
                    && b.elapsed() >= LONG_TASK
                {
                    notify(
                        &format!("{} finished", s.project),
                        &format!("after {}", crate::app::fmt_duration(b.elapsed().as_secs())),
                    );
                }
            }
            e.busy_since = s.busy_since;
            // Needs the user: one of our permission bubbles, or the terminal's prompt.
            let waiting = !s.pending.is_empty() || s.state == AgentState::Waiting;
            match (waiting, e.waiting_since) {
                (true, None) => {
                    e.waiting_since = Some(Instant::now());
                    e.notified_wait = false;
                    if cfg.sounds {
                        play(Sound::Attention, cfg.volume);
                    }
                }
                (true, Some(t))
                    if !e.notified_wait
                        && cfg.notifications
                        && t.elapsed() >= Duration::from_secs(cfg.notify_after_s) =>
                {
                    e.notified_wait = true;
                    let what = s
                        .pending
                        .front()
                        .map(|p| p.summary.clone())
                        .unwrap_or_else(|| s.activity.clone());
                    notify(&format!("{} needs you", s.project), &what);
                }
                (false, Some(_)) => e.waiting_since = None,
                _ => {}
            }
        }
    }
}

/// Sends a notification without blocking the UI (D-Bus calls can take a while).
pub fn notify(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let r = notify_rust::Notification::new()
            .appname("Screen Agents")
            .summary(&title)
            .body(&body)
            .show();
        if let Err(e) = r {
            crate::applog::line(&format!("notification failed: {e}"));
        }
    });
}

#[derive(Clone, Copy)]
pub enum Sound {
    Done,
    Attention,
}

/// Short synthesized tone as a 16-bit mono WAV.
fn wav(sound: Sound, volume: f32) -> Vec<u8> {
    const RATE: u32 = 22050;
    // (frequency Hz, duration s) notes
    let notes: &[(f32, f32)] = match sound {
        Sound::Done => &[(784.0, 0.09), (1046.5, 0.16)],
        Sound::Attention => &[(880.0, 0.07), (0.0, 0.05), (880.0, 0.07)],
    };
    let mut samples: Vec<i16> = vec![];
    for &(f, d) in notes {
        let n = (d * RATE as f32) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // quick attack, exponential decay: a soft "bell"
            let env = (t * 400.0).min(1.0) * (-t * 18.0).exp();
            let v = (2.0 * std::f32::consts::PI * f * t).sin() * env * volume.clamp(0.0, 1.0);
            samples.push((v * i16::MAX as f32 * 0.8) as i16);
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Writes the WAV once per (sound, volume) into the cache folder.
fn sound_file(sound: Sound, volume: f32) -> Option<PathBuf> {
    let dir = dirs::cache_dir()?.join("screen-agents");
    let name = match sound {
        Sound::Done => "done",
        Sound::Attention => "attention",
    };
    let p = dir.join(format!("{name}-{}.wav", (volume * 100.0).round() as u32));
    if !p.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::write(&p, wav(sound, volume)).ok()?;
    }
    Some(p)
}

pub fn play(sound: Sound, volume: f32) {
    std::thread::spawn(move || {
        let Some(p) = sound_file(sound, volume) else {
            return;
        };
        play_file(&p);
    });
}

#[cfg(target_os = "linux")]
fn play_file(p: &std::path::Path) {
    use std::process::{Command, Stdio};
    for (cmd, args) in [
        ("pw-play", &[][..]),
        ("paplay", &[][..]),
        ("aplay", &["-q"][..]),
    ] {
        let ok = Command::new(cmd)
            .args(args)
            .arg(p)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            return;
        }
    }
}

#[cfg(target_os = "macos")]
fn play_file(p: &std::path::Path) {
    let _ = std::process::Command::new("afplay").arg(p).status();
}

#[cfg(windows)]
fn play_file(p: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_FILENAME, SND_NODEFAULT};
    let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    // Synchronous: we are already on our own thread.
    unsafe {
        PlaySoundW(
            w.as_ptr(),
            std::ptr::null_mut(),
            SND_FILENAME | SND_NODEFAULT,
        )
    };
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn play_file(_: &std::path::Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_matches_data() {
        let w = wav(Sound::Done, 0.5);
        assert_eq!(&w[0..4], b"RIFF");
        let data_len = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(w.len(), 44 + data_len);
        assert!(data_len > 1000);
    }
}
