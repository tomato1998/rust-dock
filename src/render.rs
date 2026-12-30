use crate::config::{effective_colors, ItemKind};
use crate::dock::{DockLayout, DockRuntime};
use crate::gdiplus::{
    argb, create_rounded_rect_path, GdipCreateBitmapFromScan0, GdipCreateFont,
    GdipCreateFontFamilyFromName, GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill,
    GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDeleteStringFormat, GdipDisposeImage,
    GdipDrawImageRect, GdipDrawLine, GdipDrawPath, GdipDrawString, GdipFillEllipse, GdipFillPath,
    GdipGetGenericFontFamilySansSerif, GdipSetInterpolationMode, GdipSetPixelOffsetMode,
    GdipSetSmoothingMode, GdipSetStringFormatAlign, GdipSetStringFormatLineAlign,
    GdipSetTextRenderingHint, GpBitmap, GpBrush, GpFont, GpFontFamily, GpGraphics, GpPen,
    GpSolidFill, GpStringFormat, LayeredSurface, RectF, FONT_STYLE_BOLD,
    INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC, PIXEL_FORMAT_32BPP_PARGB,
    PIXEL_OFFSET_MODE_HIGH_QUALITY, SMOOTHING_MODE_HIGH_QUALITY, STRING_ALIGNMENT_CENTER,
    TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT, UNIT_PIXEL,
};
use crate::win_util::to_wide;
use std::ptr;

pub fn render_dock(surface: &mut LayeredSurface, rt: &DockRuntime, layout: &DockLayout) {
    if !surface.ensure_size(layout.win_w, layout.win_h) {
        return;
    }
    surface.clear();

    let s = rt.dpi_scale;
    let is_hidden = rt.slide_progress <= 0.005;

    unsafe {
        let mut g: *mut GpGraphics = ptr::null_mut();
        if GdipCreateFromHDC(surface.hdc(), &mut g) != 0 || g.is_null() {
            return;
        }
        GdipSetSmoothingMode(g, SMOOTHING_MODE_HIGH_QUALITY);
        GdipSetInterpolationMode(g, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
        GdipSetPixelOffsetMode(g, PIXEL_OFFSET_MODE_HIGH_QUALITY);
        GdipSetTextRenderingHint(g, TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT);

        let theme = effective_colors(&rt.config.appearance);
        let bg_rgb = theme.bg;
        let border_rgb = theme.border;
        let text_rgb = theme.text;

        if is_hidden {
            let trigger_left = (layout.win_w as f32 - layout.trigger_w) * 0.5;
            paint_alpha_hit_strip(
                surface,
                trigger_left.floor().max(0.0) as i32,
                0,
                layout.trigger_w.ceil() as i32,
                layout.trigger_h.ceil() as i32,
            );

            if rt.config.appearance.show_hide_hint {
                let pill_w = 56.0 * s;
                let pill_h = 3.0 * s;
                let pill_x = (layout.win_w as f32 - pill_w) * 0.5;
                let pill_y = 2.0 * s;
                let path = create_rounded_rect_path(pill_x, pill_y, pill_w, pill_h, pill_h * 0.5);
                if !path.is_null() {
                    let mut brush: *mut GpSolidFill = ptr::null_mut();
                    GdipCreateSolidFill(argb(135, 230, 240, 255), &mut brush);
                    if !brush.is_null() {
                        GdipFillPath(g, brush as *mut GpBrush, path);
                        GdipDeleteBrush(brush as *mut GpBrush);
                    }
                    GdipDeletePath(path);
                }
            }

            GdipDeleteGraphics(g);
            return;
        }

        // Draw group tab pills when custom groups exist
        if !layout.group_tabs.is_empty() {
            for tab in &layout.group_tabs {
                let ty = tab.y + layout.y_offset;
                paint_alpha_hit_strip(
                    surface,
                    tab.x.floor().max(0.0) as i32,
                    ty.floor().max(0.0) as i32,
                    tab.width.ceil() as i32,
                    tab.height.ceil() as i32,
                );
                let path = create_rounded_rect_path(
                    tab.x,
                    ty,
                    tab.width,
                    tab.height,
                    tab.height * 0.5,
                );
                if !path.is_null() {
                    let fill = if tab.active {
                        argb(215, 37, 99, 235)
                    } else {
                        argb(115, 18, 22, 32)
                    };
                    let mut brush: *mut GpSolidFill = ptr::null_mut();
                    GdipCreateSolidFill(fill, &mut brush);
                    if !brush.is_null() {
                        GdipFillPath(g, brush as *mut GpBrush, path);
                        GdipDeleteBrush(brush as *mut GpBrush);
                    }
                    GdipDeletePath(path);
                }
                draw_tab_label(
                    g,
                    &tab.label,
                    tab.x,
                    ty,
                    tab.width,
                    tab.height,
                    11.0 * s,
                    tab.active,
                );
            }
        }

        let sx = layout.shelf_x;
        let sy = layout.shelf_y + layout.y_offset;
        let sw = layout.shelf_w;
        let sh = layout.shelf_h;
        let radius = (rt.config.appearance.corner_radius as f32) * s;

        paint_alpha_hit_strip(
            surface,
            sx.floor().max(0.0) as i32,
            sy.floor().max(0.0) as i32,
            sw.ceil() as i32,
            sh.ceil() as i32,
        );

        let show_bg = rt.config.appearance.show_background && rt.config.appearance.opacity > 0;
        let show_border = show_bg && rt.config.appearance.show_border;

        if show_bg {
            for pass in 0..3 {
                let expand = (pass as f32 + 1.0) * 3.5 * s;
                let alpha = match pass {
                    0 => 38,
                    1 => 22,
                    _ => 10,
                };
                let shadow_path = create_rounded_rect_path(
                    sx - expand * 0.4,
                    sy + (pass as f32 + 1.0) * 2.0 * s,
                    sw + expand * 0.8,
                    sh + expand * 0.45,
                    radius + expand * 0.3,
                );
                if !shadow_path.is_null() {
                    let mut brush: *mut GpSolidFill = ptr::null_mut();
                    GdipCreateSolidFill(argb(alpha, 0, 0, 0), &mut brush);
                    if !brush.is_null() {
                        GdipFillPath(g, brush as *mut GpBrush, shadow_path);
                        GdipDeleteBrush(brush as *mut GpBrush);
                    }
                    GdipDeletePath(shadow_path);
                }
            }

            let shelf_path = create_rounded_rect_path(sx, sy, sw, sh, radius);
            if !shelf_path.is_null() {
                let mut bg_brush: *mut GpSolidFill = ptr::null_mut();
                GdipCreateSolidFill(
                    argb(rt.config.appearance.opacity, bg_rgb.0, bg_rgb.1, bg_rgb.2),
                    &mut bg_brush,
                );
                if !bg_brush.is_null() {
                    GdipFillPath(g, bg_brush as *mut GpBrush, shelf_path);
                    GdipDeleteBrush(bg_brush as *mut GpBrush);
                }

                if show_border {
                    let mut border_pen: *mut GpPen = ptr::null_mut();
                    GdipCreatePen1(
                        argb(120, border_rgb.0, border_rgb.1, border_rgb.2),
                        1.0 * s,
                        UNIT_PIXEL,
                        &mut border_pen,
                    );
                    if !border_pen.is_null() {
                        GdipDrawPath(g, border_pen, shelf_path);
                        GdipDeletePen(border_pen);
                    }
                }
                GdipDeletePath(shelf_path);
            }
        }

        if layout.slots.is_empty() {
            let hint = if rt.config.dock.active_group.is_empty() {
                "拖入快捷方式或文件到此处"
            } else {
                "当前分组为空，可拖入文件创建"
            };
            draw_shadowed_text(
                g,
                hint,
                sx + sw * 0.5,
                sy + sh * 0.5 - 10.0 * s,
                sw,
                12.5 * s,
                false,
                if show_bg { text_rgb } else { (255, 255, 255) },
            );
        }

        let active_drag = rt.drag_state.as_ref().filter(|d| d.active);
        for slot in &layout.slots {
            let item = &rt.config.items[slot.item_index];
            let iy = slot.y + layout.y_offset;

            if item.kind == ItemKind::Separator {
                let cx = slot.x + slot.width * 0.5;
                if show_bg {
                    let mut pen: *mut GpPen = ptr::null_mut();
                    GdipCreatePen1(
                        argb(95, border_rgb.0, border_rgb.1, border_rgb.2),
                        (1.5 * s).max(1.0),
                        UNIT_PIXEL,
                        &mut pen,
                    );
                    if !pen.is_null() {
                        GdipDrawLine(g, pen, cx, iy, cx, iy + slot.height);
                        GdipDeletePen(pen);
                    }
                } else {
                    let mut shadow_pen: *mut GpPen = ptr::null_mut();
                    GdipCreatePen1(
                        argb(95, 0, 0, 0),
                        (2.0 * s).max(1.0),
                        UNIT_PIXEL,
                        &mut shadow_pen,
                    );
                    if !shadow_pen.is_null() {
                        GdipDrawLine(
                            g,
                            shadow_pen,
                            cx + 1.0,
                            iy + 1.0,
                            cx + 1.0,
                            iy + slot.height + 1.0,
                        );
                        GdipDeletePen(shadow_pen);
                    }
                    let mut light_pen: *mut GpPen = ptr::null_mut();
                    GdipCreatePen1(
                        argb(135, 255, 255, 255),
                        (1.5 * s).max(1.0),
                        UNIT_PIXEL,
                        &mut light_pen,
                    );
                    if !light_pen.is_null() {
                        GdipDrawLine(g, light_pen, cx, iy, cx, iy + slot.height);
                        GdipDeletePen(light_pen);
                    }
                }
                continue;
            }

            let is_dragged = active_drag.is_some_and(|d| d.item_index == slot.item_index);
            let bounce_y = rt.bounce_offset_px(slot.item_index);

            let (draw_x, draw_y) = if is_dragged {
                let drag = active_drag.unwrap();
                let max_x = (layout.win_w as f32 - slot.width - 8.0 * s).max(0.0);
                let max_y = (layout.win_h as f32 - slot.height - 26.0 * s).max(0.0);
                (
                    (drag.curr_x - slot.width * 0.5).clamp(8.0 * s, max_x),
                    (drag.curr_y - slot.height * 0.5).clamp(0.0, max_y),
                )
            } else {
                (slot.x, iy + bounce_y)
            };

            if let Some(Some(icon)) = rt.icons.get(slot.item_index) {
                let mut bmp: *mut GpBitmap = ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    icon.width,
                    icon.height,
                    icon.width * 4,
                    PIXEL_FORMAT_32BPP_PARGB,
                    icon.bgra_premul.as_ptr() as *mut u8,
                    &mut bmp,
                ) == 0
                    && !bmp.is_null()
                {
                    GdipDrawImageRect(g, bmp, draw_x, draw_y, slot.width, slot.height);
                    GdipDisposeImage(bmp);
                }
            }

            if is_dragged && active_drag.is_some_and(|d| d.will_remove) {
                draw_remove_badge(g, draw_x + slot.width, draw_y, s);
                draw_shadowed_text(
                    g,
                    "松手移除",
                    draw_x + slot.width * 0.5,
                    draw_y + slot.height + 4.0 * s,
                    layout.win_w as f32,
                    12.0 * s,
                    true,
                    (255, 110, 110),
                );
            }
        }

        // 2-line borderless floating hover label: Software Name + optional Note
        if rt.config.appearance.show_labels && active_drag.is_none() {
            if let Some(idx) = rt.hovered_index {
                if let Some(slot) = layout.slots.iter().find(|sl| sl.item_index == idx) {
                    if let Some(item) = rt.config.items.get(idx) {
                        if item.kind == ItemKind::App && !item.name.is_empty() {
                            let center_x = slot.x + slot.width * 0.5;
                            let top_y = slot.y + layout.y_offset + slot.height + 6.0 * s;
                            let main_rgb = if show_bg { text_rgb } else { (255, 255, 255) };
                            draw_shadowed_text(
                                g,
                                &item.name,
                                center_x,
                                top_y,
                                layout.win_w as f32 - 16.0 * s,
                                13.0 * s,
                                true,
                                main_rgb,
                            );
                            let note = item.note.trim();
                            if !note.is_empty() {
                                let note_rgb = if show_bg { text_rgb } else { (216, 230, 255) };
                                draw_shadowed_text(
                                    g,
                                    note,
                                    center_x,
                                    top_y + 18.0 * s,
                                    layout.win_w as f32 - 16.0 * s,
                                    11.5 * s,
                                    false,
                                    note_rgb,
                                );
                            }
                        }
                    }
                }
            }
        }

        GdipDeleteGraphics(g);
    }
}

unsafe fn draw_remove_badge(g: *mut GpGraphics, right_x: f32, top_y: f32, dpi_scale: f32) {
    let d = 18.0 * dpi_scale;
    let bx = right_x - d * 0.65;
    let by = (top_y - d * 0.2).max(1.0);

    let mut bg: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(argb(235, 224, 56, 56), &mut bg);
    if !bg.is_null() {
        GdipFillEllipse(g, bg as *mut GpBrush, bx, by, d, d);
        GdipDeleteBrush(bg as *mut GpBrush);
    }

    let mut pen: *mut GpPen = ptr::null_mut();
    GdipCreatePen1(
        argb(255, 255, 255, 255),
        (2.0 * dpi_scale).max(1.5),
        UNIT_PIXEL,
        &mut pen,
    );
    if !pen.is_null() {
        let pad = d * 0.30;
        GdipDrawLine(g, pen, bx + pad, by + pad, bx + d - pad, by + d - pad);
        GdipDrawLine(g, pen, bx + d - pad, by + pad, bx + pad, by + d - pad);
        GdipDeletePen(pen);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_tab_label(
    g: *mut GpGraphics,
    text: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    size_px: f32,
    active: bool,
) {
    let (family, font) = create_ui_font(size_px, active);
    if font.is_null() {
        if !family.is_null() {
            GdipDeleteFontFamily(family);
        }
        return;
    }
    let mut fmt: *mut GpStringFormat = ptr::null_mut();
    GdipCreateStringFormat(0, 0, &mut fmt);
    if !fmt.is_null() {
        GdipSetStringFormatAlign(fmt, STRING_ALIGNMENT_CENTER);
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
    GdipCreateSolidFill(
        if active {
            argb(255, 255, 255, 255)
        } else {
            argb(235, 240, 245, 255)
        },
        &mut brush,
    );
    if !brush.is_null() {
        GdipDrawString(
            g,
            wide.as_ptr(),
            -1,
            font,
            &rect,
            fmt,
            brush as *const GpBrush,
        );
        GdipDeleteBrush(brush as *mut GpBrush);
    }
    if !fmt.is_null() {
        GdipDeleteStringFormat(fmt);
    }
    GdipDeleteFont(font);
    if !family.is_null() {
        GdipDeleteFontFamily(family);
    }
}

fn paint_alpha_hit_strip(surface: &mut LayeredSurface, x: i32, y: i32, w: i32, h: i32) {
    let bits = surface.bits_mut();
    if bits.is_null() {
        return;
    }
    let sw = surface.width();
    let sh = surface.height();
    let x0 = x.clamp(0, sw);
    let y0 = y.clamp(0, sh);
    let x1 = (x + w).clamp(0, sw);
    let y1 = (y + h).clamp(0, sh);
    unsafe {
        for py in y0..y1 {
            let row = (py * sw * 4) as isize;
            for px in x0..x1 {
                let a_ptr = bits.offset(row + (px * 4 + 3) as isize);
                if *a_ptr == 0 {
                    *a_ptr = 1;
                }
            }
        }
    }
}

unsafe fn create_ui_font(size_px: f32, bold: bool) -> (*mut GpFontFamily, *mut GpFont) {
    let family_name = to_wide("Microsoft YaHei UI");
    let mut family: *mut GpFontFamily = ptr::null_mut();
    if GdipCreateFontFamilyFromName(family_name.as_ptr(), ptr::null_mut(), &mut family) != 0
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
    (family, font)
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_shadowed_text(
    g: *mut GpGraphics,
    text: &str,
    center_x: f32,
    top_y: f32,
    max_width: f32,
    size_px: f32,
    bold: bool,
    rgb: (u8, u8, u8),
) {
    let (family, font) = create_ui_font(size_px, bold);
    if font.is_null() {
        if !family.is_null() {
            GdipDeleteFontFamily(family);
        }
        return;
    }
    let mut fmt: *mut GpStringFormat = ptr::null_mut();
    GdipCreateStringFormat(0, 0, &mut fmt);
    if !fmt.is_null() {
        GdipSetStringFormatAlign(fmt, STRING_ALIGNMENT_CENTER);
        GdipSetStringFormatLineAlign(fmt, STRING_ALIGNMENT_CENTER);
    }

    let w = max_width.max(120.0);
    let h = size_px * 1.65;
    let wide = to_wide(text);

    let mut shadow_brush: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(argb(180, 0, 0, 0), &mut shadow_brush);
    if !shadow_brush.is_null() {
        for (ox, oy) in [(0.0f32, 1.5f32), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.5)] {
            let sr = RectF {
                x: center_x - w * 0.5 + ox,
                y: top_y + oy,
                width: w,
                height: h,
            };
            GdipDrawString(
                g,
                wide.as_ptr(),
                -1,
                font,
                &sr,
                fmt,
                shadow_brush as *const GpBrush,
            );
        }
        GdipDeleteBrush(shadow_brush as *mut GpBrush);
    }

    let rect = RectF {
        x: center_x - w * 0.5,
        y: top_y,
        width: w,
        height: h,
    };
    let mut text_brush: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(argb(255, rgb.0, rgb.1, rgb.2), &mut text_brush);
    if !text_brush.is_null() {
        GdipDrawString(
            g,
            wide.as_ptr(),
            -1,
            font,
            &rect,
            fmt,
            text_brush as *const GpBrush,
        );
        GdipDeleteBrush(text_brush as *mut GpBrush);
    }

    if !fmt.is_null() {
        GdipDeleteStringFormat(fmt);
    }
    GdipDeleteFont(font);
    if !family.is_null() {
        GdipDeleteFontFamily(family);
    }
}
