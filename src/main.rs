#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod dock;
mod gdiplus;
mod icon;
mod item_editor;
mod render;
mod settings_ui;
mod shortcut;
mod tray;
mod win_util;
mod window;

use config::{resolve_config_path, AppConfig};
use gdiplus::GdiPlusGuard;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use win_util::to_wide;

static RELAUNCH_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_relaunch() {
    RELAUNCH_REQUESTED.store(true, Ordering::SeqCst);
}
use window::DockApp;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

struct CliArgs {
    config_path: Option<PathBuf>,
    export_path: Option<PathBuf>,
    import_path: Option<PathBuf>,
}

fn parse_args() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut out = CliArgs {
        config_path: None,
        export_path: None,
        import_path: None,
    };

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => {
                if let Some(val) = args.next() {
                    out.config_path = Some(PathBuf::from(val));
                }
            }
            "--export-config" => {
                if let Some(val) = args.next() {
                    out.export_path = Some(PathBuf::from(val));
                }
            }
            "--import-config" => {
                if let Some(val) = args.next() {
                    out.import_path = Some(PathBuf::from(val));
                }
            }
            _ => {}
        }
    }
    out
}

fn main() {
    let cli = parse_args();
    let cfg_path = resolve_config_path(cli.config_path.as_deref());

    // Headless CLI config export/import support
    if let Some(export_path) = cli.export_path {
        let cfg = AppConfig::load_or_create(&cfg_path);
        if cfg.export_to_path(&export_path).is_err() {
            std::process::exit(1);
        }
        return;
    }
    if let Some(import_path) = cli.import_path {
        match AppConfig::import_from_path(&import_path) {
            Ok(cfg) => {
                if cfg.save_to_path(&cfg_path).is_err() {
                    std::process::exit(1);
                }
            }
            Err(_) => std::process::exit(1),
        }
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    win_util::enable_visual_styles();

    // Single-instance guard (matches Inno Setup AppMutex)
    let mutex_name = to_wide(r"Local\RustDockSingleInstance");
    let mutex = unsafe { CreateMutexW(ptr::null(), 1, mutex_name.as_ptr()) };
    if !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(mutex) };
        return;
    }

    let com_hr = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let _gdiplus = match GdiPlusGuard::new() {
        Ok(guard) => guard,
        Err(_) => {
            if com_hr >= 0 {
                unsafe { CoUninitialize() };
            }
            if !mutex.is_null() {
                unsafe { CloseHandle(mutex) };
            }
            std::process::exit(1);
        }
    };

    let config = AppConfig::load_or_create(&cfg_path);
    let _app = match DockApp::create(cfg_path.clone(), config) {
        Ok(app) => app,
        Err(_) => {
            if com_hr >= 0 {
                unsafe { CoUninitialize() };
            }
            if !mutex.is_null() {
                unsafe { CloseHandle(mutex) };
            }
            std::process::exit(1);
        }
    };

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    drop(_app);
    drop(_gdiplus);
    if com_hr >= 0 {
        unsafe { CoUninitialize() };
    }
    if !mutex.is_null() {
        unsafe { CloseHandle(mutex) };
    }

    if RELAUNCH_REQUESTED.load(Ordering::SeqCst) {
        if let Ok(exe) = std::env::current_exe() {
            let args = if let Some(ref custom) = cli.config_path {
                format!("--config \"{}\"", custom.display())
            } else {
                String::new()
            };
            let _ = win_util::shell_open(&exe.to_string_lossy(), &args, "");
        }
    }
}
