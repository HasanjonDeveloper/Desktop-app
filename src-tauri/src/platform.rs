//! Oyna joylashuvi va Windows'ga xos kichik yordamchilar.

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

/// Bar oynasining balandligi (CSS px). Panel 52 px, tepada va pastda 16 px shaffof joy.
pub const BAR_HEIGHT: f64 = 84.0;
/// Panel (pill) oyna ichida tepadan qancha pastda boshlanadi.
pub const BAR_PAD_TOP: f64 = 16.0;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Ish maydoni: ekranning taskbar egallamagan qismi (fizik piksellarda).
pub fn work_area(app: &AppHandle) -> Rect {
    #[cfg(windows)]
    if let Some(r) = win_work_area() {
        return r;
    }
    if let Ok(Some(m)) = app.primary_monitor() {
        let p = m.position();
        let s = m.size();
        return Rect {
            left: p.x,
            top: p.y,
            right: p.x + s.width as i32,
            bottom: p.y + s.height as i32 - 48,
        };
    }
    Rect { left: 0, top: 0, right: 1920, bottom: 1032 }
}

#[cfg(windows)]
fn win_work_area() -> Option<Rect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
}

/// Barni ekran pastida, taskbar ustida o'rtaga qo'yadi.
/// "Asosiy bar" rejimida esa ekranning eng pastiga, asl taskbar o'rniga qo'yadi.
pub fn place_bar(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    let Ok(size) = bar.outer_size() else { return };
    let area = if crate::settings::get(app).main_mode {
        match bar.current_monitor().ok().flatten().or_else(|| app.primary_monitor().ok().flatten()) {
            Some(m) => {
                let p = m.position();
                let s = m.size();
                Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 }
            }
            None => work_area(app),
        }
    } else {
        work_area(app)
    };
    let x = area.left + ((area.right - area.left) - size.width as i32) / 2;
    let y = area.bottom - size.height as i32;
    let _ = bar.set_position(PhysicalPosition::new(x, y));
}

pub fn show_bar(app: &AppHandle) {
    place_bar(app);
    if let Some(bar) = app.get_webview_window("bar") {
        show_no_activate(&bar);
        crate::settings::apply_bar_pin(app);
    }
}

pub fn toggle_bar(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    if bar.is_visible().unwrap_or(false) {
        let _ = bar.hide();
        for name in ["media", "system", "toast"] {
            if let Some(w) = app.get_webview_window(name) {
                let _ = w.hide();
            }
        }
    } else {
        show_bar(app);
    }
}

/// Bar ichidagi panel kengligi o'zgarsa (masalan, qo'shiq nomi uzunlashsa),
/// oyna o'lchamini panelga moslab, shaffof "o'lik" joylarni qisqartiradi.
#[tauri::command]
pub fn fit_bar(app: AppHandle, width: f64) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    let max = match (bar.current_monitor(), bar.scale_factor()) {
        (Ok(Some(m)), Ok(k)) => m.size().width as f64 / k - 8.0,
        _ => 1800.0,
    };
    let w = (width + 40.0).clamp(300.0, max.max(300.0));
    let _ = bar.set_size(LogicalSize::new(w, BAR_HEIGHT));
    place_bar(&app);
}

/// Oynani fokusni o'g'irlamasdan ko'rsatadi (siz ishlayotgan dastur faol qoladi).
pub fn show_no_activate(w: &WebviewWindow) {
    #[cfg(windows)]
    {
        if let Some(h) = hwnd(w) {
            use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
            unsafe {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            return;
        }
    }
    let _ = w.show();
}

/// Oynaning Windows identifikatori (HWND) raqam ko'rinishida.
pub fn hwnd_raw(w: &WebviewWindow) -> Option<usize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = w.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as usize),
        _ => None,
    }
}

#[cfg(windows)]
fn hwnd(w: &WebviewWindow) -> Option<windows::Win32::Foundation::HWND> {
    hwnd_raw(w).map(|h| windows::Win32::Foundation::HWND(h as *mut core::ffi::c_void))
}

/// Kursor joyi (fizik piksellarda).
pub fn cursor() -> Option<(f64, f64)> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt).ok()? };
        Some((pt.x as f64, pt.y as f64))
    }
    #[cfg(not(windows))]
    None
}

/// Oynani fokusni olmasdan boshqa oddiy oynalar ustiga chiqaradi.
pub fn bring_to_top(w: &WebviewWindow) {
    #[cfg(windows)]
    if let Some(h) = hwnd(w) {
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        };
        unsafe {
            let _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    #[cfg(not(windows))]
    let _ = w;
}
