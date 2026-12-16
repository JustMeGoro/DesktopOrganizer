use crate::core::models::{BatteryStat, DiskStat, SystemStats};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::{
    core::{s, w, PCWSTR},
    Win32::{
        Foundation::FILETIME,
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
        },
        System::{
            LibraryLoader::{GetProcAddress, LoadLibraryW},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
    },
};

pub const SYS_EXTRA_TEMP: u8 = 1 << 0;
pub const SYS_EXTRA_GPU: u8 = 1 << 1;
pub const SYS_EXTRA_NET: u8 = 1 << 2;
pub const SYS_EXTRA_UPTIME: u8 = 1 << 3;

const DRIVE_FIXED: u32 = 3;

// ---- Lazy dynamic PDH.dll bindings (0 KB RAM when Temp/GPU/Network toggles are OFF) ----

type PdhHQuery = *mut c_void;
type PdhHCounter = *mut c_void;
const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

#[repr(C)]
struct PdhFmtCounterValue {
    c_status: u32,
    _pad: u32,
    double_value: f64,
}

#[repr(C)]
struct PdhFmtCounterValueItemW {
    sz_name: *mut u16,
    fmt_value: PdhFmtCounterValue,
}

type FnPdhOpenQueryW = unsafe extern "system" fn(*const u16, usize, *mut PdhHQuery) -> u32;
type FnPdhAddEnglishCounterW =
    unsafe extern "system" fn(PdhHQuery, *const u16, usize, *mut PdhHCounter) -> u32;
type FnPdhCollectQueryData = unsafe extern "system" fn(PdhHQuery) -> u32;
type FnPdhGetFormattedCounterArrayW = unsafe extern "system" fn(
    PdhHCounter,
    u32,
    *mut u32,
    *mut u32,
    *mut PdhFmtCounterValueItemW,
) -> u32;

struct PdhApi {
    open_query: FnPdhOpenQueryW,
    add_english_counter: FnPdhAddEnglishCounterW,
    collect_query_data: FnPdhCollectQueryData,
    get_formatted_array: FnPdhGetFormattedCounterArrayW,
}

struct PdhSampler {
    api: PdhApi,
    query: PdhHQuery,
    temp_counter: PdhHCounter,
    gpu_counter: PdhHCounter,
    net_rx_counter: PdhHCounter,
    net_tx_counter: PdhHCounter,
    tried_temp: bool,
    tried_gpu: bool,
    tried_net: bool,
    primed: bool,
}

// Safety: PdhSampler is only ever accessed behind SYS_STATE Mutex.
unsafe impl Send for PdhSampler {}

impl PdhSampler {
    fn try_load() -> Option<Self> {
        unsafe {
            let hmod = LoadLibraryW(w!("pdh.dll")).ok()?;
            let p_open = GetProcAddress(hmod, s!("PdhOpenQueryW"))?;
            let p_add = GetProcAddress(hmod, s!("PdhAddEnglishCounterW"))?;
            let p_collect = GetProcAddress(hmod, s!("PdhCollectQueryData"))?;
            let p_arr = GetProcAddress(hmod, s!("PdhGetFormattedCounterArrayW"))?;

            let api = PdhApi {
                open_query: std::mem::transmute(p_open),
                add_english_counter: std::mem::transmute(p_add),
                collect_query_data: std::mem::transmute(p_collect),
                get_formatted_array: std::mem::transmute(p_arr),
            };

            let mut query: PdhHQuery = std::ptr::null_mut();
            if (api.open_query)(std::ptr::null(), 0, &mut query) != 0 || query.is_null() {
                return None;
            }
            Some(Self {
                api,
                query,
                temp_counter: std::ptr::null_mut(),
                gpu_counter: std::ptr::null_mut(),
                net_rx_counter: std::ptr::null_mut(),
                net_tx_counter: std::ptr::null_mut(),
                tried_temp: false,
                tried_gpu: false,
                tried_net: false,
                primed: false,
            })
        }
    }

    unsafe fn add_counter(&self, path: &str) -> PdhHCounter {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut h: PdhHCounter = std::ptr::null_mut();
        if (self.api.add_english_counter)(self.query, wide.as_ptr(), 0, &mut h) == 0 {
            h
        } else {
            std::ptr::null_mut()
        }
    }

    unsafe fn read_counter_values(&self, counter: PdhHCounter) -> Vec<f64> {
        if counter.is_null() {
            return Vec::new();
        }
        let mut buf_size: u32 = 0;
        let mut item_count: u32 = 0;
        let st = (self.api.get_formatted_array)(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            std::ptr::null_mut(),
        );
        if st != PDH_MORE_DATA || buf_size == 0 || item_count == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; buf_size as usize];
        let items_ptr = buf.as_mut_ptr() as *mut PdhFmtCounterValueItemW;
        let st2 = (self.api.get_formatted_array)(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            items_ptr,
        );
        if st2 != 0 {
            return Vec::new();
        }
        let slice = std::slice::from_raw_parts(items_ptr, item_count as usize);
        let mut out = Vec::with_capacity(item_count as usize);
        for item in slice {
            if item.fmt_value.c_status <= 1 && item.fmt_value.double_value.is_finite() {
                out.push(item.fmt_value.double_value);
            }
        }
        out
    }

    fn sample(&mut self, flags: u8) -> (Option<f32>, Option<f32>, f64, f64) {
        unsafe {
            let mut added_new = false;
            if (flags & SYS_EXTRA_TEMP) != 0 && !self.tried_temp {
                self.tried_temp = true;
                self.temp_counter = self.add_counter(r"\Thermal Zone Information(*)\Temperature");
                added_new = true;
            }
            if (flags & SYS_EXTRA_GPU) != 0 && !self.tried_gpu {
                self.tried_gpu = true;
                self.gpu_counter =
                    self.add_counter(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
                added_new = true;
            }
            if (flags & SYS_EXTRA_NET) != 0 && !self.tried_net {
                self.tried_net = true;
                self.net_rx_counter = self.add_counter(r"\Network Interface(*)\Bytes Received/sec");
                self.net_tx_counter = self.add_counter(r"\Network Interface(*)\Bytes Sent/sec");
                added_new = true;
            }

            if (self.api.collect_query_data)(self.query) != 0 {
                return (None, None, 0.0, 0.0);
            }
            if !self.primed || added_new {
                self.primed = true;
                // Rate counters (GPU/Net) need a second collect on the next tick; temp is instant
            }

            let temp_c = if (flags & SYS_EXTRA_TEMP) != 0 {
                let vals = self.read_counter_values(self.temp_counter);
                vals.into_iter()
                    .filter_map(|v| {
                        // Thermal Zone Information reports Kelvin (e.g. 320.0 -> 46.85 C)
                        // or occasionally Celsius directly if < 150.
                        let c = if v > 200.0 { v - 273.15 } else { v };
                        if (15.0..=115.0).contains(&c) {
                            Some(c as f32)
                        } else {
                            None
                        }
                    })
                    .reduce(f32::max)
                    .map(|c| (c * 10.0).round() / 10.0)
            } else {
                None
            };

            let gpu_pct = if (flags & SYS_EXTRA_GPU) != 0 {
                let vals = self.read_counter_values(self.gpu_counter);
                if vals.is_empty() {
                    None
                } else {
                    let sum: f64 = vals.into_iter().filter(|v| *v >= 0.0).sum();
                    Some((sum.clamp(0.0, 100.0) as f32 * 10.0).round() / 10.0)
                }
            } else {
                None
            };

            let (net_down_kbps, net_up_kbps) = if (flags & SYS_EXTRA_NET) != 0 {
                let rx_bytes: f64 = self
                    .read_counter_values(self.net_rx_counter)
                    .into_iter()
                    .filter(|v| *v >= 0.0)
                    .sum();
                let tx_bytes: f64 = self
                    .read_counter_values(self.net_tx_counter)
                    .into_iter()
                    .filter(|v| *v >= 0.0)
                    .sum();
                (rx_bytes / 1024.0, tx_bytes / 1024.0)
            } else {
                (0.0, 0.0)
            };

            (temp_c, gpu_pct, net_down_kbps, net_up_kbps)
        }
    }
}

struct CpuSample {
    idle: u64,
    kernel: u64,
    user: u64,
    disks: Vec<DiskStat>,
    last_disk_refresh: Instant,
    pdh: Option<PdhSampler>,
    pdh_init_attempted: bool,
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

/// Pure Win32 system stats (~0 KB overhead; lazy PDH only when extra toggles are ON).
pub fn get_system_stats() -> SystemStats {
    get_system_stats_with_flags(0)
}

pub fn get_system_stats_with_flags(flags: u8) -> SystemStats {
    let sample_mutex = SYS_STATE.get_or_init(|| {
        let (idle, kernel, user) = read_cpu_times();
        Mutex::new(CpuSample {
            idle,
            kernel,
            user,
            disks: read_disks(),
            last_disk_refresh: Instant::now(),
            pdh: None,
            pdh_init_attempted: false,
        })
    });

    let want_pdh = (flags & (SYS_EXTRA_TEMP | SYS_EXTRA_GPU | SYS_EXTRA_NET)) != 0;

    let (cpu_percent, disks, temp_celsius, gpu_percent, net_down_kbps, net_up_kbps) =
        if let Ok(mut prev) = sample_mutex.lock() {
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

            let (temp_c, gpu_pct, net_dn, net_up) = if want_pdh {
                if prev.pdh.is_none() && !prev.pdh_init_attempted {
                    prev.pdh_init_attempted = true;
                    prev.pdh = PdhSampler::try_load();
                }
                if let Some(ref mut pdh) = prev.pdh {
                    pdh.sample(flags)
                } else {
                    (None, None, 0.0, 0.0)
                }
            } else {
                (None, None, 0.0, 0.0)
            };

            (cpu, prev.disks.clone(), temp_c, gpu_pct, net_dn, net_up)
        } else {
            (0.0, Vec::new(), None, None, 0.0, 0.0)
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

    let uptime_secs = if (flags & SYS_EXTRA_UPTIME) != 0 {
        unsafe { GetTickCount64() / 1000 }
    } else {
        0
    };

    SystemStats {
        cpu_percent: (cpu_percent * 10.0).round() / 10.0,
        ram_used_gb: (ram_used_gb * 10.0).round() / 10.0,
        ram_total_gb: (ram_total_gb * 10.0).round() / 10.0,
        ram_percent: (ram_percent * 10.0).round() / 10.0,
        disks,
        battery: get_battery_stat(),
        temp_celsius,
        gpu_percent,
        net_down_kbps,
        net_up_kbps,
        uptime_secs,
    }
}
