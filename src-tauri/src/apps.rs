//! Sevimli dasturlar ro'yxati. U %APPDATA%\uz.hasanjon.pillpanel\apps.json faylida saqlanadi.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppItem {
    pub id: String,
    pub name: String,
    /// Dastur yo'li (masalan, C:\...\app.exe) yoki havola (https://, tg://).
    pub target: String,
    /// Ichki ikonka nomi: folder, globe, code, term, chat. Bo'sh bo'lsa, harf ko'rsatiladi.
    pub icon: String,
    /// Rang: amber, blue, violet, slate, green, pink, cyan
    pub color: String,
}

fn item(id: &str, name: &str, target: &str, icon: &str, color: &str) -> AppItem {
    AppItem {
        id: id.into(),
        name: name.into(),
        target: target.into(),
        icon: icon.into(),
        color: color.into(),
    }
}

fn defaults() -> Vec<AppItem> {
    vec![
        item("files", "Fayllar", "explorer.exe", "folder", "amber"),
        item("browser", "Brauzer", "https://www.google.com", "globe", "blue"),
        item(
            "code",
            "VS Code",
            "%LOCALAPPDATA%\\Programs\\Microsoft VS Code\\Code.exe",
            "code",
            "violet",
        ),
        item("term", "Terminal", "wt.exe", "term", "slate"),
        item("chat", "Telegram", "tg://", "chat", "green"),
    ]
}

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("apps.json"))
}

fn load(app: &AppHandle) -> Vec<AppItem> {
    config_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(defaults)
}

fn save(app: &AppHandle, list: &[AppItem]) -> Result<(), String> {
    let p = config_path(app).ok_or("sozlamalar papkasi topilmadi")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let s = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(p, s).map_err(|e| e.to_string())
}

/// %LOCALAPPDATA% kabi o'zgaruvchilarni haqiqiy yo'lga almashtiradi.
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                out.push_str(&std::env::var(name).unwrap_or_else(|_| format!("%{name}%")));
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[tauri::command]
pub fn list_apps(app: AppHandle) -> Vec<AppItem> {
    load(&app)
}

#[tauri::command]
pub fn launch_app(app: AppHandle, id: String) -> Result<(), String> {
    let list = load(&app);
    let it = list.iter().find(|a| a.id == id).ok_or("dastur topilmadi")?;
    let target = expand_env(&it.target);
    if target.contains("://") {
        app.opener().open_url(&target, None::<&str>).map_err(|e| e.to_string())
    } else {
        app.opener().open_path(&target, None::<&str>).map_err(|e| e.to_string())
    }
}

/// "+" tugmasi: dastur faylini tanlash oynasini ochadi va ro'yxatga qo'shadi.
#[tauri::command]
pub async fn add_app(app: AppHandle) -> Result<Vec<AppItem>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Panelga qo'shiladigan dasturni tanlang")
        .add_filter("Dasturlar", &["exe", "lnk", "bat", "cmd", "url"])
        .blocking_pick_file();
    let mut list = load(&app);
    let Some(fp) = picked else { return Ok(list) };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Dastur".into());
    let colors = ["pink", "cyan", "amber", "blue", "violet", "green"];
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
        .to_string();
    list.push(AppItem {
        id,
        name,
        target: path.to_string_lossy().to_string(),
        icon: String::new(),
        color: colors[list.len() % colors.len()].into(),
    });
    save(&app, &list)?;
    Ok(list)
}

#[tauri::command]
pub fn remove_app(app: AppHandle, id: String) -> Result<Vec<AppItem>, String> {
    let mut list = load(&app);
    list.retain(|a| a.id != id);
    save(&app, &list)?;
    Ok(list)
}
