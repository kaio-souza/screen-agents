//! System tray / menu bar icon: open the panel, hide/show pets, quit.
//! Uses tray-icon (StatusNotifierItem over D-Bus on Linux, no GTK; on GNOME it
//! needs the AppIndicator extension). Failure is logged and ignored.

use crate::server::Repaint;
use std::sync::{Arc, Mutex};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    ShowPanel,
    TogglePets,
    Quit,
}

pub struct Tray {
    _icon: Option<TrayIcon>,
    cmds: Arc<Mutex<Vec<Cmd>>>,
}

impl Tray {
    /// Must run on the main thread, after the event loop exists (macOS).
    pub fn new(icon_rgba: Vec<u8>, size: u32, repaint: Repaint) -> Self {
        let cmds: Arc<Mutex<Vec<Cmd>>> = Arc::default();
        let show = MenuItem::new("Open panel", true, None);
        let toggle = MenuItem::new("Hide / show pets", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let ids = [
            (show.id().clone(), Cmd::ShowPanel),
            (toggle.id().clone(), Cmd::TogglePets),
            (quit.id().clone(), Cmd::Quit),
        ];
        let menu = Menu::new();
        let built = menu
            .append_items(&[&show, &toggle, &PredefinedMenuItem::separator(), &quit])
            .map_err(|e| e.to_string())
            .and_then(|_| {
                tray_icon::Icon::from_rgba(icon_rgba, size, size).map_err(|e| e.to_string())
            })
            .and_then(|icon| {
                TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Screen Agents")
                    .with_icon(icon)
                    .build()
                    .map_err(|e| e.to_string())
            });
        let icon = match built {
            Ok(i) => Some(i),
            Err(e) => {
                crate::applog::line(&format!("tray icon unavailable: {e}"));
                None
            }
        };
        let c = cmds.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            if let Some((_, cmd)) = ids.iter().find(|(id, _)| *id == e.id) {
                c.lock().unwrap().push(*cmd);
                repaint();
            }
        })));
        Self { _icon: icon, cmds }
    }

    pub fn take(&self) -> Vec<Cmd> {
        std::mem::take(&mut *self.cmds.lock().unwrap())
    }
}
