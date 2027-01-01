use super::*;
use windows::Win32::Graphics::Direct2D::ID2D1DCRenderTarget;
pub struct Surface {
    pub target: ID2D1DCRenderTarget,
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u32,
    size: SIZE,
    client: RECT,
    maximized: bool,
}
impl Surface {
    pub unsafe fn new(hwnd: HWND, target: ID2D1DCRenderTarget) -> Self {
        Self {
            target,
            hwnd,
            dc: CreateCompatibleDC(None),
            bitmap: Default::default(),
            original: Default::default(),
            bits: std::ptr::null_mut(),
            size: Default::default(),
            client: Default::default(),
            maximized: false,
        }
    }
    pub unsafe fn resize(&mut self, w: i32, h: i32) -> Result<()> {
        // A maximized WS_OVERLAPPEDWINDOW extends past the work area.
        // Bind Direct2D to the client portion of a window-sized bitmap
        // so image coordinates, hit testing and the visible edges agree.
        let mut client = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        self.maximized = IsZoomed(self.hwnd).as_bool();
        let (w, h) = if self.maximized {
            let mut outer = RECT::default();
            GetWindowRect(self.hwnd, &mut outer)?;
            let mut origin = POINT::default();
            ClientToScreen(self.hwnd, &mut origin).ok()?;
            client.left = origin.x - outer.left;
            client.top = origin.y - outer.top;
            client.right += client.left;
            client.bottom += client.top;
            (outer.right - outer.left, outer.bottom - outer.top)
        } else {
            (w, h)
        };
        if self.size.cx == w && self.size.cy == h && self.client == client {
            return Ok(());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = std::ptr::null_mut();
        let b = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut raw, None, 0)?;
        let old = SelectObject(self.dc, b.into());
        if self.bitmap.is_invalid() {
            self.original = old
        } else {
            let _ = DeleteObject(old);
        }
        self.bitmap = b;
        self.bits = raw.cast();
        self.size = SIZE { cx: w, cy: h };
        self.client = client;
        self.target.BindDC(self.dc, &client)
    }
    pub unsafe fn present(&mut self, dpi: f32, square: bool) -> Result<()> {
        let (w, ht) = (self.size.cx as usize, self.size.cy as usize);
        if !square && !self.maximized {
            let pixels = std::slice::from_raw_parts_mut(self.bits, w * ht);
            round(pixels, w, ht, 19. * dpi / 96.);
        }
        // The size passed here also sets the HWND bounds. Always use the
        // full bitmap, never the inset client size used to draw the image.
        UpdateLayeredWindow(
            self.hwnd,
            None,
            None,
            Some(&self.size),
            Some(self.dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            }),
            ULW_ALPHA,
        )
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.bitmap.is_invalid() {
                SelectObject(self.dc, self.original);
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}
// Superelipse simétrica. Solo se modifican las cuatro esquinas del DIB premultiplicado.
fn round(pixels: &mut [u32], w: usize, h: usize, r: f32) {
    let n = (r.ceil() as usize).min(w / 2).min(h / 2);
    for y in 0..n {
        for x in 0..n {
            let u = (r - x as f32 - 0.5).max(0.);
            let v = (r - y as f32 - 0.5).max(0.);
            let distance = (u.powf(2.35) + v.powf(2.35)).powf(1. / 2.35);
            let a = ((r + 0.5 - distance) * 255.).clamp(0., 255.) as u32;
            if a == 255 {
                break;
            }
            for index in [
                y * w + x,
                (y + 1) * w - x - 1,
                (h - 1 - y) * w + x,
                (h - y) * w - x - 1,
            ] {
                let mut c = pixels[index].to_ne_bytes();
                for b in &mut c {
                    *b = ((*b as u32 * a + 127) / 255) as u8
                }
                pixels[index] = u32::from_ne_bytes(c);
            }
        }
    }
}
#[test]
fn mask() {
    let mut p = [u32::MAX; 64 * 64];
    round(&mut p, 64, 64, 19.);
    assert_eq!(p[0], 0);
    assert_eq!(p[32], u32::MAX);
    assert!(p.iter().any(|&v| v > 0 && v < u32::MAX));
    assert!(p.iter().eq(p.iter().rev()))
}

#[cfg(test)]
impl Surface {
    pub unsafe fn snapshot(&self, path: &str) -> Result<()> {
        init();
        let (w, h) = (self.size.cx as u32, self.size.cy as u32);
        let frame = Frame {
            original: None,
            data: std::slice::from_raw_parts(self.bits.cast::<u8>(), w as usize * h as usize * 4)
                .to_vec(),
            w,
            h,
            count: 1,
            full: true,
        };
        save(&frame, std::path::Path::new(path))
    }
}
