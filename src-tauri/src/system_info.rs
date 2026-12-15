use crate::models::{BatteryStat, DiskStat, SystemStats};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

struct CachedSys {
    sys: System,
    disks: Vec<DiskStat>,
    last_disk_refresh: Instant,
}

static SYS_STATE: OnceLock<Mutex<CachedSys>> = OnceLock::new();

fn read_disks() -> Vec<DiskStat> {
    let disks_list = Disks::new_with_refreshed_list();
    let mut disks = Vec::new();
    for d in disks_list.list() {
        let total = d.total_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        if total < 1.0 {
            continue;
        }
        let avail = d.available_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        let used = (total - avail).max(0.0);
        let pct = (used / total) * 100.0;
        let mount = d.mount_point().to_string_lossy().to_string();
        let name = d.name().to_string_lossy().to_string();
        disks.push(DiskStat {
            name: if name.is_empty() { mount.clone() } else { name },
            mount,
            used_gb: (used * 10.0).round() / 10.0,
            total_gb: (total * 10.0).round() / 10.0,
            percent: (pct * 10.0).round() / 10.0,
        });
    }
    disks
}

fn sys_mutex() -> &'static Mutex<CachedSys> {
    SYS_STATE.get_or_init(|| {
        let mut s = System::new();
        s.refresh_cpu_usage();
        s.refresh_memory();
        Mutex::new(CachedSys {
            sys: s,
            disks: read_disks(),
            last_disk_refresh: Instant::now(),
        })
    })
}

pub fn get_battery_stat() -> BatteryStat {
    #[cfg(windows)]
    unsafe {
        let mut status = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut status).is_ok() {
            let no_battery = (status.BatteryFlag & 128) != 0 || status.BatteryLifePercent == 255;
            if no_battery {
                return BatteryStat {
                    present: false,
                    percent: 100,
                    charging: true,
                    remaining_minutes: None,
                };
            }
            let remaining_minutes =
                if status.BatteryLifeTime != u32::MAX && status.BatteryLifeTime > 0 {
                    Some(status.BatteryLifeTime / 60)
                } else {
                    None
                };
            return BatteryStat {
                present: true,
                percent: status.BatteryLifePercent.min(100),
                charging: status.ACLineStatus == 1,
                remaining_minutes,
            };
        }
    }

    BatteryStat {
        present: false,
        percent: 100,
        charging: true,
        remaining_minutes: None,
    }
}

pub fn get_system_stats() -> SystemStats {
    let (cpu_percent, ram_used_gb, ram_total_gb, ram_percent, disks) = {
        if let Ok(mut cached) = sys_mutex().lock() {
            cached.sys.refresh_cpu_usage();
            cached.sys.refresh_memory();

            if cached.last_disk_refresh.elapsed() > Duration::from_secs(30) {
                cached.disks = read_disks();
                cached.last_disk_refresh = Instant::now();
            }

            let cpu = cached.sys.global_cpu_usage();
            let total = cached.sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            let used = cached.sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            let pct = if total > 0.0 {
                (used / total) * 100.0
            } else {
                0.0
            };
            (cpu, used, total, pct, cached.disks.clone())
        } else {
            (0.0, 0.0, 0.0, 0.0, Vec::new())
        }
    };

    SystemStats {
        cpu_percent: (cpu_percent * 10.0).round() / 10.0,
        ram_used_gb: (ram_used_gb * 10.0).round() / 10.0,
        ram_total_gb: (ram_total_gb * 10.0).round() / 10.0,
        ram_percent: (ram_percent * 10.0).round() / 10.0,
        disks,
        battery: get_battery_stat(),
    }
}
