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
    video_bitmap: Option<(std::sync::Weak<Frame>, ID2D1Bitmap)>,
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
            (t.cast()?, Some(surface::Surface::new(hwnd, t)))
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
    pub unsafe fn video(&mut self, f: &Arc<Frame>, r: R) -> Result<()> {
        // A slider can animate several times per video frame. A weak identity
        // lets the decoder keep reusing its pixel buffer via Arc::try_unwrap.
        if let Some((source, b)) = self.video_bitmap.as_mut().filter(|(_, b)| {
            let size = b.GetPixelSize();
            size.width == f.w && size.height == f.h
        }) {
            if source.as_ptr() != Arc::as_ptr(f) {
                b.CopyFromMemory(None, f.data.as_ptr().cast(), f.w * 4)?;
                *source = Arc::downgrade(f);
            }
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
            self.video_bitmap = Some((Arc::downgrade(f), b));
        }
        self.rt.DrawBitmap(
            &self.video_bitmap.as_ref().unwrap().1,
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
        self.frost_round(r, area, f, 18.);
    }
    pub unsafe fn frost_round(&self, r: R, area: R, f: &Frame, corner: f32) -> Option<Frost> {
        if r.bottom <= area.top
            || r.right <= area.left
            || r.left >= area.right
            || r.top >= area.bottom
        {
            return None;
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
        Some(Frost {
            area: r,
            w,
            h,
            data,
        })
    }
}

// Keep the panel's existing premultiplied samples for the active lens. No
// second blur or readback from the render target during scrubbing.
pub struct Frost {
    area: R,
    w: u32,
    h: u32,
    data: Vec<u8>,
}

impl Frost {
    fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        // Match DrawBitmap's linear filter, including its half-texel offset.
        let axis = |p: f32, start: f32, end: f32, n: u32| {
            let t = ((p - start) * n as f32 / (end - start) - 0.5).clamp(0., (n - 1) as f32);
            (t as u32, (t as u32 + 1).min(n - 1), t.fract())
        };
        let (l, r, dx) = axis(x, self.area.left, self.area.right, self.w);
        let (t, b, dy) = axis(y, self.area.top, self.area.bottom, self.h);
        let channel = |k: usize| {
            let at = |i, j| self.data[((j * self.w + i) * 4) as usize + k] as f32;
            let row = |j| at(l, j) * (1. - dx) + at(r, j) * dx;
            row(t) * (1. - dy) + row(b) * dy
        };
        // Dark glass, then the frosted video, then the panel's dark overlay, BGRA.
        let keep = 1. - channel(3) / 255.;
        std::array::from_fn(|k| {
            let glass = [52., 50., 50.][k] * keep + channel(k);
            glass * 0.72 + [20., 16., 16.][k] * 0.28
        })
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
            16 => {
                outline(-7.5, -7.5, 15., 15., 7.5);
                self.rt
                    .PushAxisAlignedClip(&rect(x, y - 8., 8., 16.), D2D1_ANTIALIAS_MODE_ALIASED);
                self.pill(rect(x - 7.5, y - 7.5, 15., 15.), 7.5, fg, 1.);
                self.rt.PopAxisAlignedClip();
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

// Track bounds include both end caps. The same inset is used for painting,
// absolute clicks and relative drags, independent of the animated lens size.
#[derive(Clone, Copy, Default)]
pub struct SliderTrack {
    pub bounds: R,
}

impl SliderTrack {
    const HALF_WIDTH: f32 = 11.;
    const RADIUS: f32 = 8.75;

    pub fn new(left: f32, right: f32, cy: f32) -> Self {
        Self {
            bounds: rect(
                left,
                cy - 15.,
                (right - left).max(2. * Self::HALF_WIDTH + 1.),
                30.,
            ),
        }
    }

    fn travel(self) -> f32 {
        (self.bounds.right - self.bounds.left - 2. * Self::HALF_WIDTH).max(1.)
    }

    pub fn center(self, value: f64) -> f32 {
        self.bounds.left + Self::HALF_WIDTH + self.travel() * value.clamp(0., 1.) as f32
    }

    pub fn value(self, x: f32) -> f32 {
        ((x - self.center(0.)) / self.travel()).clamp(0., 1.)
    }

    pub fn grab_offset(self, x: f32, value: f64) -> f32 {
        let delta = x - self.center(value);
        if delta.abs() < Self::HALF_WIDTH {
            delta
        } else {
            0.
        }
    }
}

impl Canvas {
    pub unsafe fn glass_slider(
        &self,
        track: SliderTrack,
        fraction: f64,
        pose: slider_motion::ThumbPose,
        frost: Option<&Frost>,
    ) {
        let slider_motion::ThumbPose {
            lift,
            glass,
            stretch: velocity,
        } = pose;
        let r = track.bounds;
        let cy = (r.top + r.bottom) * 0.5;
        let cx = track.center(fraction);
        let rail = 3.25;
        let muted = 0.18;
        // A 6.5 pt track with a white fill. Clip a full capsule so that the
        // split is straight, including when it shows through the moving thumb.
        let groove = rect(r.left, cy - rail, r.right - r.left, rail * 2.);
        self.pill(groove, rail, 0xffffff, muted);
        let split = r.left + fraction.clamp(0., 1.) as f32 * (r.right - r.left);
        if split > r.left {
            self.rt.PushAxisAlignedClip(
                &rect(r.left - 1., r.top, split - r.left + 1., 30.),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            self.pill(groove, rail, 0xffffff, 1.);
            self.rt.PopAxisAlignedClip();
        }
        let radius = SliderTrack::RADIUS + 3.75 * lift - velocity.abs() * 0.7;
        let hw = SliderTrack::HALF_WIDTH + 5. * lift + velocity.abs() * 2.4;
        let flat = hw - radius;
        let shape = |pad: f32, dy: f32| {
            rect(
                cx - hw - pad,
                cy - radius - pad + dy,
                2. * (hw + pad),
                2. * (radius + pad),
            )
        };
        // Soft contact shadow, slightly heavier below the thumb.
        for (pad, opacity) in [
            (5., 0.012),
            (4., 0.018),
            (3., 0.032),
            (2., 0.046),
            (1., 0.064),
        ] {
            let pad = pad * (1. + 0.3 * lift);
            self.pill(shape(pad, 0.75 + lift), radius + pad, 0, opacity);
        }
        // Both resting sliders are solid white vectors, even on hover. Only
        // the pressed lens needs a bitmap or any per-pixel work.
        if glass == 0. {
            self.pill(shape(0., 0.), radius, 0xffffff, 1.);
            return;
        }

        let mut dpi = 96.;
        let mut other = 96.;
        self.rt.GetDpi(&mut dpi, &mut other);
        let scale = (dpi / 96.).clamp(2., 4.);
        let w = ((hw + 1.) * 2. * scale).ceil() as u32;
        let h = ((radius + 1.) * 2. * scale).ceil() as u32;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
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

                // Magnify the track through the middle and curve it back
                // towards its actual position around the rounded ends.
                let rim = (dist / radius).min(1.).powi(5);
                let sx = cx + x * 0.74 + dx * rim * 0.59 + velocity * 1.2;
                let sy = y * (0.63 + 0.78 * rim);
                let backdrop = frost.map_or([43., 40., 40.], |f| f.sample(sx, cy + sy));
                let cap = sx - sx.clamp(r.left + rail, r.right - rail);
                let on_track = (rail + 0.5 - (cap * cap + sy * sy).sqrt()).clamp(0., 1.);
                let filled = (split - sx + 0.5).clamp(0., 1.);
                let coverage = on_track * (muted + (1. - muted) * filled);

                // Directional specular edges, leaving the center clear.
                let light = ((dx * 0.55 + y * 0.835) / radius).abs().min(1.);
                let rim_light = (1. - edge).clamp(0., 1.).powi(2) * (0.32 + 0.67 * light);
                let reflection = (rim_light + rim * 0.38 * light.powi(6)).min(1.);
                let at = ((j * w + i) * 4) as usize;
                for k in 0..3 {
                    let base = backdrop[k] + (255. - backdrop[k]) * coverage;
                    let refracted = base * (1. - 0.38 * rim);
                    let body = 255. - (255. - refracted) * (1. - reflection) * 0.92 * glass;
                    pixels[at + k] = (body * alpha).round() as u8;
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
            self.pill(shape(0., 0.), radius, 0xffffff, 1.)
        }
    }
}

#[test]
fn slider_travel_and_grab() {
    for len in [84., 164., 320.] {
        let track = SliderTrack::new(47.5, 47.5 + len, 33.);
        assert_eq!(track.center(0.), 58.5);
        assert_eq!(track.center(1.), track.bounds.right - 11.);
        assert_eq!(track.value(track.bounds.left), 0.);
        assert_eq!(track.value(track.bounds.right), 1.);
        for value in [0., 0.25, 0.5, 0.75, 1.] {
            let x = track.center(value);
            let grab = track.grab_offset(x + 8., value);
            assert_eq!(grab, 8.);
            assert_eq!(track.value(x + 8. - grab), value as f32);
            assert_eq!(track.grab_offset(x + 12., value), 0.);
        }
    }
}
