use std::ffi::c_void;
use std::ptr;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowRect, IsIconic,
    IsWindowVisible, IsZoomed, WindowFromPoint, GA_ROOT, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL,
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

fn is_desktop_window_class(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    let cls = from_wide(&buf[..len as usize]);
    matches!(
        cls.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "SysListView32"
            | "SHELLDLL_DefView"
    )
}

/// Returns true if a fullscreen app, borderless fullscreen window, or maximized window
/// is active on the specified monitor.
pub fn is_fullscreen_or_maximized_on_monitor(
    monitor_rect: (i32, i32, i32, i32),
    own_hwnds: &[HWND],
) -> bool {
    if is_fullscreen_app_active() {
        return true;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null()
            || own_hwnds.contains(&fg)
            || is_desktop_window_class(fg)
            || IsWindowVisible(fg) == 0
            || IsIconic(fg) != 0
        {
            return false;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(fg, &mut rc) == 0 {
            return false;
        }
        let (ml, mt, mr, mb) = monitor_rect;
        let cx = (rc.left + rc.right) / 2;
        let cy = (rc.top + rc.bottom) / 2;
        let on_this_monitor = cx >= ml && cx <= mr && cy >= mt && cy <= mb;
        if !on_this_monitor {
            return false;
        }
        if IsZoomed(fg) != 0 {
            return true;
        }
        rc.left <= ml + 4 && rc.top <= mt + 4 && rc.right >= mr - 4 && rc.bottom >= mb - 4
    }
}

/// Returns true when the desktop (not a normal/maximized/fullscreen app window) is active
/// or exposed at the top edge directly under `cursor_x`.
pub fn is_desktop_at_top_edge(
    monitor_rect: (i32, i32, i32, i32),
    cursor_x: i32,
    own_hwnds: &[HWND],
) -> bool {
    if is_fullscreen_or_maximized_on_monitor(monitor_rect, own_hwnds) {
        return false;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || is_desktop_window_class(fg) || own_hwnds.contains(&fg) {
            return true;
        }
        // Sample a point slightly below the top edge to check whether the desktop
        // wallpaper/icons are actually visible there.
        let sample = POINT {
            x: cursor_x.clamp(monitor_rect.0 + 1, monitor_rect.2 - 1),
            y: monitor_rect.1 + 28,
        };
        let under = WindowFromPoint(sample);
        if under.is_null() {
            return true;
        }
        let root = GetAncestor(under, GA_ROOT);
        root.is_null()
            || is_desktop_window_class(under)
            || is_desktop_window_class(root)
            || own_hwnds.contains(&root)
    }
}

pub fn is_left_mouse_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// Activates ComCtl32 v6 visual styles via `shell32.dll` resource #124 so native
/// controls (sliders, buttons, checkboxes, combo boxes) render with modern Windows styling.
pub fn enable_visual_styles() {
    #[repr(C)]
    struct ActCtxW {
        cb_size: u32,
        dw_flags: u32,
        lp_source: *const u16,
        w_processor_architecture: u16,
        w_lang_id: u16,
        lp_assembly_directory: *const u16,
        lp_resource_name: *const u16,
        lp_application_name: *const u16,
        h_module: *mut c_void,
    }

    const ACTCTX_FLAG_RESOURCE_NAME_VALID: u32 = 0x008;
    const ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID: u32 = 0x004;

    extern "system" {
        fn CreateActCtxW(p_act_ctx: *const ActCtxW) -> *mut c_void;
        fn ActivateActCtx(h_act_ctx: *mut c_void, lp_cookie: *mut usize) -> i32;
        fn GetSystemDirectoryW(lp_buffer: *mut u16, u_size: u32) -> u32;
    }

    unsafe {
        let mut sys_dir = [0u16; 260];
        let len = GetSystemDirectoryW(sys_dir.as_mut_ptr(), sys_dir.len() as u32);
        if len == 0 {
            return;
        }
        let source = to_wide("shell32.dll");
        let ctx = ActCtxW {
            cb_size: std::mem::size_of::<ActCtxW>() as u32,
            dw_flags: ACTCTX_FLAG_RESOURCE_NAME_VALID | ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID,
            lp_source: source.as_ptr(),
            w_processor_architecture: 0,
            w_lang_id: 0,
            lp_assembly_directory: sys_dir.as_ptr(),
            lp_resource_name: 124usize as *const u16,
            lp_application_name: ptr::null(),
            h_module: ptr::null_mut(),
        };
        let handle = CreateActCtxW(&ctx);
        if handle as isize != -1 && !handle.is_null() {
            let mut cookie = 0usize;
            let _ = ActivateActCtx(handle, &mut cookie);
        }
    }
}

/// Applies Windows 11 rounded window corners via `dwmapi.dll` (no-op on older Windows).
pub fn apply_rounded_window_corners(hwnd: HWND) {
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: i32 = 2;

    unsafe {
        let dll = to_wide("dwmapi.dll");
        let module = LoadLibraryW(dll.as_ptr());
        if module.is_null() {
            return;
        }
        let proc = GetProcAddress(module, c"DwmSetWindowAttribute".as_ptr() as *const u8);
        if let Some(f) = proc {
            let set_attr: DwmSetWindowAttributeFn = std::mem::transmute(f);
            let pref = DWMWCP_ROUND;
            let _ = set_attr(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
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
