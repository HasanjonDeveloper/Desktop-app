//! Panel menyusi: tray ikonkasida va panelda sichqonchaning o'ng tugmasi bosilganda chiqadi.
//! Asosiy bar rejimida asl taskbar (va undagi tray ikonkasi) yashirilgani uchun
//! panelning o'zidagi menyu muhim: rejimni o'chirish va chiqish shu yerda.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Runtime, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{platform, settings, taskbar, updater};

pub fn build<R: Runtime, M: tauri::Manager<R>>(m: &M) -> tauri::Result<Menu<R>> {
    let app = m.app_handle();
    let s = settings::get_generic(app);
    let main_label = if s.main_mode {
        "Asosiy bar rejimini o'chirish (taskbarni qaytarish)"
    } else {
        "Asosiy bar rejimi: taskbar o'rniga ishlatish"
    };
    let pin_label = if s.bar_pinned { "Panelni bo'shatish" } else { "Panelni qadash (oynalar ustida)" };
    let main = MenuItem::with_id(m, "main", main_label, true, None::<&str>)?;
    let pin = MenuItem::with_id(m, "pin", pin_label, !s.main_mode, None::<&str>)?;
    let toggle = MenuItem::with_id(m, "toggle", "Panelni yashirish / ko'rsatish", true, None::<&str>)?;
    let update = MenuItem::with_id(m, "update", "Yangilanishni tekshirish", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(m)?;
    let quit = MenuItem::with_id(m, "quit", "Chiqish", true, None::<&str>)?;
    Menu::with_items(m, &[&main, &pin, &toggle, &update, &sep, &quit])
}

pub fn handle(app: &AppHandle, id: &str) {
    match id {
        "main" => {
            if taskbar::main_mode(app) {
                taskbar::set_main_mode(app, false);
            } else {
                let app = app.clone();
                crate::popup::hide_unpinned(&app);
                std::thread::spawn(move || {
                    let yes = app
                        .dialog()
                        .message(
                            "Asl Windows taskbari yashiriladi va panel uning o'rnini egallaydi: Start tugmasi va ochiq oynalar panelda bo'ladi.\n\nQaytarish oson: panelda sichqonchaning o'ng tugmasini bosib \"Asosiy bar rejimini o'chirish\" ni tanlang yoki ilovadan chiqing. Taskbar avvalgi holiga qaytadi.",
                        )
                        .title("Asosiy bar rejimi")
                        .kind(MessageDialogKind::Info)
                        .buttons(MessageDialogButtons::OkCancelCustom("Yoqish".into(), "Bekor qilish".into()))
                        .blocking_show();
                    if yes {
                        taskbar::set_main_mode(&app, true);
                    }
                });
            }
        }
        "pin" => settings::toggle_bar_pin(app),
        "toggle" => platform::toggle_bar(app),
        "update" => updater::spawn_check(app.clone(), true),
        "quit" => {
            taskbar::restore_taskbar(app);
            app.exit(0);
        }
        _ => {}
    }
}

/// Panelda o'ng tugma bosilganda menyuni kursor joyida ochadi.
#[tauri::command]
pub fn show_bar_menu(window: WebviewWindow) {
    if let Ok(menu) = build(&window) {
        let _ = window.popup_menu(&menu);
    }
}

/// Tray menyusidagi yozuvlarni joriy holatga moslaydi.
pub fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), build(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}
