//! Ekran tepasidan tushib keladigan xabar ("drop" bildirishnoma).
//! Hozircha panelning o'z hodisalari uchun: qo'shiq almashganda shu xabar chiqadi.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::platform;

#[derive(Serialize, Clone)]
pub struct Toast {
    pub title: String,
    pub body: String,
    pub art: Option<String>,
    /// "music" yoki "info"
    pub kind: String,
}

pub fn notify(app: &AppHandle, toast: Toast) {
    let Some(win) = app.get_webview_window("toast") else { return };
    let area = platform::work_area(app);
    if let Ok(size) = win.outer_size() {
        let x = area.left + ((area.right - area.left) - size.width as i32) / 2;
        let _ = win.set_position(PhysicalPosition::new(x, area.top));
    }
    platform::show_no_activate(&win);
    let _ = win.set_always_on_top(true);
    let _ = app.emit_to("toast", "toast", toast);
}
