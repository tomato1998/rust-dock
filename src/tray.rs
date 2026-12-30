use crate::win_util::{from_wide, to_wide};
use std::path::PathBuf;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, PostMessageW,
    SetForegroundWindow, TrackPopupMenuEx, HICON, MF_SEPARATOR, MF_STRING, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

pub const WM_TRAYICON: u32 = WM_APP + 1;

pub const CMD_ITEM_OPEN: u32 = 1001;
pub const CMD_ITEM_LOCATION: u32 = 1002;
pub const CMD_ITEM_EDIT: u32 = 1004;

pub const CMD_OPEN_SETTINGS: u32 = 2000;
pub const CMD_RESTART: u32 = 2098;
pub const CMD_EXIT: u32 = 2099;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn add(hwnd: HWND, hicon: HICON, tooltip: &str) -> Self {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = hicon;

        let tip_w = to_wide(tooltip);
        let copy_len = tip_w.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip_w[..copy_len]);
        if let Some(last) = nid.szTip.last_mut() {
            *last = 0;
        }

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 };
        Self { hwnd, hicon, added }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
        if !self.hicon.is_null() {
            unsafe { DestroyIcon(self.hicon) };
            self.hicon = ptr::null_mut();
        }
    }
}

/// Minimal Dock right-click menu:
/// - On app icon: Open, Edit Name/Note/Group, Open File Location, Open Settings.
/// - On blank dock area: Open Settings.
pub fn show_dock_menu(hwnd: HWND, clicked_app_item: bool) -> u32 {
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return 0;
        }

        if clicked_app_item {
            append_text(hmenu, CMD_ITEM_OPEN, "打开 (&O)");
            append_text(hmenu, CMD_ITEM_EDIT, "编辑名称/备注/分组... (&E)");
            append_text(hmenu, CMD_ITEM_LOCATION, "打开文件位置 (&F)");
            AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        }

        append_text(hmenu, CMD_OPEN_SETTINGS, "打开设置 (&S)");
        track_and_destroy(hwnd, hmenu)
    }
}

/// Minimal taskbar tray right-click menu:
/// Open Settings, Restart, Exit.
pub fn show_tray_menu(hwnd: HWND) -> u32 {
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return 0;
        }

        append_text(hmenu, CMD_OPEN_SETTINGS, "打开设置 (&S)");
        append_text(hmenu, CMD_RESTART, "重新启动 (&R)");
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        append_text(hmenu, CMD_EXIT, "退出 (&X)");
        track_and_destroy(hwnd, hmenu)
    }
}

unsafe fn track_and_destroy(hwnd: HWND, hmenu: *mut core::ffi::c_void) -> u32 {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(
        hmenu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        pt.x,
        pt.y,
        hwnd,
        ptr::null(),
    ) as u32;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(hmenu);
    cmd
}

unsafe fn append_text(hmenu: *mut core::ffi::c_void, id: u32, text: &str) {
    let wide = to_wide(text);
    AppendMenuW(hmenu, MF_STRING, id as usize, wide.as_ptr());
}

pub fn pick_export_path(hwnd: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let default_name = to_wide("rust-dock-config.toml");
    let copy_len = default_name.len().min(file_buf.len());
    file_buf[..copy_len].copy_from_slice(&default_name[..copy_len]);

    let filter = to_double_null_filter(&[
        ("TOML 配置文件 (*.toml)", "*.toml"),
        ("所有文件 (*.*)", "*.*"),
    ]);
    let title = to_wide("导出 RustDock 配置文件");
    let def_ext = to_wide("toml");

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetSaveFileNameW(&mut ofn) != 0 };
    if ok {
        let s = from_wide(&file_buf);
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}

pub fn pick_import_path(hwnd: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let filter = to_double_null_filter(&[
        ("TOML 配置文件 (*.toml)", "*.toml"),
        ("所有文件 (*.*)", "*.*"),
    ]);
    let title = to_wide("导入 RustDock 配置文件");

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) != 0 };
    if ok {
        let s = from_wide(&file_buf);
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}

pub fn pick_target_file(hwnd: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let filter = to_double_null_filter(&[
        ("应用程序与快捷方式 (*.exe;*.lnk;*.bat;*.cmd)", "*.exe;*.lnk;*.bat;*.cmd"),
        ("所有文件 (*.*)", "*.*"),
    ]);
    let title = to_wide("选择程序或快捷方式");

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) != 0 };
    if ok {
        let s = from_wide(&file_buf);
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}

fn to_double_null_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
    let mut out = Vec::new();
    for (label, pattern) in pairs {
        out.extend(label.encode_utf16());
        out.push(0);
        out.extend(pattern.encode_utf16());
        out.push(0);
    }
    out.push(0);
    out
}
