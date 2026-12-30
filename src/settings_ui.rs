use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::AppConfig;
use crate::gdiplus::{
    argb, create_rounded_rect_path, GdipCreateFont, GdipCreateFontFamilyFromName,
    GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawLine,
    GdipDrawPath, GdipDrawString, GdipFillPath, GdipGetGenericFontFamilySansSerif,
    GdipSetSmoothingMode, GdipSetTextRenderingHint, GpBrush, GpFont, GpFontFamily, GpGraphics,
    GpPen, GpSolidFill, RectF, FONT_STYLE_BOLD, SMOOTHING_MODE_HIGH_QUALITY,
    TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT, UNIT_PIXEL,
};
use crate::win_util::{apply_rounded_window_corners, from_wide, to_wide};
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetStockObject,
    SetBkColor, SetBkMode, SetTextColor, DEFAULT_CHARSET, DEFAULT_GUI_FONT, HBRUSH, HFONT,
    PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, GWLP_USERDATA, IDC_ARROW,
    SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_HSCROLL, WM_NCCREATE, WM_PAINT, WM_SETFONT, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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
const SS_RIGHT: u32 = 0x0002;
const TBS_NOTICKS: u32 = 0x0010;
const ES_AUTOHSCROLL: u32 = 0x0080;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CBN_SELCHANGE: u32 = 1;

const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_GETCURSEL: u32 = 0x0188;
const LB_GETTEXT: u32 = 0x0189;
const LB_GETTEXTLEN: u32 = 0x018A;
const LBS_NOTIFY: u32 = 0x0001;

const CANVAS_REF: u32 = 0x00F9_F5F3; // #F3F5F9
const CARD_REF: u32 = 0x00FF_FFFF; // #FFFFFF
const ACCENT_REF: u32 = 0x00EB_6325; // #2563EB (BGR)
const TEXT_REF: u32 = 0x003B_291E; // #1E293B (BGR)

const HOTKEY_PRESETS: &[&str] = &[
    "Alt+Space",
    "Alt+D",
    "Alt+Q",
    "Ctrl+Alt+Space",
    "Ctrl+Alt+D",
    "Ctrl+Space",
];

// Control IDs
const ID_SLIDER_ICON_SIZE: i32 = 301;
const ID_SLIDER_ROUNDNESS: i32 = 302;
const ID_CHK_HOVER_ZOOM: i32 = 303;
const ID_SLIDER_HOVER_SCALE: i32 = 304;
const ID_SLIDER_SPACING: i32 = 305;
const ID_SLIDER_ANIM_MS: i32 = 306;
const ID_CHK_SHOW_BG: i32 = 307;
const ID_CHK_SHOW_BORDER: i32 = 308;
const ID_SLIDER_OPACITY: i32 = 309;
const ID_CHK_SHOW_LABELS: i32 = 310;
const ID_CHK_SHOW_HINT: i32 = 311;

const ID_CHK_AUTO_HIDE: i32 = 312;
const ID_CHK_DESKTOP_ONLY: i32 = 313;
const ID_CHK_FULLSCREEN: i32 = 314;
const ID_CHK_TOP_MOST: i32 = 315;
const ID_CHK_LOCK_ITEMS: i32 = 316;
const ID_CHK_AUTOSTART: i32 = 317;
const ID_SLIDER_HIDE_DELAY: i32 = 318;
const ID_CHK_HOTKEY: i32 = 319;
const ID_COMBO_HOTKEY: i32 = 320;

const ID_LIST_GROUPS: i32 = 330;
const ID_EDIT_GROUP: i32 = 331;
const ID_BTN_ADD_GROUP: i32 = 332;
const ID_BTN_DEL_GROUP: i32 = 333;

const ID_BTN_EXPORT: i32 = 340;
const ID_BTN_IMPORT: i32 = 341;
const ID_BTN_RESET: i32 = 342;
const ID_BTN_OK: i32 = 343;

struct SettingsState {
    dock_hwnd: HWND,
    config: AppConfig,
    dpi_scale: f32,
    font: HFONT,
    owns_font: bool,
    canvas_brush: HBRUSH,
    card_brush: HBRUSH,
    syncing: bool,

    slider_icon_size: HWND,
    lbl_icon_size: HWND,
    slider_roundness: HWND,
    lbl_roundness: HWND,
    chk_hover_zoom: HWND,
    slider_hover_scale: HWND,
    lbl_hover_scale: HWND,
    slider_spacing: HWND,
    lbl_spacing: HWND,
    slider_anim_ms: HWND,
    lbl_anim_ms: HWND,

    chk_show_bg: HWND,
    chk_show_border: HWND,
    slider_opacity: HWND,
    lbl_opacity: HWND,
    chk_show_labels: HWND,
    chk_show_hint: HWND,

    chk_auto_hide: HWND,
    chk_desktop_only: HWND,
    chk_fullscreen: HWND,
    chk_top_most: HWND,
    chk_lock_items: HWND,
    chk_autostart: HWND,
    slider_hide_delay: HWND,
    lbl_hide_delay: HWND,
    chk_hotkey: HWND,
    combo_hotkey: HWND,

    list_groups: HWND,
    edit_group: HWND,

    value_labels: Vec<HWND>,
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
        let hk_on = self.config.dock.hotkey_enabled;
        unsafe {
            EnableWindow(self.slider_hover_scale, i32::from(zoom_on));
            EnableWindow(self.lbl_hover_scale, i32::from(zoom_on));
            EnableWindow(self.chk_show_border, i32::from(bg_on));
            EnableWindow(self.slider_opacity, i32::from(bg_on));
            EnableWindow(self.lbl_opacity, i32::from(bg_on));
            EnableWindow(self.combo_hotkey, i32::from(hk_on));
        }
    }

    fn update_labels(&self) {
        set_text(
            self.lbl_icon_size,
            &format!("{} px", self.config.appearance.icon_size),
        );
        set_text(
            self.lbl_roundness,
            &format!("{}%", self.config.appearance.icon_roundness),
        );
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

    fn sync_group_list(&self) {
        unsafe {
            SendMessageW(self.list_groups, LB_RESETCONTENT, 0, 0);
            for g in self.config.all_groups() {
                let gw = to_wide(&g);
                SendMessageW(self.list_groups, LB_ADDSTRING, 0, gw.as_ptr() as LPARAM);
            }
        }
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
            SendMessageW(
                self.slider_roundness,
                TBM_SETPOS,
                1,
                self.config.appearance.icon_roundness as LPARAM,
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
            set_check(self.chk_desktop_only, self.config.dock.desktop_only_hover);
            set_check(self.chk_fullscreen, self.config.dock.pause_in_fullscreen);
            set_check(self.chk_top_most, self.config.dock.always_on_top);
            set_check(self.chk_lock_items, self.config.dock.lock_items);
            set_check(self.chk_autostart, is_autostart_enabled());
            SendMessageW(
                self.slider_hide_delay,
                TBM_SETPOS,
                1,
                self.config.dock.hide_delay_ms as LPARAM,
            );
            set_check(self.chk_hotkey, self.config.dock.hotkey_enabled);

            let preset_idx = HOTKEY_PRESETS
                .iter()
                .position(|p| p.eq_ignore_ascii_case(&self.config.dock.hotkey))
                .unwrap_or(0);
            SendMessageW(self.combo_hotkey, CB_SETCURSEL, preset_idx, 0);
        }
        self.sync_group_list();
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
        } else if slider == self.slider_roundness {
            self.config.appearance.icon_roundness = pos.clamp(0, 50) as u8;
            if final_change {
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

    fn handle_command(&mut self, id: i32, notif: u32, hwnd: HWND) {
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
            ID_CHK_DESKTOP_ONLY => {
                self.config.dock.desktop_only_hover = get_check(self.chk_desktop_only);
                self.emit_apply(true);
            }
            ID_CHK_FULLSCREEN => {
                self.config.dock.pause_in_fullscreen = get_check(self.chk_fullscreen);
                self.emit_apply(true);
            }
            ID_CHK_TOP_MOST => {
                self.config.dock.always_on_top = get_check(self.chk_top_most);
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
            ID_CHK_HOTKEY => {
                self.config.dock.hotkey_enabled = get_check(self.chk_hotkey);
                self.update_enabled_states();
                self.emit_apply(true);
            }
            ID_COMBO_HOTKEY if notif == CBN_SELCHANGE => {
                let sel = unsafe { SendMessageW(self.combo_hotkey, 0x0147, 0, 0) } as isize; // CB_GETCURSEL
                if sel >= 0 && (sel as usize) < HOTKEY_PRESETS.len() {
                    self.config.dock.hotkey = HOTKEY_PRESETS[sel as usize].to_string();
                    self.emit_apply(true);
                }
            }
            ID_BTN_ADD_GROUP => {
                let name = unsafe { read_window_text(self.edit_group) };
                if !name.is_empty() {
                    self.config.ensure_group(&name);
                    set_text(self.edit_group, "");
                    self.sync_group_list();
                    self.emit_apply(true);
                }
            }
            ID_BTN_DEL_GROUP => {
                let sel = unsafe { SendMessageW(self.list_groups, LB_GETCURSEL, 0, 0) } as isize;
                if sel >= 0 {
                    let len =
                        unsafe { SendMessageW(self.list_groups, LB_GETTEXTLEN, sel as usize, 0) };
                    if len > 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        unsafe {
                            SendMessageW(
                                self.list_groups,
                                LB_GETTEXT,
                                sel as usize,
                                buf.as_mut_ptr() as LPARAM,
                            );
                        }
                        let gname = from_wide(&buf);
                        self.config.remove_group(&gname);
                        self.sync_group_list();
                        self.emit_apply(true);
                    }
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

        let canvas_brush = CreateSolidBrush(CANVAS_REF);
        let card_brush = CreateSolidBrush(CARD_REF);

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(settings_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: canvas_brush,
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let s = dpi_scale.clamp(1.0, 2.5);
        let px = |v: i32| -> i32 { (v as f32 * s).round() as i32 };

        let win_w = px(736);
        let win_h = px(548);
        let scr_w = GetSystemMetrics(SM_CXSCREEN).max(win_w);
        let scr_h = GetSystemMetrics(SM_CYSCREEN).max(win_h);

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
            dpi_scale: s,
            font,
            owns_font,
            canvas_brush,
            card_brush,
            syncing: true,
            slider_icon_size: ptr::null_mut(),
            lbl_icon_size: ptr::null_mut(),
            slider_roundness: ptr::null_mut(),
            lbl_roundness: ptr::null_mut(),
            chk_hover_zoom: ptr::null_mut(),
            slider_hover_scale: ptr::null_mut(),
            lbl_hover_scale: ptr::null_mut(),
            slider_spacing: ptr::null_mut(),
            lbl_spacing: ptr::null_mut(),
            slider_anim_ms: ptr::null_mut(),
            lbl_anim_ms: ptr::null_mut(),
            chk_show_bg: ptr::null_mut(),
            chk_show_border: ptr::null_mut(),
            slider_opacity: ptr::null_mut(),
            lbl_opacity: ptr::null_mut(),
            chk_show_labels: ptr::null_mut(),
            chk_show_hint: ptr::null_mut(),
            chk_auto_hide: ptr::null_mut(),
            chk_desktop_only: ptr::null_mut(),
            chk_fullscreen: ptr::null_mut(),
            chk_top_most: ptr::null_mut(),
            chk_lock_items: ptr::null_mut(),
            chk_autostart: ptr::null_mut(),
            slider_hide_delay: ptr::null_mut(),
            lbl_hide_delay: ptr::null_mut(),
            chk_hotkey: ptr::null_mut(),
            combo_hotkey: ptr::null_mut(),
            list_groups: ptr::null_mut(),
            edit_group: ptr::null_mut(),
            value_labels: Vec::new(),
        });

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            (scr_w - win_w) / 2,
            (scr_h - win_h) / 2,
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
            DeleteObject(canvas_brush);
            DeleteObject(card_brush);
            return ptr::null_mut();
        }
        apply_rounded_window_corners(hwnd);

        // === Left Column ===
        // Card 1: 图标与动画 (x=18, y=62, w=334, h=222)
        let lx = 34;
        let mut y = 100;
        let (sl, lb) = create_slider_row(hwnd, "图标大小", lx, y, px, font, ID_SLIDER_ICON_SIZE, 24, 96, 8);
        state.slider_icon_size = sl;
        state.lbl_icon_size = lb;
        state.value_labels.push(lb);
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "图标圆角", lx, y, px, font, ID_SLIDER_ROUNDNESS, 0, 50, 5);
        state.slider_roundness = sl;
        state.lbl_roundness = lb;
        state.value_labels.push(lb);
        y += 30;

        state.chk_hover_zoom = create_checkbox(hwnd, "启用鼠标滑动放大", px(lx), px(y), px(200), px(22), font, ID_CHK_HOVER_ZOOM);
        y += 28;

        let (sl, lb) = create_slider_row(hwnd, "放大倍数", lx, y, px, font, ID_SLIDER_HOVER_SCALE, 100, 220, 10);
        state.slider_hover_scale = sl;
        state.lbl_hover_scale = lb;
        state.value_labels.push(lb);
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "图标间距", lx, y, px, font, ID_SLIDER_SPACING, 2, 32, 4);
        state.slider_spacing = sl;
        state.lbl_spacing = lb;
        state.value_labels.push(lb);
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "动画时长", lx, y, px, font, ID_SLIDER_ANIM_MS, 80, 450, 40);
        state.slider_anim_ms = sl;
        state.lbl_anim_ms = lb;
        state.value_labels.push(lb);

        // Card 2: 外观样式 (x=18, y=298, w=334, h=144)
        y = 338;
        state.chk_show_bg = create_checkbox(hwnd, "显示底栏背景", px(lx), px(y), px(136), px(22), font, ID_CHK_SHOW_BG);
        state.chk_show_border = create_checkbox(hwnd, "显示底栏边框", px(lx + 150), px(y), px(136), px(22), font, ID_CHK_SHOW_BORDER);
        y += 32;

        let (sl, lb) = create_slider_row(hwnd, "透明度", lx, y, px, font, ID_SLIDER_OPACITY, 0, 255, 25);
        state.slider_opacity = sl;
        state.lbl_opacity = lb;
        state.value_labels.push(lb);
        y += 34;

        state.chk_show_labels = create_checkbox(hwnd, "悬停显示名称与备注", px(lx), px(y), px(152), px(22), font, ID_CHK_SHOW_LABELS);
        state.chk_show_hint = create_checkbox(hwnd, "桌面微光指示条", px(lx + 160), px(y), px(136), px(22), font, ID_CHK_SHOW_HINT);

        // === Right Column ===
        // Card 3: 隐藏规则与快捷键 (x=368, y=62, w=334, h=222)
        let rx = 384;
        y = 100;
        state.chk_auto_hide = create_checkbox(hwnd, "顶部自动隐藏", px(rx), px(y), px(140), px(22), font, ID_CHK_AUTO_HIDE);
        state.chk_top_most = create_checkbox(hwnd, "窗口置顶", px(rx + 154), px(y), px(120), px(22), font, ID_CHK_TOP_MOST);
        y += 28;

        state.chk_desktop_only = create_checkbox(hwnd, "仅在桌面时鼠标触发弹出", px(rx), px(y), px(240), px(22), font, ID_CHK_DESKTOP_ONLY);
        y += 28;

        state.chk_fullscreen = create_checkbox(hwnd, "全屏 / 最大化窗口时隐藏避让", px(rx), px(y), px(260), px(22), font, ID_CHK_FULLSCREEN);
        y += 28;

        state.chk_lock_items = create_checkbox(hwnd, "锁定图标防拖拽", px(rx), px(y), px(140), px(22), font, ID_CHK_LOCK_ITEMS);
        state.chk_autostart = create_checkbox(hwnd, "开机自动启动", px(rx + 154), px(y), px(130), px(22), font, ID_CHK_AUTOSTART);
        y += 30;

        let (sl, lb) = create_slider_row(hwnd, "隐藏延迟", rx, y, px, font, ID_SLIDER_HIDE_DELAY, 100, 1500, 100);
        state.slider_hide_delay = sl;
        state.lbl_hide_delay = lb;
        state.value_labels.push(lb);
        y += 32;

        state.chk_hotkey = create_checkbox(hwnd, "快捷键弹出", px(rx), px(y + 2), px(110), px(22), font, ID_CHK_HOTKEY);
        let combo = CreateWindowExW(
            0,
            to_wide("COMBOBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST,
            px(rx + 118),
            px(y),
            px(172),
            px(160),
            hwnd,
            ID_COMBO_HOTKEY as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(combo, WM_SETFONT, font as WPARAM, 1);
        for preset in HOTKEY_PRESETS {
            let pw = to_wide(preset);
            SendMessageW(combo, CB_ADDSTRING, 0, pw.as_ptr() as LPARAM);
        }
        state.combo_hotkey = combo;

        // Card 4: 分组管理 (x=368, y=298, w=334, h=144)
        state.list_groups = CreateWindowExW(
            0,
            to_wide("LISTBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY,
            px(rx),
            px(336),
            px(184),
            px(92),
            hwnd,
            ID_LIST_GROUPS as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.list_groups, WM_SETFONT, font as WPARAM, 1);

        state.edit_group = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            to_wide("EDIT").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
            px(rx + 196),
            px(336),
            px(106),
            px(25),
            hwnd,
            ID_EDIT_GROUP as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.edit_group, WM_SETFONT, font as WPARAM, 1);

        create_button(hwnd, "添加分组", px(rx + 196), px(368), px(106), px(27), font, ID_BTN_ADD_GROUP, false);
        create_button(hwnd, "删除选中", px(rx + 196), px(400), px(106), px(27), font, ID_BTN_DEL_GROUP, false);

        // === Bottom Action Bar ===
        let by = px(464);
        create_button(hwnd, "导出配置...", px(18), by, px(96), px(32), font, ID_BTN_EXPORT, false);
        create_button(hwnd, "导入配置...", px(122), by, px(96), px(32), font, ID_BTN_IMPORT, false);
        create_button(hwnd, "恢复默认", px(226), by, px(88), px(32), font, ID_BTN_RESET, false);
        create_button(hwnd, "完成", px(606), by, px(96), px(32), font, ID_BTN_OK, true);

        state.sync_controls();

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
        px(x),
        px(y + 3),
        px(68),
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
        px(x + 70),
        px(y),
        px(174),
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
        px(x + 244),
        px(y + 3),
        px(58),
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

unsafe fn read_window_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    from_wide(&buf).trim().to_string()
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

unsafe fn paint_settings_chrome(
    hdc: *mut core::ffi::c_void,
    rc: &windows_sys::Win32::Foundation::RECT,
    state: &SettingsState,
) {
    FillRect(hdc, rc, state.canvas_brush);
    let s = state.dpi_scale;

    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SMOOTHING_MODE_HIGH_QUALITY);
    GdipSetTextRenderingHint(g, TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT);

    // Header title + subtitle
    draw_text(
        g,
        "RustDock 设置",
        20.0 * s,
        12.0 * s,
        240.0 * s,
        26.0 * s,
        17.0 * s,
        true,
        argb(255, 15, 23, 42),
    );
    draw_text(
        g,
        "超轻量级 Windows 桌面 Dock · 所有改动实时预览生效",
        20.0 * s,
        36.0 * s,
        420.0 * s,
        18.0 * s,
        11.5 * s,
        false,
        argb(255, 100, 116, 139),
    );

    // Fluent rounded white cards
    draw_card(g, 18.0 * s, 62.0 * s, 334.0 * s, 224.0 * s, "图标与动画", s);
    draw_card(g, 18.0 * s, 298.0 * s, 334.0 * s, 144.0 * s, "外观样式", s);
    draw_card(g, 368.0 * s, 62.0 * s, 334.0 * s, 224.0 * s, "隐藏规则与快捷键", s);
    draw_card(g, 368.0 * s, 298.0 * s, 334.0 * s, 144.0 * s, "分组管理", s);

    // Subtle divider above footer action bar
    let mut sep_pen: *mut GpPen = ptr::null_mut();
    GdipCreatePen1(argb(255, 226, 232, 240), 1.0 * s, UNIT_PIXEL, &mut sep_pen);
    if !sep_pen.is_null() {
        GdipDrawLine(g, sep_pen, 18.0 * s, 454.0 * s, 702.0 * s, 454.0 * s);
        GdipDeletePen(sep_pen);
    }

    GdipDeleteGraphics(g);
}

unsafe fn draw_card(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, title: &str, s: f32) {
    let path = create_rounded_rect_path(x, y, w, h, 10.0 * s);
    if !path.is_null() {
        let mut fill: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(argb(255, 255, 255, 255), &mut fill);
        if !fill.is_null() {
            GdipFillPath(g, fill as *mut GpBrush, path);
            GdipDeleteBrush(fill as *mut GpBrush);
        }
        let mut pen: *mut GpPen = ptr::null_mut();
        GdipCreatePen1(argb(255, 226, 232, 240), 1.0 * s, UNIT_PIXEL, &mut pen);
        if !pen.is_null() {
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
    }

    // Blue accent bar beside card heading
    let bar = create_rounded_rect_path(x + 14.0 * s, y + 13.0 * s, 3.5 * s, 14.0 * s, 1.8 * s);
    if !bar.is_null() {
        let mut accent: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(argb(255, 37, 99, 235), &mut accent);
        if !accent.is_null() {
            GdipFillPath(g, accent as *mut GpBrush, bar);
            GdipDeleteBrush(accent as *mut GpBrush);
        }
        GdipDeletePath(bar);
    }

    draw_text(
        g,
        title,
        x + 23.0 * s,
        y + 10.0 * s,
        w - 32.0 * s,
        20.0 * s,
        13.0 * s,
        true,
        argb(255, 15, 23, 42),
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text(
    g: *mut GpGraphics,
    text: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    size_px: f32,
    bold: bool,
    color: u32,
) {
    let fname = to_wide("Microsoft YaHei UI");
    let mut family: *mut GpFontFamily = ptr::null_mut();
    if GdipCreateFontFamilyFromName(fname.as_ptr(), ptr::null_mut(), &mut family) != 0
        || family.is_null()
    {
        GdipGetGenericFontFamilySansSerif(&mut family);
    }
    let mut font: *mut GpFont = ptr::null_mut();
    if !family.is_null() {
        GdipCreateFont(
            family,
            size_px,
            if bold { FONT_STYLE_BOLD } else { 0 },
            UNIT_PIXEL,
            &mut font,
        );
    }
    if !font.is_null() {
        let wide = to_wide(text);
        let rect = RectF {
            x,
            y,
            width: w,
            height: h,
        };
        let mut brush: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(color, &mut brush);
        if !brush.is_null() {
            GdipDrawString(
                g,
                wide.as_ptr(),
                -1,
                font,
                &rect,
                ptr::null(),
                brush as *const GpBrush,
            );
            GdipDeleteBrush(brush as *mut GpBrush);
        }
        GdipDeleteFont(font);
    }
    if !family.is_null() {
        GdipDeleteFontFamily(family);
    }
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
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_settings_chrome(hdc, &ps.rcPaint, state);
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as _;
            let ctrl = lparam as HWND;
            SetBkMode(hdc, TRANSPARENT as i32);
            SetBkColor(hdc, CARD_REF);
            if state.value_labels.contains(&ctrl) {
                SetTextColor(hdc, ACCENT_REF);
            } else {
                SetTextColor(hdc, TEXT_REF);
            }
            state.card_brush as LRESULT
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
            let notif = ((wparam >> 16) & 0xFFFF) as u32;
            state.handle_command(id, notif, hwnd);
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
            let canvas_brush = state.canvas_brush;
            let card_brush = state.card_brush;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = Box::from_raw(ptr);
            if owns_font && !font.is_null() {
                DeleteObject(font);
            }
            DeleteObject(canvas_brush);
            DeleteObject(card_brush);
            if !dock_hwnd.is_null() {
                SendMessageW(dock_hwnd, WM_SETTINGS_CLOSED, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
