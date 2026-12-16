use crate::core::models::{BatteryStat, DiskStat, SystemStats};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::FILETIME,
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
        },
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
    },
};

const DRIVE_FIXED: u32 = 3;

struct CpuSample {
    idle: u64,
    kernel: u64,
    user: u64,
    disks: Vec<DiskStat>,
    last_disk_refresh: Instant,
}

static SYS_STATE: OnceLock<Mutex<CpuSample>> = OnceLock::new();

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_cpu_times() -> (u64, u64, u64) {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            (ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user))
        } else {
            (0, 0, 0)
        }
    }
}

fn read_disks() -> Vec<DiskStat> {
    let mut disks = Vec::new();
    let mut buf = [0u16; 256];
    let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    if len == 0 || len > buf.len() {
        return disks;
    }

    let mut i = 0;
    while i < len {
        let start = i;
        while i < len && buf[i] != 0 {
            i += 1;
        }
        if i > start {
            let root = &buf[start..=i]; // includes NUL terminator
            let drive_type = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
            if drive_type == DRIVE_FIXED {
                let mut free_avail: u64 = 0;
                let mut total_bytes: u64 = 0;
                let mut total_free: u64 = 0;
                let ok = unsafe {
                    GetDiskFreeSpaceExW(
                        PCWSTR(root.as_ptr()),
                        Some(&mut free_avail),
                        Some(&mut total_bytes),
                        Some(&mut total_free),
                    )
                    .is_ok()
                };
                if ok && total_bytes > 1024 * 1024 * 1024 {
                    let total_gb = total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                    let free_gb = total_free as f64 / (1024.0 * 1024.0 * 1024.0);
                    let used_gb = (total_gb - free_gb).max(0.0);
                    let pct = (used_gb / total_gb) * 100.0;
                    let mount = String::from_utf16_lossy(&buf[start..i]);

                    let mut vol_name = [0u16; 64];
                    let got_vol = unsafe {
                        GetVolumeInformationW(
                            PCWSTR(root.as_ptr()),
                            Some(&mut vol_name),
                            None,
                            None,
                            None,
                            None,
                        )
                        .is_ok()
                    };
                    let label = if got_vol {
                        let vlen = vol_name.iter().position(|&c| c == 0).unwrap_or(0);
                        String::from_utf16_lossy(&vol_name[..vlen])
                    } else {
                        String::new()
                    };

                    disks.push(DiskStat {
                        name: if label.is_empty() {
                            mount.clone()
                        } else {
                            label
                        },
                        mount,
                        used_gb: (used_gb * 10.0).round() / 10.0,
                        total_gb: (total_gb * 10.0).round() / 10.0,
                        percent: (pct * 10.0).round() / 10.0,
                    });
                }
            }
        }
        i += 1;
    }
    disks
}

pub fn get_battery_stat() -> BatteryStat {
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
    BatteryStat::default()
}

/// Pure Win32 system stats (~0 KB overhead, no sysinfo/WMI/PDH buffers).
pub fn get_system_stats() -> SystemStats {
    let sample_mutex = SYS_STATE.get_or_init(|| {
        let (idle, kernel, user) = read_cpu_times();
        Mutex::new(CpuSample {
            idle,
            kernel,
            user,
            disks: read_disks(),
            last_disk_refresh: Instant::now(),
        })
    });

    let (cpu_percent, disks) = if let Ok(mut prev) = sample_mutex.lock() {
        let (idle, kernel, user) = read_cpu_times();
        let d_idle = idle.saturating_sub(prev.idle);
        let d_kernel = kernel.saturating_sub(prev.kernel);
        let d_user = user.saturating_sub(prev.user);
        let total = d_kernel.saturating_add(d_user);
        prev.idle = idle;
        prev.kernel = kernel;
        prev.user = user;

        let cpu = if total > 0 {
            let busy = total.saturating_sub(d_idle);
            ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };

        if prev.last_disk_refresh.elapsed() > Duration::from_secs(30) {
            prev.disks = read_disks();
            prev.last_disk_refresh = Instant::now();
        }
        (cpu, prev.disks.clone())
    } else {
        (0.0, Vec::new())
    };

    let (ram_used_gb, ram_total_gb, ram_percent) = unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() && mem.ullTotalPhys > 0 {
            let total = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let used = (total - avail).max(0.0);
            let pct = (used / total) * 100.0;
            (used, total, pct)
        } else {
            (0.0, 0.0, 0.0)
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
