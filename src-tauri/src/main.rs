// Pill Panel: Windows taskbar ustida suzib turadigan ixcham panel.
// Oddiy rejimda ilova taskbarga tegmaydi: u faqat o'zining shaffof oynalarini ochadi.
// "Asosiy bar" rejimida (menyudan yoqiladi) asl taskbar yashiriladi va ilovadan
// chiqqanda yoki rejim o'chirilganda avvalgi holiga qaytariladi.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod media;
mod menu;
mod platform;
mod popup;
mod settings;
mod stats;
mod taskbar;
mod toast;
mod updater;

use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent};

fn main() {
    let app = tauri::Builder::default()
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
        .manage(taskbar::TaskbarState::default())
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
            taskbar::get_main_mode,
            taskbar::list_windows,
            taskbar::get_icon,
            taskbar::open_start,
            taskbar::open_shell,
            taskbar::activate_window,
            taskbar::peek_taskbar,
            menu::show_bar_menu,
        ])
        .on_window_event(popup::on_window_event)
        .on_menu_event(|app, event| menu::handle(app, event.id().as_ref()))
        .setup(|app| {
            let handle = app.handle().clone();
            *app.state::<settings::SettingsState>().0.lock().unwrap() = settings::load(&handle);
            platform::show_bar(&handle);
            taskbar::apply(&handle);
            popup::start_hover_watch(handle.clone());
            stats::start(handle.clone());
            media::start(handle.clone());
            taskbar::start(handle.clone());
            build_tray(app)?;
            updater::spawn_check(handle, false);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Pill Panel ishga tushmadi");

    app.run(|app, event| {
        // Ilova qanday yopilmasin (menyu, yangilash, Windows'dan chiqish), taskbar qaytariladi.
        if let RunEvent::Exit = event {
            taskbar::restore_taskbar(app);
        }
    });
}

/// Tray (soat yonidagi) ikonka. Menyu bandlari `menu::handle` da bajariladi.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = menu::build(app)?;
    let mut tray = TrayIconBuilder::with_id("main").tooltip("Pill Panel").menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
