//! Media kartasi va tizim paneli: ochish, yopish, kursor bilan ko'rsatish va qadash (pin).
//!
//! Oddiy holatda panel boshqa joy bosilganda yoki kursor undan chiqib ketganda yopiladi.
//! Qadalgan holatda panel barcha oynalar ustida turadi va o'zi yopilmaydi.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, Window, WindowEvent};

use crate::platform::{self, BAR_PAD_TOP};

/// Bar ichidagi bo'lakning joyi (CSS px, bar oynasiga nisbatan).
#[derive(Deserialize, Clone, Copy, Default, Debug)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Default)]
pub struct PopupState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    media: Pop,
    system: Pop,
    /// Tizim paneli kursor bilan ochilgan bo'lsa, shu bo'lak ustidan chiqqanda yopiladi.
    hover_open: bool,
}

#[derive(Default, Clone, Copy)]
struct Pop {
    pinned: bool,
    last_auto_hide: Option<Instant>,
    /// Popup ochilgan bar bo'lagining joyi: kursor shu yerda tursa, popup yopilmaydi.
    anchor: CssRect,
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
    // Faqat qadalgan panel boshqa oynalar ustida doim turadi.
    // Qadalmagan panel oddiy oyna kabi ochiladi, shuning uchun ilovaning xabar oynalarini to'smaydi.
    let pinned = get_pinned_raw(app, name);
    let _ = win.set_always_on_top(pinned);
    if !pinned {
        platform::bring_to_top(win);
    }
    let _ = app.emit("popup-shown", json!({ "name": name }));
}

fn hide(app: &AppHandle, name: &str) {
    if let Some(w) = app.get_webview_window(name) {
        let _ = w.hide();
    }
    if name == "system" {
        app.state::<PopupState>().inner.lock().unwrap().hover_open = false;
    }
}

/// Bo'lak bosilganda: yopiq bo'lsa ochadi, ochiq bo'lsa yopadi.
#[tauri::command]
pub fn toggle_popup(app: AppHandle, state: State<PopupState>, name: String, center_x: f64, rect: Option<CssRect>) {
    let Some(win) = app.get_webview_window(&name) else { return };
    let was_hover = {
        let mut i = state.inner.lock().unwrap();
        let hover = name == "system" && i.hover_open;
        if let Some(p) = pop(&mut i, &name) {
            if let Some(r) = rect {
                p.anchor = r;
            }
            // Shu bosishning o'zi popupni yopgan bo'lsa (fokus yo'qolgani uchun), qayta ochmaymiz.
            if let Some(t) = p.last_auto_hide.take() {
                if t.elapsed() < Duration::from_millis(350) {
                    return;
                }
            }
        }
        hover
    };
    if was_hover {
        // Kursor bilan ochilgan panel bosilsa, u ochiq qoladi va boshqa joy bosilganda yopiladi.
        state.inner.lock().unwrap().hover_open = false;
        let _ = win.set_focus();
        return;
    }
    if win.is_visible().unwrap_or(false) {
        hide(&app, &name);
    } else {
        open(&app, &win, &name, center_x, true);
    }
}

#[tauri::command]
pub fn hide_popup(app: AppHandle, name: String) {
    hide(&app, &name);
}

/// Tizim bo'lagi ustiga kursor kelganda panelni fokusni olmasdan ko'rsatadi.
/// Yopish ishini `start_hover_watch` bajaradi: u kursor joyini o'zi kuzatadi,
/// shuning uchun sichqoncha tez chiqib ketsa ham panel ochiq qolib ketmaydi.
#[tauri::command]
pub fn hover(app: AppHandle, state: State<PopupState>, rect: CssRect, center_x: f64) {
    let Some(win) = app.get_webview_window("system") else { return };
    if win.is_visible().unwrap_or(false) {
        return;
    }
    {
        let mut i = state.inner.lock().unwrap();
        i.hover_open = true;
        i.system.anchor = rect;
    }
    open(&app, &win, "system", center_x, false);
}

fn inside(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Har 120 ms da kursorni tekshiradi. Qadalmagan va fokussiz popup (media yoki tizim),
/// kursor popup va uning bar bo'lagidan 350 ms dan ko'p tashqarida tursa, yopiladi.
/// Fokusdagi popup esa boshqa joy bosilganda (fokus yo'qolganda) yopiladi.
/// Ikkalasi birga ishlagani uchun popup hech qachon ochiq qolib ketmaydi.
pub fn start_hover_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut outside: [Option<Instant>; 2] = [None, None];
        loop {
            std::thread::sleep(Duration::from_millis(120));
            for (idx, name) in ["media", "system"].iter().enumerate() {
                let (pinned, rect) = {
                    let st = app.state::<PopupState>();
                    let mut i = st.inner.lock().unwrap();
                    match pop(&mut i, name) {
                        Some(p) => (p.pinned, p.anchor),
                        None => continue,
                    }
                };
                let (Some(win), Some(bar)) = (app.get_webview_window(name), app.get_webview_window("bar")) else {
                    continue;
                };
                if pinned || !win.is_visible().unwrap_or(false) || win.is_focused().unwrap_or(false) {
                    outside[idx] = None;
                    continue;
                }
                let Some((cx, cy)) = platform::cursor() else { continue };
                let over_popup = match (win.outer_position(), win.outer_size()) {
                    (Ok(p), Ok(s)) => inside(cx, cy, p.x as f64, p.y as f64, s.width as f64, s.height as f64),
                    _ => false,
                };
                let over_seg = match (bar.outer_position(), bar.scale_factor()) {
                    (Ok(p), Ok(k)) => inside(
                        cx,
                        cy,
                        p.x as f64 + rect.x * k,
                        // Bo'lak bilan popup orasidagi kichik bo'shliqni ham "ichkari" deb hisoblaymiz.
                        p.y as f64 + (rect.y - 24.0) * k,
                        rect.w * k,
                        (rect.h + 24.0) * k,
                    ),
                    _ => false,
                };
                if over_popup || over_seg {
                    outside[idx] = None;
                } else {
                    let t = *outside[idx].get_or_insert_with(Instant::now);
                    if t.elapsed() >= Duration::from_millis(350) {
                        outside[idx] = None;
                        hide(&app, name);
                    }
                }
            }
        }
    });
}

/// Ilovaning xabar oynasi ochilishidan oldin qadalmagan popuplarni yopadi.
pub fn hide_unpinned(app: &AppHandle) {
    for name in ["media", "system"] {
        if !get_pinned_raw(app, name) {
            hide(app, name);
        }
    }
}

fn get_pinned_raw(app: &AppHandle, name: &str) -> bool {
    let st = app.state::<PopupState>();
    let mut i = st.inner.lock().unwrap();
    pop(&mut i, name).map(|p| p.pinned).unwrap_or(false)
}

/// Pin: qadalsa panel barcha oynalar ustida turadi va o'zi yopilmaydi.
#[tauri::command]
pub fn set_pinned(app: AppHandle, state: State<PopupState>, name: String, pinned: bool) -> bool {
    {
        let mut i = state.inner.lock().unwrap();
        if let Some(p) = pop(&mut i, &name) {
            p.pinned = pinned;
        }
        if name == "system" && !pinned {
            i.hover_open = false;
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
        let do_hide = {
            let mut i = st.inner.lock().unwrap();
            match pop(&mut i, &label) {
                Some(p) if !p.pinned => {
                    p.last_auto_hide = Some(Instant::now());
                    true
                }
                _ => false,
            }
        };
        if do_hide {
            hide(app, &label);
        }
    }
}
