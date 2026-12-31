//! Media kartasi va tizim paneli: ochish, yopish, kursor bilan ko'rsatish va qadash (pin).
//!
//! Oddiy holatda panel boshqa joy bosilganda yopiladi.
//! Qadalgan holatda panel barcha oynalar ustida turadi va o'zi yopilmaydi.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, Window, WindowEvent};

use crate::platform::{self, BAR_PAD_TOP};

#[derive(Default)]
pub struct PopupState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    media: Pop,
    system: Pop,
    hover_bar: bool,
    hover_popup: bool,
    hover_gen: u64,
}

#[derive(Default, Clone, Copy)]
struct Pop {
    pinned: bool,
    last_auto_hide: Option<Instant>,
}

fn pop<'a>(i: &'a mut Inner, name: &str) -> Option<&'a mut Pop> {
    match name {
        "media" => Some(&mut i.media),
        "system" => Some(&mut i.system),
        _ => None,
    }
}

/// Popupni bar ustiga, bosilgan bo'lak markaziga qarab joylaydi.
fn position(app: &AppHandle, win: &WebviewWindow, center_x: f64) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    let (Ok(bp), Ok(scale), Ok(ps)) = (bar.outer_position(), bar.scale_factor(), win.outer_size()) else {
        return;
    };
    let area = platform::work_area(app);
    let w = ps.width as i32;
    let h = ps.height as i32;
    let mut x = bp.x + (center_x * scale) as i32 - w / 2;
    x = x.max(area.left).min(area.right - w);
    let pill_top = bp.y + (BAR_PAD_TOP * scale) as i32;
    let y = (pill_top - h - (4.0 * scale) as i32).max(area.top);
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

fn open(app: &AppHandle, win: &WebviewWindow, name: &str, center_x: f64, focus: bool) {
    position(app, win, center_x);
    if focus {
        let _ = win.show();
        let _ = win.set_focus();
    } else {
        platform::show_no_activate(win);
    }
    let _ = app.emit("popup-shown", json!({ "name": name }));
}

/// Bo'lak bosilganda: yopiq bo'lsa ochadi, ochiq bo'lsa yopadi.
#[tauri::command]
pub fn toggle_popup(app: AppHandle, state: State<PopupState>, name: String, center_x: f64) {
    let Some(win) = app.get_webview_window(&name) else { return };
    {
        let mut i = state.inner.lock().unwrap();
        if let Some(p) = pop(&mut i, &name) {
            // Shu bosishning o'zi popupni yopgan bo'lsa (fokus yo'qolgani uchun), qayta ochmaymiz.
            if let Some(t) = p.last_auto_hide.take() {
                if t.elapsed() < Duration::from_millis(350) {
                    return;
                }
            }
        }
    }
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    } else {
        open(&app, &win, &name, center_x, true);
    }
}

#[tauri::command]
pub fn hide_popup(app: AppHandle, name: String) {
    if let Some(w) = app.get_webview_window(&name) {
        let _ = w.hide();
    }
}

/// Tizim bo'lagi ustiga kursor kelganda panelni ko'rsatadi,
/// kursor bar va paneldan chiqqach biroz kutib yopadi (qadalmagan bo'lsa).
#[tauri::command]
pub fn hover(app: AppHandle, state: State<PopupState>, zone: String, inside: bool, center_x: Option<f64>) {
    let gen = {
        let mut i = state.inner.lock().unwrap();
        match zone.as_str() {
            "bar" => i.hover_bar = inside,
            "popup" => i.hover_popup = inside,
            _ => return,
        }
        i.hover_gen += 1;
        i.hover_gen
    };
    let Some(win) = app.get_webview_window("system") else { return };
    if inside {
        if zone == "bar" && !win.is_visible().unwrap_or(false) {
            open(&app, &win, "system", center_x.unwrap_or(0.0), false);
        }
        return;
    }
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(380));
        let st = app2.state::<PopupState>();
        let keep = {
            let i = st.inner.lock().unwrap();
            i.hover_gen != gen || i.hover_bar || i.hover_popup || i.system.pinned
        };
        if keep {
            return;
        }
        if let Some(w) = app2.get_webview_window("system") {
            // Panel ichida bosilgan bo'lsa, u fokusda: boshqa joy bosilganda yopiladi.
            if !w.is_focused().unwrap_or(false) {
                let _ = w.hide();
            }
        }
    });
}

/// Pin: qadalsa panel barcha oynalar ustida turadi va o'zi yopilmaydi.
#[tauri::command]
pub fn set_pinned(app: AppHandle, state: State<PopupState>, name: String, pinned: bool) -> bool {
    {
        let mut i = state.inner.lock().unwrap();
        if let Some(p) = pop(&mut i, &name) {
            p.pinned = pinned;
        }
    }
    if let Some(w) = app.get_webview_window(&name) {
        let _ = w.set_always_on_top(pinned);
    }
    let _ = app.emit("pin-changed", json!({ "name": name, "pinned": pinned }));
    pinned
}

#[tauri::command]
pub fn get_pinned(state: State<PopupState>, name: String) -> bool {
    let mut i = state.inner.lock().unwrap();
    pop(&mut i, &name).map(|p| p.pinned).unwrap_or(false)
}

/// Popup fokusni yo'qotsa (boshqa joy bosildi) va qadalmagan bo'lsa, yopiladi.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let label = window.label().to_string();
    if label != "media" && label != "system" {
        return;
    }
    if let WindowEvent::Focused(false) = event {
        let app = window.app_handle();
        let st = app.state::<PopupState>();
        let hide = {
            let mut i = st.inner.lock().unwrap();
            match pop(&mut i, &label) {
                Some(p) if !p.pinned => {
                    p.last_auto_hide = Some(Instant::now());
                    true
                }
                _ => false,
            }
        };
        if hide {
            let _ = window.hide();
        }
    }
}
