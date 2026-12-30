use crate::config::{effective_colors, ItemKind};
use crate::dock::{DockLayout, DockRuntime};
use crate::gdiplus::{
    argb, create_rounded_rect_path, GdipCreateBitmapFromScan0, GdipCreateFont,
    GdipCreateFontFamilyFromName, GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill,
    GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDeleteStringFormat, GdipDisposeImage,
    GdipDrawImageRect, GdipDrawLine, GdipDrawPath, GdipDrawString, GdipFillPath,
    GdipGetGenericFontFamilySansSerif, GdipMeasureString, GdipSetInterpolationMode,
    GdipSetPixelOffsetMode, GdipSetSmoothingMode, GdipSetStringFormatAlign,
    GdipSetStringFormatLineAlign, GdipSetTextRenderingHint, GpBitmap, GpBrush, GpFont,
    GpFontFamily, GpGraphics, GpPen, GpSolidFill, GpStringFormat, LayeredSurface, RectF,
    FONT_STYLE_BOLD, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC, PIXEL_FORMAT_32BPP_PARGB,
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
            // Paint a tiny alpha=1 hit strip across the top trigger zone so WM_DROPFILES
            // and hover work even while the dock is completely tucked away.
            let trigger_left = (layout.win_w as f32 - layout.trigger_w) * 0.5;
            paint_alpha_hit_strip(
                surface,
                trigger_left.floor().max(0.0) as i32,
                0,
                layout.trigger_w.ceil() as i32,
                layout.trigger_h.ceil() as i32,
            );

            if rt.config.appearance.show_hide_hint {
                let pill_w = 60.0 * s;
                let pill_h = 3.0 * s;
                let pill_x = (layout.win_w as f32 - pill_w) * 0.5;
                let pill_y = 2.0 * s;
                let path = create_rounded_rect_path(pill_x, pill_y, pill_w, pill_h, pill_h * 0.5);
                if !path.is_null() {
                    let mut brush: *mut GpSolidFill = ptr::null_mut();
                    GdipCreateSolidFill(argb(145, 220, 232, 255), &mut brush);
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

        // Shelf coordinates (with vertical slide offset)
        let sx = layout.shelf_x;
        let sy = layout.shelf_y + layout.y_offset;
        let sw = layout.shelf_w;
        let sh = layout.shelf_h;
        let radius = (rt.config.appearance.corner_radius as f32) * s;

        // Soft multi-pass drop shadow
        for pass in 0..3 {
            let expand = (pass as f32 + 1.0) * 3.5 * s;
            let alpha = match pass {
                0 => 42,
                1 => 24,
                _ => 12,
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

        // Main rounded translucent shelf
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
            GdipDeletePath(shelf_path);
        }

        // Empty hint when no items exist
        if rt.config.items.is_empty() {
            let hint = "拖入快捷方式或文件到此处";
            let rect = RectF {
                x: sx,
                y: sy,
                width: sw,
                height: sh,
            };
            draw_centered_text(g, hint, &rect, 12.5 * s, argb(200, text_rgb.0, text_rgb.1, text_rgb.2));
        }

        // Render items (separators + icons)
        let active_drag = rt.drag_state.as_ref().filter(|d| d.active);
        for slot in &layout.slots {
            let item = &rt.config.items[slot.index];
            let iy = slot.y + layout.y_offset;

            if item.kind == ItemKind::Separator {
                let cx = slot.x + slot.width * 0.5;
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
                continue;
            }

            let is_dragged = active_drag.is_some_and(|d| d.item_index == slot.index);
            let bounce_y = rt.bounce_offset_px(slot.index);

            let (draw_x, draw_y) = if is_dragged {
                let drag = active_drag.unwrap();
                (drag.curr_x - slot.width * 0.5, drag.curr_y - slot.height * 0.5)
            } else {
                (slot.x, iy + bounce_y)
            };

            if is_dragged && active_drag.is_some_and(|d| d.will_remove) {
                let warn_path = create_rounded_rect_path(
                    draw_x - 4.0 * s,
                    draw_y - 4.0 * s,
                    slot.width + 8.0 * s,
                    slot.height + 8.0 * s,
                    10.0 * s,
                );
                if !warn_path.is_null() {
                    let mut warn_brush: *mut GpSolidFill = ptr::null_mut();
                    GdipCreateSolidFill(argb(140, 220, 58, 58), &mut warn_brush);
                    if !warn_brush.is_null() {
                        GdipFillPath(g, warn_brush as *mut GpBrush, warn_path);
                        GdipDeleteBrush(warn_brush as *mut GpBrush);
                    }
                    GdipDeletePath(warn_path);
                }
            }

            if let Some(Some(icon)) = rt.icons.get(slot.index) {
                let mut bmp: *mut GpBitmap = ptr::null_mut();
                let mut ptr_copy = icon.bgra_premul.clone();
                if GdipCreateBitmapFromScan0(
                    icon.width,
                    icon.height,
                    icon.width * 4,
                    PIXEL_FORMAT_32BPP_PARGB,
                    ptr_copy.as_mut_ptr(),
                    &mut bmp,
                ) == 0
                    && !bmp.is_null()
                {
                    GdipDrawImageRect(g, bmp, draw_x, draw_y, slot.width, slot.height);
                    GdipDisposeImage(bmp);
                }
            }
        }

        // Hover tooltip pill below the hovered icon
        if rt.config.appearance.show_labels && active_drag.is_none() {
            if let Some(idx) = rt.hovered_index {
                if let (Some(item), Some(slot)) =
                    (rt.config.items.get(idx), layout.slots.get(idx))
                {
                    if item.kind == ItemKind::App && !item.name.is_empty() {
                        let center_x = slot.x + slot.width * 0.5;
                        let top_y = slot.y + layout.y_offset + slot.height + 8.0 * s;
                        draw_tooltip_pill(
                            g,
                            &item.name,
                            center_x,
                            top_y,
                            layout.win_w as f32,
                            s,
                            bg_rgb,
                            border_rgb,
                            text_rgb,
                        );
                    }
                }
            }
        }

        GdipDeleteGraphics(g);
    }
}

/// Directly writes alpha = 1 into the top hit zone strip so layered window hit-testing
/// and OLE/WM_DROPFILES receive cursor events cleanly without any visible artifact.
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
                *bits.offset(row + (px * 4 + 3) as isize) = 1;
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

unsafe fn draw_centered_text(
    g: *mut GpGraphics,
    text: &str,
    rect: &RectF,
    size_px: f32,
    color: u32,
) {
    let (family, font) = create_ui_font(size_px, false);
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
    let mut brush: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(color, &mut brush);
    if !brush.is_null() {
        GdipDrawString(
            g,
            wide.as_ptr(),
            -1,
            font,
            rect,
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

#[allow(clippy::too_many_arguments)]
unsafe fn draw_tooltip_pill(
    g: *mut GpGraphics,
    text: &str,
    center_x: f32,
    top_y: f32,
    max_win_w: f32,
    dpi_scale: f32,
    bg_rgb: (u8, u8, u8),
    border_rgb: (u8, u8, u8),
    text_rgb: (u8, u8, u8),
) {
    let (family, font) = create_ui_font(12.5 * dpi_scale, true);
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
    let layout_rect = RectF {
        x: 0.0,
        y: 0.0,
        width: max_win_w - 24.0 * dpi_scale,
        height: 40.0 * dpi_scale,
    };
    let mut bbox = RectF::default();
    let mut fitted = 0i32;
    let mut lines = 0i32;
    GdipMeasureString(
        g,
        wide.as_ptr(),
        -1,
        font,
        &layout_rect,
        fmt,
        &mut bbox,
        &mut fitted,
        &mut lines,
    );

    let pad_x = 11.0 * dpi_scale;
    let pad_y = 4.0 * dpi_scale;
    let pill_w = (bbox.width + pad_x * 2.0).max(40.0 * dpi_scale).min(max_win_w - 16.0 * dpi_scale);
    let pill_h = (bbox.height + pad_y * 2.0).max(22.0 * dpi_scale);
    let pill_x = (center_x - pill_w * 0.5).clamp(8.0 * dpi_scale, max_win_w - pill_w - 8.0 * dpi_scale);

    let path = create_rounded_rect_path(pill_x, top_y, pill_w, pill_h, pill_h * 0.5);
    if !path.is_null() {
        let mut bg_brush: *mut GpSolidFill = ptr::null_mut();
        GdipCreateSolidFill(argb(232, bg_rgb.0, bg_rgb.1, bg_rgb.2), &mut bg_brush);
        if !bg_brush.is_null() {
            GdipFillPath(g, bg_brush as *mut GpBrush, path);
            GdipDeleteBrush(bg_brush as *mut GpBrush);
        }

        let mut pen: *mut GpPen = ptr::null_mut();
        GdipCreatePen1(
            argb(135, border_rgb.0, border_rgb.1, border_rgb.2),
            1.0 * dpi_scale,
            UNIT_PIXEL,
            &mut pen,
        );
        if !pen.is_null() {
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
    }

    let text_rect = RectF {
        x: pill_x,
        y: top_y,
        width: pill_w,
        height: pill_h,
    };
    let mut text_brush: *mut GpSolidFill = ptr::null_mut();
    GdipCreateSolidFill(argb(250, text_rgb.0, text_rgb.1, text_rgb.2), &mut text_brush);
    if !text_brush.is_null() {
        GdipDrawString(
            g,
            wide.as_ptr(),
            -1,
            font,
            &text_rect,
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
