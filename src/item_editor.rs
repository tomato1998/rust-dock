use crate::config::DockItem;
use crate::gdiplus::{
    argb, create_rounded_rect_path, GdipCreateFont, GdipCreateFontFamilyFromName,
    GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawPath,
    GdipDrawString, GdipFillPath, GdipGetGenericFontFamilySansSerif, GdipSetSmoothingMode,
    GdipSetTextRenderingHint, GpBrush, GpFont, GpFontFamily, GpGraphics, GpPen, GpSolidFill,
    RectF, FONT_STYLE_BOLD, SMOOTHING_MODE_HIGH_QUALITY, TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT,
    UNIT_PIXEL,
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
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, GWLP_USERDATA, IDC_ARROW,
    SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_NCCREATE, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_CAPTION,
    WS_CHILD, WS_EX_CLIENTEDGE, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub const WM_ITEM_EDITED: u32 = WM_APP + 6;
pub const WM_ITEM_EDITOR_CLOSED: u32 = WM_APP + 7;

const CB_ADDSTRING: u32 = 0x0143;
const CBS_DROPDOWN: u32 = 0x0002;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const ES_AUTOHSCROLL: u32 = 0x0080;

const ID_EDIT_NAME: i32 = 501;
const ID_EDIT_NOTE: i32 = 502;
const ID_COMBO_GROUP: i32 = 503;
const ID_EDIT_TARGET: i32 = 504;
const ID_EDIT_ARGS: i32 = 505;
const ID_BTN_SAVE: i32 = 510;
const ID_BTN_CANCEL: i32 = 511;

const CANVAS_REF: u32 = 0x00F9_F5F3; // #F3F5F9
const CARD_REF: u32 = 0x00FF_FFFF; // #FFFFFF

struct EditorState {
    dock_hwnd: HWND,
    item_index: usize,
    base_item: DockItem,
    dpi_scale: f32,
    font: HFONT,
    owns_font: bool,
    canvas_brush: HBRUSH,
    card_brush: HBRUSH,
    edit_name: HWND,
    edit_note: HWND,
    combo_group: HWND,
    edit_target: HWND,
    edit_args: HWND,
}

pub struct EditedItemPayload {
    pub index: usize,
    pub item: DockItem,
}

pub fn open(
    existing: HWND,
    dock_hwnd: HWND,
    item_index: usize,
    item: &DockItem,
    groups: &[String],
    dpi_scale: f32,
) -> HWND {
    if !existing.is_null() {
        unsafe { DestroyWindow(existing) };
    }

    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("RustDockItemEditorClass");
        let title = to_wide("编辑图标属性");

        let canvas_brush = CreateSolidBrush(CANVAS_REF);
        let card_brush = CreateSolidBrush(CARD_REF);

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(editor_wnd_proc),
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

        let win_w = px(440);
        let win_h = px(352);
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

        let mut state = Box::new(EditorState {
            dock_hwnd,
            item_index,
            base_item: item.clone(),
            dpi_scale: s,
            font,
            owns_font,
            canvas_brush,
            card_brush,
            edit_name: ptr::null_mut(),
            edit_note: ptr::null_mut(),
            combo_group: ptr::null_mut(),
            edit_target: ptr::null_mut(),
            edit_args: ptr::null_mut(),
        });

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            (scr_w - win_w) / 2,
            (scr_h - win_h) / 2,
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            state.as_mut() as *mut EditorState as *mut core::ffi::c_void,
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

        let lx = px(32);
        let ex = px(108);
        let ew = px(282);
        let mut y = 66;

        create_label(hwnd, "名称", lx, px(y + 4), px(70), px(20), font);
        state.edit_name = create_edit(hwnd, &item.name, ex, px(y), ew, px(26), font, ID_EDIT_NAME);
        y += 38;

        create_label(hwnd, "备注", lx, px(y + 4), px(70), px(20), font);
        state.edit_note = create_edit(hwnd, &item.note, ex, px(y), ew, px(26), font, ID_EDIT_NOTE);
        y += 38;

        create_label(hwnd, "分组", lx, px(y + 4), px(70), px(20), font);
        let combo = create_combo(hwnd, ex, px(y), ew, px(160), font, ID_COMBO_GROUP);
        let none_w = to_wide("");
        SendMessageW(combo, CB_ADDSTRING, 0, none_w.as_ptr() as LPARAM);
        for g in groups {
            let gw = to_wide(g);
            SendMessageW(combo, CB_ADDSTRING, 0, gw.as_ptr() as LPARAM);
        }
        let g_val = to_wide(&item.group);
        SetWindowTextW(combo, g_val.as_ptr());
        state.combo_group = combo;
        y += 38;

        create_label(hwnd, "目标路径", lx, px(y + 4), px(70), px(20), font);
        state.edit_target =
            create_edit(hwnd, &item.target, ex, px(y), ew, px(26), font, ID_EDIT_TARGET);
        y += 38;

        create_label(hwnd, "启动参数", lx, px(y + 4), px(70), px(20), font);
        state.edit_args = create_edit(hwnd, &item.args, ex, px(y), ew, px(26), font, ID_EDIT_ARGS);

        create_button(hwnd, "取消", px(226), px(270), px(88), px(32), font, ID_BTN_CANCEL, false);
        create_button(hwnd, "保存", px(322), px(270), px(88), px(32), font, ID_BTN_SAVE, true);

        let _ = Box::into_raw(state);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        hwnd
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
        WS_CHILD | WS_VISIBLE,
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
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    id: i32,
) -> HWND {
    let cls = to_wide("EDIT");
    let txt = to_wide(text);
    let ctrl = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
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
unsafe fn create_combo(
    parent: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: HFONT,
    id: i32,
) -> HWND {
    let cls = to_wide("COMBOBOX");
    let ctrl = CreateWindowExW(
        0,
        cls.as_ptr(),
        ptr::null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN,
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

unsafe fn paint_editor_bg(hdc: *mut core::ffi::c_void, rc: &windows_sys::Win32::Foundation::RECT, state: &EditorState) {
    FillRect(hdc, rc, state.canvas_brush);
    let s = state.dpi_scale;

    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SMOOTHING_MODE_HIGH_QUALITY);
    GdipSetTextRenderingHint(g, TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT);

    // Header
    draw_text(g, "编辑图标属性", 18.0 * s, 12.0 * s, 300.0 * s, 24.0 * s, 15.0 * s, true, argb(255, 15, 23, 42));
    draw_text(g, "备注会在悬停图标时显示在名称下方，分组可直接输入新名称", 18.0 * s, 34.0 * s, 400.0 * s, 18.0 * s, 11.5 * s, false, argb(255, 100, 116, 139));

    // White rounded card
    let card = create_rounded_rect_path(16.0 * s, 54.0 * s, 394.0 * s, 204.0 * s, 10.0 * s);
    if !card.is_null() {
        let mut fill: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(argb(255, 255, 255, 255), &mut fill);
        if !fill.is_null() {
            GdipFillPath(g, fill as *mut GpBrush, card);
            GdipDeleteBrush(fill as *mut GpBrush);
        }
        let mut pen: *mut GpPen = ptr::null_mut();
        GdipCreatePen1(argb(255, 226, 232, 240), 1.0 * s, UNIT_PIXEL, &mut pen);
        if !pen.is_null() {
            GdipDrawPath(g, pen, card);
            GdipDeletePen(pen);
        }
        GdipDeletePath(card);
    }

    GdipDeleteGraphics(g);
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
    if GdipCreateFontFamilyFromName(fname.as_ptr(), ptr::null_mut(), &mut family) != 0 || family.is_null() {
        GdipGetGenericFontFamilySansSerif(&mut family);
    }
    let mut font: *mut GpFont = ptr::null_mut();
    if !family.is_null() {
        GdipCreateFont(family, size_px, if bold { FONT_STYLE_BOLD } else { 0 }, UNIT_PIXEL, &mut font);
    }
    if !font.is_null() {
        let wide = to_wide(text);
        let rect = RectF { x, y, width: w, height: h };
        let mut brush: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(color, &mut brush);
        if !brush.is_null() {
            GdipDrawString(g, wide.as_ptr(), -1, font, &rect, ptr::null(), brush as *const GpBrush);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
        GdipDeleteFont(font);
    }
    if !family.is_null() {
        GdipDeleteFontFamily(family);
    }
}

unsafe extern "system" fn editor_wnd_proc(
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

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EditorState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_editor_bg(hdc, &ps.rcPaint, state);
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as _;
            SetBkMode(hdc, TRANSPARENT as i32);
            SetBkColor(hdc, CARD_REF);
            SetTextColor(hdc, 0x002B_291E);
            state.card_brush as LRESULT
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            match id {
                ID_BTN_SAVE => {
                    let mut updated = state.base_item.clone();
                    updated.name = read_window_text(state.edit_name);
                    updated.note = read_window_text(state.edit_note);
                    updated.group = read_window_text(state.combo_group);
                    updated.target = read_window_text(state.edit_target);
                    updated.args = read_window_text(state.edit_args);
                    let payload = EditedItemPayload {
                        index: state.item_index,
                        item: updated,
                    };
                    if !state.dock_hwnd.is_null() {
                        SendMessageW(
                            state.dock_hwnd,
                            WM_ITEM_EDITED,
                            0,
                            &payload as *const EditedItemPayload as LPARAM,
                        );
                    }
                    DestroyWindow(hwnd);
                }
                ID_BTN_CANCEL => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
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
                SendMessageW(dock_hwnd, WM_ITEM_EDITOR_CLOSED, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
