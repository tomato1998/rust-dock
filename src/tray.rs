use crate::autostart::is_autostart_enabled;
use crate::config::DockSettings;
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
    SetForegroundWindow, TrackPopupMenuEx, HICON, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

pub const WM_TRAYICON: u32 = WM_APP + 1;

pub const CMD_ITEM_OPEN: u32 = 1001;
pub const CMD_ITEM_LOCATION: u32 = 1002;
pub const CMD_ITEM_REMOVE: u32 = 1003;
pub const CMD_ITEM_EDIT: u32 = 1004;

pub const CMD_OPEN_SETTINGS: u32 = 2000;
pub const CMD_TOGGLE_SHOW: u32 = 2001;
pub const CMD_TOGGLE_AUTO_HIDE: u32 = 2002;
pub const CMD_TOGGLE_TOP_MOST: u32 = 2003;
pub const CMD_TOGGLE_LOCK: u32 = 2004;
pub const CMD_TOGGLE_AUTOSTART: u32 = 2005;
pub const CMD_ADD_SEPARATOR: u32 = 2006;
pub const CMD_EXPORT_CONFIG: u32 = 2007;
pub const CMD_IMPORT_CONFIG: u32 = 2008;
pub const CMD_OPEN_CONFIG: u32 = 2009;
pub const CMD_RELOAD_CONFIG: u32 = 2010;
pub const CMD_TOGGLE_DESKTOP_ONLY: u32 = 2011;
pub const CMD_EXIT: u32 = 2099;

pub const CMD_GROUP_SWITCH_BASE: u32 = 3000;
pub const CMD_ITEM_GROUP_BASE: u32 = 3200;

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

pub fn show_context_menu(
    hwnd: HWND,
    settings: &DockSettings,
    is_visible: bool,
    clicked_app_item: bool,
    groups: &[String],
    item_group: &str,
) -> u32 {
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return 0;
        }

        if clicked_app_item {
            append_text(hmenu, CMD_ITEM_OPEN, "打开 (&O)", false);
            append_text(hmenu, CMD_ITEM_EDIT, "编辑名称/备注/分组... (&E)", false);
            append_text(hmenu, CMD_ITEM_LOCATION, "打开文件位置 (&F)", false);
            if !groups.is_empty() {
                let sub = CreatePopupMenu();
                if !sub.is_null() {
                    append_text(sub, CMD_ITEM_GROUP_BASE, "默认 (不分组)", item_group.is_empty());
                    for (i, g) in groups.iter().take(60).enumerate() {
                        append_text(sub, CMD_ITEM_GROUP_BASE + 1 + i as u32, g, item_group == g);
                    }
                    let label = to_wide("移动到分组");
                    AppendMenuW(hmenu, MF_POPUP | MF_STRING, sub as usize, label.as_ptr());
                }
            }
            if !settings.lock_items {
                append_text(hmenu, CMD_ITEM_REMOVE, "从 Dock 移除 (&D)", false);
            }
            AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        }

        append_text(hmenu, CMD_OPEN_SETTINGS, "设置... (&S)", false);
        append_text(
            hmenu,
            CMD_TOGGLE_SHOW,
            if is_visible { "隐藏 Dock" } else { "显示 Dock" },
            false,
        );

        if !groups.is_empty() {
            let sub = CreatePopupMenu();
            if !sub.is_null() {
                append_text(
                    sub,
                    CMD_GROUP_SWITCH_BASE,
                    "全部",
                    settings.active_group.is_empty(),
                );
                for (i, g) in groups.iter().take(60).enumerate() {
                    append_text(
                        sub,
                        CMD_GROUP_SWITCH_BASE + 1 + i as u32,
                        g,
                        settings.active_group == *g,
                    );
                }
                let label = to_wide("切换分组");
                AppendMenuW(hmenu, MF_POPUP | MF_STRING, sub as usize, label.as_ptr());
            }
        }
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());

        append_text(hmenu, CMD_TOGGLE_AUTO_HIDE, "顶部自动隐藏", settings.auto_hide);
        append_text(
            hmenu,
            CMD_TOGGLE_DESKTOP_ONLY,
            "仅在桌面时弹出",
            settings.desktop_only_hover,
        );
        append_text(hmenu, CMD_TOGGLE_TOP_MOST, "窗口置顶", settings.always_on_top);
        append_text(hmenu, CMD_TOGGLE_LOCK, "锁定图标", settings.lock_items);
        append_text(
            hmenu,
            CMD_TOGGLE_AUTOSTART,
            "开机自启",
            is_autostart_enabled(),
        );
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());

        if !settings.lock_items {
            append_text(hmenu, CMD_ADD_SEPARATOR, "添加分隔符", false);
        }
        append_text(hmenu, CMD_EXPORT_CONFIG, "导出配置文件...", false);
        append_text(hmenu, CMD_IMPORT_CONFIG, "导入配置文件...", false);
        append_text(hmenu, CMD_OPEN_CONFIG, "打开配置文件", false);
        append_text(hmenu, CMD_RELOAD_CONFIG, "重新加载配置", false);
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        append_text(hmenu, CMD_EXIT, "退出 RustDock", false);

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
}

unsafe fn append_text(hmenu: *mut core::ffi::c_void, id: u32, text: &str, checked: bool) {
    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    let wide = to_wide(text);
    AppendMenuW(hmenu, flags, id as usize, wide.as_ptr());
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
