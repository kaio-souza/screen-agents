//! Windows 11 draws a 1px border, rounded corners and a drop shadow around every
//! undecorated window, which shows as a white halo around the pets. Strip them
//! from our pet windows (titles start with "screen-agent ") via DWM.

use windows_sys::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows_sys::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
};
use windows_sys::core::BOOL;

unsafe extern "system" fn visit(hwnd: HWND, _: LPARAM) -> BOOL {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != GetCurrentProcessId() {
            return TRUE;
        }
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        if !String::from_utf16_lossy(&buf[..n]).starts_with("screen-agent ") {
            return TRUE;
        }
        let set = |attr: i32, val: u32| {
            DwmSetWindowAttribute(hwnd, attr as u32, &val as *const u32 as *const _, 4);
        };
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32);
        set(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED as u32); // no shadow
    }
    TRUE
}

/// Cheap; call every second or so to catch newly created pet windows.
pub fn strip_pet_chrome() {
    unsafe { EnumWindows(Some(visit), 0) };
}
