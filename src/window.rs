use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::{parse_hotkey, AppConfig, DockItem, ItemKind};
use crate::dock::{DockRuntime, DragState, HideState, DRAG_START_THRESHOLD_PX};
use crate::gdiplus::LayeredSurface;
use crate::icon::create_app_hicon;
use crate::item_editor::{self, EditedItemPayload, WM_ITEM_EDITED, WM_ITEM_EDITOR_CLOSED};
use crate::render::render_dock;
use crate::settings_ui::{
    self, ACTION_EXPORT, ACTION_IMPORT, ACTION_RESET, WM_SETTINGS_ACTION, WM_SETTINGS_APPLY,
    WM_SETTINGS_CLOSED,
};
use crate::shortcut::item_from_dropped_path;
use crate::tray::{
    pick_export_path, pick_import_path, show_context_menu, TrayIcon, CMD_ADD_SEPARATOR, CMD_EXIT,
    CMD_EXPORT_CONFIG, CMD_GROUP_SWITCH_BASE, CMD_IMPORT_CONFIG, CMD_ITEM_EDIT,
    CMD_ITEM_GROUP_BASE, CMD_ITEM_LOCATION, CMD_ITEM_OPEN, CMD_ITEM_REMOVE, CMD_OPEN_CONFIG,
    CMD_OPEN_SETTINGS, CMD_RELOAD_CONFIG, CMD_TOGGLE_AUTOSTART, CMD_TOGGLE_AUTO_HIDE,
    CMD_TOGGLE_DESKTOP_ONLY, CMD_TOGGLE_LOCK, CMD_TOGGLE_SHOW, CMD_TOGGLE_TOP_MOST, WM_TRAYICON,
};
use crate::win_util::{
    from_wide, get_monitor_rect, get_tick_ms, get_time_sec, is_desktop_at_top_edge,
    is_fullscreen_or_maximized_on_monitor, is_left_mouse_down, open_file_location, shell_open,
    to_wide, trim_working_set,
};
use std::path::PathBuf;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos,
    GetWindowLongPtrW, KillTimer, LoadCursorW, MessageBoxW, PostQuitMessage, RegisterClassExW,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, HWND_NOTOPMOST,
    HWND_TOPMOST, IDC_ARROW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MSGFLT_ALLOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WM_CAPTURECHANGED, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
    WS_EX_ACCEPTFILES, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const TIMER_ANIM: usize = 1;
const TIMER_EDGE: usize = 2;
const HOTKEY_ID: i32 = 1;
const WM_COPYGLOBALDATA: u32 = 0x0049;
const WM_COPYDATA: u32 = 0x004A;

pub struct DockApp {
    hwnd: HWND,
    settings_hwnd: HWND,
    editor_hwnd: HWND,
    config_path: PathBuf,
    runtime: DockRuntime,
    surface: LayeredSurface,
    tray: Option<TrayIcon>,
    anim_timer_active: bool,
    window_suppressed: bool,
    hotkey_registered: bool,
}

impl DockApp {
    pub fn create(config_path: PathBuf, config: AppConfig) -> Result<Box<Self>, String> {
        let dpi_scale = unsafe { GetDpiForSystem() as f32 / 96.0 }.clamp(1.0, 3.0);
        let mon_rect = get_monitor_rect(config.dock.monitor);
        let always_on_top = config.dock.always_on_top;

        let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
        let class_name = to_wide("RustDockWndClass");
        let wnd_title = to_wide("RustDock");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        unsafe { RegisterClassExW(&wc) };

        let mut app = Box::new(Self {
            hwnd: ptr::null_mut(),
            settings_hwnd: ptr::null_mut(),
            editor_hwnd: ptr::null_mut(),
            config_path,
            runtime: DockRuntime::new(config, mon_rect, dpi_scale),
            surface: LayeredSurface::new(),
            tray: None,
            anim_timer_active: false,
            window_suppressed: false,
            hotkey_registered: false,
        });

        let layout = app.runtime.compute_layout();
        let ex_style = WS_EX_LAYERED
            | WS_EX_TOOLWINDOW
            | WS_EX_ACCEPTFILES
            | if always_on_top { WS_EX_TOPMOST } else { 0 };

        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                wnd_title.as_ptr(),
                WS_POPUP,
                layout.win_x,
                layout.win_y,
                layout.win_w,
                layout.win_h,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                app.as_mut() as *mut DockApp as *mut core::ffi::c_void,
            )
        };
        if hwnd.is_null() {
            return Err("创建分层窗口失败 (CreateWindowExW)".to_string());
        }
        app.hwnd = hwnd;

        unsafe {
            DragAcceptFiles(hwnd, 1);
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_DROPFILES, MSGFLT_ALLOW, ptr::null_mut());
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, ptr::null_mut());
            let _ = ChangeWindowMessageFilterEx(
                hwnd,
                WM_COPYGLOBALDATA,
                MSGFLT_ALLOW,
                ptr::null_mut(),
            );

            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetTimer(hwnd, TIMER_EDGE, 100, None);
        }

        app.sync_hotkey();

        let tray_icon = create_app_hicon(32);
        app.tray = Some(TrayIcon::add(hwnd, tray_icon, "RustDock"));

        app.redraw();
        if app.runtime.config.dock.auto_hide {
            trim_working_set();
            app.runtime.memory_trimmed = true;
        }
        Ok(app)
    }

    fn own_hwnds(&self) -> [HWND; 3] {
        [self.hwnd, self.settings_hwnd, self.editor_hwnd]
    }

    fn sync_hotkey(&mut self) {
        unsafe {
            if self.hotkey_registered {
                UnregisterHotKey(self.hwnd, HOTKEY_ID);
                self.hotkey_registered = false;
            }
            if self.runtime.config.dock.hotkey_enabled {
                if let Some((mods, vk)) = parse_hotkey(&self.runtime.config.dock.hotkey) {
                    if RegisterHotKey(self.hwnd, HOTKEY_ID, mods, vk) != 0 {
                        self.hotkey_registered = true;
                    }
                }
            }
        }
    }

    fn set_suppressed(&mut self, suppress: bool) {
        if suppress == self.window_suppressed {
            return;
        }
        self.window_suppressed = suppress;
        unsafe {
            ShowWindow(self.hwnd, if suppress { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
    }

    fn can_hover_wake_now(&self, cursor_x: i32) -> bool {
        let own = self.own_hwnds();
        if self.runtime.config.dock.pause_in_fullscreen
            && is_fullscreen_or_maximized_on_monitor(self.runtime.monitor_rect, &own)
        {
            return false;
        }
        if self.runtime.config.dock.desktop_only_hover {
            if is_left_mouse_down() {
                // Allow dragging files/shortcuts from Explorer to the top edge on non-fullscreen windows
                return true;
            }
            return is_desktop_at_top_edge(self.runtime.monitor_rect, cursor_x, &own);
        }
        true
    }

    fn redraw(&mut self) {
        let layout = self.runtime.compute_layout();
        render_dock(&mut self.surface, &self.runtime, &layout);
        self.surface
            .commit_to_window(self.hwnd, layout.win_x, layout.win_y, layout.slide_alpha);
    }

    fn ensure_anim_timer(&mut self) {
        if !self.anim_timer_active {
            unsafe { SetTimer(self.hwnd, TIMER_ANIM, 10, None) };
            self.runtime.last_tick_sec = get_time_sec();
            self.anim_timer_active = true;
        }
    }

    fn stop_anim_timer(&mut self) {
        if self.anim_timer_active {
            unsafe { KillTimer(self.hwnd, TIMER_ANIM) };
            self.anim_timer_active = false;
        }
    }

    fn apply_topmost(&self) {
        let insert_after = if self.runtime.config.dock.always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        unsafe {
            SetWindowPos(
                self.hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn save_config(&self) {
        let _ = self.runtime.config.save_to_path(&self.config_path);
    }

    fn sync_settings_ui(&self) {
        if !self.settings_hwnd.is_null() {
            settings_ui::sync_from_config(self.settings_hwnd, &self.runtime.config);
        }
    }

    fn handle_hotkey(&mut self) {
        if self.runtime.slide_progress > 0.3 {
            self.runtime.force_hide();
            self.ensure_anim_timer();
        } else {
            self.runtime.hotkey_pinned = true;
            self.set_suppressed(false);
            self.apply_topmost();
            self.runtime.show();
            self.ensure_anim_timer();
            self.redraw();
        }
    }

    fn handle_edge_timer(&mut self) {
        if self.runtime.menu_open
            || self.runtime.drag_state.is_some()
            || !self.editor_hwnd.is_null()
        {
            return;
        }
        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } == 0 {
            return;
        }
        let layout = self.runtime.compute_layout();
        let now = get_tick_ms();
        let own = self.own_hwnds();

        match self.runtime.hide_state {
            HideState::Hidden => {
                if !self.runtime.config.dock.auto_hide {
                    self.set_suppressed(false);
                    return;
                }
                let can_wake = self.can_hover_wake_now(pt.x);
                // Completely hide the layered window when another app is active/maximized
                // so the top trigger strip never steals clicks from browser tabs or titlebars.
                self.set_suppressed(!can_wake);
                if can_wake && self.runtime.is_cursor_in_trigger_zone(&layout, pt.x, pt.y) {
                    self.runtime.show();
                    self.ensure_anim_timer();
                }
            }
            HideState::Showing | HideState::Visible => {
                // Immediately tuck away if a fullscreen/maximized window takes over
                // (unless explicitly summoned via global hotkey or Settings is open).
                if !self.runtime.hotkey_pinned
                    && self.settings_hwnd.is_null()
                    && self.runtime.config.dock.auto_hide
                    && self.runtime.config.dock.pause_in_fullscreen
                    && is_fullscreen_or_maximized_on_monitor(self.runtime.monitor_rect, &own)
                {
                    self.runtime.force_hide();
                    self.ensure_anim_timer();
                    return;
                }

                if self.runtime.is_cursor_over_active_dock(&layout, pt.x, pt.y) {
                    // Once cursor enters a hotkey-summoned dock, hand back to normal auto-hide
                    self.runtime.hotkey_pinned = false;
                } else {
                    if self.runtime.hover_x.is_some() || self.runtime.hovered_index.is_some() {
                        self.runtime.update_hover(None, None);
                        self.ensure_anim_timer();
                    }
                    if self.runtime.config.dock.auto_hide
                        && self.settings_hwnd.is_null()
                        && !self.runtime.hotkey_pinned
                    {
                        self.runtime.start_hide_countdown(now);
                        self.ensure_anim_timer();
                    }
                }
            }
            HideState::Hiding { .. } => {
                if (self.runtime.is_cursor_over_active_dock(&layout, pt.x, pt.y)
                    || self.runtime.is_cursor_in_trigger_zone(&layout, pt.x, pt.y))
                    && self.can_hover_wake_now(pt.x)
                {
                    self.runtime.show();
                    self.ensure_anim_timer();
                }
            }
        }
    }

    fn handle_anim_timer(&mut self) {
        let now_sec = get_time_sec();
        let now_ms = get_tick_ms();
        let result = self.runtime.tick(now_sec, now_ms);
        if result.needs_redraw {
            self.redraw();
        }
        if result.just_settled_hidden {
            self.redraw();
            if !self.runtime.memory_trimmed {
                trim_working_set();
                self.runtime.memory_trimmed = true;
            }
        }
        if !result.keep_animating {
            self.stop_anim_timer();
        }
    }

    fn handle_drop_files(&mut self, hdrop: HDROP) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { DragQueryPoint(hdrop, &mut pt) };

        let count = unsafe { DragQueryFileW(hdrop, 0xFFFF_FFFF, ptr::null_mut(), 0) };
        let layout = self.runtime.compute_layout();
        let mut insert_at = self.runtime.insertion_index_for_x(&layout, pt.x as f32);
        let active_group = self.runtime.config.dock.active_group.clone();
        let mut added_any = false;

        for i in 0..count {
            let len = unsafe { DragQueryFileW(hdrop, i, ptr::null_mut(), 0) };
            if len == 0 {
                continue;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            unsafe { DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32) };
            let path_str = from_wide(&buf);
            let path = PathBuf::from(path_str);
            let mut item = item_from_dropped_path(&path);
            if !active_group.is_empty() {
                item.group = active_group.clone();
            }
            if self.runtime.insert_item(insert_at, item) {
                insert_at += 1;
                added_any = true;
            }
        }
        unsafe { DragFinish(hdrop) };

        if added_any {
            self.save_config();
            self.set_suppressed(false);
            self.runtime.show();
            self.ensure_anim_timer();
            self.redraw();
        }
    }

    fn handle_mouse_move(&mut self, local_x: f32, local_y: f32) {
        let layout = self.runtime.compute_layout();
        let should_remove = self.runtime.should_remove_at_y(&layout, local_y);
        let dpi_scale = self.runtime.dpi_scale;

        if let Some(drag) = self.runtime.drag_state.as_mut() {
            drag.curr_x = local_x;
            drag.curr_y = local_y;
            let dist = (local_x - drag.start_x).hypot(local_y - drag.start_y);
            if !drag.active
                && dist >= DRAG_START_THRESHOLD_PX
                && !self.runtime.config.dock.lock_items
            {
                drag.active = true;
            }
            if drag.active {
                let shelf_bottom = layout.shelf_y + layout.shelf_h + layout.y_offset;
                drag.will_remove = should_remove;

                if !drag.will_remove && local_y <= shelf_bottom + 20.0 * dpi_scale {
                    let from = drag.item_index;
                    let mut target = self.runtime.insertion_index_for_x(&layout, local_x);
                    if target > from {
                        target -= 1;
                    }
                    let target = target.min(self.runtime.config.items.len().saturating_sub(1));
                    if target != from
                        && self.runtime.config.items[from].group
                            == self.runtime.config.items[target].group
                    {
                        self.runtime.move_item(from, target);
                        if let Some(d) = self.runtime.drag_state.as_mut() {
                            d.item_index = target;
                        }
                    }
                }
                self.redraw();
                return;
            }
        }

        if matches!(
            self.runtime.hide_state,
            HideState::Hidden | HideState::Hiding { .. }
        ) {
            let screen_x = layout.win_x + local_x as i32;
            if !self.can_hover_wake_now(screen_x) {
                return;
            }
            self.runtime.show();
        }

        self.runtime.update_hover(Some(local_x), Some(local_y));
        self.ensure_anim_timer();
    }

    fn handle_lbutton_down(&mut self, local_x: f32, local_y: f32) {
        let layout = self.runtime.compute_layout();
        if let Some(group_name) = self.runtime.hit_test_group_tab(&layout, local_x, local_y) {
            self.runtime.set_active_group(&group_name);
            self.save_config();
            self.sync_settings_ui();
            self.redraw();
            return;
        }
        if let Some(idx) = self.runtime.hit_test_slot(&layout, local_x, local_y) {
            self.runtime.drag_state = Some(DragState {
                item_index: idx,
                start_x: local_x,
                start_y: local_y,
                curr_x: local_x,
                curr_y: local_y,
                active: false,
                will_remove: false,
            });
            unsafe { SetCapture(self.hwnd) };
        }
    }

    fn finish_lbutton_up(&mut self, drag: Option<DragState>, local_x: f32, local_y: f32) {
        let Some(drag) = drag else {
            return;
        };

        let layout = self.runtime.compute_layout();
        let dist = (local_x - drag.start_x).hypot(local_y - drag.start_y);
        let is_drag = drag.active
            || (!self.runtime.config.dock.lock_items && dist >= DRAG_START_THRESHOLD_PX);

        if is_drag {
            let should_remove =
                drag.will_remove || self.runtime.should_remove_at_y(&layout, local_y);
            if should_remove && !self.runtime.config.dock.lock_items {
                self.runtime.remove_item(drag.item_index);
            }
            self.save_config();
            self.ensure_anim_timer();
            self.redraw();
            return;
        }

        if let Some(item) = self.runtime.config.items.get(drag.item_index) {
            if item.kind == ItemKind::App {
                let target = item.target.clone();
                let args = item.args.clone();
                let working_dir = item.working_dir.clone();
                self.runtime.hotkey_pinned = false;
                self.runtime.trigger_bounce(drag.item_index);
                self.ensure_anim_timer();
                shell_open(&target, &args, &working_dir);
            }
        }
    }

    fn open_settings(&mut self) {
        self.set_suppressed(false);
        self.runtime.show();
        self.ensure_anim_timer();
        self.settings_hwnd = settings_ui::open_or_focus(
            self.settings_hwnd,
            self.hwnd,
            &self.runtime.config,
            self.runtime.dpi_scale,
        );
    }

    fn open_item_editor(&mut self, idx: usize) {
        let Some(item) = self.runtime.config.items.get(idx).cloned() else {
            return;
        };
        let groups = self.runtime.config.all_groups();
        self.editor_hwnd = item_editor::open(
            self.editor_hwnd,
            self.hwnd,
            idx,
            &item,
            &groups,
            self.runtime.dpi_scale,
        );
    }

    fn do_export_config(&mut self) {
        let owner = if !self.settings_hwnd.is_null() {
            self.settings_hwnd
        } else {
            self.hwnd
        };
        if let Some(dest) = pick_export_path(owner) {
            match self.runtime.config.export_to_path(&dest) {
                Ok(()) => {
                    let msg = format!("配置文件已导出至：\n{}", dest.display());
                    show_message(owner, "RustDock 导出成功", &msg, false);
                }
                Err(err) => show_message(owner, "RustDock 导出失败", &err, true),
            }
        }
    }

    fn do_import_config(&mut self) {
        let owner = if !self.settings_hwnd.is_null() {
            self.settings_hwnd
        } else {
            self.hwnd
        };
        if let Some(src) = pick_import_path(owner) {
            match AppConfig::import_from_path(&src) {
                Ok(cfg) => {
                    let mon_rect = get_monitor_rect(cfg.dock.monitor);
                    self.runtime.apply_config(cfg, mon_rect, true);
                    self.apply_topmost();
                    self.sync_hotkey();
                    self.save_config();
                    self.sync_settings_ui();
                    self.set_suppressed(false);
                    self.runtime.show();
                    self.ensure_anim_timer();
                    self.redraw();
                }
                Err(err) => show_message(owner, "RustDock 导入失败", &err, true),
            }
        }
    }

    fn handle_context_menu(&mut self, clicked_item: Option<usize>) {
        self.runtime.menu_open = true;
        let is_visible = self.runtime.slide_progress > 0.2;
        let is_app = clicked_item
            .and_then(|idx| self.runtime.config.items.get(idx))
            .is_some_and(|i| i.kind == ItemKind::App);
        let groups = self.runtime.config.all_groups();
        let item_group = clicked_item
            .and_then(|idx| self.runtime.config.items.get(idx))
            .map(|i| i.group.clone())
            .unwrap_or_default();

        let cmd = show_context_menu(
            self.hwnd,
            &self.runtime.config.dock,
            is_visible,
            is_app,
            &groups,
            &item_group,
        );
        self.runtime.menu_open = false;

        if (CMD_GROUP_SWITCH_BASE..CMD_ITEM_GROUP_BASE).contains(&cmd) {
            let offset = (cmd - CMD_GROUP_SWITCH_BASE) as usize;
            let next_group = if offset == 0 {
                String::new()
            } else {
                groups.get(offset - 1).cloned().unwrap_or_default()
            };
            self.runtime.set_active_group(&next_group);
            self.save_config();
            self.sync_settings_ui();
            self.redraw();
            return;
        }

        if (CMD_ITEM_GROUP_BASE..CMD_ITEM_GROUP_BASE + 100).contains(&cmd) {
            if let Some(idx) = clicked_item {
                let offset = (cmd - CMD_ITEM_GROUP_BASE) as usize;
                let target_group = if offset == 0 {
                    String::new()
                } else {
                    groups.get(offset - 1).cloned().unwrap_or_default()
                };
                if let Some(item) = self.runtime.config.items.get_mut(idx) {
                    item.group = target_group;
                    self.save_config();
                    self.sync_settings_ui();
                    self.redraw();
                }
            }
            return;
        }

        match cmd {
            CMD_ITEM_OPEN => {
                if let Some(idx) = clicked_item {
                    if let Some(item) = self.runtime.config.items.get(idx) {
                        let target = item.target.clone();
                        let args = item.args.clone();
                        let working_dir = item.working_dir.clone();
                        self.runtime.hotkey_pinned = false;
                        self.runtime.trigger_bounce(idx);
                        self.ensure_anim_timer();
                        shell_open(&target, &args, &working_dir);
                    }
                }
            }
            CMD_ITEM_EDIT => {
                if let Some(idx) = clicked_item {
                    self.open_item_editor(idx);
                }
            }
            CMD_ITEM_LOCATION => {
                if let Some(idx) = clicked_item {
                    if let Some(item) = self.runtime.config.items.get(idx) {
                        open_file_location(&item.target);
                    }
                }
            }
            CMD_ITEM_REMOVE => {
                if let Some(idx) = clicked_item {
                    self.runtime.remove_item(idx);
                    self.save_config();
                    self.redraw();
                }
            }
            CMD_OPEN_SETTINGS => self.open_settings(),
            CMD_TOGGLE_SHOW => {
                if self.runtime.slide_progress > 0.2 {
                    self.runtime.force_hide();
                } else {
                    self.runtime.hotkey_pinned = true;
                    self.set_suppressed(false);
                    self.runtime.show();
                }
                self.ensure_anim_timer();
            }
            CMD_TOGGLE_AUTO_HIDE => {
                let next = !self.runtime.config.dock.auto_hide;
                self.runtime.config.dock.auto_hide = next;
                if !next {
                    self.set_suppressed(false);
                    self.runtime.show();
                }
                self.save_config();
                self.sync_settings_ui();
                self.ensure_anim_timer();
            }
            CMD_TOGGLE_DESKTOP_ONLY => {
                self.runtime.config.dock.desktop_only_hover =
                    !self.runtime.config.dock.desktop_only_hover;
                self.save_config();
                self.sync_settings_ui();
            }
            CMD_TOGGLE_TOP_MOST => {
                self.runtime.config.dock.always_on_top = !self.runtime.config.dock.always_on_top;
                self.apply_topmost();
                self.save_config();
                self.sync_settings_ui();
            }
            CMD_TOGGLE_LOCK => {
                self.runtime.config.dock.lock_items = !self.runtime.config.dock.lock_items;
                self.save_config();
                self.sync_settings_ui();
            }
            CMD_TOGGLE_AUTOSTART => {
                let target = !is_autostart_enabled();
                if let Err(err) = set_autostart(target) {
                    show_message(self.hwnd, "RustDock", &err, true);
                }
                self.sync_settings_ui();
            }
            CMD_ADD_SEPARATOR => {
                let insert_at = clicked_item
                    .map(|i| i + 1)
                    .unwrap_or(self.runtime.config.items.len());
                let mut sep = DockItem::separator();
                sep.group = self.runtime.config.dock.active_group.clone();
                self.runtime.insert_item(insert_at, sep);
                self.save_config();
                self.redraw();
            }
            CMD_EXPORT_CONFIG => self.do_export_config(),
            CMD_IMPORT_CONFIG => self.do_import_config(),
            CMD_OPEN_CONFIG => {
                if !self.config_path.exists() {
                    self.save_config();
                }
                let path_str = self.config_path.to_string_lossy().to_string();
                shell_open(&path_str, "", "");
            }
            CMD_RELOAD_CONFIG => match AppConfig::load_from_path(&self.config_path) {
                Ok(cfg) => {
                    let mon_rect = get_monitor_rect(cfg.dock.monitor);
                    self.runtime.apply_config(cfg, mon_rect, true);
                    self.apply_topmost();
                    self.sync_hotkey();
                    self.sync_settings_ui();
                    self.redraw();
                }
                Err(err) => show_message(self.hwnd, "RustDock 重载失败", &err, true),
            },
            CMD_EXIT => {
                unsafe { DestroyWindow(self.hwnd) };
            }
            _ => {}
        }
    }

    fn refresh_monitor_and_dpi(&mut self) {
        let dpi_scale = unsafe { GetDpiForSystem() as f32 / 96.0 }.clamp(1.0, 3.0);
        self.runtime.dpi_scale = dpi_scale;
        self.runtime.monitor_rect = get_monitor_rect(self.runtime.config.dock.monitor);
        self.runtime.reload_all_icons();
        self.redraw();
    }
}

fn show_message(hwnd: HWND, title: &str, text: &str, is_error: bool) {
    let t = to_wide(title);
    let m = to_wide(text);
    let flags = MB_OK | if is_error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), flags) };
}

#[inline]
fn signed_loword(lp: LPARAM) -> f32 {
    (lp & 0xFFFF) as i16 as f32
}

#[inline]
fn signed_hiword(lp: LPARAM) -> f32 {
    ((lp >> 16) & 0xFFFF) as i16 as f32
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DockApp;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    // Handle WM_LBUTTONUP before borrowing `&mut DockApp` because `ReleaseCapture()`
    // synchronously dispatches `WM_CAPTURECHANGED` on the same thread. Taking `drag_state`
    // first ensures it is not wiped out before removal runs and avoids aliasing UB.
    if msg == WM_LBUTTONUP {
        let lx = signed_loword(lparam);
        let ly = signed_hiword(lparam);
        let drag = (*ptr).runtime.drag_state.take();
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
        (*ptr).finish_lbutton_up(drag, lx, ly);
        return 0;
    }

    let app = &mut *ptr;

    match msg {
        WM_TIMER => {
            if wparam == TIMER_EDGE {
                app.handle_edge_timer();
            } else if wparam == TIMER_ANIM {
                app.handle_anim_timer();
            }
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                app.handle_hotkey();
            }
            0
        }
        WM_DROPFILES => {
            app.handle_drop_files(wparam as HDROP);
            0
        }
        WM_MOUSEMOVE => {
            app.handle_mouse_move(signed_loword(lparam), signed_hiword(lparam));
            0
        }
        WM_LBUTTONDOWN => {
            app.handle_lbutton_down(signed_loword(lparam), signed_hiword(lparam));
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16;
            let step = if delta > 0 { -1 } else { 1 };
            if app.runtime.cycle_group(step) {
                app.save_config();
                app.sync_settings_ui();
                app.redraw();
            }
            0
        }
        WM_CAPTURECHANGED => {
            if app.runtime.drag_state.take().is_some() {
                app.redraw();
            }
            0
        }
        WM_RBUTTONUP => {
            let layout = app.runtime.compute_layout();
            let clicked = app
                .runtime
                .hit_test_slot(&layout, signed_loword(lparam), signed_hiword(lparam));
            app.handle_context_menu(clicked);
            0
        }
        WM_SETTINGS_APPLY => {
            if lparam != 0 {
                let cfg = (*(lparam as *const AppConfig)).clone();
                let reload_and_save = wparam != 0;
                let mon_rect = get_monitor_rect(cfg.dock.monitor);
                app.runtime.apply_config(cfg, mon_rect, reload_and_save);
                app.apply_topmost();
                app.sync_hotkey();
                app.set_suppressed(false);
                app.runtime.show();
                app.ensure_anim_timer();
                app.redraw();
                if reload_and_save {
                    app.save_config();
                }
            }
            0
        }
        WM_SETTINGS_ACTION => {
            match wparam {
                ACTION_EXPORT => app.do_export_config(),
                ACTION_IMPORT => app.do_import_config(),
                ACTION_RESET => {
                    let mut reset = AppConfig::default_starter();
                    reset.items = app.runtime.config.items.clone();
                    reset.dock.groups = app.runtime.config.dock.groups.clone();
                    let mon_rect = get_monitor_rect(reset.dock.monitor);
                    app.runtime.apply_config(reset, mon_rect, true);
                    app.apply_topmost();
                    app.sync_hotkey();
                    app.save_config();
                    app.sync_settings_ui();
                    app.set_suppressed(false);
                    app.runtime.show();
                    app.ensure_anim_timer();
                    app.redraw();
                }
                _ => {}
            }
            0
        }
        WM_SETTINGS_CLOSED => {
            app.settings_hwnd = ptr::null_mut();
            app.save_config();
            0
        }
        WM_ITEM_EDITED => {
            if lparam != 0 {
                let payload = &*(lparam as *const EditedItemPayload);
                if payload.index < app.runtime.config.items.len() {
                    let new_group = payload.item.group.trim().to_string();
                    app.runtime.config.items[payload.index] = payload.item.clone();
                    if !new_group.is_empty() {
                        app.runtime.config.ensure_group(&new_group);
                    }
                    app.runtime.reload_item_icon(payload.index);
                    app.save_config();
                    app.sync_settings_ui();
                    app.redraw();
                }
            }
            0
        }
        WM_ITEM_EDITOR_CLOSED => {
            app.editor_hwnd = ptr::null_mut();
            0
        }
        WM_TRAYICON => {
            let event = (lparam & 0xFFFF) as u32;
            match event {
                windows_sys::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP => {
                    app.handle_context_menu(None);
                }
                windows_sys::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP => {
                    app.handle_hotkey();
                }
                _ => {}
            }
            0
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            app.refresh_monitor_and_dpi();
            0
        }
        WM_DESTROY => {
            if app.hotkey_registered {
                UnregisterHotKey(hwnd, HOTKEY_ID);
                app.hotkey_registered = false;
            }
            if !app.editor_hwnd.is_null() {
                DestroyWindow(app.editor_hwnd);
                app.editor_hwnd = ptr::null_mut();
            }
            if !app.settings_hwnd.is_null() {
                DestroyWindow(app.settings_hwnd);
                app.settings_hwnd = ptr::null_mut();
            }
            KillTimer(hwnd, TIMER_ANIM);
            KillTimer(hwnd, TIMER_EDGE);
            app.tray.take();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
