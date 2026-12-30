use std::ffi::c_void;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
    HDC, HGDIOBJ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub type GpStatus = i32;
pub type GpGraphics = c_void;
pub type GpImage = c_void;
pub type GpBitmap = c_void;
pub type GpBrush = c_void;
pub type GpSolidFill = c_void;
pub type GpPen = c_void;
pub type GpPath = c_void;
pub type GpFontFamily = c_void;
pub type GpFont = c_void;
pub type GpStringFormat = c_void;

pub const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E200B;
pub const SMOOTHING_MODE_HIGH_QUALITY: i32 = 4;
pub const INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC: i32 = 7;
pub const PIXEL_OFFSET_MODE_HIGH_QUALITY: i32 = 2;
pub const TEXT_RENDERING_HINT_ANTI_ALIAS_GRID_FIT: i32 = 3;
pub const UNIT_PIXEL: i32 = 2;
pub const STRING_ALIGNMENT_CENTER: i32 = 1;
pub const FILL_MODE_ALTERNATE: i32 = 0;
pub const FONT_STYLE_BOLD: i32 = 1;

#[repr(C)]
pub struct GdiplusStartupInput {
    pub gdiplus_version: u32,
    pub debug_event_callback: *const c_void,
    pub suppress_background_thread: i32,
    pub suppress_external_codecs: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

// Resolved via windows-sys's bundled import library (windows.0.52.0).
extern "system" {
    pub fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> GpStatus;
    pub fn GdiplusShutdown(token: usize);

    pub fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut GpGraphics) -> GpStatus;
    pub fn GdipDeleteGraphics(graphics: *mut GpGraphics) -> GpStatus;
    pub fn GdipSetSmoothingMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    pub fn GdipSetInterpolationMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    pub fn GdipSetPixelOffsetMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    pub fn GdipSetTextRenderingHint(graphics: *mut GpGraphics, mode: i32) -> GpStatus;

    pub fn GdipCreatePath(fill_mode: i32, path: *mut *mut GpPath) -> GpStatus;
    pub fn GdipDeletePath(path: *mut GpPath) -> GpStatus;
    pub fn GdipAddPathArc(
        path: *mut GpPath,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GpStatus;
    pub fn GdipClosePathFigure(path: *mut GpPath) -> GpStatus;
    pub fn GdipFillPath(
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        path: *mut GpPath,
    ) -> GpStatus;
    pub fn GdipDrawPath(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        path: *mut GpPath,
    ) -> GpStatus;

    pub fn GdipCreateSolidFill(color: u32, brush: *mut *mut GpSolidFill) -> GpStatus;
    pub fn GdipDeleteBrush(brush: *mut GpBrush) -> GpStatus;

    pub fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut GpPen) -> GpStatus;
    pub fn GdipDeletePen(pen: *mut GpPen) -> GpStatus;

    pub fn GdipDrawLine(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> GpStatus;

    pub fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut *mut GpBitmap,
    ) -> GpStatus;
    pub fn GdipLoadImageFromFile(filename: *const u16, image: *mut *mut GpImage) -> GpStatus;
    pub fn GdipDisposeImage(image: *mut GpImage) -> GpStatus;
    pub fn GdipGetImageGraphicsContext(image: *mut GpImage, graphics: *mut *mut GpGraphics)
        -> GpStatus;
    pub fn GdipDrawImageRect(
        graphics: *mut GpGraphics,
        image: *mut GpImage,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;

    pub fn GdipCreateFontFamilyFromName(
        name: *const u16,
        font_collection: *mut c_void,
        font_family: *mut *mut GpFontFamily,
    ) -> GpStatus;
    pub fn GdipGetGenericFontFamilySansSerif(native_family: *mut *mut GpFontFamily) -> GpStatus;
    pub fn GdipDeleteFontFamily(font_family: *mut GpFontFamily) -> GpStatus;
    pub fn GdipCreateFont(
        font_family: *mut GpFontFamily,
        em_size: f32,
        style: i32,
        unit: i32,
        font: *mut *mut GpFont,
    ) -> GpStatus;
    pub fn GdipDeleteFont(font: *mut GpFont) -> GpStatus;
    pub fn GdipCreateStringFormat(
        format_attributes: i32,
        language: u16,
        format: *mut *mut GpStringFormat,
    ) -> GpStatus;
    pub fn GdipDeleteStringFormat(format: *mut GpStringFormat) -> GpStatus;
    pub fn GdipSetStringFormatAlign(format: *mut GpStringFormat, align: i32) -> GpStatus;
    pub fn GdipSetStringFormatLineAlign(format: *mut GpStringFormat, align: i32) -> GpStatus;
    pub fn GdipMeasureString(
        graphics: *mut GpGraphics,
        string: *const u16,
        length: i32,
        font: *const GpFont,
        layout_rect: *const RectF,
        string_format: *const GpStringFormat,
        bounding_box: *mut RectF,
        codepoints_fitted: *mut i32,
        lines_filled: *mut i32,
    ) -> GpStatus;
    pub fn GdipDrawString(
        graphics: *mut GpGraphics,
        string: *const u16,
        length: i32,
        font: *const GpFont,
        layout_rect: *const RectF,
        string_format: *const GpStringFormat,
        brush: *const GpBrush,
    ) -> GpStatus;
}

#[inline]
pub fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub struct GdiPlusGuard {
    token: usize,
}

impl GdiPlusGuard {
    pub fn new() -> Result<Self, String> {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: ptr::null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        let status = unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) };
        if status != 0 {
            return Err(format!("GdiplusStartup 失败 (status {status})"));
        }
        Ok(Self { token })
    }
}

impl Drop for GdiPlusGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe { GdiplusShutdown(self.token) };
        }
    }
}

/// Reusable top-down 32-bit premultiplied BGRA DIB surface for `UpdateLayeredWindow`.
pub struct LayeredSurface {
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl LayeredSurface {
    pub fn new() -> Self {
        Self {
            hdc: ptr::null_mut(),
            bitmap: ptr::null_mut(),
            old_obj: ptr::null_mut(),
            bits: ptr::null_mut(),
            width: 0,
            height: 0,
        }
    }

    pub fn ensure_size(&mut self, width: i32, height: i32) -> bool {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h && !self.hdc.is_null() && !self.bits.is_null() {
            return true;
        }
        self.destroy();

        unsafe {
            let hdc = CreateCompatibleDC(ptr::null_mut());
            if hdc.is_null() {
                return false;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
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
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(hdc);
                return false;
            }
            let old_obj = SelectObject(hdc, bitmap);
            self.hdc = hdc;
            self.bitmap = bitmap;
            self.old_obj = old_obj;
            self.bits = bits as *mut u8;
            self.width = w;
            self.height = h;
            true
        }
    }

    pub fn clear(&mut self) {
        if !self.bits.is_null() && self.width > 0 && self.height > 0 {
            let byte_len = (self.width as usize) * (self.height as usize) * 4;
            unsafe {
                ptr::write_bytes(self.bits, 0, byte_len);
            }
        }
    }

    pub fn hdc(&self) -> HDC {
        self.hdc
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn bits_mut(&mut self) -> *mut u8 {
        self.bits
    }

    pub fn commit_to_window(&self, hwnd: HWND, x: i32, y: i32) {
        if self.hdc.is_null() || self.width <= 0 || self.height <= 0 {
            return;
        }
        let dst = POINT { x, y };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                ptr::null_mut(),
                &dst,
                &size,
                self.hdc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }

    fn destroy(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                if !self.old_obj.is_null() {
                    SelectObject(self.hdc, self.old_obj);
                    self.old_obj = ptr::null_mut();
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                    self.bitmap = ptr::null_mut();
                }
                DeleteDC(self.hdc);
                self.hdc = ptr::null_mut();
            }
        }
        self.bits = ptr::null_mut();
        self.width = 0;
        self.height = 0;
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        self.destroy();
    }
}

pub unsafe fn create_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut GpPath {
    let mut path: *mut GpPath = ptr::null_mut();
    if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) != 0 || path.is_null() {
        return ptr::null_mut();
    }
    let r = radius.max(0.0).min(w * 0.5).min(h * 0.5);
    let d = r * 2.0;
    if d <= 0.5 {
        // Fallback degenerate arcs to form sharp rectangle
        GdipAddPathArc(path, x, y, 0.5, 0.5, 180.0, 90.0);
        GdipAddPathArc(path, x + w - 0.5, y, 0.5, 0.5, 270.0, 90.0);
        GdipAddPathArc(path, x + w - 0.5, y + h - 0.5, 0.5, 0.5, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - 0.5, 0.5, 0.5, 90.0, 90.0);
    } else {
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    }
    GdipClosePathFigure(path);
    path
}
