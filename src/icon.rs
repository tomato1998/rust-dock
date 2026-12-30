use crate::config::{DockItem, ItemKind};
use crate::gdiplus::{
    GdipCreateBitmapFromScan0, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRect,
    GdipGetImageGraphicsContext, GdipLoadImageFromFile, GdipSetInterpolationMode, GpBitmap,
    GpGraphics, GpImage, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC, PIXEL_FORMAT_32BPP_PARGB,
};
use crate::win_util::to_wide;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use windows_sys::core::GUID;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SHGFI_SYSICONINDEX,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetIconInfo, HICON, ICONINFO,
};

const SHIL_EXTRALARGE: i32 = 2; // 48x48
const SHIL_JUMBO: i32 = 4; // 256x256
const ILD_TRANSPARENT: u32 = 0x00000001;

const IID_IIMAGE_LIST: GUID = GUID {
    data1: 0x46EB5926,
    data2: 0x582E,
    data3: 0x4017,
    data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
};

#[repr(C)]
struct ComObject {
    vtable: *const *const c_void,
}

type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type GetIconFn = unsafe extern "system" fn(*mut c_void, i32, u32, *mut HICON) -> i32;

#[derive(Clone)]
pub struct CachedIcon {
    pub width: i32,
    pub height: i32,
    pub bgra_premul: Vec<u8>,
}

pub fn load_item_icon(item: &DockItem, desired_size: i32, roundness_pct: u8) -> Option<CachedIcon> {
    if item.kind == ItemKind::Separator {
        return None;
    }

    let size = desired_size.clamp(32, 256);

    let mut icon = if !item.icon.trim().is_empty() {
        load_custom_icon(item.icon.trim(), size)
    } else {
        None
    };
    if icon.is_none() {
        icon = load_shell_icon(item.target.trim(), size);
    }
    let mut cached = icon.unwrap_or_else(|| create_placeholder_icon(size));
    apply_rounded_corners(&mut cached, roundness_pct);
    Some(cached)
}

/// Applies a smooth anti-aliased rounded-rectangle SDF alpha mask to a premultiplied
/// BGRA icon so square app icons gain clean rounded corners without jagged edges.
pub fn apply_rounded_corners(icon: &mut CachedIcon, roundness_pct: u8) {
    if roundness_pct == 0 || icon.width <= 0 || icon.height <= 0 {
        return;
    }
    let w = icon.width as f32;
    let h = icon.height as f32;
    let r = (w.min(h) * (roundness_pct.min(50) as f32 / 100.0)).max(0.0);
    if r <= 0.5 {
        return;
    }
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let bx = half_w - r;
    let by = half_h - r;

    for y in 0..icon.height {
        let py = (y as f32 + 0.5 - half_h).abs() - by;
        for x in 0..icon.width {
            let px = (x as f32 + 0.5 - half_w).abs() - bx;
            let sdf = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - r;
            let mask = if sdf <= -0.6 {
                1.0
            } else if sdf >= 0.6 {
                0.0
            } else {
                let t = (0.6 - sdf) / 1.2;
                t * t * (3.0 - 2.0 * t)
            };
            if mask >= 0.999 {
                continue;
            }
            let idx = ((y * icon.width + x) * 4) as usize;
            if mask <= 0.001 {
                icon.bgra_premul[idx] = 0;
                icon.bgra_premul[idx + 1] = 0;
                icon.bgra_premul[idx + 2] = 0;
                icon.bgra_premul[idx + 3] = 0;
            } else {
                icon.bgra_premul[idx] = (icon.bgra_premul[idx] as f32 * mask).round() as u8;
                icon.bgra_premul[idx + 1] =
                    (icon.bgra_premul[idx + 1] as f32 * mask).round() as u8;
                icon.bgra_premul[idx + 2] =
                    (icon.bgra_premul[idx + 2] as f32 * mask).round() as u8;
                icon.bgra_premul[idx + 3] =
                    (icon.bgra_premul[idx + 3] as f32 * mask).round() as u8;
            }
        }
    }
}

fn load_custom_icon(spec: &str, size: i32) -> Option<CachedIcon> {
    let (path_part, index_part) = match spec.rsplit_once(',') {
        Some((p, idx)) if idx.trim().parse::<i32>().is_ok() => {
            (p.trim().trim_matches('"'), idx.trim().parse::<i32>().ok())
        }
        _ => (spec.trim().trim_matches('"'), None),
    };

    let path = Path::new(path_part);
    if !path.exists() {
        return None;
    }

    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if matches!(lower.as_str(), "png" | "ico" | "bmp" | "jpg" | "jpeg" | "webp")
            && index_part.is_none()
        {
            if let Some(img) = load_image_via_gdiplus(path_part, size) {
                return Some(img);
            }
        }
    }

    let idx = index_part.unwrap_or(0);
    let wide = to_wide(path_part);
    let mut large_icon: HICON = ptr::null_mut();
    let count = unsafe { ExtractIconExW(wide.as_ptr(), idx, &mut large_icon, ptr::null_mut(), 1) };
    if count > 0 && !large_icon.is_null() {
        let res = hicon_to_cached_icon(large_icon);
        unsafe { DestroyIcon(large_icon) };
        if res.is_some() {
            return res;
        }
    }

    load_shell_icon(path_part, size)
}

fn load_image_via_gdiplus(path: &str, size: i32) -> Option<CachedIcon> {
    let wide = to_wide(path);
    unsafe {
        let mut image: *mut GpImage = ptr::null_mut();
        if GdipLoadImageFromFile(wide.as_ptr(), &mut image) != 0 || image.is_null() {
            return None;
        }

        let mut buf = vec![0u8; (size * size * 4) as usize];
        let mut bitmap: *mut GpBitmap = ptr::null_mut();
        if GdipCreateBitmapFromScan0(
            size,
            size,
            size * 4,
            PIXEL_FORMAT_32BPP_PARGB,
            buf.as_mut_ptr(),
            &mut bitmap,
        ) != 0
            || bitmap.is_null()
        {
            GdipDisposeImage(image);
            return None;
        }

        let mut g: *mut GpGraphics = ptr::null_mut();
        if GdipGetImageGraphicsContext(bitmap, &mut g) == 0 && !g.is_null() {
            GdipSetInterpolationMode(g, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
            GdipDrawImageRect(g, image, 0.0, 0.0, size as f32, size as f32);
            GdipDeleteGraphics(g);
        }

        GdipDisposeImage(bitmap);
        GdipDisposeImage(image);

        Some(CachedIcon {
            width: size,
            height: size,
            bgra_premul: buf,
        })
    }
}

fn load_shell_icon(target: &str, desired_size: i32) -> Option<CachedIcon> {
    if target.is_empty() {
        return None;
    }
    let wide = to_wide(target);

    unsafe {
        let mut shfi: SHFILEINFOW = std::mem::zeroed();
        let ret = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        if ret != 0 {
            let icon_index = shfi.iIcon;
            if desired_size > 48 {
                if let Some(hicon) = get_icon_from_image_list(SHIL_JUMBO, icon_index) {
                    let cached = hicon_to_cached_icon(hicon);
                    DestroyIcon(hicon);
                    if let Some(icon) = cached {
                        if !is_legacy_corner_icon(&icon) {
                            return Some(icon);
                        }
                    }
                }
            }
            if let Some(hicon) = get_icon_from_image_list(SHIL_EXTRALARGE, icon_index) {
                let cached = hicon_to_cached_icon(hicon);
                DestroyIcon(hicon);
                if cached.is_some() {
                    return cached;
                }
            }
        }

        // Fallback: standard SHGFI_ICON | SHGFI_LARGEICON
        let mut shfi2: SHFILEINFOW = std::mem::zeroed();
        let ret2 = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi2,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ret2 != 0 && !shfi2.hIcon.is_null() {
            let cached = hicon_to_cached_icon(shfi2.hIcon);
            DestroyIcon(shfi2.hIcon);
            return cached;
        }
    }
    None
}

unsafe fn get_icon_from_image_list(shil_size: i32, icon_index: i32) -> Option<HICON> {
    let mut img_list: *mut c_void = ptr::null_mut();
    let hr = SHGetImageList(shil_size, &IID_IIMAGE_LIST, &mut img_list);
    if hr < 0 || img_list.is_null() {
        return None;
    }

    let vtable = (*(img_list as *const ComObject)).vtable;
    let get_icon: GetIconFn = std::mem::transmute(*vtable.add(10));
    let release: ReleaseFn = std::mem::transmute(*vtable.add(2));

    let mut hicon: HICON = ptr::null_mut();
    let hr_icon = get_icon(img_list, icon_index, ILD_TRANSPARENT, &mut hicon);
    release(img_list);

    if hr_icon >= 0 && !hicon.is_null() {
        Some(hicon)
    } else {
        None
    }
}

/// Detects Windows' classic SHIL_JUMBO quirk where a legacy 48x48 icon sits in the
/// top-left corner of a 256x256 canvas with empty transparent space everywhere else.
fn is_legacy_corner_icon(icon: &CachedIcon) -> bool {
    if icon.width < 128 || icon.height < 128 {
        return false;
    }
    let w = icon.width as usize;
    let h = icon.height as usize;
    let check_x = (w * 2) / 5;
    let check_y = (h * 2) / 5;
    for y in check_y..h {
        let row = y * w * 4;
        for x in check_x..w {
            if icon.bgra_premul[row + x * 4 + 3] > 8 {
                return false;
            }
        }
    }
    true
}

fn hicon_to_cached_icon(hicon: HICON) -> Option<CachedIcon> {
    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut info) == 0 {
            return None;
        }

        let res = read_icon_info(&info);

        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        res
    }
}

unsafe fn read_icon_info(info: &ICONINFO) -> Option<CachedIcon> {
    if info.hbmColor.is_null() {
        return None;
    }
    let mut bmp: BITMAP = std::mem::zeroed();
    if GetObjectW(
        info.hbmColor,
        std::mem::size_of::<BITMAP>() as i32,
        &mut bmp as *mut _ as *mut c_void,
    ) == 0
    {
        return None;
    }
    let w = bmp.bmWidth;
    let h = bmp.bmHeight.abs();
    if w <= 0 || h <= 0 || w > 512 || h > 512 {
        return None;
    }

    let hdc = CreateCompatibleDC(ptr::null_mut());
    if hdc.is_null() {
        return None;
    }

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };

    let pixel_count = (w as usize) * (h as usize);
    let mut bgra = vec![0u8; pixel_count * 4];
    let lines = GetDIBits(
        hdc,
        info.hbmColor,
        0,
        h as u32,
        bgra.as_mut_ptr() as *mut c_void,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    if lines == 0 {
        DeleteDC(hdc);
        return None;
    }

    let has_alpha = bgra.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    if !has_alpha && !info.hbmMask.is_null() {
        let mut mask = vec![0u8; pixel_count * 4];
        let mask_lines = GetDIBits(
            hdc,
            info.hbmMask,
            0,
            h as u32,
            mask.as_mut_ptr() as *mut c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if mask_lines != 0 {
            for i in 0..pixel_count {
                let m = mask[i * 4];
                bgra[i * 4 + 3] = if m == 0 { 255 } else { 0 };
            }
        } else {
            for px in bgra.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }
    } else if !has_alpha {
        for px in bgra.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
    }

    DeleteDC(hdc);

    // Premultiply RGB by alpha for PixelFormat32bppPARGB
    for px in bgra.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
        }
    }

    Some(CachedIcon {
        width: w,
        height: h,
        bgra_premul: bgra,
    })
}

pub fn create_placeholder_icon(size: i32) -> CachedIcon {
    let s = size.clamp(32, 128);
    let mut bgra = vec![0u8; (s * s * 4) as usize];
    for y in 0..s {
        for x in 0..s {
            let nx = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let qx = nx.abs() - 0.56;
            let qy = ny.abs() - 0.56;
            let d = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - 0.24;
            let a = (1.0 - (d / 0.05).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let t = (ny + 1.0) * 0.5;
            let r = (72.0 + (40.0 - 72.0) * t) * a;
            let g = (146.0 + (96.0 - 146.0) * t) * a;
            let b = (232.0 + (188.0 - 232.0) * t) * a;
            let idx = ((y * s + x) * 4) as usize;
            bgra[idx] = b as u8;
            bgra[idx + 1] = g as u8;
            bgra[idx + 2] = r as u8;
            bgra[idx + 3] = (a * 255.0) as u8;
        }
    }
    CachedIcon {
        width: s,
        height: s,
        bgra_premul: bgra,
    }
}

/// Generates a crisp runtime HICON for the system tray and window icon.
pub fn create_app_hicon(size: i32) -> HICON {
    let s = size.clamp(16, 64);
    unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        if hdc.is_null() {
            return ptr::null_mut();
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: s,
                biHeight: -s,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed()],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let hbm_color: HBITMAP =
            CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if hbm_color.is_null() || bits.is_null() {
            if !hbm_color.is_null() {
                DeleteObject(hbm_color);
            }
            DeleteDC(hdc);
            return ptr::null_mut();
        }

        let slice = std::slice::from_raw_parts_mut(bits as *mut u8, (s * s * 4) as usize);
        let aa = 1.8 / s as f32;
        let sd_rbox = |px: f32, py: f32, bx: f32, by: f32, r: f32| -> f32 {
            let qx = px.abs() - bx + r;
            let qy = py.abs() - by + r;
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        };
        let blend = |dst: &mut (f32, f32, f32, f32), sr: f32, sg: f32, sb: f32, sa: f32| {
            let sa = sa.clamp(0.0, 1.0);
            let oa = sa + dst.3 * (1.0 - sa);
            if oa > 1e-5 {
                dst.0 = (sr * sa + dst.0 * dst.3 * (1.0 - sa)) / oa;
                dst.1 = (sg * sa + dst.1 * dst.3 * (1.0 - sa)) / oa;
                dst.2 = (sb * sa + dst.2 * dst.3 * (1.0 - sa)) / oa;
                dst.3 = oa;
            }
        };
        struct TileSpec {
            cx: f32,
            cy: f32,
            hs: f32,
            r: f32,
            top_c: (f32, f32, f32),
            bot_c: (f32, f32, f32),
        }
        let tiles = [
            TileSpec { cx: -0.44, cy: 0.02, hs: 0.20, r: 0.08, top_c: (0.99, 0.45, 0.42), bot_c: (0.94, 0.27, 0.42) },
            TileSpec { cx: 0.00, cy: -0.10, hs: 0.25, r: 0.10, top_c: (0.29, 0.78, 1.00), bot_c: (0.14, 0.42, 0.96) },
            TileSpec { cx: 0.44, cy: 0.02, hs: 0.20, r: 0.08, top_c: (0.23, 0.87, 0.65), bot_c: (0.06, 0.62, 0.56) },
        ];

        for y in 0..s {
            let ny = (y as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            for x in 0..s {
                let nx = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
                let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

                let d_bg = sd_rbox(nx, ny, 0.90, 0.90, 0.42);
                let a_bg = (1.0 - ((d_bg + aa) / (aa * 2.0))).clamp(0.0, 1.0);
                if a_bg > 0.0 {
                    let t = ((ny + 1.0) * 0.5).clamp(0.0, 1.0);
                    blend(
                        &mut col,
                        0.14 + (0.05 - 0.14) * t,
                        0.19 + (0.07 - 0.19) * t,
                        0.30 + (0.14 - 0.30) * t,
                        a_bg,
                    );
                }

                // Translucent glass dock shelf
                let d_bar = sd_rbox(nx, ny - 0.26, 0.72, 0.17, 0.16);
                let a_bar = (1.0 - ((d_bar + aa) / (aa * 2.0))).clamp(0.0, 1.0) * a_bg;
                if a_bar > 0.0 {
                    blend(&mut col, 0.78, 0.88, 1.0, a_bar * 0.32);
                }

                // Three glossy Dock app tiles (center popped larger)
                for tile in &tiles {
                    let d_ic = sd_rbox(nx - tile.cx, ny - tile.cy, tile.hs, tile.hs, tile.r);
                    let a_ic = (1.0 - ((d_ic + aa) / (aa * 2.0))).clamp(0.0, 1.0) * a_bg;
                    if a_ic > 0.0 {
                        let it = ((ny - (tile.cy - tile.hs)) / (tile.hs * 2.0)).clamp(0.0, 1.0);
                        blend(
                            &mut col,
                            tile.top_c.0 + (tile.bot_c.0 - tile.top_c.0) * it,
                            tile.top_c.1 + (tile.bot_c.1 - tile.top_c.1) * it,
                            tile.top_c.2 + (tile.bot_c.2 - tile.top_c.2) * it,
                            a_ic,
                        );
                    }
                }

                let idx = ((y * s + x) * 4) as usize;
                slice[idx] = (col.2.clamp(0.0, 1.0) * 255.0) as u8;
                slice[idx + 1] = (col.1.clamp(0.0, 1.0) * 255.0) as u8;
                slice[idx + 2] = (col.0.clamp(0.0, 1.0) * 255.0) as u8;
                slice[idx + 3] = (col.3.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }

        let mut mask_bits: *mut c_void = ptr::null_mut();
        let hbm_mask: HBITMAP =
            CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut mask_bits, ptr::null_mut(), 0);
        if !hbm_mask.is_null() && !mask_bits.is_null() {
            ptr::write_bytes(mask_bits as *mut u8, 0, (s * s * 4) as usize);
        }

        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&icon_info);

        DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DeleteDC(hdc);
        hicon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_corner_mask_clears_corners_and_keeps_center() {
        let size = 64;
        let mut icon = CachedIcon {
            width: size,
            height: size,
            bgra_premul: vec![255u8; (size * size * 4) as usize],
        };
        apply_rounded_corners(&mut icon, 22);
        // Top-left corner should be transparent
        assert_eq!(icon.bgra_premul[3], 0);
        // Bottom-right corner should be transparent
        assert_eq!(icon.bgra_premul[(size * size * 4 - 1) as usize], 0);
        // Center pixel should remain opaque
        let center_idx = (((size / 2) * size + (size / 2)) * 4 + 3) as usize;
        assert_eq!(icon.bgra_premul[center_idx], 255);
    }
}
