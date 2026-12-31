//! Avtomatik yangilash.
//!
//! Ilova ishga tushgach GitHub'dagi so'nggi relizni tekshiradi. Yangi versiya bo'lsa,
//! "Yangilash bor" deb so'raydi va faqat siz rozi bo'lsangiz yuklab o'rnatadi.
//! Yuklangan fayl imzosi ilovaga o'rnatilgan ochiq kalit bilan tekshiriladi:
//! imzo mos kelmasa, o'rnatish rad etiladi.

use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// `manual` = tray menyusidan "Yangilanishni tekshirish" bosilgan.
pub fn spawn_check(app: AppHandle, manual: bool) {
    std::thread::spawn(move || {
        if !manual {
            std::thread::sleep(Duration::from_secs(8));
        }
        tauri::async_runtime::block_on(check(app, manual));
    });
}

fn info(app: &AppHandle, text: &str) {
    crate::popup::hide_unpinned(app);
    app.dialog()
        .message(text)
        .title("Pill Panel")
        .kind(MessageDialogKind::Info)
        .blocking_show();
}

async fn check(app: AppHandle, manual: bool) {
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            if manual {
                info(&app, &format!("Yangilanishni tekshirib bo'lmadi: {e}"));
            }
            return;
        }
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let text = format!(
                "Pill Panel'ning yangi versiyasi bor: {} (hozirgisi {}).\n\nYuklab olib o'rnatamizmi? Panel bir zumga yopilib, qayta ochiladi.",
                update.version, update.current_version
            );
            crate::popup::hide_unpinned(&app);
            let yes = app
                .dialog()
                .message(text)
                .title("Yangilash bor")
                .kind(MessageDialogKind::Info)
                .buttons(MessageDialogButtons::OkCancelCustom("Yangilash".into(), "Keyinroq".into()))
                .blocking_show();
            if !yes {
                return;
            }
            match update.download_and_install(|_, _| {}, || {}).await {
                Ok(()) => app.restart(),
                Err(e) => info(&app, &format!("Yangilab bo'lmadi: {e}")),
            }
        }
        Ok(None) => {
            if manual {
                info(&app, "Sizda eng so'nggi versiya o'rnatilgan.");
            }
        }
        Err(e) => {
            if manual {
                let msg = e.to_string();
                if msg.contains("release JSON") || msg.contains("404") {
                    // GitHub'da hali yangilash fayli (latest.json) bilan reliz chiqmagan.
                    info(&app, "Hozircha yangi versiya chiqarilmagan. Sizda so'nggi versiya turibdi.");
                } else {
                    info(&app, &format!("Yangilanishni tekshirib bo'lmadi: {msg}"));
                }
            }
        }
    }
}
