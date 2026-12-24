//! Global pointer position, read straight from the X server (Linux/XWayland).
//!
//! While dragging, the pet window moves along with the mouse; computing the
//! global position as `window position + local position` uses a stale window
//! position and makes the pet jitter or slip away from the pointer. X knows the
//! real position no matter which window is underneath.

use eframe::egui::{Pos2, pos2};

pub struct Pointer {
    pub pos: Pos2,
    /// Left button is pressed.
    pub primary_down: bool,
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::cell::RefCell;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, KeyButMask};
    use x11rb::rust_connection::RustConnection;

    thread_local! {
        static CONN: RefCell<Option<Option<(RustConnection, u32)>>> = const { RefCell::new(None) };
    }

    pub fn query() -> Option<Pointer> {
        CONN.with(|c| {
            let mut c = c.borrow_mut();
            let conn = c.get_or_insert_with(|| {
                let (conn, screen) = x11rb::connect(None).ok()?;
                let root = conn.setup().roots.get(screen)?.root;
                Some((conn, root))
            });
            let (conn, root) = conn.as_ref()?;
            let r = conn.query_pointer(*root).ok()?.reply().ok()?;
            Some(Pointer {
                pos: pos2(r.root_x as f32, r.root_y as f32),
                primary_down: r.mask.contains(KeyButMask::BUTTON1),
            })
        })
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    pub fn query() -> Option<Pointer> {
        None
    }
}

/// Position in egui points (`ppp` = pixels per point).
pub fn query(ppp: f32) -> Option<Pointer> {
    imp::query().map(|mut p| {
        p.pos = pos2(p.pos.x / ppp, p.pos.y / ppp);
        p
    })
}
