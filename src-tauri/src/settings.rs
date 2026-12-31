//! Ilova sozlamalari: %APPDATA%\uz.hasanjon.pillpanel\settings.json

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    /// Panel qadalgan (fixed) bo'lsa, boshqa oynalar ustida doim ko'rinadi.
    /// Qadalmagan bo'lsa, oddiy oyna kabi boshqa dasturlar ortida qoladi.
    pub bar_pinned: bool,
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
        let _ = bar.set_always_on_top(bar_pinned(app));
    }
}

#[tauri::command]
pub fn get_bar_pinned(app: AppHandle) -> bool {
    bar_pinned(&app)
}

#[tauri::command]
pub fn set_bar_pinned(app: AppHandle, state: State<SettingsState>, pinned: bool) -> bool {
    let snapshot = {
        let mut s = state.0.lock().unwrap();
        s.bar_pinned = pinned;
        s.clone()
    };
    save(&app, &snapshot);
    apply_bar_pin(&app);
    let _ = app.emit("bar-pin-changed", json!({ "pinned": pinned }));
    pinned
}

pub fn toggle_bar_pin(app: &AppHandle) {
    let next = !bar_pinned(app);
    let st = app.state::<SettingsState>();
    let _ = set_bar_pinned(app.clone(), st, next);
}
