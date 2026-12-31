// Pill Panel: Windows taskbar ustida suzib turadigan ixcham panel.
// Ilova taskbarni almashtirmaydi va tizim fayllari yoki reyestrga tegmaydi:
// u faqat o'zining shaffof oynalarini ochadi, ularni tray menyusidan yopish mumkin.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod media;
mod platform;
mod popup;
mod settings;
mod stats;
mod toast;
mod updater;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        // Ikkinchi nusxa ochilsa, yangi panel yaratilmaydi, mavjudi ko'rsatiladi.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            platform::show_bar(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(popup::PopupState::default())
        .manage(settings::SettingsState::default())
        .manage(stats::StatsCache::default())
        .manage(media::MediaCtl::new())
        .invoke_handler(tauri::generate_handler![
            apps::list_apps,
            apps::launch_app,
            apps::add_app,
            apps::remove_app,
            media::get_media,
            media::media_command,
            stats::get_stats,
            popup::toggle_popup,
            popup::hide_popup,
            popup::hover,
            popup::set_pinned,
            popup::get_pinned,
            platform::fit_bar,
            settings::get_bar_pinned,
            settings::set_bar_pinned,
        ])
        .on_window_event(popup::on_window_event)
        .setup(|app| {
            let handle = app.handle().clone();
            *app.state::<settings::SettingsState>().0.lock().unwrap() = settings::load(&handle);
            platform::show_bar(&handle);
            popup::start_hover_watch(handle.clone());
            stats::start(handle.clone());
            media::start(handle.clone());
            build_tray(app)?;
            updater::spawn_check(handle, false);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Pill Panel ishga tushmadi");
}

/// Tray (soat yonidagi) ikonka: panelni yashirish va ilovadan chiqish shu yerda.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Panelni yashirish / ko'rsatish", true, None::<&str>)?;
    let pin = MenuItem::with_id(app, "pin", "Panelni qadash / bo'shatish", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "Yangilanishni tekshirish", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Chiqish", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &pin, &update, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Pill Panel")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => platform::toggle_bar(app),
            "pin" => settings::toggle_bar_pin(app),
            "update" => updater::spawn_check(app.clone(), true),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
