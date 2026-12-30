use crate::config::{DockItem, ItemKind};
use crate::win_util::{from_wide, to_wide};
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, STGM_READ};

const CLSID_SHELL_LINK: GUID = GUID {
    data1: 0x00021401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_LINK_W: GUID = GUID {
    data1: 0x000214F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPERSIST_FILE: GUID = GUID {
    data1: 0x0000010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

#[repr(C)]
struct ComObject {
    vtable: *const *const c_void,
}

type QueryInterfaceFn = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type PersistLoadFn = unsafe extern "system" fn(*mut c_void, *const u16, u32) -> i32;
type GetPathFn = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> i32;
type GetStringFn = unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> i32;
type GetIconLocFn = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut i32) -> i32;

#[derive(Debug, Clone, Default)]
pub struct ResolvedShortcut {
    pub target: String,
    pub args: String,
    pub working_dir: String,
    pub icon: String,
}

unsafe fn com_release(obj: *mut c_void) {
    if obj.is_null() {
        return;
    }
    let vtable = (*(obj as *const ComObject)).vtable;
    let release: ReleaseFn = std::mem::transmute(*vtable.add(2));
    release(obj);
}

pub fn resolve_lnk(path: &Path) -> Option<ResolvedShortcut> {
    let raw_str = path.to_string_lossy();
    let wide_path = to_wide(&raw_str);

    unsafe {
        let mut shell_link: *mut c_void = ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_SHELL_LINK,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINK_W,
            &mut shell_link,
        );
        if hr < 0 || shell_link.is_null() {
            return None;
        }

        let sl_vtable = (*(shell_link as *const ComObject)).vtable;
        let query_interface: QueryInterfaceFn = std::mem::transmute(*sl_vtable.add(0));

        let mut persist_file: *mut c_void = ptr::null_mut();
        let hr_qi = query_interface(shell_link, &IID_IPERSIST_FILE, &mut persist_file);
        if hr_qi < 0 || persist_file.is_null() {
            com_release(shell_link);
            return None;
        }

        let pf_vtable = (*(persist_file as *const ComObject)).vtable;
        let load: PersistLoadFn = std::mem::transmute(*pf_vtable.add(5));
        let hr_load = load(persist_file, wide_path.as_ptr(), STGM_READ);
        com_release(persist_file);

        if hr_load < 0 {
            com_release(shell_link);
            return None;
        }

        let get_path: GetPathFn = std::mem::transmute(*sl_vtable.add(3));
        let get_working_dir: GetStringFn = std::mem::transmute(*sl_vtable.add(8));
        let get_args: GetStringFn = std::mem::transmute(*sl_vtable.add(10));
        let get_icon_loc: GetIconLocFn = std::mem::transmute(*sl_vtable.add(16));

        let mut buf = vec![0u16; 1024];
        let mut target = String::new();
        if get_path(shell_link, buf.as_mut_ptr(), buf.len() as i32, ptr::null_mut(), 0) >= 0 {
            target = from_wide(&buf).trim().to_string();
        }

        buf.fill(0);
        let mut args = String::new();
        if get_args(shell_link, buf.as_mut_ptr(), buf.len() as i32) >= 0 {
            args = from_wide(&buf).trim().to_string();
        }

        buf.fill(0);
        let mut working_dir = String::new();
        if get_working_dir(shell_link, buf.as_mut_ptr(), buf.len() as i32) >= 0 {
            working_dir = from_wide(&buf).trim().to_string();
        }

        buf.fill(0);
        let mut icon_idx: i32 = 0;
        let mut icon = String::new();
        if get_icon_loc(shell_link, buf.as_mut_ptr(), buf.len() as i32, &mut icon_idx) >= 0 {
            let icon_path = from_wide(&buf).trim().to_string();
            if !icon_path.is_empty() {
                icon = if icon_idx != 0 {
                    format!("{icon_path},{icon_idx}")
                } else {
                    icon_path
                };
            }
        }

        com_release(shell_link);

        // Some UWP/Shell shortcuts yield an empty target path; fall back to launching the .lnk itself
        if target.is_empty() {
            target = raw_str.to_string();
            args.clear();
        } else if working_dir.is_empty() {
            if let Some(parent) = Path::new(&target).parent() {
                working_dir = parent.to_string_lossy().to_string();
            }
        }

        Some(ResolvedShortcut {
            target,
            args,
            working_dir,
            icon,
        })
    }
}

pub fn display_name_for_path(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if path.is_dir() {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            return name.to_string();
        }
        return path.to_string_lossy().to_string();
    }

    if matches!(ext.as_str(), "lnk" | "exe" | "bat" | "cmd" | "url") {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            return stem.to_string();
        }
    }

    path.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

pub fn item_from_dropped_path(path: &Path) -> DockItem {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let name = display_name_for_path(path);

    if ext == "lnk" {
        if let Some(resolved) = resolve_lnk(path) {
            return DockItem {
                name,
                note: String::new(),
                group: String::new(),
                target: resolved.target,
                args: resolved.args,
                working_dir: resolved.working_dir,
                icon: resolved.icon,
                kind: ItemKind::App,
            };
        }
    }

    let working_dir = if path.is_dir() {
        path.to_string_lossy().to_string()
    } else {
        path.parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };

    DockItem {
        name,
        note: String::new(),
        group: String::new(),
        target: path.to_string_lossy().to_string(),
        args: String::new(),
        working_dir,
        icon: String::new(),
        kind: ItemKind::App,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_strips_executable_and_lnk_extensions() {
        assert_eq!(display_name_for_path(Path::new(r"C:\Apps\Note.lnk")), "Note");
        assert_eq!(display_name_for_path(Path::new(r"C:\Apps\Tool.exe")), "Tool");
        assert_eq!(display_name_for_path(Path::new(r"C:\Docs\report.pdf")), "report.pdf");
    }

    #[test]
    fn item_from_regular_file_populates_target_and_parent_dir() {
        let item = item_from_dropped_path(Path::new(r"D:\Work\notes.md"));
        assert_eq!(item.name, "notes.md");
        assert_eq!(item.target, r"D:\Work\notes.md");
        assert_eq!(item.working_dir, r"D:\Work");
        assert_eq!(item.kind, ItemKind::App);
    }
}
