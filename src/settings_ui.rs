use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::{AppConfig, DockItem, ItemKind};
use crate::gdiplus::{
    argb, create_rounded_rect_path, GdipCreateFont, GdipCreateFontFamilyFromName,
    GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawLine,
    GdipDrawPath, GdipDrawString, GdipFillPath, GdipGetGenericFontFamilySansSerif,
    GdipSetSmoothingMode, GdipSetStringFormatLineAlign, GdipSetTextRenderingHint, GpBrush, GpFont,
    GpFontFamily, GpGraphics, GpPen, GpSolidFill, GpStringFormat, RectF, FONT_STYLE_BOLD,
    GdipCreateStringFormat, GdipDeleteStringFormat, SMOOTHING_MODE_HIGH_QUALITY,
    STRING_ALIGNMENT_CENTER, TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT, UNIT_PIXEL,
};
use crate::shortcut::item_from_dropped_path;
use crate::tray::pick_target_file;
use crate::win_util::{apply_rounded_window_corners, from_wide, to_wide};
use std::path::{Path, PathBuf};
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetStockObject,
    InvalidateRect, SetBkColor, SetBkMode, SetTextColor, DEFAULT_CHARSET, DEFAULT_GUI_FONT, HBRUSH,
    HFONT, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, GWLP_USERDATA, IDC_ARROW,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_HSCROLL, WM_LBUTTONDOWN, WM_NCCREATE, WM_PAINT, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub const WM_SETTINGS_APPLY: u32 = WM_APP + 2;
pub const WM_SETTINGS_CLOSED: u32 = WM_APP + 3;
pub const WM_SETTINGS_ACTION: u32 = WM_APP + 4;

pub const ACTION_EXPORT: usize = 1;
pub const ACTION_IMPORT: usize = 2;
pub const ACTION_RESET: usize = 3;
pub const ACTION_OPEN_CONFIG: usize = 4;
pub const ACTION_RELOAD_CONFIG: usize = 5;
pub const ACTION_TOGGLE_SHOW: usize = 6;
pub const ACTION_RESTART: usize = 7;

const WM_SETTINGS_SYNC: u32 = WM_APP + 5;

const TAB_COUNT: usize = 5;
const TAB_TITLES: [&str; TAB_COUNT] = [
    "外观与图标",
    "行为与隐藏",
    "快捷方式管理",
    "分组管理",
    "配置与维护",
];
const TAB_SUBTITLES: [&str; TAB_COUNT] = [
    "调整图标大小、圆角、滑动放大动画与底栏样式（实时预览）",
    "设置桌面自动隐藏、全屏避让、置顶、自启与呼出快捷键",
    "添加、编辑、排序或删除 Dock 上的快捷方式与备注",
    "管理自定义分组，并控制是否在 Dock 顶部显示分组条",
    "导入、导出或重载配置文件，重启或重置默认外观",
];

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

const CBS_DROPDOWN: u32 = 0x0002;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CBN_SELCHANGE: u32 = 1;

const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const LB_GETTEXT: u32 = 0x0189;
const LB_GETTEXTLEN: u32 = 0x018A;
const LBS_NOTIFY: u32 = 0x0001;
const LBN_SELCHANGE: u32 = 1;

const CANVAS_REF: u32 = 0x00FC_F8F6; // #F6F8FC (BGR)
const CARD_REF: u32 = 0x00FF_FFFF; // #FFFFFF
const ACCENT_REF: u32 = 0x00EB_6325; // #2563EB (BGR)
const TEXT_REF: u32 = 0x003B_291E; // #1E293B (BGR)
const MUTED_REF: u32 = 0x008B_7464; // #64748B (BGR)

const HOTKEY_PRESETS: &[&str] = &[
    "Alt+Space",
    "Alt+D",
    "Alt+Q",
    "Ctrl+Alt+Space",
    "Ctrl+Alt+D",
    "Ctrl+Space",
];

// Control IDs - Tab 0 (Appearance)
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

// Control IDs - Tab 1 (Behavior)
const ID_CHK_AUTO_HIDE: i32 = 320;
const ID_CHK_DESKTOP_ONLY: i32 = 321;
const ID_CHK_FULLSCREEN: i32 = 322;
const ID_SLIDER_HIDE_DELAY: i32 = 323;
const ID_BTN_TOGGLE_SHOW: i32 = 324;
const ID_CHK_TOP_MOST: i32 = 325;
const ID_CHK_LOCK_ITEMS: i32 = 326;
const ID_CHK_AUTOSTART: i32 = 327;
const ID_CHK_HOTKEY: i32 = 328;
const ID_COMBO_HOTKEY: i32 = 329;

// Control IDs - Tab 2 (Shortcuts Manager)
const ID_LIST_ITEMS: i32 = 340;
const ID_BTN_ITEM_NEW: i32 = 341;
const ID_BTN_ITEM_SEP: i32 = 342;
const ID_BTN_ITEM_UP: i32 = 343;
const ID_BTN_ITEM_DOWN: i32 = 344;
const ID_BTN_ITEM_DEL: i32 = 345;
const ID_EDIT_ITEM_NAME: i32 = 346;
const ID_EDIT_ITEM_TARGET: i32 = 347;
const ID_BTN_ITEM_BROWSE: i32 = 348;
const ID_EDIT_ITEM_ARGS: i32 = 349;
const ID_COMBO_ITEM_GROUP: i32 = 350;
const ID_EDIT_ITEM_NOTE: i32 = 351;
const ID_BTN_ITEM_SAVE: i32 = 352;
const ID_BTN_ITEM_ADD: i32 = 353;

// Control IDs - Tab 3 (Groups)
const ID_CHK_SHOW_GROUP_BAR: i32 = 360;
const ID_COMBO_ACTIVE_GROUP: i32 = 361;
const ID_LIST_GROUPS: i32 = 362;
const ID_EDIT_GROUP: i32 = 363;
const ID_BTN_ADD_GROUP: i32 = 364;
const ID_BTN_RENAME_GROUP: i32 = 365;
const ID_BTN_DEL_GROUP: i32 = 366;

// Control IDs - Tab 4 (Config & Maintenance)
const ID_BTN_EXPORT: i32 = 380;
const ID_BTN_IMPORT: i32 = 381;
const ID_BTN_OPEN_CFG: i32 = 382;
const ID_BTN_RELOAD_CFG: i32 = 383;
const ID_BTN_RESET: i32 = 384;
const ID_BTN_RESTART: i32 = 385;

// Footer
const ID_BTN_OK: i32 = 399;

struct SettingsState {
    dock_hwnd: HWND,
    config_path: PathBuf,
    config: AppConfig,
    dpi_scale: f32,
    font: HFONT,
    owns_font: bool,
    canvas_brush: HBRUSH,
    card_brush: HBRUSH,
    syncing: bool,
    active_tab: usize,
    tab_controls: [Vec<HWND>; TAB_COUNT],
    value_labels: Vec<HWND>,
    muted_labels: Vec<HWND>,

    // Tab 0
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

    // Tab 1
    chk_auto_hide: HWND,
    chk_desktop_only: HWND,
    chk_fullscreen: HWND,
    slider_hide_delay: HWND,
    lbl_hide_delay: HWND,
    chk_top_most: HWND,
    chk_lock_items: HWND,
    chk_autostart: HWND,
    chk_hotkey: HWND,
    combo_hotkey: HWND,

    // Tab 2 (Shortcuts)
    list_items: HWND,
    edit_item_name: HWND,
    edit_item_target: HWND,
    edit_item_args: HWND,
    combo_item_group: HWND,
    edit_item_note: HWND,

    // Tab 3 (Groups)
    chk_show_group_bar: HWND,
    combo_active_group: HWND,
    list_groups: HWND,
    edit_group: HWND,

    // Tab 4
    lbl_cfg_path: HWND,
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

    fn switch_tab(&mut self, tab: usize, hwnd: HWND) {
        let next = tab.min(TAB_COUNT - 1);
        if next == self.active_tab {
            return;
        }
        self.active_tab = next;
        self.apply_tab_visibility();
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }

    fn apply_tab_visibility(&self) {
        for (i, ctrls) in self.tab_controls.iter().enumerate() {
            let cmd = if i == self.active_tab { SW_SHOW } else { SW_HIDE };
            for &c in ctrls {
                unsafe { ShowWindow(c, cmd) };
            }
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

    fn sync_group_widgets(&self) {
        let groups = self.config.all_groups();
        let active = self.config.dock.active_group.clone();
        unsafe {
            // Groups ListBox
            let prev_g = SendMessageW(self.list_groups, LB_GETCURSEL, 0, 0);
            SendMessageW(self.list_groups, LB_RESETCONTENT, 0, 0);
            for g in &groups {
                let gw = to_wide(g);
                SendMessageW(self.list_groups, LB_ADDSTRING, 0, gw.as_ptr() as LPARAM);
            }
            if prev_g >= 0 && (prev_g as usize) < groups.len() {
                SendMessageW(self.list_groups, LB_SETCURSEL, prev_g as usize, 0);
            }

            // Active group ComboBox
            SendMessageW(self.combo_active_group, CB_RESETCONTENT, 0, 0);
            let all_w = to_wide("全部");
            SendMessageW(self.combo_active_group, CB_ADDSTRING, 0, all_w.as_ptr() as LPARAM);
            let mut active_idx = 0usize;
            for (i, g) in groups.iter().enumerate() {
                let gw = to_wide(g);
                SendMessageW(self.combo_active_group, CB_ADDSTRING, 0, gw.as_ptr() as LPARAM);
                if g == &active {
                    active_idx = i + 1;
                }
            }
            SendMessageW(self.combo_active_group, CB_SETCURSEL, active_idx, 0);

            // Shortcut editor group ComboBox (editable)
            let prev_text = read_window_text(self.combo_item_group);
            SendMessageW(self.combo_item_group, CB_RESETCONTENT, 0, 0);
            let empty_w = to_wide("");
            SendMessageW(self.combo_item_group, CB_ADDSTRING, 0, empty_w.as_ptr() as LPARAM);
            for g in &groups {
                let gw = to_wide(g);
                SendMessageW(self.combo_item_group, CB_ADDSTRING, 0, gw.as_ptr() as LPARAM);
            }
            set_text(self.combo_item_group, &prev_text);
        }
    }

    fn sync_items_list(&self, keep_sel: Option<isize>) {
        unsafe {
            let sel = keep_sel.unwrap_or_else(|| SendMessageW(self.list_items, LB_GETCURSEL, 0, 0));
            SendMessageW(self.list_items, LB_RESETCONTENT, 0, 0);
            for item in &self.config.items {
                let line = format_item_row(item);
                let lw = to_wide(&line);
                SendMessageW(self.list_items, LB_ADDSTRING, 0, lw.as_ptr() as LPARAM);
            }
            let len = self.config.items.len() as isize;
            if sel >= 0 && sel < len {
                SendMessageW(self.list_items, LB_SETCURSEL, sel as usize, 0);
            }
        }
    }

    fn load_selected_item_into_form(&self) {
        let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
        if sel < 0 || (sel as usize) >= self.config.items.len() {
            return;
        }
        let item = &self.config.items[sel as usize];
        set_text(self.edit_item_name, &item.name);
        set_text(self.edit_item_target, &item.target);
        set_text(self.edit_item_args, &item.args);
        set_text(self.combo_item_group, &item.group);
        set_text(self.edit_item_note, &item.note);
    }

    fn clear_item_form(&self) {
        unsafe { SendMessageW(self.list_items, LB_SETCURSEL, usize::MAX, 0) };
        set_text(self.edit_item_name, "");
        set_text(self.edit_item_target, "");
        set_text(self.edit_item_args, "");
        set_text(self.combo_item_group, &self.config.dock.active_group);
        set_text(self.edit_item_note, "");
    }

    fn read_item_form(&self) -> DockItem {
        let target = unsafe { read_window_text(self.edit_item_target) };
        let working_dir = Path::new(&target)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        DockItem {
            name: unsafe { read_window_text(self.edit_item_name) },
            note: unsafe { read_window_text(self.edit_item_note) },
            group: unsafe { read_window_text(self.combo_item_group) },
            target,
            args: unsafe { read_window_text(self.edit_item_args) },
            working_dir,
            icon: String::new(),
            kind: ItemKind::App,
        }
    }

    fn sync_controls(&mut self) {
        self.syncing = true;
        unsafe {
            // Tab 0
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

            // Tab 1
            set_check(self.chk_auto_hide, self.config.dock.auto_hide);
            set_check(self.chk_desktop_only, self.config.dock.desktop_only_hover);
            set_check(self.chk_fullscreen, self.config.dock.pause_in_fullscreen);
            SendMessageW(
                self.slider_hide_delay,
                TBM_SETPOS,
                1,
                self.config.dock.hide_delay_ms as LPARAM,
            );
            set_check(self.chk_top_most, self.config.dock.always_on_top);
            set_check(self.chk_lock_items, self.config.dock.lock_items);
            set_check(self.chk_autostart, is_autostart_enabled());
            set_check(self.chk_hotkey, self.config.dock.hotkey_enabled);
            let preset_idx = HOTKEY_PRESETS
                .iter()
                .position(|p| p.eq_ignore_ascii_case(&self.config.dock.hotkey))
                .unwrap_or(0);
            SendMessageW(self.combo_hotkey, CB_SETCURSEL, preset_idx, 0);

            // Tab 3
            set_check(self.chk_show_group_bar, self.config.dock.show_group_bar);
        }
        self.sync_group_widgets();
        self.sync_items_list(None);
        set_text(
            self.lbl_cfg_path,
            &format!("当前配置文件：{}", self.config_path.display()),
        );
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
            // Tab 0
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

            // Tab 1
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
            ID_BTN_TOGGLE_SHOW => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_TOGGLE_SHOW, 0);
            },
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
                let sel = unsafe { SendMessageW(self.combo_hotkey, CB_GETCURSEL, 0, 0) } as isize;
                if sel >= 0 && (sel as usize) < HOTKEY_PRESETS.len() {
                    self.config.dock.hotkey = HOTKEY_PRESETS[sel as usize].to_string();
                    self.emit_apply(true);
                }
            }

            // Tab 2 (Shortcuts Manager)
            ID_LIST_ITEMS if notif == LBN_SELCHANGE => {
                self.load_selected_item_into_form();
            }
            ID_BTN_ITEM_NEW => {
                self.clear_item_form();
            }
            ID_BTN_ITEM_BROWSE => {
                if let Some(path) = pick_target_file(hwnd) {
                    let item = item_from_dropped_path(&path);
                    set_text(self.edit_item_name, &item.name);
                    set_text(self.edit_item_target, &item.target);
                    set_text(self.edit_item_args, &item.args);
                }
            }
            ID_BTN_ITEM_ADD => {
                let item = self.read_item_form();
                if item.target.is_empty() && item.name.is_empty() {
                    return;
                }
                if !item.group.is_empty() {
                    self.config.ensure_group(&item.group);
                }
                self.config.items.push(item);
                let new_idx = (self.config.items.len() - 1) as isize;
                self.sync_group_widgets();
                self.sync_items_list(Some(new_idx));
                self.emit_apply(true);
            }
            ID_BTN_ITEM_SAVE => {
                let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
                if sel >= 0 && (sel as usize) < self.config.items.len() {
                    let idx = sel as usize;
                    let mut updated = self.read_item_form();
                    if self.config.items[idx].kind == ItemKind::Separator {
                        updated.kind = ItemKind::Separator;
                    } else {
                        updated.icon = self.config.items[idx].icon.clone();
                    }
                    if !updated.group.is_empty() {
                        self.config.ensure_group(&updated.group);
                    }
                    self.config.items[idx] = updated;
                    self.sync_group_widgets();
                    self.sync_items_list(Some(sel));
                    self.emit_apply(true);
                }
            }
            ID_BTN_ITEM_SEP => {
                let mut sep = DockItem::separator();
                sep.group = unsafe { read_window_text(self.combo_item_group) };
                let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
                let pos = if sel >= 0 && (sel as usize) < self.config.items.len() {
                    (sel + 1) as usize
                } else {
                    self.config.items.len()
                };
                self.config.items.insert(pos, sep);
                self.sync_items_list(Some(pos as isize));
                self.emit_apply(true);
            }
            ID_BTN_ITEM_UP => {
                let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
                if sel > 0 && (sel as usize) < self.config.items.len() {
                    let idx = sel as usize;
                    self.config.items.swap(idx, idx - 1);
                    self.sync_items_list(Some((idx - 1) as isize));
                    self.emit_apply(true);
                }
            }
            ID_BTN_ITEM_DOWN => {
                let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
                if sel >= 0 && (sel as usize) + 1 < self.config.items.len() {
                    let idx = sel as usize;
                    self.config.items.swap(idx, idx + 1);
                    self.sync_items_list(Some((idx + 1) as isize));
                    self.emit_apply(true);
                }
            }
            ID_BTN_ITEM_DEL => {
                let sel = unsafe { SendMessageW(self.list_items, LB_GETCURSEL, 0, 0) } as isize;
                if sel >= 0 && (sel as usize) < self.config.items.len() {
                    let idx = sel as usize;
                    self.config.items.remove(idx);
                    let next_sel = if self.config.items.is_empty() {
                        -1
                    } else {
                        (idx.min(self.config.items.len() - 1)) as isize
                    };
                    self.sync_items_list(Some(next_sel));
                    if next_sel >= 0 {
                        self.load_selected_item_into_form();
                    } else {
                        self.clear_item_form();
                    }
                    self.emit_apply(true);
                }
            }

            // Tab 3 (Groups)
            ID_CHK_SHOW_GROUP_BAR => {
                self.config.dock.show_group_bar = get_check(self.chk_show_group_bar);
                self.emit_apply(true);
            }
            ID_COMBO_ACTIVE_GROUP if notif == CBN_SELCHANGE => {
                let sel =
                    unsafe { SendMessageW(self.combo_active_group, CB_GETCURSEL, 0, 0) } as isize;
                let groups = self.config.all_groups();
                self.config.dock.active_group = if sel <= 0 {
                    String::new()
                } else {
                    groups.get((sel - 1) as usize).cloned().unwrap_or_default()
                };
                self.emit_apply(true);
            }
            ID_LIST_GROUPS if notif == LBN_SELCHANGE => {
                if let Some(gname) = read_selected_listbox_text(self.list_groups) {
                    set_text(self.edit_group, &gname);
                }
            }
            ID_BTN_ADD_GROUP => {
                let name = unsafe { read_window_text(self.edit_group) };
                if !name.is_empty() {
                    self.config.ensure_group(&name);
                    set_text(self.edit_group, "");
                    self.sync_group_widgets();
                    self.emit_apply(true);
                }
            }
            ID_BTN_RENAME_GROUP => {
                let new_name = unsafe { read_window_text(self.edit_group) };
                if let Some(old_name) = read_selected_listbox_text(self.list_groups) {
                    if !new_name.is_empty() && new_name != old_name {
                        self.config.rename_group(&old_name, &new_name);
                        self.sync_group_widgets();
                        self.sync_items_list(None);
                        self.emit_apply(true);
                    }
                }
            }
            ID_BTN_DEL_GROUP => {
                if let Some(gname) = read_selected_listbox_text(self.list_groups) {
                    self.config.remove_group(&gname);
                    set_text(self.edit_group, "");
                    self.sync_group_widgets();
                    self.sync_items_list(None);
                    self.emit_apply(true);
                }
            }

            // Tab 4 (Config & Maintenance)
            ID_BTN_EXPORT => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_EXPORT, 0);
            },
            ID_BTN_IMPORT => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_IMPORT, 0);
            },
            ID_BTN_OPEN_CFG => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_OPEN_CONFIG, 0);
            },
            ID_BTN_RELOAD_CFG => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_RELOAD_CONFIG, 0);
            },
            ID_BTN_RESET => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_RESET, 0);
            },
            ID_BTN_RESTART => unsafe {
                SendMessageW(self.dock_hwnd, WM_SETTINGS_ACTION, ACTION_RESTART, 0);
            },

            ID_BTN_OK => {
                self.emit_apply(true);
                unsafe { DestroyWindow(hwnd) };
            }
            _ => {}
        }
    }
}

fn format_item_row(item: &DockItem) -> String {
    if item.kind == ItemKind::Separator {
        return if item.group.trim().is_empty() {
            "──── 分隔符 ────".to_string()
        } else {
            format!("[{}] ── 分隔符 ──", item.group.trim())
        };
    }
    let mut s = if item.group.trim().is_empty() {
        item.name.clone()
    } else {
        format!("[{}] {}", item.group.trim(), item.name)
    };
    if !item.note.trim().is_empty() {
        s.push_str(&format!("  ·  {}", item.note.trim()));
    }
    s
}

pub fn open_or_focus(
    existing: HWND,
    dock_hwnd: HWND,
    config_path: &Path,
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
        let class_name = to_wide("RustDockSettingsClassV4");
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

        let win_w = px(748);
        let win_h = px(532);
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
            config_path: config_path.to_path_buf(),
            config: config.clone(),
            dpi_scale: s,
            font,
            owns_font,
            canvas_brush,
            card_brush,
            syncing: true,
            active_tab: 0,
            tab_controls: Default::default(),
            value_labels: Vec::new(),
            muted_labels: Vec::new(),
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
            slider_hide_delay: ptr::null_mut(),
            lbl_hide_delay: ptr::null_mut(),
            chk_top_most: ptr::null_mut(),
            chk_lock_items: ptr::null_mut(),
            chk_autostart: ptr::null_mut(),
            chk_hotkey: ptr::null_mut(),
            combo_hotkey: ptr::null_mut(),
            list_items: ptr::null_mut(),
            edit_item_name: ptr::null_mut(),
            edit_item_target: ptr::null_mut(),
            edit_item_args: ptr::null_mut(),
            combo_item_group: ptr::null_mut(),
            edit_item_note: ptr::null_mut(),
            chk_show_group_bar: ptr::null_mut(),
            combo_active_group: ptr::null_mut(),
            list_groups: ptr::null_mut(),
            edit_group: ptr::null_mut(),
            lbl_cfg_path: ptr::null_mut(),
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

        let cx = 200; // content left inside cards

        // ===== TAB 0: 外观与图标 =====
        let t0 = &mut state.tab_controls[0];
        let mut y = 110;
        let (l, sl, lb) = create_slider_row(hwnd, "图标大小", cx, y, 360, px, font, ID_SLIDER_ICON_SIZE, 24, 96, 8);
        state.slider_icon_size = sl;
        state.lbl_icon_size = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);
        y += 32;

        let (l, sl, lb) = create_slider_row(hwnd, "图标圆角", cx, y, 360, px, font, ID_SLIDER_ROUNDNESS, 0, 50, 5);
        state.slider_roundness = sl;
        state.lbl_roundness = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);
        y += 32;

        state.chk_hover_zoom = create_checkbox(hwnd, "启用鼠标滑动放大", px(cx), px(y), px(220), px(22), font, ID_CHK_HOVER_ZOOM);
        t0.push(state.chk_hover_zoom);
        y += 28;

        let (l, sl, lb) = create_slider_row(hwnd, "放大倍数", cx, y, 360, px, font, ID_SLIDER_HOVER_SCALE, 100, 220, 10);
        state.slider_hover_scale = sl;
        state.lbl_hover_scale = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);
        y += 32;

        let (l, sl, lb) = create_slider_row(hwnd, "图标间距", cx, y, 360, px, font, ID_SLIDER_SPACING, 2, 32, 4);
        state.slider_spacing = sl;
        state.lbl_spacing = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);
        y += 32;

        let (l, sl, lb) = create_slider_row(hwnd, "动画时长", cx, y, 360, px, font, ID_SLIDER_ANIM_MS, 80, 450, 40);
        state.slider_anim_ms = sl;
        state.lbl_anim_ms = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);

        // Card 2 (y=318..436)
        y = 352;
        state.chk_show_bg = create_checkbox(hwnd, "显示底栏背景", px(cx), px(y), px(150), px(22), font, ID_CHK_SHOW_BG);
        state.chk_show_border = create_checkbox(hwnd, "显示底栏边框", px(cx + 168), px(y), px(150), px(22), font, ID_CHK_SHOW_BORDER);
        t0.extend([state.chk_show_bg, state.chk_show_border]);
        y += 30;

        let (l, sl, lb) = create_slider_row(hwnd, "背景透明度", cx, y, 360, px, font, ID_SLIDER_OPACITY, 0, 255, 25);
        state.slider_opacity = sl;
        state.lbl_opacity = lb;
        state.value_labels.push(lb);
        t0.extend([l, sl, lb]);
        y += 32;

        state.chk_show_labels = create_checkbox(hwnd, "悬停显示名称与备注", px(cx), px(y), px(176), px(22), font, ID_CHK_SHOW_LABELS);
        state.chk_show_hint = create_checkbox(hwnd, "桌面隐藏态微光指示条", px(cx + 190), px(y), px(190), px(22), font, ID_CHK_SHOW_HINT);
        t0.extend([state.chk_show_labels, state.chk_show_hint]);

        // ===== TAB 1: 行为与隐藏 =====
        let t1 = &mut state.tab_controls[1];
        y = 112;
        state.chk_auto_hide = create_checkbox(hwnd, "顶部自动隐藏", px(cx), px(y), px(200), px(22), font, ID_CHK_AUTO_HIDE);
        let btn_toggle = create_button(hwnd, "立即显示 / 隐藏 Dock", px(cx + 318), px(y - 3), px(162), px(28), font, ID_BTN_TOGGLE_SHOW, false);
        t1.extend([state.chk_auto_hide, btn_toggle]);
        y += 32;

        state.chk_desktop_only = create_checkbox(hwnd, "仅在桌面时鼠标触发弹出（非桌面不弹出）", px(cx), px(y), px(340), px(22), font, ID_CHK_DESKTOP_ONLY);
        t1.push(state.chk_desktop_only);
        y += 32;

        state.chk_fullscreen = create_checkbox(hwnd, "全屏 / 最大化窗口时自动隐藏避让", px(cx), px(y), px(340), px(22), font, ID_CHK_FULLSCREEN);
        t1.push(state.chk_fullscreen);
        y += 34;

        let (l, sl, lb) = create_slider_row(hwnd, "隐藏延迟", cx, y, 360, px, font, ID_SLIDER_HIDE_DELAY, 100, 1500, 100);
        state.slider_hide_delay = sl;
        state.lbl_hide_delay = lb;
        state.value_labels.push(lb);
        t1.extend([l, sl, lb]);

        // Card 2: 窗口与快捷键
        y = 312;
        state.chk_top_most = create_checkbox(hwnd, "窗口始终置顶", px(cx), px(y), px(150), px(22), font, ID_CHK_TOP_MOST);
        state.chk_lock_items = create_checkbox(hwnd, "锁定图标防拖拽", px(cx + 168), px(y), px(150), px(22), font, ID_CHK_LOCK_ITEMS);
        state.chk_autostart = create_checkbox(hwnd, "开机自动启动", px(cx + 336), px(y), px(140), px(22), font, ID_CHK_AUTOSTART);
        t1.extend([state.chk_top_most, state.chk_lock_items, state.chk_autostart]);
        y += 38;

        state.chk_hotkey = create_checkbox(hwnd, "启用全局快捷键弹出", px(cx), px(y + 2), px(166), px(22), font, ID_CHK_HOTKEY);
        let combo_hk = CreateWindowExW(
            0,
            to_wide("COMBOBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST,
            px(cx + 178),
            px(y),
            px(180),
            px(160),
            hwnd,
            ID_COMBO_HOTKEY as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(combo_hk, WM_SETFONT, font as WPARAM, 1);
        for preset in HOTKEY_PRESETS {
            let pw = to_wide(preset);
            SendMessageW(combo_hk, CB_ADDSTRING, 0, pw.as_ptr() as LPARAM);
        }
        state.combo_hotkey = combo_hk;
        t1.extend([state.chk_hotkey, combo_hk]);

        // ===== TAB 2: 快捷方式管理 =====
        let t2 = &mut state.tab_controls[2];
        state.list_items = CreateWindowExW(
            0,
            to_wide("LISTBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY,
            px(196),
            px(110),
            px(214),
            px(268),
            hwnd,
            ID_LIST_ITEMS as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.list_items, WM_SETFONT, font as WPARAM, 1);
        t2.push(state.list_items);

        let b_new = create_button(hwnd, "新建", px(196), px(386), px(66), px(27), font, ID_BTN_ITEM_NEW, false);
        let b_sep = create_button(hwnd, "分隔符", px(268), px(386), px(70), px(27), font, ID_BTN_ITEM_SEP, false);
        let b_del = create_button(hwnd, "删除", px(344), px(386), px(66), px(27), font, ID_BTN_ITEM_DEL, false);
        let b_up = create_button(hwnd, "上移 ↑", px(196), px(418), px(104), px(27), font, ID_BTN_ITEM_UP, false);
        let b_dn = create_button(hwnd, "下移 ↓", px(306), px(418), px(104), px(27), font, ID_BTN_ITEM_DOWN, false);
        t2.extend([b_new, b_sep, b_del, b_up, b_dn]);

        let fx = 434;
        let fex = 498;
        let few = 198;
        let mut fy = 114;

        let ln = create_label(hwnd, "名称", px(fx), px(fy + 4), px(60), px(20), font);
        state.edit_item_name = create_edit(hwnd, px(fex), px(fy), px(few), px(25), font, ID_EDIT_ITEM_NAME);
        t2.extend([ln, state.edit_item_name]);
        fy += 38;

        let lt = create_label(hwnd, "目标", px(fx), px(fy + 4), px(60), px(20), font);
        state.edit_item_target = create_edit(hwnd, px(fex), px(fy), px(few - 64), px(25), font, ID_EDIT_ITEM_TARGET);
        let b_brw = create_button(hwnd, "浏览...", px(fex + few - 58), px(fy), px(58), px(25), font, ID_BTN_ITEM_BROWSE, false);
        t2.extend([lt, state.edit_item_target, b_brw]);
        fy += 38;

        let la = create_label(hwnd, "参数", px(fx), px(fy + 4), px(60), px(20), font);
        state.edit_item_args = create_edit(hwnd, px(fex), px(fy), px(few), px(25), font, ID_EDIT_ITEM_ARGS);
        t2.extend([la, state.edit_item_args]);
        fy += 38;

        let lg = create_label(hwnd, "分组", px(fx), px(fy + 4), px(60), px(20), font);
        state.combo_item_group = CreateWindowExW(
            0,
            to_wide("COMBOBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN,
            px(fex),
            px(fy),
            px(few),
            px(160),
            hwnd,
            ID_COMBO_ITEM_GROUP as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.combo_item_group, WM_SETFONT, font as WPARAM, 1);
        t2.extend([lg, state.combo_item_group]);
        fy += 38;

        let lno = create_label(hwnd, "备注", px(fx), px(fy + 4), px(60), px(20), font);
        state.edit_item_note = create_edit(hwnd, px(fex), px(fy), px(few), px(25), font, ID_EDIT_ITEM_NOTE);
        t2.extend([lno, state.edit_item_note]);
        fy += 46;

        let b_save = create_button(hwnd, "保存到选中项", px(fx), px(fy), px(124), px(30), font, ID_BTN_ITEM_SAVE, false);
        let b_add = create_button(hwnd, "添加为新快捷方式", px(fx + 132), px(fy), px(130), px(30), font, ID_BTN_ITEM_ADD, false);
        t2.extend([b_save, b_add]);

        let tip_l = create_label(hwnd, "提示：也可直接从桌面或资源管理器拖入快捷方式 / 文件", px(fx), px(fy + 44), px(262), px(36), font);
        state.muted_labels.push(tip_l);
        t2.push(tip_l);

        // ===== TAB 3: 分组管理 =====
        let t3 = &mut state.tab_controls[3];
        state.chk_show_group_bar = create_checkbox(
            hwnd,
            "在 Dock 顶部显示分组切换条（关闭后仅显示当前选中分组或全部）",
            px(cx),
            px(114),
            px(460),
            px(22),
            font,
            ID_CHK_SHOW_GROUP_BAR,
        );
        let l_ag = create_label(hwnd, "当前显示分组", px(cx), px(152), px(96), px(20), font);
        state.combo_active_group = CreateWindowExW(
            0,
            to_wide("COMBOBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST,
            px(cx + 104),
            px(148),
            px(210),
            px(160),
            hwnd,
            ID_COMBO_ACTIVE_GROUP as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.combo_active_group, WM_SETFONT, font as WPARAM, 1);
        t3.extend([state.chk_show_group_bar, l_ag, state.combo_active_group]);

        state.list_groups = CreateWindowExW(
            0,
            to_wide("LISTBOX").as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY,
            px(cx),
            px(244),
            px(268),
            px(168),
            hwnd,
            ID_LIST_GROUPS as isize as _,
            hinstance,
            ptr::null(),
        );
        SendMessageW(state.list_groups, WM_SETFONT, font as WPARAM, 1);

        let l_gn = create_label(hwnd, "分组名称", px(cx + 286), px(246), px(120), px(20), font);
        state.edit_group = create_edit(hwnd, px(cx + 286), px(270), px(190), px(26), font, ID_EDIT_GROUP);
        let b_ga = create_button(hwnd, "添加新分组", px(cx + 286), px(306), px(190), px(30), font, ID_BTN_ADD_GROUP, false);
        let b_gr = create_button(hwnd, "重命名选中分组", px(cx + 286), px(344), px(190), px(30), font, ID_BTN_RENAME_GROUP, false);
        let b_gd = create_button(hwnd, "删除选中分组", px(cx + 286), px(382), px(190), px(30), font, ID_BTN_DEL_GROUP, false);
        t3.extend([state.list_groups, l_gn, state.edit_group, b_ga, b_gr, b_gd]);

        // ===== TAB 4: 配置与维护 =====
        let t4 = &mut state.tab_controls[4];
        state.lbl_cfg_path = create_label(hwnd, "", px(cx), px(114), px(480), px(22), font);
        state.muted_labels.push(state.lbl_cfg_path);
        let b_exp = create_button(hwnd, "导出配置文件...", px(cx), px(152), px(114), px(32), font, ID_BTN_EXPORT, false);
        let b_imp = create_button(hwnd, "导入配置文件...", px(cx + 122), px(152), px(114), px(32), font, ID_BTN_IMPORT, false);
        let b_opn = create_button(hwnd, "打开配置文件", px(cx + 244), px(152), px(114), px(32), font, ID_BTN_OPEN_CFG, false);
        let b_rel = create_button(hwnd, "重新加载配置", px(cx + 366), px(152), px(114), px(32), font, ID_BTN_RELOAD_CFG, false);
        t4.extend([state.lbl_cfg_path, b_exp, b_imp, b_opn, b_rel]);

        let b_rst = create_button(hwnd, "恢复默认外观设置（保留快捷方式与分组）", px(cx), px(262), px(280), px(32), font, ID_BTN_RESET, false);
        let b_res = create_button(hwnd, "重新启动 RustDock", px(cx + 292), px(262), px(188), px(32), font, ID_BTN_RESTART, false);
        let l_tip4 = create_label(
            hwnd,
            "提示：便携模式下可将 config.toml 放在 rust-dock.exe 同目录自动读取。",
            px(cx),
            px(308),
            px(480),
            px(22),
            font,
        );
        state.muted_labels.push(l_tip4);
        t4.extend([b_rst, b_res, l_tip4]);

        // Footer button (always visible)
        create_button(hwnd, "完成", px(616), px(452), px(100), px(32), font, ID_BTN_OK, true);

        state.sync_controls();
        state.apply_tab_visibility();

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

unsafe fn create_label(
    parent: HWND,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
) -> HWND {
    let cls = to_wide("STATIC");
    let txt = to_wide(text);
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD,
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
unsafe fn create_edit(
    parent: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    id: i32,
) -> HWND {
    let cls = to_wide("EDIT");
    let ctrl = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        cls.as_ptr(),
        ptr::null(),
        WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL,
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
unsafe fn create_slider_row(
    parent: HWND,
    label: &str,
    x: i32,
    y: i32,
    slider_w: i32,
    px: impl Fn(i32) -> i32,
    font: HFONT,
    id: i32,
    min: i32,
    max: i32,
    page: i32,
) -> (HWND, HWND, HWND) {
    let static_cls = to_wide("STATIC");
    let lbl_txt = to_wide(label);
    let lbl = CreateWindowExW(
        0,
        static_cls.as_ptr(),
        lbl_txt.as_ptr(),
        WS_CHILD,
        px(x),
        px(y + 3),
        px(76),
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
        WS_CHILD | WS_TABSTOP | TBS_NOTICKS,
        px(x + 80),
        px(y),
        px(slider_w),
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
        WS_CHILD | SS_RIGHT,
        px(x + 80 + slider_w + 4),
        px(y + 3),
        px(58),
        px(20),
        parent,
        ptr::null_mut(),
        GetModuleHandleW(ptr::null()),
        ptr::null(),
    );
    SendMessageW(val_lbl, WM_SETFONT, font as WPARAM, 1);

    (lbl, slider, val_lbl)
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
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX,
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

fn read_selected_listbox_text(hwnd: HWND) -> Option<String> {
    let sel = unsafe { SendMessageW(hwnd, LB_GETCURSEL, 0, 0) } as isize;
    if sel < 0 {
        return None;
    }
    let len = unsafe { SendMessageW(hwnd, LB_GETTEXTLEN, sel as usize, 0) };
    if len <= 0 {
        return None;
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    unsafe { SendMessageW(hwnd, LB_GETTEXT, sel as usize, buf.as_mut_ptr() as LPARAM) };
    Some(from_wide(&buf))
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

    // Sidebar background (#EAF0F7)
    let sb = create_rounded_rect_path(0.0, 0.0, 162.0 * s, 540.0 * s, 0.0);
    if !sb.is_null() {
        let mut fill: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(argb(255, 234, 240, 247), &mut fill);
        if !fill.is_null() {
            GdipFillPath(g, fill as *mut GpBrush, sb);
            GdipDeleteBrush(fill as *mut GpBrush);
        }
        GdipDeletePath(sb);
    }
    let mut div_pen: *mut GpPen = ptr::null_mut();
    GdipCreatePen1(argb(255, 218, 226, 238), 1.0 * s, UNIT_PIXEL, &mut div_pen);
    if !div_pen.is_null() {
        GdipDrawLine(g, div_pen, 162.0 * s, 0.0, 162.0 * s, 540.0 * s);
        GdipDeletePen(div_pen);
    }

    // Sidebar brand header
    draw_text(g, "RustDock", 20.0 * s, 18.0 * s, 128.0 * s, 26.0 * s, 17.5 * s, true, argb(255, 15, 23, 42));
    draw_text(g, "v0.4.0 · 轻量桌面 Dock", 20.0 * s, 42.0 * s, 134.0 * s, 18.0 * s, 10.5 * s, false, argb(255, 100, 116, 139));

    // Sidebar tab items
    for (i, title) in TAB_TITLES.iter().enumerate() {
        let ty = (76 + i as i32 * 44) as f32 * s;
        let th = 36.0 * s;
        let active = i == state.active_tab;
        if active {
            let pill = create_rounded_rect_path(10.0 * s, ty, 142.0 * s, th, 8.0 * s);
            if !pill.is_null() {
                let mut fill: *mut GpSolidFill = ptr::null_mut();
                GdipCreateSolidFill(argb(255, 255, 255, 255), &mut fill);
                if !fill.is_null() {
                    GdipFillPath(g, fill as *mut GpBrush, pill);
                    GdipDeleteBrush(fill as *mut GpBrush);
                }
                GdipDeletePath(pill);
            }
            let bar = create_rounded_rect_path(12.0 * s, ty + 9.0 * s, 3.5 * s, 18.0 * s, 2.0 * s);
            if !bar.is_null() {
                let mut accent: *mut GpSolidFill = ptr::null_mut();
                GdipCreateSolidFill(argb(255, 37, 99, 235), &mut accent);
                if !accent.is_null() {
                    GdipFillPath(g, accent as *mut GpBrush, bar);
                    GdipDeleteBrush(accent as *mut GpBrush);
                }
                GdipDeletePath(bar);
            }
        }
        draw_text_vcenter(
            g,
            title,
            24.0 * s,
            ty,
            124.0 * s,
            th,
            13.0 * s,
            active,
            if active {
                argb(255, 29, 78, 216)
            } else {
                argb(255, 51, 65, 85)
            },
        );
    }

    // Active tab page header
    draw_text(
        g,
        TAB_TITLES[state.active_tab],
        182.0 * s,
        16.0 * s,
        420.0 * s,
        26.0 * s,
        17.0 * s,
        true,
        argb(255, 15, 23, 42),
    );
    draw_text(
        g,
        TAB_SUBTITLES[state.active_tab],
        182.0 * s,
        41.0 * s,
        520.0 * s,
        18.0 * s,
        11.5 * s,
        false,
        argb(255, 100, 116, 139),
    );

    // Tab-specific Fluent cards
    match state.active_tab {
        0 => {
            draw_card(g, 182.0 * s, 72.0 * s, 534.0 * s, 234.0 * s, "图标与缩放动画", s);
            draw_card(g, 182.0 * s, 318.0 * s, 534.0 * s, 122.0 * s, "背景与标签样式", s);
        }
        1 => {
            draw_card(g, 182.0 * s, 72.0 * s, 534.0 * s, 190.0 * s, "自动隐藏与窗口避让", s);
            draw_card(g, 182.0 * s, 274.0 * s, 534.0 * s, 146.0 * s, "窗口行为与全局快捷键", s);
        }
        2 => {
            draw_card(g, 182.0 * s, 72.0 * s, 240.0 * s, 384.0 * s, "已有快捷方式", s);
            draw_card(g, 426.0 * s, 72.0 * s, 290.0 * s, 384.0 * s, "编辑 / 添加快捷方式", s);
        }
        3 => {
            draw_card(g, 182.0 * s, 72.0 * s, 534.0 * s, 122.0 * s, "Dock 分组栏显示", s);
            draw_card(g, 182.0 * s, 206.0 * s, 534.0 * s, 224.0 * s, "自定义分组列表", s);
        }
        4 => {
            draw_card(g, 182.0 * s, 72.0 * s, 534.0 * s, 136.0 * s, "配置文件导入与导出", s);
            draw_card(g, 182.0 * s, 222.0 * s, 534.0 * s, 136.0 * s, "系统维护与重置", s);
        }
        _ => {}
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

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text_vcenter(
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
        let mut fmt: *mut GpStringFormat = ptr::null_mut();
        GdipCreateStringFormat(0, 0, &mut fmt);
        if !fmt.is_null() {
            GdipSetStringFormatLineAlign(fmt, STRING_ALIGNMENT_CENTER);
        }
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
            GdipDrawString(g, wide.as_ptr(), -1, font, &rect, fmt, brush as *const GpBrush);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
        if !fmt.is_null() {
            GdipDeleteStringFormat(fmt);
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
        WM_LBUTTONDOWN => {
            let lx = (lparam & 0xFFFF) as i16 as f32;
            let ly = ((lparam >> 16) & 0xFFFF) as i16 as f32;
            let s = state.dpi_scale;
            if lx >= 8.0 * s && lx <= 156.0 * s {
                for i in 0..TAB_COUNT {
                    let ty = (76 + i as i32 * 44) as f32 * s;
                    if ly >= ty && ly <= ty + 36.0 * s {
                        state.switch_tab(i, hwnd);
                        break;
                    }
                }
            }
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as _;
            let ctrl = lparam as HWND;
            SetBkMode(hdc, TRANSPARENT as i32);
            SetBkColor(hdc, CARD_REF);
            if state.value_labels.contains(&ctrl) {
                SetTextColor(hdc, ACCENT_REF);
            } else if state.muted_labels.contains(&ctrl) {
                SetTextColor(hdc, MUTED_REF);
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
