//! Posição global do ponteiro, lida direto do servidor X (Linux/XWayland).
//!
//! Durante o arrasto a janela do pet se move junto com o mouse; calcular a
//! posição global a partir de `posição da janela + posição local` usa uma
//! posição de janela atrasada e faz o pet tremer/escapar do ponteiro. O X sabe
//! a posição real, independente de qual janela está embaixo.

use eframe::egui::{pos2, Pos2};

pub struct Pointer {
    pub pos: Pos2,
    /// Botão esquerdo pressionado.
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

/// Posição em pontos egui (`ppp` = pixels por ponto).
pub fn query(ppp: f32) -> Option<Pointer> {
    imp::query().map(|mut p| {
        p.pos = pos2(p.pos.x / ppp, p.pos.y / ppp);
        p
    })
}
