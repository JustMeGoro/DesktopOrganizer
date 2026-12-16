use crate::core::icons::extract_icon_bgra;
use crate::render::lucide::{build_icon_geometries, create_lucide_stroke_style};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::Rgba;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::{
    core::{w, Interface, PCWSTR},
    Win32::{
        Foundation::{HWND, POINT},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW,
                    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F,
                    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
                },
                D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory,
                ID2D1Factory1, ID2D1Geometry, ID2D1LinearGradientBrush, ID2D1RenderTarget,
                ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ARC_SEGMENT,
                D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE,
                D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
                D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
                D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
                D2D1_LAYER_OPTIONS1_NONE, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
                D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
            },
            Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0},
            Direct3D11::{
                D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                D3D11_SDK_VERSION,
            },
            DirectComposition::{
                DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface,
                IDCompositionTarget, IDCompositionVisual,
            },
            DirectWrite::{
                DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
                DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
                DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_FAR,
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT,
                DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
            },
            Dxgi::{
                Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM},
                IDXGIDevice, IDXGISurface,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
            },
        },
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    },
};

#[derive(Debug, Clone, Copy, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn inset(&self, d: f32) -> Self {
        Self {
            x: self.x + d,
            y: self.y + d,
            w: (self.w - 2.0 * d).max(0.0),
            h: (self.h - 2.0 * d).max(0.0),
        }
    }

    pub fn to_d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Normal,
    Medium,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TextFormatKey {
    size_tenths: u16,
    weight: FontWeight,
    align: TextAlign,
    valign: VAlign,
    wrap: bool,
}

/// Core hardware-accelerated graphics engine shared across desktop panels & settings window.
/// Uses Direct3D11 + Direct2D 1.1 + DirectWrite + DirectComposition with per-panel surfaces
/// (zero fullscreen backbuffer allocation -> ~8-15 MB total RAM!).
pub struct GraphicsEngine {
    pub _d3d_device: ID3D11Device,
    pub d2d_factory: ID2D1Factory1,
    pub _d2d_device: ID2D1Device,
    pub d2d_ctx: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    pub dcomp: IDCompositionDevice,
    pub wic: Option<IWICImagingFactory>,
    brush: ID2D1SolidColorBrush,
    lucide_stroke: Option<ID2D1StrokeStyle>,
    lucide_cache: RefCell<HashMap<LucideIcon, Vec<ID2D1Geometry>>>,
    text_formats: RefCell<HashMap<TextFormatKey, IDWriteTextFormat>>,
    icon_bitmaps: RefCell<HashMap<String, Option<ID2D1Bitmap1>>>,
    image_bitmaps: RefCell<HashMap<String, Option<ID2D1Bitmap1>>>,
}

impl GraphicsEngine {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let mut d3d_device: Option<ID3D11Device> = None;
            let levels = [D3D_FEATURE_LEVEL_11_0];

            let hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            );
            if hr.is_err() || d3d_device.is_none() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    None,
                )
                .map_err(|e| format!("D3D11CreateDevice failed: {}", e))?;
            }
            let d3d_device = d3d_device.ok_or("Missing D3D11 device")?;
            let dxgi_device: IDXGIDevice = d3d_device
                .cast()
                .map_err(|e| format!("Cast IDXGIDevice failed: {}", e))?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {}", e))?;

            let d2d_device = d2d_factory
                .CreateDevice(&dxgi_device)
                .map_err(|e| format!("D2D CreateDevice failed: {}", e))?;

            let d2d_ctx = d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("D2D CreateDeviceContext failed: {}", e))?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {}", e))?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                .map_err(|e| format!("DCompositionCreateDevice failed: {}", e))?;

            let wic: Option<IWICImagingFactory> =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();

            let brush = d2d_ctx
                .CreateSolidColorBrush(&Rgba::WHITE.to_d2d(), None)
                .map_err(|e| format!("CreateSolidColorBrush failed: {}", e))?;
            let lucide_stroke = create_lucide_stroke_style(&d2d_factory);

            Ok(Self {
                _d3d_device: d3d_device,
                d2d_factory,
                _d2d_device: d2d_device,
                d2d_ctx,
                dwrite,
                dcomp,
                wic,
                brush,
                lucide_stroke,
                lucide_cache: RefCell::new(HashMap::new()),
                text_formats: RefCell::new(HashMap::new()),
                icon_bitmaps: RefCell::new(HashMap::new()),
                image_bitmaps: RefCell::new(HashMap::new()),
            })
        }
    }

    pub fn create_target_for_hwnd(&self, hwnd: HWND) -> Result<IDCompositionTarget, String> {
        unsafe {
            self.dcomp
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| format!("CreateTargetForHwnd failed: {}", e))
        }
    }

    pub fn create_visual(&self) -> Result<IDCompositionVisual, String> {
        unsafe {
            self.dcomp
                .CreateVisual()
                .map_err(|e| format!("CreateVisual failed: {}", e))
        }
    }

    pub fn create_surface(&self, width_px: u32, height_px: u32) -> Result<IDCompositionSurface, String> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        unsafe {
            self.dcomp
                .CreateSurface(
                    w,
                    h,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )
                .map_err(|e| format!("CreateSurface({w}x{h}) failed: {}", e))
        }
    }

    pub fn commit(&self) {
        unsafe {
            let _ = self.dcomp.Commit();
        }
    }

    /// Draws onto a per-panel DirectComposition surface using logical DIP coordinates (`scale`).
    pub fn draw_to_surface<F>(&self, surface: &IDCompositionSurface, scale: f32, draw_fn: F)
    where
        F: FnOnce(&D2dPainter<'_>),
    {
        unsafe {
            let mut offset = POINT::default();
            let Ok(dxgi_surface) = surface.BeginDraw::<IDXGISurface>(None, &mut offset) else {
                return;
            };

            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };

            if let Ok(target_bmp) = self
                .d2d_ctx
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))
            {
                self.d2d_ctx.SetTarget(&target_bmp);
                self.d2d_ctx.BeginDraw();
                self.d2d_ctx.SetTransform(&windows::Foundation::Numerics::Matrix3x2 {
                    M11: scale,
                    M12: 0.0,
                    M21: 0.0,
                    M22: scale,
                    M31: offset.x as f32,
                    M32: offset.y as f32,
                });
                self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));

                let painter = D2dPainter { engine: self };
                draw_fn(&painter);

                let _ = self.d2d_ctx.EndDraw(None, None);
                self.d2d_ctx.SetTarget(None);
            }

            let _ = surface.EndDraw();
        }
    }

    fn get_text_format(&self, key: TextFormatKey) -> Option<IDWriteTextFormat> {
        if let Some(fmt) = self.text_formats.borrow().get(&key) {
            return Some(fmt.clone());
        }

        let weight: DWRITE_FONT_WEIGHT = match key.weight {
            FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::Medium => DWRITE_FONT_WEIGHT_MEDIUM,
            FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        let size = (key.size_tenths as f32 / 10.0).max(7.0);

        let fmt = unsafe {
            self.dwrite
                .CreateTextFormat(
                    w!("Segoe UI Variable"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("cs-CZ"),
                )
                .or_else(|_| {
                    self.dwrite.CreateTextFormat(
                        w!("Segoe UI"),
                        None,
                        weight,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        w!("cs-CZ"),
                    )
                })
                .ok()?
        };

        unsafe {
            let ta: DWRITE_TEXT_ALIGNMENT = match key.align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let pa: DWRITE_PARAGRAPH_ALIGNMENT = match key.valign {
                VAlign::Top => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
                VAlign::Center => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                VAlign::Bottom => DWRITE_PARAGRAPH_ALIGNMENT_FAR,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(pa);
            if key.wrap {
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            } else {
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trimming, &ellipsis);
                }
            }
        }

        let mut cache = self.text_formats.borrow_mut();
        if cache.len() > 128 {
            cache.clear();
        }
        cache.insert(key, fmt.clone());
        Some(fmt)
    }

    pub fn get_icon_bitmap(&self, path: &str) -> Option<ID2D1Bitmap1> {
        if let Some(cached) = self.icon_bitmaps.borrow().get(path) {
            return cached.clone();
        }

        let bmp = extract_icon_bgra(path).and_then(|raw| unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..Default::default()
            };
            self.d2d_ctx
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: raw.width,
                        height: raw.height,
                    },
                    Some(raw.bgra_premultiplied.as_ptr() as *const _),
                    raw.width * 4,
                    &props,
                )
                .ok()
        });

        let mut cache = self.icon_bitmaps.borrow_mut();
        if cache.len() >= 192 {
            cache.clear();
        }
        cache.insert(path.to_string(), bmp.clone());
        bmp
    }

    /// Loads any PNG/JPG/WebP/BMP file directly into a GPU `ID2D1Bitmap1` via Windows Imaging Component.
    pub fn get_image_bitmap(&self, path: &str) -> Option<ID2D1Bitmap1> {
        if path.trim().is_empty() {
            return None;
        }
        if let Some(cached) = self.image_bitmaps.borrow().get(path) {
            return cached.clone();
        }

        let bmp = self.wic.as_ref().and_then(|wic| unsafe {
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let decoder = wic
                .CreateDecoderFromFilename(
                    PCWSTR(wide.as_ptr()),
                    None,
                    windows::Win32::Foundation::GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let converter = wic.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;

            let mut w = 0u32;
            let mut h = 0u32;
            converter.GetSize(&mut w, &mut h).ok()?;
            if w == 0 || h == 0 || w > 4096 || h > 4096 {
                return None;
            }
            let stride = w * 4;
            let mut buf = vec![0u8; (stride * h) as usize];
            converter.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;

            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..Default::default()
            };
            self.d2d_ctx
                .CreateBitmap(
                    D2D_SIZE_U { width: w, height: h },
                    Some(buf.as_ptr() as *const _),
                    stride,
                    &props,
                )
                .ok()
        });

        let mut cache = self.image_bitmaps.borrow_mut();
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(path.to_string(), bmp.clone());
        bmp
    }

    pub fn clear_image_cache(&self) {
        self.image_bitmaps.borrow_mut().clear();
    }

    pub fn draw_lucide_geometries(
        &self,
        icon: LucideIcon,
        rect: RectF,
        color: Rgba,
        stroke_width: f32,
    ) {
        if color.a <= 0.001 || rect.w <= 1.0 || rect.h <= 1.0 {
            return;
        }
        {
            let mut cache = self.lucide_cache.borrow_mut();
            cache
                .entry(icon)
                .or_insert_with(|| build_icon_geometries(&self.d2d_factory, icon));
        }

        let sz = rect.w.min(rect.h);
        let s = sz / 24.0;
        let ox = rect.x + (rect.w - sz) * 0.5;
        let oy = rect.y + (rect.h - sz) * 0.5;

        unsafe {
            let mut prev = windows::Foundation::Numerics::Matrix3x2::default();
            self.d2d_ctx.GetTransform(&mut prev);
            let next = windows::Foundation::Numerics::Matrix3x2 {
                M11: prev.M11 * s,
                M12: 0.0,
                M21: 0.0,
                M22: prev.M22 * s,
                M31: prev.M31 + ox * prev.M11,
                M32: prev.M32 + oy * prev.M22,
            };
            self.d2d_ctx.SetTransform(&next);
            self.brush.SetColor(&color.to_d2d());

            if let Some(geos) = self.lucide_cache.borrow().get(&icon) {
                for g in geos {
                    self.d2d_ctx.DrawGeometry(
                        g,
                        &self.brush,
                        stroke_width,
                        self.lucide_stroke.as_ref(),
                    );
                }
            }

            self.d2d_ctx.SetTransform(&prev);
        }
    }
}

/// Immediate-mode Direct2D drawing facade bound to the active surface pass.
pub struct D2dPainter<'a> {
    pub engine: &'a GraphicsEngine,
}

impl<'a> D2dPainter<'a> {
    #[inline]
    fn set_color(&self, color: Rgba) {
        unsafe {
            self.engine.brush.SetColor(&color.to_d2d());
        }
    }

    pub fn fill_rect(&self, rect: RectF, color: Rgba) {
        if color.a <= 0.001 || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        self.set_color(color);
        unsafe {
            self.engine
                .d2d_ctx
                .FillRectangle(&rect.to_d2d(), &self.engine.brush);
        }
    }

    pub fn fill_rounded_rect(&self, rect: RectF, radius: f32, color: Rgba) {
        if color.a <= 0.001 || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: rect.to_d2d(),
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.engine
                .d2d_ctx
                .FillRoundedRectangle(&rr, &self.engine.brush);
        }
    }

    pub fn stroke_rounded_rect(&self, rect: RectF, radius: f32, color: Rgba, width: f32) {
        if color.a <= 0.001 || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: rect.to_d2d(),
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.engine
                .d2d_ctx
                .DrawRoundedRectangle(&rr, &self.engine.brush, width, None);
        }
    }

    pub fn fill_rounded_gradient(
        &self,
        rect: RectF,
        radius: f32,
        top: Rgba,
        bottom: Rgba,
        angle_deg: f32,
    ) {
        if (top.a <= 0.001 && bottom.a <= 0.001) || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let rad = (angle_deg - 90.0).to_radians();
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let dx = rad.cos() * rect.w * 0.5;
        let dy = rad.sin() * rect.h * 0.5;

        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: top.to_d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: bottom.to_d2d(),
            },
        ];

        unsafe {
            if let Ok(stop_col) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.engine.d2d_ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F {
                        x: cx - dx,
                        y: cy - dy,
                    },
                    endPoint: D2D_POINT_2F {
                        x: cx + dx,
                        y: cy + dy,
                    },
                };
                if let Ok(grad_brush) =
                    self.engine
                        .d2d_ctx
                        .CreateLinearGradientBrush(&props, None, &stop_col)
                {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: rect.to_d2d(),
                        radiusX: r,
                        radiusY: r,
                    };
                    let b: ID2D1LinearGradientBrush = grad_brush;
                    self.engine.d2d_ctx.FillRoundedRectangle(&rr, &b);
                }
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if color.a <= 0.001 || r <= 0.0 {
            return;
        }
        self.set_color(color);
        let ellipse = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.engine.d2d_ctx.FillEllipse(&ellipse, &self.engine.brush);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, color: Rgba, width: f32) {
        if color.a <= 0.001 || r <= 0.0 {
            return;
        }
        self.set_color(color);
        let ellipse = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.engine
                .d2d_ctx
                .DrawEllipse(&ellipse, &self.engine.brush, width, None);
        }
    }

    /// Draws a clockwise progress arc starting at 12 o'clock (`progress` in 0.0..=1.0).
    pub fn stroke_progress_arc(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        progress: f32,
        color: Rgba,
        width: f32,
    ) {
        let p = progress.clamp(0.0, 1.0);
        if p <= 0.001 || r <= 1.0 {
            return;
        }
        if p >= 0.999 {
            self.stroke_circle(cx, cy, r, color, width);
            return;
        }

        let start_angle = -std::f32::consts::FRAC_PI_2;
        let sweep = p * std::f32::consts::TAU;
        let end_angle = start_angle + sweep;

        let sx = cx + r * start_angle.cos();
        let sy = cy + r * start_angle.sin();
        let ex = cx + r * end_angle.cos();
        let ey = cy + r * end_angle.sin();

        unsafe {
            let Ok(geo) = self.engine.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(D2D_POINT_2F { x: sx, y: sy }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: D2D_POINT_2F { x: ex, y: ey },
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep > std::f32::consts::PI {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let style = ID2D1Factory::CreateStrokeStyle(
                &self.engine.d2d_factory,
                &stroke_props,
                None,
            )
            .ok();
            self.set_color(color);
            self.engine
                .d2d_ctx
                .DrawGeometry(&geo, &self.engine.brush, width, style.as_ref());
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: Rgba, width: f32) {
        if color.a <= 0.001 {
            return;
        }
        self.set_color(color);
        unsafe {
            self.engine.d2d_ctx.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &self.engine.brush,
                width,
                None,
            );
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        rect: RectF,
        size: f32,
        weight: FontWeight,
        color: Rgba,
        align: TextAlign,
        valign: VAlign,
        wrap: bool,
    ) {
        if text.is_empty() || color.a <= 0.001 || rect.w <= 1.0 || rect.h <= 1.0 {
            return;
        }
        let key = TextFormatKey {
            size_tenths: (size * 10.0).round().clamp(60.0, 900.0) as u16,
            weight,
            align,
            valign,
            wrap,
        };
        let Some(fmt) = self.engine.get_text_format(key) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        self.set_color(color);
        unsafe {
            self.engine.d2d_ctx.DrawText(
                &wide,
                &fmt,
                &rect.to_d2d(),
                &self.engine.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn draw_icon_for_path(&self, path: &str, dst: RectF) -> bool {
        if let Some(bmp) = self.engine.get_icon_bitmap(path) {
            self.draw_bitmap(&bmp, dst, 1.0);
            true
        } else {
            false
        }
    }

    /// Draws an exact 24x24 Lucide vector icon scaled sharply into `rect` with `stroke_width` (default 2.0).
    pub fn draw_lucide(&self, icon: LucideIcon, rect: RectF, color: Rgba, stroke_width: f32) {
        self.engine
            .draw_lucide_geometries(icon, rect, color, stroke_width);
    }

    pub fn draw_lucide_centered(
        &self,
        icon: LucideIcon,
        rect: RectF,
        size: f32,
        color: Rgba,
        stroke_width: f32,
    ) {
        let icon_r = RectF::new(
            rect.x + (rect.w - size) * 0.5,
            rect.y + (rect.h - size) * 0.5,
            size,
            size,
        );
        self.draw_lucide(icon, icon_r, color, stroke_width);
    }

    pub fn draw_bitmap(&self, bmp: &ID2D1Bitmap1, dst: RectF, opacity: f32) {
        unsafe {
            ID2D1RenderTarget::DrawBitmap(
                &self.engine.d2d_ctx,
                bmp,
                Some(&dst.to_d2d()),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub fn push_clip(&self, rect: RectF) {
        unsafe {
            self.engine.d2d_ctx.PushAxisAlignedClip(
                &rect.to_d2d(),
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.engine.d2d_ctx.PopAxisAlignedClip();
        }
    }

    pub fn with_rounded_clip<F: FnOnce()>(&self, rect: RectF, radius: f32, f: F) {
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: rect.to_d2d(),
                radiusX: r,
                radiusY: r,
            };
            if let Ok(geo) = self.engine.d2d_factory.CreateRoundedRectangleGeometry(&rr) {
                let mut params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect.to_d2d(),
                    geometricMask: std::mem::ManuallyDrop::new(Some(geo.into())),
                    maskAntialiasMode:
                        windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: windows::Foundation::Numerics::Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.engine.d2d_ctx.PushLayer(&params, None);
                f();
                self.engine.d2d_ctx.PopLayer();
                std::mem::ManuallyDrop::drop(&mut params.geometricMask);
            } else {
                self.push_clip(rect);
                f();
                self.pop_clip();
            }
        }
    }
}
