use std::ptr;
use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn shell_open(target: &str, args: &str, working_dir: &str) -> bool {
    if target.trim().is_empty() {
        return false;
    }
    let verb = to_wide("open");
    let file = to_wide(target);
    let params = if args.trim().is_empty() {
        None
    } else {
        Some(to_wide(args))
    };
    let dir = if working_dir.trim().is_empty() {
        None
    } else {
        Some(to_wide(working_dir))
    };

    let ret = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
            dir.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    (ret as isize) > 32
}

pub fn open_file_location(target: &str) {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return;
    }
    let arg = format!("/select,\"{}\"", trimmed);
    let verb = to_wide("open");
    let explorer = to_wide("explorer.exe");
    let params = to_wide(&arg);
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            explorer.as_ptr(),
            params.as_ptr(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn is_fullscreen_app_active() -> bool {
    let mut state = 0i32;
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    if hr < 0 {
        return false;
    }
    state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

struct MonitorCollect {
    rects: Vec<(i32, i32, i32, i32)>,
    primary_idx: usize,
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let collect = &mut *(lparam as *mut MonitorCollect);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    if GetMonitorInfoW(hmonitor, &mut info) != 0 {
        if (info.dwFlags & 1) != 0 {
            collect.primary_idx = collect.rects.len();
        }
        collect.rects.push((
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        ));
    }
    1
}

/// Returns `(left, top, right, bottom)` for the requested monitor index.
/// Index 0 maps to the primary monitor when available.
pub fn get_monitor_rect(monitor_index: usize) -> (i32, i32, i32, i32) {
    let mut collect = MonitorCollect {
        rects: Vec::new(),
        primary_idx: 0,
    };
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(enum_monitor_proc),
            &mut collect as *mut _ as LPARAM,
        );
    }
    if !collect.rects.is_empty() {
        // Put primary monitor at index 0 for predictable config semantics
        if collect.primary_idx != 0 {
            collect.rects.swap(0, collect.primary_idx);
        }
        let idx = monitor_index.min(collect.rects.len() - 1);
        return collect.rects[idx];
    }
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(600);
    (0, 0, w, h)
}

pub fn get_time_sec() -> f64 {
    static INV_FREQ: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let inv_freq = *INV_FREQ.get_or_init(|| {
        let mut freq = 0i64;
        unsafe {
            windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut freq);
        }
        if freq > 0 {
            1.0 / freq as f64
        } else {
            0.0
        }
    });
    if inv_freq > 0.0 {
        let mut count = 0i64;
        unsafe {
            windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut count);
        }
        count as f64 * inv_freq
    } else {
        get_tick_ms() as f64 * 0.001
    }
}

pub fn get_tick_ms() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}
