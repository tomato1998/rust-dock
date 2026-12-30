use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::AppConfig;
use crate::win_util::to_wide;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetStockObject, SetBkMode, COLOR_WINDOW, DEFAULT_CHARSET,
    DEFAULT_GUI_FONT, HBRUSH, HFONT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics,
    GetWindowLongPtrW, LoadCursorW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, GWLP_USERDATA, IDC_ARROW, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_HSCROLL, WM_NCCREATE, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

pub const WM_SETTINGS_APPLY: u32 = WM_APP + 2;
pub const WM_SETTINGS_CLOSED: u32 = WM_APP + 3;
pub const WM_SETTINGS_ACTION: u32 = WM_APP + 4;

pub const ACTION_EXPORT: usize = 1;
pub const ACTION_IMPORT: usize = 2;
pub const ACTION_RESET: usize = 3;

const WM_SETTINGS_SYNC: u32 = WM_APP + 5;

const TBM_GETPOS: u32 = 0x0400;
const TBM_SETPOS: u32 = 0x0405;
const TBM_SETRANGEMIN: u32 = 0x0407;
const TBM_SETRANGEMAX: u32 = 0x0408;
const TBM_SETPAGESIZE: u32 = 0x0415;
const TB_THUMBPOSITION: u32 = 4;
const TB_THUMBTRACK: u32 = 5;
const TB_ENDTRACK: u32 = 8;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_UNCHECKED: usize = 0;
const BST_CHECKED: usize = 1;

const BS_AUTOCHECKBOX: u32 = 0x0003;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_GROUPBOX: u32 = 0x0007;
const SS_RIGHT: u32 = 0x0002;
const TBS_NOTICKS: u32 = 0x0010;

// Control IDs
const ID_SLIDER_ICON_SIZE: i32 = 301;
const ID_CHK_HOVER_ZOOM: i32 = 302;
const ID_SLIDER_HOVER_SCALE: i32 = 303;
const ID_SLIDER_SPACING: i32 = 304;
const ID_SLIDER_ANIM_MS: i32 = 305;
const ID_SLIDER_HIDE_DELAY: i32 = 306;
const ID_CHK_SHOW_BG: i32 = 307;
const ID_CHK_SHOW_BORDER: i32 = 308;
const ID_SLIDER_OPACITY: i32 = 309;
const ID_CHK_SHOW_LABELS: i32 = 310;
const ID_CHK_SHOW_HINT: i32 = 311;
const ID_CHK_AUTO_HIDE: i32 = 312;
const ID_CHK_TOP_MOST: i32 = 313;
const ID_CHK_FULLSCREEN: i32 = 314;
const ID_CHK_LOCK_ITEMS: i32 = 315;
const ID_CHK_AUTOSTART: i32 = 316;
const ID_BTN_EXPORT: i32 = 320;
const ID_BTN_IMPORT: i32 = 321;
const ID_BTN_RESET: i32 = 322;
const ID_BTN_OK: i32 = 323;

struct SettingsState {
    dock_hwnd: HWND,
    config: AppConfig,
    font: HFONT,
    owns_font: bool,
    syncing: bool,

    slider_icon_size: HWND,
    lbl_icon_size: HWND,
    chk_hover_zoom: HWND,
    slider_hover_scale: HWND,
    lbl_hover_scale: HWND,
    slider_spacing: HWND,
    lbl_spacing: HWND,
    slider_anim_ms: HWND,
    lbl_anim_ms: HWND,
    slider_hide_delay: HWND,
    lbl_hide_delay: HWND,

    chk_show_bg: HWND,
    chk_show_border: HWND,
    slider_opacity: HWND,
    lbl_opacity: HWND,

    chk_show_labels: HWND,
    chk_show_hint: HWND,
    chk_auto_hide: HWND,
    chk_top_most: HWND,
    chk_fullscreen: HWND,
    chk_lock_items: HWND,
    chk_autostart: HWND,
}

impl SettingsState {
    fn emit_apply(&self, reload_and_save: bool) {
        if self.syncing || self.dock_hwnd.is_null() {
            return;
        }
        unsafe {
            SendMessageW(
                self.dock_hwnd,
                WM_SETTINGS_APPLY,
                usize::from(reload_and_save),
                &self.config as *const AppConfig as LPARAM,
            );
        }
    }

    fn update_enabled_states(&self) {
        let zoom_on = self.config.appearance.hover_zoom_enabled;
        let bg_on = self.config.appearance.show_background;
        unsafe {
            EnableWindow(self.slider_hover_scale, i32::from(zoom_on));
            EnableWindow(self.lbl_hover_scale, i32::from(zoom_on));
            EnableWindow(self.chk_show_border, i32::from(bg_on));
            EnableWindow(self.slider_opacity, i32::from(bg_on));
            EnableWindow(self.lbl_opacity, i32::from(bg_on));
        }
    }

    fn update_labels(&self) {
        set_text(self.lbl_icon_size, &format!("{} px", self.config.appearance.icon_size));
        set_text(
            self.lbl_hover_scale,
            &format!("{:.2}x", self.config.appearance.hover_scale),
        );
        set_text(
            self.lbl_spacing,
            &format!("{} px", self.config.appearance.icon_spacing),
        );
        set_text(self.lbl_anim_ms, &format!("{} ms", self.config.dock.anim_ms));
        set_text(
            self.lbl_hide_delay,
            &format!("{} ms", self.config.dock.hide_delay_ms),
        );
        set_text(self.lbl_opacity, &format!("{}", self.config.appearance.opacity));
    }

    fn sync_controls(&mut self) {
        self.syncing = true;
        unsafe {
            SendMessageW(
                self.slider_icon_size,
                TBM_SETPOS,
                1,
                self.config.appearance.icon_size as LPARAM,
            );
            set_check(self.chk_hover_zoom, self.config.appearance.hover_zoom_enabled);
            SendMessageW(
                self.slider_hover_scale,
                TBM_SETPOS,
                1,
                (self.config.appearance.hover_scale * 100.0).round() as LPARAM,
            );
            SendMessageW(
                self.slider_spacing,
                TBM_SETPOS,
                1,
                self.config.appearance.icon_spacing as LPARAM,
            );
            SendMessageW(
                self.slider_anim_ms,
                TBM_SETPOS,
                1,
                self.config.dock.anim_ms as LPARAM,
            );
            SendMessageW(
                self.slider_hide_delay,
                TBM_SETPOS,
                1,
                self.config.dock.hide_delay_ms as LPARAM,
            );
            set_check(self.chk_show_bg, self.config.appearance.show_background);
            set_check(self.chk_show_border, self.config.appearance.show_border);
            SendMessageW(
                self.slider_opacity,
                TBM_SETPOS,
                1,
                self.config.appearance.opacity as LPARAM,
            );
            set_check(self.chk_show_labels, self.config.appearance.show_labels);
            set_check(self.chk_show_hint, self.config.appearance.show_hide_hint);
            set_check(self.chk_auto_hide, self.config.dock.auto_hide);
            set_check(self.chk_top_most, self.config.dock.always_on_top);
            set_check(self.chk_fullscreen, self.config.dock.pause_in_fullscreen);
            set_check(self.chk_lock_items, self.config.dock.lock_items);
            set_check(self.chk_autostart, is_autostart_enabled());
        }
        self.update_labels();
        self.update_enabled_states();
        self.syncing = false;
    }

    fn read_slider(&mut self, slider: HWND, final_change: bool) {
        let pos = unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) } as i32;
        let mut need_icon_reload = false;
        if slider == self.slider_icon_size {
            let prev = self.config.appearance.icon_size;
            self.config.appearance.icon_size = pos.clamp(24, 96);
            if (prev <= 48) != (self.config.appearance.icon_size <= 48) || final_change {
                need_icon_reload = true;
            }
        } else if slider == self.slider_hover_scale {
            self.config.appearance.hover_scale = (pos.clamp(100, 220) as f32) / 100.0;
            if final_change {
                need_icon_reload = true;
            }
        } else if slider == self.slider_spacing {
            self.config.appearance.icon_spacing = pos.clamp(2, 32);
        } else if slider == self.slider_anim_ms {
            self.config.dock.anim_ms = pos.clamp(80, 450) as u32;
        } else if slider == self.slider_hide_delay {
            self.config.dock.hide_delay_ms = pos.clamp(100, 1500) as u32;
        } else if slider == self.slider_opacity {
            self.config.appearance.opacity = pos.clamp(0, 255) as u8;
        }
        self.update_labels();
        self.emit_apply(final_change || need_icon_reload);
    }

    fn handle_command(&mut self, id: i32, hwnd: HWND) {
        if self.syncing {
            return;
        }
        match id {
            ID_CHK_HOVER_ZOOM => {
                self.config.appearance.hover_zoom_enabled = get_check(self.chk_hover_zoom);
                self.update_enabled_states();
                self.emit_apply(true);
            }
            ID_CHK_SHOW_BG => {
                self.config.appearance.show_background = get_check(self.chk_show_bg);
                self.update_enabled_states();
                self.emit_apply(true);
            }
            ID_CHK_SHOW_BORDER => {
                self.config.appearance.show_border = get_check(self.chk_show_border);
                self.emit_apply(true);
            }
            ID_CHK_SHOW_LABELS => {
                self.config.appearance.show_labels = get_check(self.chk_show_labels);
                self.emit_apply(true);
            }
            ID_CHK_SHOW_HINT => {
                self.config.appearance.show_hide_hint = get_check(self.chk_show_hint);
                self.emit_apply(true);
            }
            ID_CHK_AUTO_HIDE => {
                self.config.dock.auto_hide = get_check(self.chk_auto_hide);
                self.emit_apply(true);
            }
            ID_CHK_TOP_MOST => {
                self.config.dock.always_on_top = get_check(self.chk_top_most);
                self.emit_apply(true);
            }
            ID_CHK_FULLSCREEN => {
                self.config.dock.pause_in_fullscreen = get_check(self.chk_fullscreen);
                self.emit_apply(true);
            }
            ID_CHK_LOCK_ITEMS => {
                self.config.dock.lock_items = get_check(self.chk_lock_items);
                self.emit_apply(true);
            }
            ID_CHK_AUTOSTART => {
                let target = get_check(self.chk_autostart);
                if set_autostart(target).is_err() {
                    unsafe { set_check(self.chk_autostart, is_autostart_enabled()) };
                }
            }
            ID_BTN_EXPORT => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_EXPORT, 0);
            },
            ID_BTN_IMPORT => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_IMPORT, 0);
            },
            ID_BTN_RESET => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_RESET, 0);
            },
            ID_BTN_OK => {
                self.emit_apply(true);
                unsafe { DestroyWindow(hwnd) };
            }
            _ => {}
        }
    }
}

pub fn open_or_focus(
    existing: HWND,
    dock_hwnd: HWND,
    config: &AppConfig,
    dpi_scale: f32,
) -> HWND {
    if !existing.is_null() {
        sync_from_config(existing, config);
        unsafe {
            ShowWindow(existing, SW_SHOW);
            SetForegroundWindow(existing);
        }
        return existing;
    }

    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("RustDockSettingsClass");
        let title = to_wide("RustDock 设置");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(settings_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let s = dpi_scale.clamp(1.0, 2.5);
        let px = |v: i32| -> i32 { (v as f32 * s).round() as i32 };

        let win_w = px(444);
        let win_h = px(548);
        let scr_w = GetSystemMetrics(SM_CXSCREEN).max(win_w);
        let scr_h = GetSystemMetrics(SM_CYSCREEN).max(win_h);
        let win_x = (scr_w - win_w) / 2;
        let win_y = (scr_h - win_h) / 2;

        let font_name = to_wide("Microsoft YaHei UI");
        let created_font = CreateFontW(
            -px(13),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            0,
            0,
            font_name.as_ptr(),
        );
        let (font, owns_font) = if !created_font.is_null() {
            (created_font, true)
        } else {
            (GetStockObject(DEFAULT_GUI_FONT) as HFONT, false)
        };

        let mut state = Box::new(SettingsState {
            dock_hwnd,
            config: config.clone(),
            font,
            owns_font,
            syncing: true,
            slider_icon_size: ptr::null_mut(),
            lbl_icon_size: ptr::null_mut(),
            chk_hover_zoom: ptr::null_mut(),
            slider_hover_scale: ptr::null_mut(),
            lbl_hover_scale: ptr::null_mut(),
            slider_spacing: ptr::null_mut(),
            lbl_spacing: ptr::null_mut(),
            slider_anim_ms: ptr::null_mut(),
            lbl_anim_ms: ptr::null_mut(),
            slider_hide_delay: ptr::null_mut(),
            lbl_hide_delay: ptr::null_mut(),
            chk_show_bg: ptr::null_mut(),
            chk_show_border: ptr::null_mut(),
            slider_opacity: ptr::null_mut(),
            lbl_opacity: ptr::null_mut(),
            chk_show_labels: ptr::null_mut(),
            chk_show_hint: ptr::null_mut(),
            chk_auto_hide: ptr::null_mut(),
            chk_top_most: ptr::null_mut(),
            chk_fullscreen: ptr::null_mut(),
            chk_lock_items: ptr::null_mut(),
            chk_autostart: ptr::null_mut(),
        });

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            win_x,
            win_y,
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            state.as_mut() as *mut SettingsState as *mut core::ffi::c_void,
        );
        if hwnd.is_null() {
            if owns_font {
                DeleteObject(font);
            }
            return ptr::null_mut();
        }

        // Build layout
        let mut y = 14;
        // Group 1: 图标与动画
        create_group(hwnd, "图标与动画", px(16), px(y), px(398), px(198), font);
        y += 24;

        let (sl, lb) = create_slider_row(hwnd, "图标大小", px(30), px(y), px, font, ID_SLIDER_ICON_SIZE, 24, 96, 8);
        state.slider_icon_size = sl;
        state.lbl_icon_size = lb;
        y += 32;

        state.chk_hover_zoom = create_checkbox(hwnd, "启用鼠标滑动放大", px(30), px(y), px(220), px(22), font, ID_CHK_HOVER_ZOOM);
        y += 26;

        let (sl, lb) = create_slider_row(hwnd, "放大倍数", px(30), px(y), px, font, ID_SLIDER_HOVER_SCALE, 100, 220, 10);
        state.slider_hover_scale = sl;
        state.lbl_hover_scale = lb;
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "图标间距", px(30), px(y), px, font, ID_SLIDER_SPACING, 2, 32, 4);
        state.slider_spacing = sl;
        state.lbl_spacing = lb;
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "动画时长", px(30), px(y), px, font, ID_SLIDER_ANIM_MS, 80, 450, 40);
        state.slider_anim_ms = sl;
        state.lbl_anim_ms = lb;
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "隐藏延迟", px(30), px(y), px, font, ID_SLIDER_HIDE_DELAY, 100, 1500, 100);
        state.slider_hide_delay = sl;
        state.lbl_hide_delay = lb;

        // Group 2: 外观样式
        y = 224;
        create_group(hwnd, "外观样式", px(16), px(y), px(398), px(92), font);
        y += 24;

        state.chk_show_bg = create_checkbox(hwnd, "显示底栏背景", px(30), px(y), px(140), px(22), font, ID_CHK_SHOW_BG);
        state.chk_show_border = create_checkbox(hwnd, "显示底栏边框", px(180), px(y), px(140), px(22), font, ID_CHK_SHOW_BORDER);
        y += 28;

        let (sl, lb) = create_slider_row(hwnd, "背景透明度", px(30), px(y), px, font, ID_SLIDER_OPACITY, 0, 255, 25);
        state.slider_opacity = sl;
        state.lbl_opacity = lb;

        // Group 3: 行为与启动
        y = 328;
        create_group(hwnd, "行为与启动", px(16), px(y), px(398), px(124), font);
        y += 24;

        state.chk_show_labels = create_checkbox(hwnd, "显示图标名称标签", px(30), px(y), px(170), px(22), font, ID_CHK_SHOW_LABELS);
        state.chk_show_hint = create_checkbox(hwnd, "隐藏时显示微光条", px(214), px(y), px(170), px(22), font, ID_CHK_SHOW_HINT);
        y += 28;

        state.chk_auto_hide = create_checkbox(hwnd, "顶部自动隐藏", px(30), px(y), px(170), px(22), font, ID_CHK_AUTO_HIDE);
        state.chk_top_most = create_checkbox(hwnd, "窗口置顶", px(214), px(y), px(170), px(22), font, ID_CHK_TOP_MOST);
        y += 28;

        state.chk_fullscreen = create_checkbox(hwnd, "全屏游戏/视频避让", px(30), px(y), px(170), px(22), font, ID_CHK_FULLSCREEN);
        state.chk_lock_items = create_checkbox(hwnd, "锁定图标防拖拽", px(214), px(y), px(170), px(22), font, ID_CHK_LOCK_ITEMS);
        y += 28;

        state.chk_autostart = create_checkbox(hwnd, "开机自动启动", px(30), px(y), px(170), px(22), font, ID_CHK_AUTOSTART);

        // Bottom buttons
        let by = px(466);
        create_button(hwnd, "导出配置...", px(16), by, px(90), px(30), font, ID_BTN_EXPORT, false);
        create_button(hwnd, "导入配置...", px(114), by, px(90), px(30), font, ID_BTN_IMPORT, false);
        create_button(hwnd, "恢复默认", px(212), by, px(84), px(30), font, ID_BTN_RESET, false);
        create_button(hwnd, "确定", px(324), by, px(90), px(30), font, ID_BTN_OK, true);

        state.sync_controls();

        // Keep heap allocation owned by window user data; freed in WM_DESTROY
        let _ = Box::into_raw(state);

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        hwnd
    }
}

pub fn sync_from_config(hwnd: HWND, config: &AppConfig) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETTINGS_SYNC,
            0,
            config as *const AppConfig as LPARAM,
        );
    }
}

unsafe fn create_group(
    parent: HWND,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
) -> HWND {
    let cls = to_wide("BUTTON");
    let txt = to_wide(text);
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | BS_GROUPBOX,
        x,
        y,
        w,
        h,
        parent,
        ptr::null_mut(),
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
    ctrl
}

#[allow(clippy::too_many_arguments)]
unsafe fn create_slider_row(
    parent: HWND,
    label: &str,
    x: i32,
    y: i32,
    px: impl Fn(i32) -> i32,
    font: HFONT,
    id: i32,
    min: i32,
    max: i32,
    page: i32,
) -> (HWND, HWND) {
    let static_cls = to_wide("STATIC");
    let lbl_txt = to_wide(label);
    let lbl = CreateWindowExW(
        0,
        static_cls.as_ptr(),
        lbl_txt.as_ptr(),
        WS_CHILD | WS_VISIBLE,
        x,
        y + px(3),
        px(78),
        px(20),
        parent,
        ptr::null_mut(),
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(lbl, WM_SETFONT, font as WPARAM, 1);

    let tb_cls = to_wide("msctls_trackbar32");
    let slider = CreateWindowExW(
        0,
        tb_cls.as_ptr(),
        ptr::null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_NOTICKS,
        x + px(80),
        y,
        px(222),
        px(24),
        parent,
        id as isize as _,
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(slider, TBM_SETRANGEMIN, 0, min as LPARAM);
    SendMessageW(slider, TBM_SETRANGEMAX, 1, max as LPARAM);
    SendMessageW(slider, TBM_SETPAGESIZE, 0, page as LPARAM);

    let val_txt = to_wide("");
    let val_lbl = CreateWindowExW(
        0,
        static_cls.as_ptr(),
        val_txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_RIGHT,
        x + px(306),
        y + px(3),
        px(62),
        px(20),
        parent,
        ptr::null_mut(),
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(val_lbl, WM_SETFONT, font as WPARAM, 1);

    (slider, val_lbl)
}

#[allow(clippy::too_many_arguments)]
unsafe fn create_checkbox(
    parent: HWND,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    id: i32,
) -> HWND {
    let cls = to_wide("BUTTON");
    let txt = to_wide(text);
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
        x,
        y,
        w,
        h,
        parent,
        id as isize as _,
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
    ctrl
}

#[allow(clippy::too_many_arguments)]
unsafe fn create_button(
    parent: HWND,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    id: i32,
    is_default: bool,
) -> HWND {
    let cls = to_wide("BUTTON");
    let txt = to_wide(text);
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | if is_default { BS_DEFPUSHBUTTON } else { 0 };
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        style,
        x,
        y,
        w,
        h,
        parent,
        id as isize as _,
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
    ctrl
}

fn set_text(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    unsafe { SetWindowTextW(hwnd, w.as_ptr()) };
}

unsafe fn set_check(hwnd: HWND, checked: bool) {
    SendMessageW(
        hwnd,
        BM_SETCHECK,
        if checked { BST_CHECKED } else { BST_UNCHECKED },
        0,
    );
}

fn get_check(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) as usize == BST_CHECKED }
}

unsafe extern "system" fn settings_wnd_proc(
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

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            SetBkMode(wparam as _, TRANSPARENT as i32);
            (COLOR_WINDOW + 1) as LRESULT
        }
        WM_HSCROLL => {
            let slider = lparam as HWND;
            let code = (wparam & 0xFFFF) as u32;
            if !slider.is_null() {
                let final_change = code == TB_ENDTRACK || code == TB_THUMBPOSITION;
                if code == TB_THUMBTRACK || final_change {
                    state.read_slider(slider, final_change);
                } else {
                    state.read_slider(slider, true);
                }
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            state.handle_command(id, hwnd);
            0
        }
        WM_SETTINGS_SYNC => {
            if lparam != 0 {
                let cfg = &*(lparam as *const AppConfig);
                state.config = cfg.clone();
                state.sync_controls();
            }
            0
        }
        WM_CLOSE => {
            state.emit_apply(true);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let dock_hwnd = state.dock_hwnd;
            let font = state.font;
            let owns_font = state.owns_font;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = Box::from_raw(ptr);
            if owns_font && !font.is_null() {
                DeleteObject(font);
            }
            if !dock_hwnd.is_null() {
                SendMessageW(dock_hwnd, WM_SETTINGS_CLOSED, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
