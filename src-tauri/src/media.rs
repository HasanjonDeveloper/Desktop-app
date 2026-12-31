//! Hozir ijro etilayotgan musiqa (Windows media sessiyasi orqali) va tizim ovozi.
//!
//! Windows'da brauzer, Spotify, Media Player va boshqalar o'z qo'shig'ini
//! "Global System Media Transport Controls" orqali e'lon qiladi. Biz o'sha
//! ma'lumotni o'qiymiz va pauza, keyingisi kabi buyruqlarni yuboramiz.
//! Barcha ishlar alohida oqimda bajariladi, shuning uchun interfeys qotmaydi.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize, Clone, Default)]
pub struct MediaInfo {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub playing: bool,
    /// Soniyalarda
    pub position: f64,
    pub duration: f64,
    pub shuffle: Option<bool>,
    /// "none" | "track" | "list"
    pub repeat: Option<String>,
    /// Albom rasmi (data: URL)
    pub art: Option<String>,
    /// 0..1, tizim ovozi
    pub volume: Option<f32>,
    pub muted: bool,
}

pub enum Cmd {
    Toggle,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Seek(f64),
    Volume(f32),
    Mute,
}

pub struct MediaCtl {
    tx: Mutex<Sender<Cmd>>,
    rx: Mutex<Option<Receiver<Cmd>>>,
    pub cache: Mutex<MediaInfo>,
}

impl MediaCtl {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx: Mutex::new(tx), rx: Mutex::new(Some(rx)), cache: Mutex::new(MediaInfo::default()) }
    }
}

#[tauri::command]
pub fn get_media(ctl: State<MediaCtl>) -> MediaInfo {
    ctl.cache.lock().unwrap().clone()
}

#[tauri::command]
pub fn media_command(ctl: State<MediaCtl>, cmd: String, value: Option<f64>) -> Result<(), String> {
    let c = match cmd.as_str() {
        "toggle" => Cmd::Toggle,
        "next" => Cmd::Next,
        "prev" => Cmd::Prev,
        "shuffle" => Cmd::Shuffle,
        "repeat" => Cmd::Repeat,
        "mute" => Cmd::Mute,
        "seek" => Cmd::Seek(value.unwrap_or(0.0)),
        "volume" => Cmd::Volume(value.unwrap_or(0.5) as f32),
        _ => return Err(format!("noma'lum buyruq: {cmd}")),
    };
    ctl.tx.lock().unwrap().send(c).map_err(|e| e.to_string())
}

pub fn start(app: AppHandle) {
    let rx = app.state::<MediaCtl>().rx.lock().unwrap().take();
    let Some(rx) = rx else { return };
    std::thread::spawn(move || {
        #[cfg(windows)]
        win::run(app, rx);
        #[cfg(not(windows))]
        {
            let _ = (app, rx);
        }
    });
}

#[cfg(windows)]
mod win {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    use tauri::{AppHandle, Emitter, Manager};
    use windows::core::Result;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as MediaProps,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    use super::{Cmd, MediaCtl, MediaInfo};

    pub fn run(app: AppHandle, rx: Receiver<Cmd>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut mgr: Option<SessionManager> = None;
        let mut art_key = String::new();
        let mut art: Option<String> = None;
        let mut last_track: Option<String> = None;

        loop {
            // Buyruqlarni kutamiz (eng ko'pi 1 soniya), keyin holatni yangilaymiz.
            let deadline = Instant::now() + Duration::from_millis(1000);
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(left) {
                    Ok(cmd) => {
                        if mgr.is_none() {
                            mgr = manager();
                        }
                        let _ = exec(mgr.as_ref(), cmd);
                        std::thread::sleep(Duration::from_millis(180));
                        break;
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }

            if mgr.is_none() {
                mgr = manager();
            }
            let mut info = match mgr.as_ref() {
                Some(m) => read(m, &mut art_key, &mut art).unwrap_or_default(),
                None => MediaInfo::default(),
            };
            if let Some((v, m)) = volume::get() {
                info.volume = Some(v);
                info.muted = m;
            }
            // Qo'shiq almashsa, ekran tepasidan xabar tushadi (birinchi tekshiruvda emas).
            let key = if info.active { format!("{}|{}", info.title, info.artist) } else { String::new() };
            if let Some(prev) = &last_track {
                if info.active && *prev != key {
                    crate::toast::notify(
                        &app,
                        crate::toast::Toast {
                            title: info.title.clone(),
                            body: info.artist.clone(),
                            art: info.art.clone(),
                            kind: "music".into(),
                        },
                    );
                }
            }
            last_track = Some(key);
            *app.state::<MediaCtl>().cache.lock().unwrap() = info.clone();
            let _ = app.emit("media", &info);
        }
    }

    fn manager() -> Option<SessionManager> {
        SessionManager::RequestAsync().ok()?.get().ok()
    }

    /// Windows vaqti: 1601-yildan beri 100 nanosoniyalar.
    fn filetime_now() -> i64 {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        (unix.as_nanos() / 100) as i64 + 11_644_473_600 * 10_000_000
    }

    fn read(m: &SessionManager, art_key: &mut String, art: &mut Option<String>) -> Result<MediaInfo> {
        let s: Session = match m.GetCurrentSession() {
            Ok(s) => s,
            Err(_) => return Ok(MediaInfo::default()),
        };
        let props = s.TryGetMediaPropertiesAsync()?.get()?;
        let title = props.Title()?.to_string();
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
        let source = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();

        let pb = s.GetPlaybackInfo()?;
        let playing = pb.PlaybackStatus()? == Status::Playing;
        let shuffle = pb.IsShuffleActive().ok().and_then(|r| r.Value().ok());
        let repeat = pb.AutoRepeatMode().ok().and_then(|r| r.Value().ok()).map(|m| {
            if m == Repeat::Track {
                "track".to_string()
            } else if m == Repeat::List {
                "list".to_string()
            } else {
                "none".to_string()
            }
        });

        let tl = s.GetTimelineProperties()?;
        let start = tl.StartTime()?.Duration as f64 / 1e7;
        let end = tl.EndTime()?.Duration as f64 / 1e7;
        let mut pos = tl.Position()?.Duration as f64 / 1e7;
        if playing {
            // Pozitsiya oxirgi yangilangan paytdagi holat, o'tgan vaqtni qo'shamiz.
            if let Ok(upd) = tl.LastUpdatedTime() {
                let elapsed = (filetime_now() - upd.UniversalTime) as f64 / 1e7;
                if elapsed > 0.0 && elapsed < 6.0 * 3600.0 {
                    pos += elapsed;
                }
            }
        }
        let duration = (end - start).max(0.0);
        let position = if duration > 0.0 { (pos - start).clamp(0.0, duration) } else { 0.0 };

        let key = format!("{title}|{artist}|{source}");
        if *art_key != key {
            *art_key = key;
            *art = thumbnail(&props);
        }

        Ok(MediaInfo {
            active: !title.is_empty(),
            title,
            artist,
            source,
            playing,
            position,
            duration,
            shuffle,
            repeat,
            art: art.clone(),
            volume: None,
            muted: false,
        })
    }

    fn thumbnail(props: &MediaProps) -> Option<String> {
        let reference = props.Thumbnail().ok()?;
        let stream = reference.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 8_000_000 {
            return None;
        }
        let input = stream.GetInputStreamAt(0).ok()?;
        let reader = DataReader::CreateDataReader(&input).ok()?;
        reader.LoadAsync(size).ok()?.get().ok()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf).ok()?;
        let ct = stream.ContentType().map(|h| h.to_string()).unwrap_or_default();
        let ct = if ct.starts_with("image/") { ct } else { "image/png".to_string() };
        Some(format!("data:{ct};base64,{}", B64.encode(buf)))
    }

    fn exec(m: Option<&SessionManager>, cmd: Cmd) -> Result<()> {
        match cmd {
            Cmd::Volume(v) => return volume::set(v),
            Cmd::Mute => return volume::toggle_mute(),
            _ => {}
        }
        let Some(m) = m else { return Ok(()) };
        let s = m.GetCurrentSession()?;
        match cmd {
            Cmd::Toggle => {
                s.TryTogglePlayPauseAsync()?.get()?;
            }
            Cmd::Next => {
                s.TrySkipNextAsync()?.get()?;
            }
            Cmd::Prev => {
                s.TrySkipPreviousAsync()?.get()?;
            }
            Cmd::Shuffle => {
                let cur = s
                    .GetPlaybackInfo()?
                    .IsShuffleActive()
                    .ok()
                    .and_then(|r| r.Value().ok())
                    .unwrap_or(false);
                s.TryChangeShuffleActiveAsync(!cur)?.get()?;
            }
            Cmd::Repeat => {
                let cur = s
                    .GetPlaybackInfo()?
                    .AutoRepeatMode()
                    .ok()
                    .and_then(|r| r.Value().ok())
                    .unwrap_or(Repeat::None);
                let next = if cur == Repeat::None {
                    Repeat::List
                } else if cur == Repeat::List {
                    Repeat::Track
                } else {
                    Repeat::None
                };
                s.TryChangeAutoRepeatModeAsync(next)?.get()?;
            }
            Cmd::Seek(sec) => {
                let start = s.GetTimelineProperties()?.StartTime()?.Duration;
                s.TryChangePlaybackPositionAsync(start + (sec.max(0.0) * 1e7) as i64)?.get()?;
            }
            Cmd::Volume(_) | Cmd::Mute => {}
        }
        Ok(())
    }

    /// Tizim ovozi (Windows Core Audio).
    mod volume {
        use windows::core::Result;
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        fn endpoint() -> Result<IAudioEndpointVolume> {
            unsafe {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
                dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            }
        }

        pub fn get() -> Option<(f32, bool)> {
            let v = endpoint().ok()?;
            unsafe {
                let level = v.GetMasterVolumeLevelScalar().ok()?;
                let muted = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                Some((level, muted))
            }
        }

        pub fn set(level: f32) -> Result<()> {
            let v = endpoint()?;
            unsafe {
                if v.GetMute().map(|b| b.as_bool()).unwrap_or(false) {
                    v.SetMute(false, std::ptr::null())?;
                }
                v.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
            }
        }

        pub fn toggle_mute() -> Result<()> {
            let v = endpoint()?;
            unsafe {
                let m = v.GetMute()?.as_bool();
                v.SetMute(!m, std::ptr::null())
            }
        }
    }
}
