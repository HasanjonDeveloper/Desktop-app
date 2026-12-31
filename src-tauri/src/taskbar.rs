//! "Asosiy bar" rejimi: panel asl Windows taskbari o'rnini egallaydi.
//!
//! Rejim yoqilganda:
//! - asl taskbar "avtomatik yashirish" holatiga o'tkaziladi va ko'rinmas qilinadi;
//! - panel ekran pastidagi joyni o'ziga band qiladi (AppBar), shuning uchun
//!   kattalashtirilgan oynalar panel ustida to'xtaydi;
//! - panelda Start tugmasi va ochiq oynalar ro'yxati paydo bo'ladi.
//!
//! Rejim o'chirilganda yoki ilovadan chiqilganda hammasi avvalgi holiga qaytadi:
//! taskbar ko'rsatiladi va uning "avtomatik yashirish" sozlamasi oldingi qiymatiga tiklanadi.
//! Tizim fayllari yoki reyestrga to'g'ridan-to'g'ri tegilmaydi, faqat Windows'ning
//! rasmiy AppBar API'si ishlatiladi.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct WinInfo {
    /// Oyna identifikatori (HWND raqami)
    pub id: String,
    pub title: String,
    /// Dastur fayli yo'li (ikonka shu bo'yicha olinadi)
    pub exe: String,
    pub active: bool,
    pub minimized: bool,
}

#[derive(Default)]
pub struct TaskbarState {
    /// exe yo'li -> ikonka (data: URL)
    icons: Mutex<HashMap<String, Option<String>>>,
    /// Asl taskbar shu vaqtgacha ko'rinib turadi (tray ikonkalari uchun)
    peek_until: Mutex<Option<Instant>>,
    /// Paneldan tashqaridagi oxirgi faol oyna (bosilganda kichraytirish uchun)
    last_fg: Mutex<usize>,
    windows: Mutex<Vec<WinInfo>>,
}

pub fn main_mode(app: &AppHandle) -> bool {
    settings::get(app).main_mode
}

#[tauri::command]
pub fn get_main_mode(app: AppHandle) -> bool {
    main_mode(&app)
}

#[tauri::command]
pub fn list_windows(app: AppHandle) -> Vec<WinInfo> {
    app.state::<TaskbarState>().windows.lock().unwrap().clone()
}

#[tauri::command]
pub fn get_icon(app: AppHandle, exe: String) -> Option<String> {
    app.state::<TaskbarState>().icons.lock().unwrap().get(&exe).cloned().flatten()
}

/// Start menyusini ochadi (Win tugmasi bosilgandek).
#[tauri::command]
pub fn open_start() {
    #[cfg(windows)]
    win::press(&[win::Key::Win]);
}

/// "notifications" = bildirishnomalar va kalendar (Win+N), "quick" = tezkor sozlamalar (Win+A).
#[tauri::command]
pub fn open_shell(what: String) {
    #[cfg(windows)]
    match what.as_str() {
        "notifications" => win::press(&[win::Key::Win, win::Key::N]),
        "quick" => win::press(&[win::Key::Win, win::Key::A]),
        _ => {}
    }
    #[cfg(not(windows))]
    let _ = what;
}

/// Ochiq oyna bosilganda: faol bo'lsa kichraytiradi, aks holda oldinga chiqaradi.
#[tauri::command]
pub fn activate_window(app: AppHandle, id: String) {
    let Ok(h) = id.parse::<usize>() else { return };
    let last = *app.state::<TaskbarState>().last_fg.lock().unwrap();
    #[cfg(windows)]
    win::activate(h, last == h);
    #[cfg(not(windows))]
    let _ = (h, last);
}

/// Tray ikonkalari uchun asl taskbarni 8 soniyaga ko'rsatadi.
#[tauri::command]
pub fn peek_taskbar(app: AppHandle) {
    let st = app.state::<TaskbarState>();
    let mut until = st.peek_until.lock().unwrap();
    if until.map(|t| t > Instant::now()).unwrap_or(false) {
        *until = None;
        #[cfg(windows)]
        win::show_taskbars(false);
    } else {
        *until = Some(Instant::now() + Duration::from_secs(8));
        #[cfg(windows)]
        win::show_taskbars(true);
    }
}

/// Rejimni yoqadi yoki o'chiradi va sozlamani saqlaydi.
pub fn set_main_mode(app: &AppHandle, on: bool) {
    if on {
        #[cfg(windows)]
        {
            let before = win::get_autohide();
            settings::update(app, |s| {
                if s.saved_autohide.is_none() {
                    s.saved_autohide = Some(before);
                }
                s.main_mode = true;
            });
        }
        #[cfg(not(windows))]
        settings::update(app, |s| s.main_mode = true);
        apply(app);
    } else {
        restore_taskbar(app);
        settings::update(app, |s| {
            s.main_mode = false;
            s.saved_autohide = None;
        });
        crate::platform::place_bar(app);
        settings::apply_bar_pin(app);
    }
    crate::menu::refresh_tray(app);
    let _ = app.emit("main-mode", json!({ "on": on }));
}

/// Saqlangan holatni qo'llaydi (ishga tushganda va rejim yoqilganda).
pub fn apply(app: &AppHandle) {
    if !main_mode(app) {
        // Oldingi sessiya kutilmaganda yopilgan bo'lsa, taskbarni qaytaramiz.
        if settings::get(app).saved_autohide.is_some() {
            restore_taskbar(app);
            settings::update(app, |s| s.saved_autohide = None);
        }
        return;
    }
    #[cfg(windows)]
    {
        win::set_autohide(true);
        win::show_taskbars(false);
    }
    register_appbar(app);
    crate::platform::place_bar(app);
    settings::apply_bar_pin(app);
}

fn register_appbar(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    let (Ok(Some(mon)), Ok(size)) = (bar.current_monitor(), bar.outer_size()) else { return };
    let p = mon.position();
    let s = mon.size();
    #[cfg(windows)]
    if let Some(h) = crate::platform::hwnd_raw(&bar) {
        win::appbar_register(h, p.x, p.y, p.x + s.width as i32, p.y + s.height as i32, size.height as i32);
    }
    #[cfg(not(windows))]
    let _ = (p, s, size);
}

/// Asl taskbarni ko'rsatadi va "avtomatik yashirish"ni oldingi holatiga qaytaradi.
/// Rejim sozlamasini o'zgartirmaydi (ilovadan chiqishda ham chaqiriladi).
pub fn restore_taskbar(app: &AppHandle) {
    #[cfg(windows)]
    {
        if let Some(bar) = app.get_webview_window("bar") {
            if let Some(h) = crate::platform::hwnd_raw(&bar) {
                win::appbar_remove(h);
            }
        }
        if let Some(prev) = settings::get(app).saved_autohide {
            win::set_autohide(prev);
        }
        win::show_taskbars(true);
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Har soniyada ochiq oynalar ro'yxatini yangilaydi va asl taskbar
/// o'zi qayta chiqib qolsa, yana yashiradi.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        #[cfg(windows)]
        win::com_init();
        let own_pid = std::process::id();
        loop {
            std::thread::sleep(Duration::from_millis(900));
            if !main_mode(&app) {
                continue;
            }
            let st = app.state::<TaskbarState>();

            // Tray uchun ko'rsatish muddati tugagan bo'lsa, taskbarni yana yashiramiz.
            let peeking = {
                let mut until = st.peek_until.lock().unwrap();
                match *until {
                    Some(t) if t > Instant::now() => true,
                    Some(_) => {
                        *until = None;
                        false
                    }
                    None => false,
                }
            };
            #[cfg(windows)]
            if !peeking {
                win::show_taskbars(false);
            }
            #[cfg(not(windows))]
            let _ = peeking;

            #[cfg(windows)]
            {
                let (list, fg) = win::enum_windows(own_pid);
                if let Some(fg) = fg {
                    *st.last_fg.lock().unwrap() = fg;
                }
                {
                    let mut icons = st.icons.lock().unwrap();
                    for w in &list {
                        if !w.exe.is_empty() && !icons.contains_key(&w.exe) {
                            let icon = win::icon_data_url(&w.exe);
                            icons.insert(w.exe.clone(), icon);
                        }
                    }
                }
                let changed = {
                    let mut cur = st.windows.lock().unwrap();
                    if *cur != list {
                        *cur = list.clone();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    let _ = app.emit_to("bar", "windows", list);
                }
            }
            #[cfg(not(windows))]
            let _ = own_pid;
        }
    });
}

#[cfg(windows)]
mod win {
    use core::ffi::c_void;

    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    use windows::core::{w, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_A, VK_LWIN, VK_N,
    };
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, SHGetFileInfoW, ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
        ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHFILEINFOW, SHGFI_ICON,
        SHGFI_LARGEICON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, EnumWindows, FindWindowW, GetClassNameW, GetForegroundWindow, GetIconInfo,
        GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, SetForegroundWindow, ShowWindow, GWLP_HWNDPARENT, GWL_EXSTYLE, HICON, ICONINFO,
        SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNA, WM_USER, WS_EX_TOOLWINDOW,
    };

    use super::WinInfo;

    pub enum Key {
        Win,
        N,
        A,
    }

    pub fn com_init() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }

    /// Tugmalarni ketma-ket bosib, teskari tartibda qo'yib yuboradi (masalan, Win+N).
    pub fn press(keys: &[Key]) {
        let code = |k: &Key| -> u8 {
            match k {
                Key::Win => VK_LWIN.0 as u8,
                Key::N => VK_N.0 as u8,
                Key::A => VK_A.0 as u8,
            }
        };
        unsafe {
            for k in keys {
                keybd_event(code(k), 0, KEYBD_EVENT_FLAGS(0), 0);
            }
            for k in keys.iter().rev() {
                keybd_event(code(k), 0, KEYEVENTF_KEYUP, 0);
            }
        }
    }

    fn hwnd(h: usize) -> HWND {
        HWND(h as *mut c_void)
    }

    fn class_name(h: HWND) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(h, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<usize>);
        v.push(h.0 as usize);
        TRUE
    }

    fn all_top_windows() -> Vec<usize> {
        let mut v: Vec<usize> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut v as *mut Vec<usize> as isize));
        }
        v
    }

    /// Asosiy va qo'shimcha monitorlardagi taskbarlarni ko'rsatadi yoki yashiradi.
    pub fn show_taskbars(show: bool) {
        for h in all_top_windows() {
            let c = class_name(hwnd(h));
            if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" {
                unsafe {
                    let visible = IsWindowVisible(hwnd(h)).as_bool();
                    if show && !visible {
                        let _ = ShowWindow(hwnd(h), SW_SHOWNA);
                    } else if !show && visible {
                        let _ = ShowWindow(hwnd(h), SW_HIDE);
                    }
                }
            }
        }
    }

    fn appbar_data(h: HWND) -> APPBARDATA {
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: h,
            ..Default::default()
        }
    }

    pub fn get_autohide() -> bool {
        let mut abd = appbar_data(HWND::default());
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
        state & ABS_AUTOHIDE != 0
    }

    pub fn set_autohide(on: bool) {
        unsafe {
            let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
            let mut abd = appbar_data(tray);
            abd.lParam = LPARAM(if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut abd);
        }
    }

    /// Panelni ekran pastidagi AppBar sifatida ro'yxatdan o'tkazadi.
    pub fn appbar_register(h: usize, left: i32, _top: i32, right: i32, bottom: i32, height: i32) {
        unsafe {
            let mut abd = appbar_data(hwnd(h));
            abd.uCallbackMessage = WM_USER + 77;
            SHAppBarMessage(ABM_NEW, &mut abd);
            abd.uEdge = ABE_BOTTOM;
            abd.rc = RECT { left, right, top: bottom - height, bottom };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.top = abd.rc.bottom - height;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
    }

    pub fn appbar_remove(h: usize) {
        unsafe {
            let mut abd = appbar_data(hwnd(h));
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
    }

    fn exe_path(pid: u32) -> String {
        unsafe {
            let Ok(hp) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(hp, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(hp);
            if ok {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            }
        }
    }

    /// Alt+Tab'da ko'rinadigan oynalar: ko'rinadigan, egasiz, sarlavhali, yashirilmagan.
    pub fn enum_windows(own_pid: u32) -> (Vec<WinInfo>, Option<usize>) {
        let fg = unsafe { GetForegroundWindow() }.0 as usize;
        let mut out = Vec::new();
        let mut fg_other = None;
        for h in all_top_windows() {
            let hw = hwnd(h);
            unsafe {
                if !IsWindowVisible(hw).as_bool() {
                    continue;
                }
                if GetWindowLongPtrW(hw, GWLP_HWNDPARENT) != 0 {
                    continue;
                }
                let ex = GetWindowLongPtrW(hw, GWL_EXSTYLE) as u32;
                if ex & WS_EX_TOOLWINDOW.0 != 0 {
                    continue;
                }
                let tlen = GetWindowTextLengthW(hw);
                if tlen <= 0 {
                    continue;
                }
                let mut cloaked: u32 = 0;
                if DwmGetWindowAttribute(
                    hw,
                    DWMWA_CLOAKED,
                    &mut cloaked as *mut u32 as *mut c_void,
                    std::mem::size_of::<u32>() as u32,
                )
                .is_ok()
                    && cloaked != 0
                {
                    continue;
                }
                let class = class_name(hw);
                if matches!(
                    class.as_str(),
                    "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
                ) {
                    continue;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hw, Some(&mut pid));
                if pid == own_pid {
                    continue;
                }
                let mut buf = vec![0u16; tlen as usize + 1];
                let n = GetWindowTextW(hw, &mut buf);
                let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                if h == fg {
                    fg_other = Some(h);
                }
                out.push(WinInfo {
                    id: h.to_string(),
                    title,
                    exe: exe_path(pid),
                    active: h == fg,
                    minimized: IsIconic(hw).as_bool(),
                });
            }
        }
        (out, fg_other)
    }

    pub fn activate(h: usize, was_active: bool) {
        let hw = hwnd(h);
        unsafe {
            if was_active && !IsIconic(hw).as_bool() {
                let _ = ShowWindow(hw, SW_MINIMIZE);
                return;
            }
            if IsIconic(hw).as_bool() {
                let _ = ShowWindow(hw, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hw);
        }
    }

    /// Dastur faylining ikonkasini PNG (data: URL) ko'rinishida qaytaradi.
    pub fn icon_data_url(path: &str) -> Option<String> {
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let mut sfi = SHFILEINFOW::default();
            let r = SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut sfi as *mut SHFILEINFOW),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if r == 0 || sfi.hIcon.is_invalid() {
                return None;
            }
            let png = icon_to_png(sfi.hIcon);
            let _ = DestroyIcon(sfi.hIcon);
            png
        }
    }

    unsafe fn icon_to_png(icon: HICON) -> Option<String> {
        let mut ii = ICONINFO::default();
        GetIconInfo(icon, &mut ii).ok()?;
        let cleanup = |ii: &ICONINFO| {
            let _ = DeleteObject(ii.hbmColor);
            let _ = DeleteObject(ii.hbmMask);
        };
        if ii.hbmColor.is_invalid() {
            cleanup(&ii);
            return None;
        }
        let mut bm = BITMAP::default();
        GetObjectW(
            ii.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut BITMAP as *mut c_void),
        );
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 || w > 256 || h > 256 {
            cleanup(&ii);
            return None;
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // yuqoridan pastga
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let hdc = GetDC(HWND::default());
        let lines = GetDIBits(
            hdc,
            ii.hbmColor,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(HWND::default(), hdc);
        cleanup(&ii);
        if lines == 0 {
            return None;
        }
        // BGRA -> RGBA; eski ikonkalarda alfa kanali bo'lmasa, to'liq ko'rinadigan qilamiz.
        let has_alpha = buf.chunks(4).any(|p| p[3] != 0);
        for p in buf.chunks_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().ok()?;
            wr.write_image_data(&buf).ok()?;
        }
        Some(format!("data:image/png;base64,{}", B64.encode(png_bytes)))
    }
}
