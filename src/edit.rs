use super::*;
pub const COLORS: [u32; 2] = [0xff3838, 0x007aff];
impl App {
    pub fn edit(&mut self, id: usize) {
        let Some(old) = self.frame.clone() else {
            return;
        };
        if !old.full {
            return;
        }
        if id == 30 || id == 31 {
            match self.edits.move_by(&old, id == 31) {
                Ok(Some(frame)) => {
                    if (old.w, old.h, old.original) != (frame.w, frame.h, frame.original) {
                        self.reset()
                    }
                    self.frame = Some(Arc::new(frame));
                    self.dirty = self.edits.dirty();
                    self.err.clear();
                }
                Ok(None) => {}
                Err(_) => {
                    self.err = "No se pudo leer el historial. No se modificó la imagen.".into()
                }
            }
            return;
        }
        let (w, h) = (old.w as usize, old.h as usize);
        let mut f = Frame {
            original: None,
            data: old.data.clone(),
            w: old.w,
            h: old.h,
            count: old.count,
            full: true,
        };
        if (70..=79).contains(&id) {
            markup::adjust(&mut f, id);
            if id == 78 {
                self.reset()
            }
        } else if id == 99 && matches!(self.tool, 5 | 6) {
            if !self.region(&mut f) {
                return;
            }
            if self.tool == 5 {
                self.reset()
            }
        } else if id == 21 || id == 32 {
            for y in 0..h {
                for x in 0..w {
                    let j = 4 * if id == 21 {
                        x * h + h - 1 - y
                    } else {
                        y * w + w - 1 - x
                    };
                    let i = (y * w + x) * 4;
                    f.data[j..j + 4].copy_from_slice(&old.data[i..i + 4])
                }
            }
            if id == 21 {
                std::mem::swap(&mut f.w, &mut f.h);
                self.reset()
            }
        } else if id == 33 {
            for p in f.data.chunks_exact_mut(4) {
                let a = (p[0] as u32 * 11 + p[1] as u32 * 59 + p[2] as u32 * 30) / 100;
                p[..3].fill(a as u8)
            }
        } else {
            let z = w as f32 / (self.area.right - self.area.left);
            let radius = (self.thickness() * 0.5 * z).clamp(1., 60.) as i32;
            let col = (COLORS[self.pen] | 0xff000000).to_le_bytes();
            for line in self.stroke().windows(2) {
                let (x, y) = line[0];
                let (u, v) = (line[1].0 - x, line[1].1 - y);
                let n = ((u.abs().max(v.abs()) * z).ceil() as usize).clamp(1, 10000);
                for k in 0..=n {
                    let t = k as f32 / n as f32;
                    let a = ((x + t * u - self.area.left) * z) as i32;
                    let b = ((y + t * v - self.area.top) * z) as i32;
                    for j in (b - radius).max(0)..=(b + radius).min(h as i32 - 1) {
                        for i in (a - radius).max(0)..=(a + radius).min(w as i32 - 1) {
                            if (i - a).pow(2) + (j - b).pow(2) <= radius * radius {
                                let off = 4 * (j as usize * w + i as usize);
                                if self.tool == 7 {
                                    for q in 0..4 {
                                        f.data[off + q] =
                                            ((old.data[off + q] as u16 * 3 + col[q] as u16 * 2) / 5)
                                                as u8
                                    }
                                } else {
                                    f.data[off..off + 4].copy_from_slice(&col)
                                }
                            }
                        }
                    }
                }
            }
        }
        match self.edits.record(&old, &f) {
            Ok(true) => {
                self.err.clear();
                self.dirty = self.edits.dirty();
                self.frame = Some(Arc::new(f))
            }
            Ok(false) => {}
            Err(_) => {
                self.err =
                    "No se aplicó la edición. Comprueba el espacio disponible para el historial."
                        .into()
            }
        }
    }
}
