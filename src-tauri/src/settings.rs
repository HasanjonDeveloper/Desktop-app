//! Ilova sozlamalari: %APPDATA%\uz.hasanjon.pillpanel\settings.json

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    /// Panel qadalgan (fixed) bo'lsa, boshqa oynalar ustida doim ko'rinadi.
    /// Qadalmagan bo'lsa, oddiy oyna kabi boshqa dasturlar ortida qoladi.
    pub bar_pinned: bool,
    /// "Asosiy bar" rejimi: asl taskbar yashiriladi, panel uning o'rnini egallaydi.
    pub main_mode: bool,
    /// Rejim yoqilishidan oldin taskbar avtomatik yashirinadimi edi. Qaytarishda shu tiklanadi.
    pub saved_autohide: Option<bool>,
}

#[derive(Default)]
pub struct SettingsState(pub Mutex<Settings>);

fn path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

pub fn load(app: &AppHandle) -> Settings {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn get(app: &AppHandle) -> Settings {
    app.state::<SettingsState>().0.lock().unwrap().clone()
}

pub fn get_generic<R: tauri::Runtime>(app: &AppHandle<R>) -> Settings {
    app.state::<SettingsState>().0.lock().unwrap().clone()
}

/// Sozlamani o'zgartiradi va faylga yozadi.
pub fn update(app: &AppHandle, f: impl FnOnce(&mut Settings)) -> Settings {
    let snapshot = {
        let st = app.state::<SettingsState>();
        let mut s = st.0.lock().unwrap();
        f(&mut s);
        s.clone()
    };
    save(app, &snapshot);
    snapshot
}

fn save(app: &AppHandle, s: &Settings) {
    if let Some(p) = path(app) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(s) {
            let _ = std::fs::write(p, text);
        }
    }
}

pub fn bar_pinned(app: &AppHandle) -> bool {
    app.state::<SettingsState>().0.lock().unwrap().bar_pinned
}

pub fn apply_bar_pin(app: &AppHandle) {
    if let Some(bar) = app.get_webview_window("bar") {
        // Asosiy bar rejimida panel taskbar o'rnida, shuning uchun doim ustida turadi.
        let s = get(app);
        let _ = bar.set_always_on_top(s.bar_pinned || s.main_mode);
    }
}

#[tauri::command]
pub fn get_bar_pinned(app: AppHandle) -> bool {
    bar_pinned(&app)
}

#[tauri::command]
pub fn set_bar_pinned(app: AppHandle, pinned: bool) -> bool {
    update(&app, |s| s.bar_pinned = pinned);
    apply_bar_pin(&app);
    crate::menu::refresh_tray(&app);
    let _ = app.emit("bar-pin-changed", json!({ "pinned": pinned }));
    pinned
}

pub fn toggle_bar_pin(app: &AppHandle) {
    let next = !bar_pinned(app);
    let _ = set_bar_pinned(app.clone(), next);
}
