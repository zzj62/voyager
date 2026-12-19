use super::*;
use windows::Win32::Graphics::{
    Direct2D::{Common::*, *},
    DirectWrite::*,
    Dxgi::Common::*,
};
use windows_numerics::Vector2;
pub type R = D2D_RECT_F;
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> R {
    R {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub fn contains(r: R, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
fn color(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (c >> 16) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
pub struct Canvas {
    pub rt: ID2D1RenderTarget,
    pub surface: Option<surface::Surface>,
    brush: ID2D1SolidColorBrush,
    fonts: Vec<IDWriteTextFormat>,
    video_bitmap: Option<ID2D1Bitmap>,
    textures: Vec<(Arc<Frame>, ID2D1Bitmap)>,
    pub dark: bool,
}
impl Canvas {
    pub unsafe fn prepare() -> Result<ID2D1DCRenderTarget> {
        let fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
        let t = fac.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            ..Default::default()
        })?;
        Ok(t)
    }
    pub unsafe fn new(hwnd: HWND, sw: bool, ready: Option<ID2D1DCRenderTarget>) -> Result<Self> {
        let (rt, surface): (ID2D1RenderTarget, _) = if sw {
            let t = match ready {
                Some(t) => t,
                None => Self::prepare()?,
            };
            (t.cast()?, Some(surface::Surface::new(t)))
        } else {
            let fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let rt = fac.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: if sw {
                        D2D1_RENDER_TARGET_TYPE_SOFTWARE
                    } else {
                        D2D1_RENDER_TARGET_TYPE_DEFAULT
                    },
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: 1,
                        height: 1,
                    },
                    ..Default::default()
                },
            )?;
            (rt.cast()?, None)
        };
        let brush = rt.CreateSolidColorBrush(&color(0, 1.), None)?;
        Ok(Self {
            rt,
            surface,
            brush,
            fonts: vec![],
            video_bitmap: None,
            textures: vec![],
            dark: false,
        })
    }
    pub unsafe fn prepare_fonts(&mut self) -> Result<()> {
        if !self.fonts.is_empty() {
            return Ok(());
        }
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut fonts = vec![];
        for (i, size) in [13., 16., 12., 20., 32.].into_iter().enumerate() {
            let f = dw.CreateTextFormat(
                if i == 1 || i == 4 {
                    w!("Segoe MDL2 Assets")
                } else {
                    w!("Segoe UI")
                },
                None,
                if i == 0 || i == 3 {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("es-ES"),
            )?;
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            fonts.push(f)
        }
        self.fonts = fonts;
        Ok(())
    }
    pub fn fg(&self) -> u32 {
        if self.dark {
            0xf5f5f7
        } else {
            0x1d1d1f
        }
    }
    pub unsafe fn pill(&self, r: R, d: f32, c: u32, a: f32) {
        self.brush.SetColor(&color(c, a));
        self.rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: d,
                radiusY: d,
            },
            &self.brush,
        )
    }
    pub unsafe fn shadow(&self, r: R) {
        for i in 1..=5 {
            let d = i as f32;
            self.pill(
                rect(
                    r.left - d,
                    r.top - d + 1.5,
                    r.right - r.left + 2. * d,
                    r.bottom - r.top + 2. * d,
                ),
                d + 1.,
                0,
                0.038 / d.sqrt(),
            )
        }
    }
    pub unsafe fn glass(&self, r: R, d: f32) {
        for i in 1..=6 {
            let m = i as f32;
            self.pill(
                rect(
                    r.left - m,
                    r.top - m + 2.,
                    r.right - r.left + 2. * m,
                    r.bottom - r.top + 2. * m,
                ),
                d + m,
                0,
                0.009,
            )
        }
        self.pill(r, d, if self.dark { 0x323234 } else { 0xffffff }, 0.94);
        self.rim(r, d, if self.dark { 0.12 } else { 0.8 })
    }
    pub unsafe fn rim(&self, r: R, d: f32, alpha: f32) {
        self.brush.SetColor(&color(0xffffff, alpha));
        self.rt.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: d,
                radiusY: d,
            },
            &self.brush,
            1.,
            None,
        )
    }
    pub unsafe fn text(&self, r: R, t: &str, font: usize, c: u32) {
        self.brush.SetColor(&color(c, 1.));
        self.rt.DrawText(
            &t.encode_utf16().collect::<Vec<_>>(),
            &self.fonts[font],
            &r,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        )
    }
    pub unsafe fn line(&self, x: f32, y: f32, u: f32, v: f32, c: u32, width: f32) {
        self.brush.SetColor(&color(c, 1.));
        self.rt.DrawLine(
            Vector2 { X: x, Y: y },
            Vector2 { X: u, Y: v },
            &self.brush,
            width,
            None,
        )
    }
    pub unsafe fn video(&mut self, f: &Frame, r: R) -> Result<()> {
        if let Some(b) = self.video_bitmap.as_ref().filter(|b| {
            let size = b.GetPixelSize();
            size.width == f.w && size.height == f.h
        }) {
            b.CopyFromMemory(None, f.data.as_ptr().cast(), f.w * 4)?;
        } else {
            let b = self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: f.w,
                    height: f.h,
                },
                Some(f.data.as_ptr().cast()),
                f.w * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )?;
            self.video_bitmap = Some(b);
        }
        self.rt.DrawBitmap(
            self.video_bitmap.as_ref().unwrap(),
            Some(&r),
            1.,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
        Ok(())
    }
    pub unsafe fn image(&mut self, f: &Arc<Frame>, r: R, pixel: bool) -> Result<()> {
        let t = if let Some(i) = self.textures.iter().position(|(a, _)| Arc::ptr_eq(a, f)) {
            self.textures.remove(i)
        } else {
            while self.textures.iter().map(|t| t.0.data.len()).sum::<usize>() + f.data.len()
                > if f.original.is_some() || self.textures.iter().any(|t| t.0.original.is_some()) {
                    210000000
                } else {
                    160000000
                }
                || self.textures.len() > 32
            {
                self.textures.remove(0);
            }
            let b = self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: f.w,
                    height: f.h,
                },
                Some(f.data.as_ptr().cast()),
                f.w * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )?;
            (f.clone(), b)
        };
        self.rt.DrawBitmap(
            &t.1,
            Some(&r),
            1.,
            if pixel {
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR
            } else {
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR
            },
            None,
        );
        self.textures.push(t);
        Ok(())
    }
    pub unsafe fn begin(&mut self, w: u32, h: u32, dpi: f32, dark: bool) -> Result<()> {
        self.dark = dark;
        let size = D2D_SIZE_U {
            width: w,
            height: h,
        };
        if let Some(s) = &mut self.surface {
            s.resize(w as _, h as _)?
        } else if self.rt.GetPixelSize() != size {
            self.rt.cast::<ID2D1HwndRenderTarget>()?.Resize(&size)?
        }
        self.rt.SetDpi(dpi, dpi);
        self.rt.BeginDraw();
        self.rt
            .Clear(Some(&color(if dark { 0x1c1c1e } else { 0xf5f5f7 }, 1.)));
        Ok(())
    }
}

impl Canvas {
    // Muestrea la imagen detrás del control en una cuadrícula de 3 DIP.
    // El desplazamiento radial se concentra en los últimos píxeles de la cápsula.
    pub unsafe fn frost(&self, r: R, area: R, f: &Frame) {
        self.frost_round(r, area, f, 18.)
    }
    pub unsafe fn frost_round(&self, r: R, area: R, f: &Frame, corner: f32) {
        if r.bottom <= area.top
            || r.right <= area.left
            || r.left >= area.right
            || r.top >= area.bottom
        {
            return;
        }
        let w = ((r.right - r.left) / 3.).ceil() as u32;
        let h = ((r.bottom - r.top) / 3.).ceil() as u32;
        let mut data = vec![0u8; (w * h * 4) as usize];
        let sx = f.w as f32 / (area.right - area.left);
        let sy = f.h as f32 / (area.bottom - area.top);
        for j in 0..h {
            for i in 0..w {
                let x = r.left + (i as f32 + 0.5) * 3.;
                let y = r.top + (j as f32 + 0.5) * 3.;
                let radius = corner
                    .min((r.right - r.left) / 2.)
                    .min((r.bottom - r.top) / 2.);
                let dx = x - x.clamp(r.left + radius, (r.right - radius).max(r.left + radius));
                let dy = y - y.clamp(r.top + radius, (r.bottom - radius).max(r.top + radius));
                let rad = (dx * dx + dy * dy).sqrt();
                if rad > corner {
                    continue;
                }
                let shift = 0.34 * (rad / corner).powi(5);
                let mut sum = [0u32; 3];
                for b in -3..=3 {
                    for a in -3..=3 {
                        let u = ((x - dx * shift - area.left + a as f32 * 3.) * sx) as i64;
                        let v = ((y - dy * shift - area.top + b as f32 * 3.) * sy) as i64;
                        let weight = ((4 - i32::abs(a)) * (4 - i32::abs(b))) as u32;
                        if u >= 0 && v >= 0 && u < f.w as i64 && v < f.h as i64 {
                            let at = (v as usize * f.w as usize + u as usize) * 4;
                            for channel in 0..3 {
                                sum[channel] += weight
                                    * (f.data[at + channel] as u32
                                        + if self.dark {
                                            0
                                        } else {
                                            255 - f.data[at + 3] as u32
                                        })
                            }
                        } else {
                            for n in &mut sum {
                                *n += weight * if self.dark { 28 } else { 245 }
                            }
                        }
                    }
                }
                let off = ((j * w + i) * 4) as usize;
                let alpha =
                    ((corner - rad).clamp(0., 3.) * if self.dark { 24. } else { 38. }) as u32;
                for q in 0..3 {
                    data[off + q] = (sum[q] * alpha / 65280) as u8
                }
                data[off + 3] = alpha as u8;
            }
        }
        if let Ok(bitmap) = self.rt.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            Some(data.as_ptr().cast()),
            w * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
            },
        ) {
            self.rt.DrawBitmap(
                &bitmap,
                Some(&r),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        }
    }
}

impl Canvas {
    pub unsafe fn symbol(&self, id: usize, r: R) -> bool {
        let x = (r.left + r.right) / 2.;
        let y = (r.top + r.bottom) / 2.;
        let fg = self.fg();
        self.brush.SetColor(&color(fg, 1.));
        let stroke =
            |a: f32, b: f32, c: f32, d: f32| self.line(x + a, y + b, x + c, y + d, fg, 1.5);
        let outline = |a, b, w, h, radius| {
            self.rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(x + a, y + b, w, h),
                    radiusX: radius,
                    radiusY: radius,
                },
                &self.brush,
                1.5,
                None,
            )
        };
        match id {
            4 => {
                outline(-9., -6.5, 18., 13., 2.5);
                stroke(-3., -6., -3., 6.);
                for k in [-3., 0., 3.] {
                    stroke(-7., k, -5., k)
                }
            }
            5 | 6 => {
                outline(-8., -8., 12., 12., 6.);
                stroke(2., 2., 8., 8.);
                stroke(-5., -2., 1., -2.);
                if id == 6 {
                    stroke(-2., -5., -2., 1.)
                }
            }
            7 => {
                for dx in [-5., 0., 5.] {
                    self.pill(rect(x + dx - 1.4, y - 1.4, 2.8, 2.8), 1.4, fg, 1.)
                }
            }
            12 => {
                outline(-3., -3., 10., 11., 2.);
                stroke(-7., 4., -5., 4.);
                stroke(-7., 4., -7., -7.);
                stroke(-7., -7., 3., -7.);
                stroke(3., -7., 3., -5.)
            }
            22 => {
                stroke(-8., 7., -6., 2.);
                stroke(-6., 2., 4., -8.);
                stroke(4., -8., 8., -4.);
                stroke(8., -4., -2., 6.);
                stroke(-2., 6., -8., 7.);
                stroke(2., -6., 6., -2.);
                stroke(1., 7., 9., 7.)
            }
            _ => return false,
        }
        true
    }
    pub unsafe fn caption(&self, r: R, t: &str, font: usize, c: u32) {
        let f = &self.fonts[font];
        let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
        self.text(r, t, font, c);
        let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
    }
}
impl Canvas {
    // Rounded triangle, mirrored by passing a negative width.
    pub unsafe fn triangle(&self, x: f32, y: f32, width: f32, height: f32) -> Result<()> {
        let path = self.rt.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        let pt = |u: f32, v: f32| Vector2 {
            X: x + width * u,
            Y: y + height * v,
        };
        let curve = |u, v, a, b| {
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: pt(u, v),
                point2: pt(a, b),
            })
        };
        sink.BeginFigure(pt(-0.5, -0.39), D2D1_FIGURE_BEGIN_FILLED);
        curve(-0.5, -0.55, -0.34, -0.47);
        sink.AddLine(pt(0.43, -0.085));
        curve(0.60, 0., 0.43, 0.085);
        sink.AddLine(pt(-0.34, 0.47));
        curve(-0.5, 0.55, -0.5, 0.39);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        self.brush.SetColor(&color(0xf6f5f3, 0.96));
        self.rt.FillGeometry(&path, &self.brush, None);
        Ok(())
    }
}

// Rasterize only the lens, in physical pixels. The rest of the track stays in Direct2D.
impl Canvas {
    pub unsafe fn glass_slider(
        &self,
        track: R,
        fraction: f64,
        lift: f32,
        velocity: f32,
        hover: bool,
        frame: Option<&Frame>,
        area: R,
    ) {
        let cy = track.top + 15.;
        let len = track.right - track.left;
        let fill = len * fraction.clamp(0., 1.) as f32;
        let cx = track.left + fill;
        let rail = 3.1 + 0.45 * lift;
        self.pill(
            rect(track.left, cy - rail, len, 2. * rail),
            rail,
            0xffffff,
            0.24,
        );
        if fill > 0. {
            self.pill(
                rect(track.left, cy - rail, fill, 2. * rail),
                rail,
                0xffffff,
                0.98,
            )
        }
        let over = if hover { (1. - lift).max(0.) } else { 0. };
        let radius = 8.7 + 3.9 * lift + 0.8 * over - velocity.abs() * 0.8;
        let flat = 2.7 + 1.6 * lift + velocity.abs() * 3.;
        let hw = radius + flat;
        for i in 1..=5 {
            let pad = i as f32 * (0.8 + lift * 0.4);
            self.pill(
                rect(
                    cx - hw - pad,
                    cy - radius - pad + 1.5 + lift,
                    2. * (hw + pad),
                    2. * (radius + pad),
                ),
                radius + pad,
                0,
                0.045,
            );
        }
        let mut dpi = 96.;
        let mut other = 96.;
        self.rt.GetDpi(&mut dpi, &mut other);
        let scale = (dpi / 96.).clamp(1.5, 4.);
        let w = ((hw + 1.) * 2. * scale).ceil() as u32;
        let h = ((radius + 1.) * 2. * scale).ceil() as u32;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        // Tint the refracted track using the same video region as the glass panel.
        let mut tint = [45., 43., 42.];
        if let Some(f) = frame.filter(|_| contains(area, cx, cy)) {
            for dy in [-8., 0., 8.] {
                for dx in [-10., 0., 10.] {
                    let u = (((cx + dx - area.left) * f.w as f32 / (area.right - area.left))
                        as u32)
                        .min(f.w - 1);
                    let v = (((cy + dy - area.top) * f.h as f32 / (area.bottom - area.top)) as u32)
                        .min(f.h - 1);
                    let at = ((v * f.w + u) * 4) as usize;
                    for k in 0..3 {
                        tint[k] += f.data[at + k] as f32 * 0.022;
                    }
                }
            }
        }
        for j in 0..h {
            let y = (j as f32 + 0.5 - h as f32 * 0.5) / scale;
            for i in 0..w {
                let x = (i as f32 + 0.5 - w as f32 * 0.5) / scale;
                let dx = x - x.clamp(-flat, flat);
                let dist = (dx * dx + y * y).sqrt();
                let edge = radius - dist;
                let alpha = (edge * scale + 0.5).clamp(0., 1.);
                if alpha == 0. {
                    continue;
                }
                let nx = dx / radius;
                let ny = y / radius;
                let rim = (dist / radius).min(1.).powi(5);
                // Bend both edges of the rail toward the inside of the capsule.
                let sx = x * (0.76 + rim * 0.57) + velocity * 1.5;
                let sy = y * (0.65 + rim * 0.9);
                let track_dist = ((sx + cx) - (sx + cx).clamp(track.left, track.right)).hypot(sy);
                let coverage = (rail + 0.6 - track_dist).clamp(0., 1.);
                let light = (-0.54 * nx - 0.84 * ny + velocity * 0.18).clamp(-1., 1.);
                let highlight = (light.max(0.).powi(4) + (-light).max(0.).powi(6) * 0.82) * rim;
                let shine = ((1. - ((ny + 0.67) * 5.).abs()).max(0.)
                    * (1. - (nx + 0.18).abs()).max(0.))
                .powi(2);
                let gloss = (highlight * 1.3
                    + shine * 0.7
                    + rim * 0.22
                    + if edge < 0.7 { 0.35 } else { 0. })
                .min(1.);
                let milk =
                    (0.94 - 0.78 * lift - 0.16 * over - 0.31 * rim + ny * 0.09).clamp(0., 1.);
                let at = ((j * w + i) * 4) as usize;
                for k in 0..3 {
                    let split = (0.5 - sx + (1. - k as f32) * rim * 1.6).clamp(0., 1.);
                    let rail_color = 0.25 + split * 0.75;
                    let base = tint[k] + (255. - tint[k]) * coverage * rail_color;
                    let body = (base + (252. - base) * milk) * (1. - 0.45 * rim);
                    pixels[at + k] = ((body + (255. - body) * gloss) * alpha).round() as u8;
                }
                pixels[at + 3] = (255. * alpha).round() as u8;
            }
        }
        let dest = rect(
            cx - w as f32 / (2. * scale),
            cy - h as f32 / (2. * scale),
            w as f32 / scale,
            h as f32 / scale,
        );
        if let Ok(b) = self.rt.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            Some(pixels.as_ptr().cast()),
            w * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
            },
        ) {
            self.rt.DrawBitmap(
                &b,
                Some(&dest),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        } else {
            self.pill(
                rect(cx - hw, cy - radius, hw * 2., radius * 2.),
                radius,
                0xffffff,
                1.,
            )
        }
    }
}
