use super::*;
pub const TOOLS: [&str; 8] = [
    "Lápiz",
    "Línea",
    "Flecha",
    "Rectángulo",
    "Elipse",
    "Recortar",
    "Pixelar",
    "Subrayador",
];
pub unsafe fn choose(h: HWND) -> usize {
    let Ok(m) = CreatePopupMenu() else { return 0 };
    for (i, label) in TOOLS.iter().enumerate() {
        let _ = AppendMenuW(m, MF_STRING, 60 + i, &HSTRING::from(*label));
    }
    for (id, label) in [
        (68, "Trazo fino"),
        (69, "Trazo grueso"),
        (70, "Exposición +"),
        (71, "Exposición −"),
        (72, "Contraste +"),
        (73, "Contraste −"),
        (74, "Saturación +"),
        (75, "Saturación −"),
        (76, "Más cálido"),
        (77, "Más frío"),
        (78, "Reducir al 50 %"),
        (79, "Ajuste automático"),
    ] {
        if id == 68 || id == 70 {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        }
        let _ = AppendMenuW(m, MF_STRING, id, &HSTRING::from(label));
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let choice = TrackPopupMenu(m, TPM_RETURNCMD, p.x, p.y, Some(0), h, None).0;
    let _ = DestroyMenu(m);
    choice as usize
}
impl App {
    pub fn stroke(&self) -> Vec<(f32, f32)> {
        if self.ink.len() < 2 || self.tool == 0 || self.tool == 7 {
            return self.ink.clone();
        }
        let a = self.ink[0];
        let b = *self.ink.last().unwrap();
        match self.tool {
            1 => vec![a, b],
            2 => {
                let t = (b.1 - a.1).atan2(b.0 - a.0);
                let tip = |dir: f32| (b.0 - 16. * dir.cos(), b.1 - 16. * dir.sin());
                vec![a, b, tip(t + 0.52), b, tip(t - 0.52)]
            }
            4 => {
                let (rx, ry) = ((b.0 - a.0) / 2., (b.1 - a.1) / 2.);
                (0..=96)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::TAU / 96.;
                        (a.0 + rx * (1. + t.cos()), a.1 + ry * (1. + t.sin()))
                    })
                    .collect()
            }
            _ => vec![a, (a.0, b.1), b, (b.0, a.1), a],
        }
    }
    pub fn thickness(&self) -> f32 {
        if self.tool == 7 {
            15.
        } else if self.thick {
            6.
        } else {
            2.5
        }
    }
    pub fn region(&self, f: &mut Frame) -> bool {
        if self.ink.len() < 2 {
            return false;
        }
        let (w, h) = (f.w as usize, f.h as usize);
        let r = self.area;
        let point = |(x, y): (f32, f32)| {
            (
                ((x - r.left) / (r.right - r.left) * w as f32)
                    .round()
                    .clamp(0., w as f32) as usize,
                ((y - r.top) / (r.bottom - r.top) * h as f32)
                    .round()
                    .clamp(0., h as f32) as usize,
            )
        };
        let (a, b) = point(self.ink[0]);
        let (c, d) = point(*self.ink.last().unwrap());
        let (x, y, u, v) = (a.min(c), b.min(d), a.max(c), b.max(d));
        if u <= x || v <= y {
            return false;
        }
        if self.tool == 5 {
            for j in y..v {
                f.data
                    .copy_within((j * w + x) * 4..(j * w + u) * 4, (j - y) * (u - x) * 4)
            }
            f.data.truncate((u - x) * (v - y) * 4);
            f.w = (u - x) as u32;
            f.h = (v - y) as u32;
        } else {
            let size = ((w as f32 / (r.right - r.left)) * 14.).max(5.) as usize;
            for j in (y..v).step_by(size) {
                for i in (x..u).step_by(size) {
                    let idx = (j * w + i) * 4;
                    let color: [u8; 4] = f.data[idx..idx + 4].try_into().unwrap();
                    for row in j..(j + size).min(v) {
                        for px in f.data[(row * w + i) * 4..(row * w + (i + size).min(u)) * 4]
                            .chunks_exact_mut(4)
                        {
                            px.copy_from_slice(&color)
                        }
                    }
                }
            }
        }
        true
    }
}
pub fn adjust(f: &mut Frame, id: usize) {
    if id == 78 {
        let (w, h) = (f.w as usize, f.h as usize);
        let (n, m) = ((w / 2).max(1), (h / 2).max(1));
        for y in 0..m {
            for x in 0..n {
                let pos = (2 * y * w + 2 * x) * 4;
                f.data.copy_within(pos..pos + 4, (y * n + x) * 4)
            }
        }
        f.data.truncate(n * m * 4);
        f.w = n as _;
        f.h = m as _;
        return;
    }
    let mut low = 255.;
    let mut high = 0.;
    if id == 79 {
        for p in f.data.chunks_exact(4).filter(|p| p[3] == 255) {
            let value = (p[0] as f32 + p[1] as f32 * 2. + p[2] as f32) / 4.;
            low = f32::min(low, value);
            high = f32::max(high, value)
        }
    }
    let sign = if id % 2 == 0 { 1. } else { -1. };
    for p in f.data.chunks_exact_mut(4) {
        let alpha = p[3] as f32;
        let gray = p[0] as f32 * 0.114 + p[1] as f32 * 0.587 + p[2] as f32 * 0.299;
        for (i, c) in p[..3].iter_mut().enumerate() {
            let x = *c as f32;
            *c = match id {
                70 | 71 => x * if sign > 0. { 1.19 } else { 0.84 },
                72 | 73 => x + (x - alpha / 2.) * sign * 0.17,
                74 | 75 => x + (x - gray) * sign * 0.22,
                76 | 77 => x + (i as f32 - 1.) * sign * alpha * 0.06,
                79 if high - low > 1. => (x - low * alpha / 255.) * 255. / (high - low),
                _ => x,
            }
            .clamp(0., alpha) as u8
        }
    }
}
