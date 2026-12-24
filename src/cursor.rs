//! Global pointer position, read from the OS (X server on Linux/XWayland,
//! Win32 on Windows, Quartz on macOS).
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

/// Positions from `imp::query` are physical pixels, except on macOS (points).
#[cfg(not(target_os = "macos"))]
const IN_POINTS: bool = false;
#[cfg(target_os = "macos")]
const IN_POINTS: bool = true;

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON,
    };

    pub fn query() -> Option<Pointer> {
        let mut p = POINT { x: 0, y: 0 };
        // winit makes the process per-monitor DPI aware, so this is in pixels.
        if unsafe { GetCursorPos(&mut p) } == 0 {
            return None;
        }
        // The physical left button is the "primary" one unless buttons are swapped.
        let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        };
        let down = unsafe { GetAsyncKeyState(key as i32) } as u16 & 0x8000 != 0;
        Some(Pointer {
            pos: pos2(p.x as f32, p.y as f32),
            primary_down: down,
        })
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::ffi::c_void;

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }
    const COMBINED_SESSION_STATE: i32 = 0;
    const LEFT_BUTTON: u32 = 0;

    pub fn query() -> Option<Pointer> {
        unsafe {
            let ev = CGEventCreate(std::ptr::null());
            if ev.is_null() {
                return None;
            }
            // Global coordinates in points, origin at the top-left of the main display.
            let p = CGEventGetLocation(ev);
            CFRelease(ev);
            Some(Pointer {
                pos: pos2(p.x as f32, p.y as f32),
                primary_down: CGEventSourceButtonState(COMBINED_SESSION_STATE, LEFT_BUTTON),
            })
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use super::*;
    pub fn query() -> Option<Pointer> {
        None
    }
}

/// Position in egui points (`ppp` = pixels per point).
pub fn query(ppp: f32) -> Option<Pointer> {
    imp::query().map(|mut p| {
        if !IN_POINTS {
            p.pos = pos2(p.pos.x / ppp, p.pos.y / ppp);
        }
        p
    })
}
