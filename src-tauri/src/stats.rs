//! Tizim ko'rsatkichlari: protsessor, xotira, disklar, internet tezligi, harorat.
//! Har soniyada bir marta yig'iladi va barcha oynalarga "stats" hodisasi bilan yuboriladi.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{Components, Disks, Networks, System};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize, Clone, Default)]
pub struct DiskInfo {
    pub name: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct Stats {
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<DiskInfo>,
    /// Bayt/soniya
    pub down: u64,
    pub up: u64,
    /// Selsiy. Windows ko'pincha haroratni administrator huquqisiz bermaydi, unda null.
    pub temp: Option<f32>,
}

#[derive(Default)]
pub struct StatsCache(pub Mutex<Stats>);

#[tauri::command]
pub fn get_stats(cache: State<StatsCache>) -> Stats {
    cache.0.lock().unwrap().clone()
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sys = System::new();
        let mut disks = Disks::new_with_refreshed_list();
        let mut nets = Networks::new_with_refreshed_list();
        let mut comps = Components::new_with_refreshed_list();

        sys.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let mut last = Instant::now();
        let mut tick: u64 = 0;

        loop {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            nets.refresh();
            if tick % 15 == 0 {
                disks.refresh_list();
            } else {
                disks.refresh();
            }
            if tick % 5 == 0 {
                comps.refresh();
            }

            let dt = last.elapsed().as_secs_f64().max(0.2);
            last = Instant::now();
            let (rx, tx) = nets
                .iter()
                .fold((0u64, 0u64), |(a, b), (_, d)| (a + d.received(), b + d.transmitted()));

            let mut list: Vec<DiskInfo> = disks
                .iter()
                .filter(|d| d.total_space() > 0)
                .map(|d| DiskInfo {
                    name: d
                        .mount_point()
                        .to_string_lossy()
                        .trim_end_matches(['\\', '/'])
                        .to_string(),
                    total: d.total_space(),
                    free: d.available_space(),
                })
                .collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list.dedup_by(|a, b| a.name == b.name);

            let temp = comps
                .iter()
                .map(|c| c.temperature())
                .filter(|t| t.is_finite() && *t > 1.0 && *t < 130.0)
                .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));

            let stats = Stats {
                cpu: sys.global_cpu_usage(),
                mem_used: sys.used_memory(),
                mem_total: sys.total_memory(),
                disks: list,
                down: (rx as f64 / dt) as u64,
                up: (tx as f64 / dt) as u64,
                temp,
            };
            *app.state::<StatsCache>().0.lock().unwrap() = stats.clone();
            let _ = app.emit("stats", &stats);

            tick += 1;
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}
