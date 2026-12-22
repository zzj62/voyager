#![windows_subsystem = "windows"]
mod animation;
mod codec;
mod draw;
mod edit;
mod history;
mod markup;
mod media;
mod native;
mod pdf;
mod preferences;
mod slider_motion;
mod sound;
mod surface;
mod tiles;
mod timeline;
use draw::*;
use media::*;
use native::*;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::*,
        Arc,
    },
    time::Instant,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const READY: u32 = WM_APP + 1;
type Image = Arc<Frame>;

// Keep the draggable title clear of every button, even on compact windows.
fn toolbar_start(w: f32) -> f32 {
    w - if w > 670. { 343. } else { 220. }
}

#[derive(Default)]
struct App {
    player: Option<video::Player>,
    sound: Option<(f64, bool)>,
    movie: bool,
    key: Key,
    layout: usize,
    drag_page: Option<usize>,
    reorder: Option<(usize, usize)>,
    tiles: tiles::Tiles,
    selection: Option<((f32, f32), (f32, f32))>,
    selecting: bool,
    locked: bool,
    pass: String,
    searching: bool,
    query: String,
    search_status: String,
    search_token: Arc<AtomicUsize>,
    frame: Option<Image>,
    cache: Vec<(Key, Image)>,
    files: Vec<PathBuf>,
    index: usize,
    epoch: Arc<AtomicUsize>,
    tx: Option<Sender<Job>>,
    background: Option<(Sender<Job>, Receiver<Reply>)>,
    window: usize,
    pending_recent: bool,
    zoom: f32,
    tween: Option<(Instant, f32, f32, f32, f32)>,
    dx: f32,
    dy: f32,
    area: R,
    scale: f32,
    drag: Option<(f32, f32)>,
    buttons: Vec<(R, usize)>,
    hover: usize,
    side: bool,
    offset: usize,
    editing: bool,
    dark: bool,
    pixel: bool,
    bg: usize,
    err: String,
    edits: timeline::Timeline,
    ink: Vec<(f32, f32)>,
    pen: usize,
    tool: usize,
    thick: bool,
    tools_anim: Option<Instant>,
    hover_start: Option<Instant>,
    fullscreen: Option<RECT>,
    dirty: bool,
    requested: Vec<Key>,
    budget: usize,
    sidebar: f32,
    resize: bool,
    progress: f32,
    animation: Option<(Instant, f32)>,
}
fn supported(p: &std::path::Path) -> bool {
    matches!(
        ext(p).as_str(),
        "jpg"
            | "jpeg"
            | "jpe"
            | "jfif"
            | "jif"
            | "jfi"
            | "png"
            | "apng"
            | "bmp"
            | "dib"
            | "gif"
            | "ico"
            | "tif"
            | "tiff"
            | "webp"
            | "svg"
            | "psd"
            | "wdp"
            | "hdp"
            | "jxr"
            | "avif"
            | "heic"
            | "heif"
            | "hif"
            | "3fr"
            | "ari"
            | "arw"
            | "bay"
            | "cr2"
            | "cr3"
            | "crw"
            | "dcs"
            | "dcr"
            | "drf"
            | "dng"
            | "erf"
            | "fff"
            | "iiq"
            | "k25"
            | "kdc"
            | "mef"
            | "mos"
            | "mrw"
            | "nef"
            | "nrw"
            | "orf"
            | "ori"
            | "pef"
            | "raf"
            | "raw"
            | "rw2"
            | "rwl"
            | "sr2"
            | "srf"
            | "srw"
            | "x3f"
    )
}
impl App {
    fn open(&mut self, p: PathBuf) {
        if self.frame.is_some() {
            history::remember(&self.key)
        }
        pdf::clear_password();
        self.pending_recent = true;
        self.locked = false;
        self.pass.clear();
        self.searching = false;
        self.query.clear();
        self.search_token.fetch_add(1, Ordering::AcqRel);
        self.layout = 0;
        self.files.clear();
        self.index = 0;
        self.offset = 0;
        self.cache.clear();
        let abs = std::path::absolute(&p).unwrap_or(p);
        let page = history::resume(&abs);
        self.offset = page.saturating_sub(1) as usize;
        self.load(Key(abs, page, 0))
    }
    fn load(&mut self, k: Key) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.tiles.reset();
        self.requested.clear();
        if let Some(p) = self.player.take() {
            self.sound = p.sound();
        }
        self.hover = 0;
        self.buttons.clear();
        self.movie = video::supported(&k.0);
        self.key = k;
        self.reset();
        self.err.clear();
        self.edits = Default::default();
        self.dirty = false;
        self.ink.clear();
        self.frame = None;
        if self.movie {
            self.editing = false;
            self.drag = None;
            return;
        }
        if let Some(i) = self.cache.iter().position(|v| v.0 == self.key && v.1.full) {
            let v = self.cache.remove(i);
            self.frame = Some(v.1.clone());
            self.cache.push(v);
            self.preload()
        } else {
            self.ask(self.key.clone(), false)
        }
    }
    fn reset(&mut self) {
        self.tween = None;
        self.selection = None;
        self.selecting = false;
        self.zoom = 0.;
        self.dx = 0.;
        self.dy = 0.
    }
    fn ask(&mut self, k: Key, bg: bool) {
        if bg && (self.cache.iter().any(|v| v.0 == k) || self.requested.contains(&k)) {
            return;
        }
        self.requested.push(k.clone());
        if bg && ext(&k.0) != "pdf" && self.window != 0 {
            let h = self.window;
            let worker = self.background.get_or_insert_with(|| {
                worker(self.epoch.clone(), move || unsafe {
                    let _ = PostMessageW(Some(HWND(h as _)), READY, WPARAM(0), LPARAM(0));
                })
            });
            let _ = worker.0.send((self.epoch.load(Ordering::Acquire), k, true));
            return;
        }
        let _ = self
            .tx
            .as_ref()
            .unwrap()
            .send((self.epoch.load(Ordering::Acquire), k, bg));
    }
    fn multi(&self) -> bool {
        ext(&self.key.0) == "pdf" || self.frame.as_ref().is_some_and(|v| v.count > 1)
    }
    fn len(&self) -> usize {
        if self.multi() {
            self.frame.as_ref().map_or(0, |f| f.count as usize)
        } else {
            self.files.len()
        }
    }
    fn pos(&self) -> usize {
        if self.multi() {
            self.key.1 as usize
        } else {
            self.index
        }
    }
    fn at(&self, i: usize) -> Key {
        if self.multi() {
            Key(self.key.0.clone(), i as u32, 0)
        } else {
            Key(self.files[i].clone(), 0, 0)
        }
    }
    fn preload(&mut self) {
        if self.movie {
            return;
        }
        for i in [self.pos() + 1, self.pos().wrapping_sub(1)] {
            if i < self.len() {
                self.ask(self.at(i), true)
            }
        }
    }
    fn receive(&mut self, (k, bg, r): Reply) {
        if !bg
            && k == self.key
            && r.as_ref()
                .is_err_and(|e| e.code().0 == 0x80070056u32 as i32)
        {
            self.locked = true;
            self.pass.clear();
            return;
        }
        if let Ok(f) = r {
            if f.full {
                self.requested.retain(|v| v != &k);
                self.cache.retain(|v| v.0 != k);
                self.cache.push((k.clone(), f.clone()));
                while self.cache.len() > 1
                    && (self.cache.len() > 64
                        || self.cache.iter().map(|v| v.1.data.len()).sum::<usize>()
                            > self.budget.max(64000000))
                {
                    let i = if self.cache.len() > 64 {
                        0
                    } else {
                        self.cache.iter().position(|v| v.0 .2 != 180).unwrap_or(0)
                    };
                    self.cache.remove(i);
                }
            }
            if k.2 == 3600
                && k.0 == self.key.0
                && k.1 == self.key.1
                && !bg
                && !self.edits.active()
                && self.zoom > 0.
                && f.full
            {
                if let Some(old) = &self.frame {
                    self.tween = None;
                    self.zoom *= old.w as f32 / f.w as f32;
                }
                self.key = k.clone();
            }
            if k == self.key && !bg && !self.edits.active() {
                self.frame = Some(f.clone());
                if f.full {
                    self.preload()
                }
            }
        } else if !bg && k == self.key {
            if k.1 > 0 && self.pending_recent {
                self.offset = 0;
                self.load(Key(k.0, 0, 0));
                return;
            }
            self.err =
                "No se pudo leer el archivo. Comprueba el formato, los permisos y el códec.".into()
        }
    }
    fn magnify(&mut self, factor: f32, x: f32, y: f32) {
        self.selection = None;
        if self.scale <= 0. {
            return;
        }
        let z = (self.scale * factor).clamp(0.01, 32.);
        let change = 1. - z / self.scale;
        self.dx += (x - (self.area.left + self.area.right) / 2.) * change;
        self.dy += (y - (self.area.top + self.area.bottom) / 2.) * change;
        self.zoom = z;
    }
    unsafe fn zoom_by(&mut self, h: HWND, factor: f32, x: f32, y: f32) {
        if self.frame.is_none() {
            return;
        }
        let target = (self.tween.map_or(self.scale, |v| v.2) * factor).clamp(0.01, 32.);
        if !motion() {
            self.magnify(target / self.scale, x, y);
            return;
        }
        let from = self.scale;
        self.tween = Some((Instant::now(), from, target, x, y));
        self.magnify((from + (target - from) * 0.18) / from, x, y);
        SetTimer(Some(h), 5, 10, None);
    }
    unsafe fn window_buttons(&mut self, c: &Canvas) {
        for (i, col) in [0xff5f57, 0xffbd2e, 0x28c840].iter().enumerate() {
            let x = 22. + i as f32 * 21.;
            let r = rect(x - 10., 20., 20., 20.);
            c.pill(rect(x - 6.5, 23.5, 13., 13.), 6.5, *col, 1.);
            self.buttons.push((r, i + 1));
            if (1..=3).contains(&self.hover) {
                c.text(r, ["×", "−", "+"][i], 2, 0x422622)
            }
        }
    }

    unsafe fn draw(&mut self, c: &mut Canvas, w: f32, h: f32, d: f32, early: bool) {
        self.buttons.clear();
        if self.movie {
            self.draw_video(c, w, h);
            return;
        }
        let fg = c.fg();
        let side = self.sidebar.min(w * 0.45) * self.progress;
        let bar = if self.editing { 111. } else { 60. };
        if let Some(f) = &self.frame {
            let spread = self.layout == 2 && self.pos() + 1 < self.len();
            let available = if spread {
                (w - side - 42.) / 2.
            } else {
                w - side - 26.
            };
            let z = if self.zoom == 0. {
                (available / f.w as f32)
                    .min((h - bar - 22.) / f.h as f32)
                    .min(if self.multi() { 10. } else { 1. / d })
            } else {
                self.zoom / d
            };
            let ratio = f.original.map_or(1., |v| v.0 as f32 / f.w as f32);
            let z = if self.zoom == 0. { z } else { z * ratio };
            self.scale = z * d / ratio;
            let (i, j) = (z * f.w as f32, z * f.h as f32);
            let mid = (w + side) / 2. + self.dx;
            self.area = rect(
                (mid - if spread { i + 7. } else { i / 2. }).round(),
                ((h + bar - j) / 2. + self.dy).round(),
                i,
                j,
            );
            if self.multi() {
                c.shadow(self.area);
                for delta in [-1isize, 1] {
                    if self.layout == 0 || self.layout == 2 && delta < 0 {
                        continue;
                    }
                    let target = self.pos().wrapping_add_signed(delta);
                    if target >= self.len() {
                        continue;
                    }
                    let key = self.at(target);
                    if let Some((_, img)) = self.cache.iter().find(|(k, _)| *k == key) {
                        let scale = if self.zoom == 0. {
                            (available / img.w as f32).min((h - bar - 22.) / img.h as f32)
                        } else {
                            self.zoom / d * if self.key.2 == 3600 { 2.25 } else { 1. }
                        };
                        let (iw, ih) = (scale * img.w as f32, scale * img.h as f32);
                        let r = if spread {
                            rect(mid + 7., (h + bar - ih) / 2. + self.dy, iw, ih)
                        } else {
                            rect(
                                mid - iw / 2.,
                                if delta < 0 {
                                    self.area.top - ih - 14.
                                } else {
                                    self.area.bottom + 14.
                                },
                                iw,
                                ih,
                            )
                        };
                        if r.top < h && r.bottom > 0. {
                            c.shadow(r);
                            let _ = c.image(img, r, self.pixel);
                        }
                    }
                }
            }
            if self.bg != 0 || self.multi() {
                c.pill(self.area, 0., if self.bg == 2 { 0 } else { 0xffffff }, 1.)
            }
            if c.image(f, self.area, self.pixel).is_err() {
                self.err = "No se pudo crear la textura".into()
            }
            if let Some(size) = f.original {
                self.tiles.paint(c, size, self.area, self.pixel);
            }
            if early {
                return;
            }
            if let Some(((x, y), (u, v))) = self.selection {
                c.pill(
                    rect(x.min(u), y.min(v), (x - u).abs(), (y - v).abs()),
                    2.,
                    0x007aff,
                    0.24,
                )
            }
            for p in self.stroke().windows(2) {
                c.line(
                    p[0].0,
                    p[0].1,
                    p[1].0,
                    p[1].1,
                    if self.tool == 5 || self.tool == 6 {
                        0x007aff
                    } else {
                        edit::COLORS[self.pen]
                    },
                    self.thickness(),
                )
            }
        } else if self.key.0.as_os_str().is_empty() {
            let y = h / 2. - 50.;
            static EYE: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
            let icon = EYE.get_or_init(|| {
                Arc::new(Frame {
                    data: include_bytes!("eye.bgra").to_vec(),
                    w: 128,
                    h: 128,
                    full: true,
                    original: None,
                    count: 1,
                })
            });
            let _ = c.image(icon, rect(w / 2. - 32., y - 43., 64., 64.), false);
            c.text(
                rect(0., y + 29., w, 34.),
                "Arrastra una imagen, vídeo o PDF",
                3,
                fg,
            );
            let r = rect(w / 2. - 77., y + 83., 154., 36.);
            c.pill(
                r,
                18.,
                if self.hover == 10 { 0x006be0 } else { 0x007aff },
                1.,
            );
            c.text(r, "Abrir archivo…", 0, 0xffffff);
            self.buttons.push((r, 10))
        }
        if self.locked {
            let r = rect(w / 2. - 170., h / 2. - 56., 340., 126.);
            c.glass(r, 22.);
            c.text(rect(r.left, r.top + 9., 340., 28.), "PDF protegido", 3, fg);
            c.pill(
                rect(r.left + 22., r.top + 45., 296., 35.),
                10.,
                0x007aff,
                0.12,
            );
            c.text(
                rect(r.left + 24., r.top + 45., 292., 35.),
                &("•".repeat(self.pass.chars().count().min(30)) + "│"),
                0,
                fg,
            );
            c.text(
                rect(r.left, r.top + 84., 340., 32.),
                "Escribe la contraseña y pulsa Intro",
                2,
                fg,
            );
        }
        if !self.err.is_empty() {
            c.text(rect(5., h - 44., w - 10., 33.), &self.err, 2, fg)
        }
        if side > 100. {
            let panel = rect(8., 61., side - 11., h - 70.);
            c.glass(panel, 19.);
            if let Some(f) = &self.frame {
                c.frost(panel, self.area, f)
            }
            c.rt.PushAxisAlignedClip(
                &rect(8., 67., side - 11., h - 84.),
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
            for row in 0..((h - 70.) / 121.).ceil() as usize {
                let i = self.offset + row;
                if i >= self.len() {
                    break;
                }
                let mut k = self.at(i);
                k.2 = 180;
                let y = 69. + row as f32 * 121.;
                let r = rect(15., y, side - 25., 115.);
                if self.drag_page.is_some() && self.hover == i + 100 {
                    c.pill(rect(r.left, r.top, r.right - r.left, 3.), 1.5, 0x0984ff, 1.)
                }
                if i == self.pos() {
                    c.pill(r, 13., 0x007aff, 0.19)
                }
                let frame = if i == self.pos() {
                    self.frame.clone()
                } else {
                    self.cache.iter().find(|v| v.0 == k).map(|v| v.1.clone())
                };
                if let Some(f) = frame {
                    let s = ((side - 45.) / f.w as f32).min(80. / f.h as f32);
                    let thumb = rect(
                        (side + 5. - f.w as f32 * s) / 2.,
                        y + 47. - f.h as f32 * s / 2.,
                        f.w as f32 * s,
                        f.h as f32 * s,
                    );
                    if self.multi() {
                        c.shadow(thumb)
                    }
                    let _ = c.image(&f, thumb, false);
                } else {
                    self.ask(k, true)
                }
                c.text(
                    rect(20., y + 88., side - 35., 22.),
                    &(i + 1).to_string(),
                    2,
                    fg,
                );
                self.buttons.push((r, i + 100))
            }
            c.rt.PopAxisAlignedClip();
            self.buttons.push((rect(side - 5., 63., 8., h - 68.), 42))
        }
        self.window_buttons(c);
        let start = toolbar_start(w);
        let mut title = self
            .key
            .0
            .file_name()
            .map(|v| v.to_string_lossy().to_string())
            .unwrap_or("voyager".into());
        let n = ((start - 155.) / 7.6).max(0.) as usize;
        if n > 3 {
            if title.chars().count() > n {
                title = title.chars().take(n - 1).collect::<String>() + "…"
            }
            let mut sub = if self.multi() {
                format!("Página {} de {}", self.pos() + 1, self.len())
            } else if let Some(f) = &self.frame {
                {
                    let (fw, fh) = f.original.unwrap_or((f.w, f.h));
                    format!("{fw} × {fh} px")
                }
            } else {
                String::new()
            };
            if self.dirty {
                sub.push_str(" · Editado")
            }
            if let Some(f) = &self.frame {
                let width = (title.chars().count().max(sub.chars().count()) as f32 * 7.7 + 34.)
                    .max(95.)
                    .min(start - 143.);
                let r = rect(137., 8., width, 44.);
                if self.area.top < 52. && self.area.right > 137. && self.area.left < r.right {
                    c.glass(r, 21.);
                    c.frost(r, self.area, f);
                }
            }
            c.caption(
                rect(
                    148.,
                    if sub.is_empty() { 19. } else { 11. },
                    start - 155.,
                    21.,
                ),
                &title,
                0,
                fg,
            );
            c.caption(
                rect(148., 30., start - 155., 17.),
                &sub,
                2,
                if self.dark { 0xaaaaaf } else { 0x69696e },
            );
        }
        let mut group = |x: f32, y: f32, items: &[(usize, &str, f32)]| {
            let width = items.iter().map(|v| v.2).sum::<f32>();
            c.glass(rect(x, y, width, 36.), 18.);
            if let Some(f) = &self.frame {
                c.frost(rect(x, y, width, 36.), self.area, f)
            }
            let mut a = x;
            for &(id, label, b) in items {
                let r = rect(a, y, b, 36.);
                if self.hover == id
                    || id == 4 && self.side
                    || id == 22 && self.editing
                    || id == 34 + self.pen && self.editing
                {
                    c.pill(
                        rect(a + 3., y + 3., b - 6., 30.),
                        15.,
                        0x0984ff,
                        0.16 * self
                            .hover_start
                            .map_or(1., |v| (v.elapsed().as_secs_f32() / 0.1).min(1.)),
                    )
                }
                if !c.symbol(id, r) {
                    c.text(
                        r,
                        label,
                        if label.starts_with(|v: char| v >= '\u{e000}') {
                            1
                        } else {
                            0
                        },
                        fg,
                    );
                }
                self.buttons.push((r, id));
                a += b
            }
        };
        group(88., 12., &[(4, "\u{e700}", 43.)]);
        group(
            start,
            12.,
            &[
                (5, "\u{e738}", 35.),
                (19, &format!("{}%", (self.scale * 100.).round() as u32), 55.),
                (6, "\u{e710}", 35.),
            ],
        );
        if w > 670. {
            group(
                start + 134.,
                12.,
                &[
                    (21, "\u{e7ad}", 38.),
                    (22, "\u{e70f}", 38.),
                    (12, "\u{e8c8}", 38.),
                ],
            )
        }
        group(w - 86., 12., &[(16, "", 38.), (7, "\u{e712}", 38.)]);
        if self.editing {
            let y = 63.
                - self.tools_anim.map_or(0., |start| {
                    12. * (1. - (start.elapsed().as_secs_f32() / 0.22).min(1.)).powi(3)
                });
            let mut items = vec![
                (30, "\u{e7a7}", 36.),
                (31, "\u{e7a6}", 36.),
                (36, markup::TOOLS[self.tool], 108.),
                (34, "Rojo", 46.),
                (35, "Azul", 46.),
                (11, "\u{e74e}", 40.),
            ];
            if w > 460. {
                items.insert(3, (32, "Voltear", 65.));
                items.insert(4, (33, "Gris", 49.));
            }
            let left = (w - items.iter().map(|v| v.2).sum::<f32>()) / 2.;
            group(left, y, &items)
        }
        if self.searching {
            let r = rect(w - 329., if self.editing { 109. } else { 60. }, 316., 44.);
            c.glass(r, 22.);
            if let Some(f) = &self.frame {
                c.frost(r, self.area, f)
            }
            c.caption(
                rect(r.left + 17., r.top + 3., 282., 23.),
                &format!("{}│", self.query),
                0,
                fg,
            );
            c.caption(
                rect(r.left + 17., r.top + 23., 282., 17.),
                &self.search_status,
                2,
                if c.dark { 0xbcbcc0 } else { 0x66666a },
            );
        }
    }
}
impl App {
    unsafe fn leave(&self, h: HWND) -> bool {
        !self.dirty
            || MessageBoxW(
                Some(h),
                w!("¿Descartar los cambios sin exportar?"),
                w!("voyager"),
                MB_YESNO | MB_ICONWARNING,
            ) == IDYES
    }
    unsafe fn action(&mut self, h: HWND, id: usize) {
        match id {
            1 => {
                if self.leave(h) {
                    if self.frame.is_some() {
                        history::remember(&self.key)
                    }
                    let _ = DestroyWindow(h);
                }
            }
            2 => {
                let _ = ShowWindow(h, SW_MINIMIZE);
            }
            3 => {
                let _ = ShowWindow(
                    h,
                    if IsZoomed(h).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
            4 => {
                self.side = !self.side;
                let mut allowed = 0i32;
                let _ = SystemParametersInfoW(
                    SPI_GETCLIENTAREAANIMATION,
                    0,
                    Some((&mut allowed as *mut i32).cast()),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                );
                if allowed != 0 {
                    self.animation = Some((Instant::now(), self.progress));
                    SetTimer(Some(h), 1, 12, None);
                } else {
                    self.progress = self.side as u8 as f32;
                }
            }
            5 | 6 => self.zoom_by(
                h,
                if id == 5 { 0.8 } else { 1.25 },
                (self.area.left + self.area.right) / 2.,
                (self.area.top + self.area.bottom) / 2.,
            ),
            7 => {
                let a = menu(
                    h,
                    ext(&self.key.0) == "pdf" && self.frame.is_some(),
                    self.dark,
                );
                self.action(h, a)
            }
            10 => {
                if self.leave(h) {
                    if let Some(p) = dialog(h, false) {
                        self.open(p)
                    }
                }
            }
            11 => {
                if let Some(f) = &self.frame {
                    if !f.full {
                        alert(h, "Espera a que termine la carga.");
                        return;
                    }
                    init();
                    if let Some(p) = dialog(h, true) {
                        if std::fs::canonicalize(&p)
                            .ok()
                            .is_some_and(|v| Some(v) == std::fs::canonicalize(&self.key.0).ok())
                        {
                            alert(h, "Exporta a otro nombre para conservar el original.")
                        } else if !matches!(ext(&p).as_str(), "png" | "jpg" | "jpeg") {
                            alert(h, "Usa la extensión .png o .jpg")
                        } else if let Err(e) = save(f, &p) {
                            alert(h, &e.to_string())
                        } else {
                            self.edits.saved();
                            self.dirty = false;
                            self.cache.clear()
                        }
                    }
                }
            }
            59 => {
                let entries = pdf::outline(&self.key.0).unwrap_or_default();
                if entries.is_empty() {
                    alert(h, "No se encontraron marcadores con destino de página.")
                } else if let Some(page) = outline_menu(h, &entries) {
                    self.action(h, page + 100)
                }
            }
            56..=58 => {
                self.layout = id - 56;
                self.reset();
                self.preload()
            }
            50 => {
                self.searching = true;
                self.search_status = "Intro para buscar · Esc para cerrar".into();
            }
            51 => {
                if let Some(((x, y), (u, v))) = self.selection {
                    if ext(&self.key.0) != "pdf" {
                        self.action(h, 15);
                        return;
                    }
                    let r = self.area;
                    let xx = |n: f32| ((n - r.left) / (r.right - r.left)) as f64;
                    let yy = |n: f32| ((n - r.top) / (r.bottom - r.top)) as f64;
                    if let Some(text) = pdf::bounded(
                        &self.key,
                        [xx(x.min(u)), yy(y.min(v)), xx(x.max(u)), yy(y.max(v))],
                    ) {
                        let _ = copy(h, &text);
                    } else {
                        alert(h, "La selección no contiene texto legible.")
                    }
                    return;
                }
                if let Some(s) = pdf::text(&self.key).filter(|s| !s.trim().is_empty()) {
                    let _ = copy(h, &s);
                } else {
                    self.action(h, 15)
                }
            }
            52..=55 | 80 => {
                if self.dirty {
                    alert(h,"Exporta primero tus marcas como imagen. Estas acciones usan el PDF original.");
                    return;
                }
                let count = self.len() as i32;
                if id == 53 && count <= 1 {
                    alert(h, "El PDF debe conservar al menos una página.");
                    return;
                }
                let page = self.key.1 as i32;
                let pages = match id {
                    80 => {
                        let Some((from, to)) = self.reorder.take() else {
                            return;
                        };
                        if from >= count as usize || to >= count as usize {
                            return;
                        }
                        let mut list: Vec<_> = (0..count).collect();
                        let p = list.remove(from);
                        list.insert(to, p);
                        list
                    }
                    52 => vec![page],
                    53 => (0..count).filter(|n| *n != page).collect(),
                    55 => std::iter::once(page)
                        .chain((0..count).filter(|n| *n != page))
                        .collect(),
                    _ => vec![],
                };
                let mut sources = vec![(self.key.0.clone(), pages)];
                if id == 54 {
                    let Some(p) = pick(h, false, true) else {
                        return;
                    };
                    sources.push((p, vec![]))
                }
                let Some(out) = pick(h, true, true) else {
                    return;
                };
                if ext(&out) != "pdf"
                    || sources.iter().any(|(p, _)| {
                        out.exists() && out.canonicalize().ok() == p.canonicalize().ok()
                    })
                {
                    alert(h, "Elige un archivo PDF distinto de los originales.");
                    return;
                }
                if pdf::export(&sources, &out).is_none() {
                    alert(
                        h,
                        "No se pudo guardar. Comprueba los permisos y la biblioteca PDFium.",
                    )
                }
            }
            81 => {
                if let Some(f) = &self.frame {
                    if copy_image(h, f).is_err() {
                        alert(h, "No se pudo copiar la imagen.")
                    }
                }
            }
            12 => {
                let _ = copy(h, &self.key.0.to_string_lossy());
            }
            13 => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", self.key.0.display()))
                    .spawn();
            }
            14 => native::print(h, &self.key.0),
            15 => {
                if let Some(mut f) = self.frame.clone() {
                    if let Some((a, b)) = self.selection {
                        let mut region = Frame {
                            original: None,
                            data: f.data.clone(),
                            w: f.w,
                            h: f.h,
                            count: 1,
                            full: true,
                        };
                        let crop = App {
                            tool: 5,
                            area: self.area,
                            ink: vec![a, b],
                            ..Default::default()
                        };
                        if !crop.region(&mut region) {
                            return;
                        }
                        f = Arc::new(region);
                    }
                    let handle = h.0 as usize;
                    std::thread::spawn(move || {
                        init();
                        let s = ocr(&f).unwrap_or_default();
                        let h = HWND(handle as _);
                        if IsWindow(Some(h)).as_bool() {
                            if s.is_empty() {
                                alert(h,"No se detectó texto. Comprueba los idiomas OCR de Windows y el tamaño de imagen.")
                            } else if copy(h, &s).is_ok() {
                                alert(
                                    h,
                                    &format!(
                                        "Texto copiado\n\n{}",
                                        s.chars().take(500).collect::<String>()
                                    ),
                                )
                            }
                        }
                    });
                }
            }
            16 => {
                self.dark = !self.dark;
                if !cfg!(test) && preferences::save_dark(self.dark).is_err() {
                    alert(
                        h,
                        "Se cambió el tema, pero no se pudo guardar para la próxima vez.",
                    );
                }
            }
            17 => self.pixel = !self.pixel,
            18 => {
                let mut r = RECT::default();
                if let Some(old) = self.fullscreen.take() {
                    r = old
                } else {
                    let _ = GetWindowRect(h, &mut r);
                    self.fullscreen = Some(r);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as _,
                        ..Default::default()
                    };
                    let _ =
                        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
                    r = mi.rcMonitor
                }
                let _ = SetWindowPos(
                    h,
                    Some(HWND_TOP),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_SHOWWINDOW,
                );
            }
            19 => self.reset(),
            20 => {
                self.reset();
                self.zoom = 1.
            }
            21 | 30..=33 => self.edit(id),
            22 => {
                self.editing = !self.editing;
                if self.editing && motion() {
                    self.tools_anim = Some(Instant::now());
                    SetTimer(Some(h), 4, 12, None);
                }
            }
            36 => {
                let cmd = markup::choose(h);
                self.action(h, cmd)
            }
            60..=67 => self.tool = id - 60,
            68 | 69 => self.thick = id == 69,
            70..=79 => self.edit(id),
            23 => self.bg = (self.bg + 1) % 3,
            24 | 25 | 100.. => {
                let i = match id {
                    24 => self.pos().wrapping_sub(1),
                    25 => self.pos() + 1,
                    _ => id - 100,
                };
                if i < self.len() && i != self.pos() && self.leave(h) {
                    let k = self.at(i);
                    if !self.multi() {
                        self.index = i
                    }
                    self.offset = i.saturating_sub(1);
                    self.load(k)
                }
            }
            34 | 35 => self.pen = id - 34,
            _ => {}
        }
    }
}
fn spawn(p: PathBuf) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg(p).spawn();
    }
}
#[link(name = "kernel32")]
extern "system" {
    fn QueryPerformanceCounter(t: *mut i64) -> i32;
    fn QueryPerformanceFrequency(t: *mut i64) -> i32;
}
fn metrics(event: &str, t: Instant) {
    if let Some(p) = std::env::var_os("VP_LOG") {
        use std::io::Write;
        let elapsed = if matches!(event, "show" | "content" | "quality" | "toolbar") {
            let (mut now, mut hz) = (0, 0);
            unsafe {
                QueryPerformanceCounter(&mut now);
                QueryPerformanceFrequency(&mut hz);
            }
            (now as u128 * 1000000) / hz.max(1) as u128
        } else {
            t.elapsed().as_micros()
        };
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(p)
        {
            let _ = writeln!(f, "{event},{elapsed}");
        }
    }
}
fn main() {
    unsafe {
        if let Err(e) = run() {
            alert(HWND::default(), &e.to_string())
        }
    }
}
unsafe fn motion() -> bool {
    let mut v = 0i32;
    let _ = SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        Some((&mut v as *mut i32).cast()),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    );
    v != 0
}
unsafe fn enable_alpha(h: HWND) {
    SetWindowLongW(
        h,
        GWL_EXSTYLE,
        GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_LAYERED.0 as i32,
    );
    SetWindowRgn(h, None, false);
}
unsafe fn run() -> Result<()> {
    let t = Instant::now();
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut software = std::env::var_os("VP_GPU").is_none();
    let prep = software.then(|| std::thread::spawn(|| Canvas::prepare()));
    let mut status = windows::Win32::System::SystemInformation::MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of_val(&status) as _;
    let _ = windows::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut status);
    let mut a = App {
        dark: preferences::dark(),
        budget: (status.ullAvailPhys / 24).clamp(64000000, 240000000) as usize,
        sidebar: 162.,
        scale: 1.,
        ..Default::default()
    };
    let handle = Arc::new(AtomicUsize::new(0));
    let wake = handle.clone();
    let (tx, rx) = worker(a.epoch.clone(), move || {
        let h = wake.load(Ordering::Acquire);
        if h != 0 {
            let _ = PostMessageW(Some(HWND(h as _)), READY, WPARAM(0), LPARAM(0));
        }
    });
    a.tx = Some(tx);
    #[cfg(not(test))]
    let mut args = std::env::args_os().skip(1);
    #[cfg(test)]
    let mut args = std::iter::once(std::ffi::OsString::from("target/samples/2000.pdf"));
    if let Some(p) = args.next() {
        a.open(p.into())
    }
    let inst = HINSTANCE(GetModuleHandleW(None)?.0);
    let class = w!("VistaPreviaNative");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: inst,
        lpszClassName: class,
        style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
        ..Default::default()
    });
    let d = GetDpiForSystem() as i32;
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let mut width = (980 * d / 96).min(sw * 9 / 10);
    let mut height = (710 * d / 96).min(sh * 8 / 10);
    if a.movie {
        height = height.min(width * 9 / 16);
        width = width.min(height * 16 / 9);
    }
    for v in rx.try_iter() {
        a.receive(v)
    }
    if let Some(f) = &a.frame {
        if !a.multi() && f.full {
            width = width.min((f.w as i32 + 26 * d / 96).max(485 * d / 96));
            height = height.min((f.h as i32 + 82 * d / 96).max(300 * d / 96));
        }
    }

    let h = CreateWindowExW(
        WS_EX_APPWINDOW
            | if software {
                WS_EX_LAYERED
            } else {
                WINDOW_EX_STYLE(0)
            },
        class,
        w!("voyager"),
        WS_OVERLAPPEDWINDOW,
        (sw - width) / 2,
        (sh - height) / 2,
        width,
        height,
        None,
        None,
        Some(inst),
        None,
    )?;
    a.window = h.0 as usize;
    handle.store(h.0 as usize, Ordering::Release);
    DragAcceptFiles(h, true);
    let _ = ShowWindow(h, SW_SHOWNORMAL);
    metrics("show", t);
    let ready = prep.and_then(|t| t.join().ok()?.ok());
    let mut c = Canvas::new(h, software, ready).or_else(|_| {
        software = true;
        enable_alpha(h);
        Canvas::new(h, true, None)
    })?;
    for p in args {
        spawn(p.into())
    }
    let mut msg = MSG::default();
    let mut first = true;
    let mut toolbar = false;
    #[cfg(test)]
    let mut stage = 0;
    let mut full = false;
    let mut scanned = PathBuf::new();
    let mut interaction = None;
    let mut slider_clock = None;
    let (mut gif_epoch, mut gif_pos) = (0, 0usize);
    let (mut gif, (gt, gr)) = (
        animation::Sequence::new(),
        channel::<(usize, animation::Sequence)>(),
    );
    let mut pdf_target = 0u32;
    let (st, sr) = channel();
    let (ft, fr) = channel();
    let _ = PostMessageW(Some(h), READY, WPARAM(0), LPARAM(0));
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        // MediaPlayer and COM create helper windows on this thread. Their close
        // and timer messages must go to their own window procedures.
        if msg.hwnd != h {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        let m = msg.message;
        let l = msg.lParam.0;
        let w = msg.wParam.0;
        let dpi = GetDpiForWindow(h) as f32;
        let d = dpi / 96.;
        let (x, y) = (l as i16 as f32 / d, (l >> 16) as i16 as f32 / d);
        let hit = || {
            a.buttons
                .iter()
                .rev()
                .find(|(r, _)| contains(*r, x, y))
                .map_or(0, |v| v.1)
        };
        match m {
            video::FRAME | video::FAILED | video::END | video::OPENED
                if a.movie && w == a.epoch.load(Ordering::Acquire) =>
            {
                if let Some(player) = &mut a.player {
                    match m {
                        video::END if a.frame.is_none() => {
                            a.video_error(Error::from_hresult(E_FAIL))
                        }
                        video::END => player.finish(),
                        video::OPENED => {
                            if player.audio_only() {
                                a.video_error(Error::from_hresult(E_FAIL))
                            }
                        }
                        video::FAILED => a.video_error(Error::from_hresult(E_FAIL)),
                        _ => {
                            if let Err(e) = player.frame(&mut a.frame) {
                                a.video_error(e)
                            }
                        }
                    }
                }
            }
            #[cfg(test)]
            WM_TIMER if w == 90 => panic!(
                "fase {stage} página {}, consulta {} estado {}",
                a.pos(),
                a.query,
                a.search_status
            ),
            WM_TIMER if w == 7 => {
                if !a.player.as_mut().is_some_and(video::Player::scan_tick) {
                    let _ = KillTimer(Some(h), 7);
                }
            }
            WM_TIMER if w == 6 => {
                let _ = KillTimer(Some(h), 6);
                if let Some(size) = a.frame.as_ref().and_then(|f| f.original) {
                    let mut r = RECT::default();
                    GetClientRect(h, &mut r)?;
                    a.tiles.request(
                        h,
                        &a.key.0,
                        size,
                        a.area,
                        (r.right as f32 / d, r.bottom as f32 / d),
                    );
                }
                continue;
            }
            WM_TIMER if w == 5 => {
                if let Some((start, from, target, x, y)) = a.tween {
                    let progress = (start.elapsed().as_secs_f32() / 0.15).min(1.);
                    let value = target + (from - target) * 0.82 * (1. - progress).powi(3);
                    a.magnify(value / a.scale, x, y);
                    if progress >= 1. {
                        a.tween = None
                    }
                }
                if a.tween.is_none() {
                    let _ = KillTimer(Some(h), 5);
                }
            }
            WM_TIMER if w == 4 => {
                if a.tools_anim.is_some_and(|t| t.elapsed().as_millis() >= 220) {
                    a.tools_anim = None
                }
                if a.hover_start
                    .is_some_and(|t| t.elapsed().as_millis() >= 100)
                {
                    a.hover_start = None
                }
                if a.tools_anim.is_none() && a.hover_start.is_none() {
                    let _ = KillTimer(Some(h), 4);
                }
            }
            WM_TIMER if w == 2 => {
                let _ = KillTimer(Some(h), 2);
                if !gif.is_empty()
                    && !a.edits.active()
                    && !a.editing
                    && gif_epoch == a.epoch.load(Ordering::Acquire)
                {
                    gif_pos = (gif_pos + 1) % gif.len();
                    a.frame = Some(gif[gif_pos].0.clone());
                    SetTimer(Some(h), 2, gif[gif_pos].1, None);
                }
            }
            WM_TIMER if w == 3 => {
                let _ = KillTimer(Some(h), 3);
                if ext(&a.key.0) == "pdf"
                    && !a.edits.active()
                    && a.key.2 == 0
                    && a.scale > 1.05
                    && a.tween.is_none()
                {
                    let mut k = a.key.clone();
                    k.2 = pdf_target;
                    a.ask(k, false);
                }
            }
            WM_TIMER if w == 1 => {
                if let Some((start, from)) = a.animation {
                    let t = (start.elapsed().as_secs_f32() / 0.25).min(1.);
                    a.progress = from + (a.side as u8 as f32 - from) * (1. - (1. - t).powi(3));
                    if t >= 1. {
                        a.animation = None;
                        let _ = KillTimer(Some(h), 1);
                    }
                }
            }
            WM_PAINT => {
                for v in rx.try_iter() {
                    a.receive(v)
                }
                let mut r = RECT::default();
                GetClientRect(h, &mut r)?;
                let _ = ValidateRect(Some(h), None);
                if r.right < 1 || r.bottom < 1 {
                    continue;
                }
                let time = Instant::now();
                if a.player.as_ref().is_some_and(|p| p.animating(time)) && !IsIconic(h).as_bool() {
                    let clock = slider_clock.get_or_insert_with(|| animation_clock(h));
                    let _ = clock.try_send(());
                }
                if a.movie && a.player.is_none() && a.err.is_empty() {
                    match video::Player::open(
                        &a.key.0,
                        a.window,
                        a.epoch.load(Ordering::Acquire),
                        sound::load().or(a.sound),
                    ) {
                        Ok(p) => a.player = Some(p),
                        Err(e) => a.video_error(e),
                    }
                }
                let early = first && a.frame.is_some() && !a.movie;
                if !early {
                    c.prepare_fonts()?
                }
                c.begin(r.right as _, r.bottom as _, dpi, a.dark || a.movie)?;
                a.draw(&mut c, r.right as f32 / d, r.bottom as f32 / d, d, early);
                if c.rt.EndDraw(None, None).is_err() {
                    if software {
                        return Err(Error::from_hresult(HRESULT(-1)));
                    }
                    software = true;
                    enable_alpha(h);
                    c = Canvas::new(h, true, None)?;
                    let _ = InvalidateRect(Some(h), None, false);
                    continue;
                }
                if let Some(s) = &mut c.surface {
                    s.present(h, dpi, a.fullscreen.is_some())?;
                }
                if let Some(f) = &a.frame {
                    let current = a.epoch.load(Ordering::Acquire);
                    if f.full && current != gif_epoch {
                        gif_epoch = current;
                        gif.clear();
                        let _ = KillTimer(Some(h), 2);
                        pdf_target = 0;
                        if matches!(ext(&a.key.0).as_str(), "gif" | "png" | "apng") {
                            let tx = gt.clone();
                            let path = a.key.0.clone();
                            let epoch = a.epoch.clone();
                            let window = h.0 as usize;
                            std::thread::spawn(move || {
                                let sequence = if ext(&path) == "gif" {
                                    animation::read(&path, &epoch, current)
                                } else if codec::animation_candidate(&path) {
                                    let mut frames = vec![];
                                    codec::read(&path, |f, delay| {
                                        frames.push((Arc::new(f), delay));
                                        epoch.load(Ordering::Acquire) == current
                                    });
                                    (frames.len() > 1).then_some(frames)
                                } else {
                                    None
                                };
                                if let Some(frames) = sequence {
                                    let _ = tx.send((current, frames));
                                    let _ = PostMessageW(
                                        Some(HWND(window as _)),
                                        READY,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            });
                        }
                    }
                    if a.scale > 1.05
                        && a.key.2 == 0
                        && ext(&a.key.0) == "pdf"
                        && pdf_target == 0
                        && !a.edits.active()
                    {
                        pdf_target = 3600;
                        SetTimer(Some(h), 3, 160, None);
                    }
                    if f.original.is_some() && a.tween.is_none() && a.drag.is_none() && a.zoom > 0.
                    {
                        SetTimer(Some(h), 6, 95, None);
                    }
                    if a.pending_recent {
                        a.pending_recent = false;
                        history::recent(a.key.0.clone())
                    }
                    if first {
                        metrics("content", t);
                        first = false
                    }
                    if f.full && !full {
                        metrics("quality", t);
                        full = true
                    }
                }
                if (a.frame.is_some() || a.movie)
                    && !a.multi()
                    && scanned != a.key.0
                    && a.files.is_empty()
                {
                    scanned = a.key.0.clone();
                    let p = scanned.clone();
                    let tx = ft.clone();
                    let window = h.0 as usize;
                    std::thread::spawn(move || {
                        let movies = video::supported(&p);
                        let mut files: Vec<_> = p
                            .parent()
                            .and_then(|d| d.read_dir().ok())
                            .into_iter()
                            .flatten()
                            .flatten()
                            .map(|e| e.path())
                            .filter(|file| {
                                if movies {
                                    video::supported(file)
                                } else {
                                    supported(file)
                                }
                            })
                            .collect();
                        files.sort();
                        let _ = tx.send((p, files));
                        let _ = PostMessageW(Some(HWND(window as _)), READY, WPARAM(0), LPARAM(0));
                    });
                }
                if !early && !toolbar {
                    metrics("toolbar", t);
                    toolbar = true;
                }
                if early {
                    let _ = InvalidateRect(Some(h), None, false);
                }
                #[cfg(test)]
                if !early && a.frame.is_some() {
                    if stage == 0 {
                        stage = 1;
                        SetTimer(Some(h), 90, 8000, None);
                        SetKeyboardState(&{
                            let mut keys = [0; 256];
                            keys[17] = 128;
                            keys
                        })?;
                        // Ctrl+D is a single toggle even if the key repeats.
                        PostMessageW(Some(h), WM_KEYDOWN, WPARAM(68), LPARAM(0))?;
                        PostMessageW(Some(h), WM_KEYDOWN, WPARAM(68), LPARAM(1 << 30))?;
                        PostMessageW(Some(h), WM_KEYDOWN, WPARAM(70), LPARAM(0))?;
                        for ch in "1998 de".chars() {
                            PostMessageW(Some(h), WM_CHAR, WPARAM(ch as _), LPARAM(0))?;
                        }
                        PostMessageW(Some(h), WM_KEYDOWN, WPARAM(13), LPARAM(0))?;
                    } else if stage == 1 && a.pos() == 1997 {
                        assert!(a.dark);
                        assert!(a.buttons.iter().any(|(_, id)| *id == 16));
                        stage = 2;
                        a.side = true;
                        a.progress = 1.;
                        let _ = InvalidateRect(Some(h), None, false);
                    } else if stage == 2 && a.cache.iter().filter(|(k, _)| k.2 == 180).count() >= 3
                    {
                        assert!(a.search_status.contains("1998"));
                        c.surface.as_ref().unwrap().snapshot("target/search.png")?;
                        stage = 3;
                        a.searching = false;
                        a.editing = true;
                        let _ = InvalidateRect(Some(h), None, false);
                    } else if stage == 3 {
                        c.surface.as_ref().unwrap().snapshot("target/dark.png")?;
                        a.editing = false;
                        a.layout = 2;
                        stage = 4;
                        let _ = InvalidateRect(Some(h), None, false);
                    } else if stage == 4 {
                        c.surface.as_ref().unwrap().snapshot("target/spread.png")?;
                        a.layout = 1;
                        a.dy = -280.;
                        stage = 5;
                        let _ = InvalidateRect(Some(h), None, false);
                    } else if stage == 5 {
                        c.surface
                            .as_ref()
                            .unwrap()
                            .snapshot("target/continuous.png")?;
                        let photo = PathBuf::from(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg");
                        if photo.exists() {
                            a.open(photo);
                            stage = 6;
                        } else {
                            let _ = DestroyWindow(h);
                        }
                    } else if stage == 6 {
                        a.zoom = 1.;
                        a.side = false;
                        a.progress = 0.;
                        stage = 7;
                        let _ = InvalidateRect(Some(h), None, false);
                    } else if stage == 7 {
                        c.surface.as_ref().unwrap().snapshot("target/glass.png")?;
                        let _ = DestroyWindow(h);
                        stage = 8;
                    }
                }
                metrics("frame", time);
                if let Some(start) = interaction.take() {
                    metrics("input", start)
                }
                continue;
            }
            READY => {
                if let Some((_, rx)) = &a.background {
                    let replies: Vec<_> = rx.try_iter().collect();
                    for reply in replies {
                        a.receive(reply)
                    }
                }
                for (token, page) in sr.try_iter() {
                    if token == a.search_token.load(Ordering::Acquire) && a.searching {
                        if let Some(i) = page {
                            a.action(h, 100 + i as usize);
                            a.search_status = format!("Página {} · Intro para continuar", i + 1)
                        } else {
                            a.search_status = "Sin resultados de texto".into()
                        }
                    }
                }

                for v in rx.try_iter() {
                    a.receive(v)
                }
                for (id, seq) in gr.try_iter() {
                    if id == a.epoch.load(Ordering::Acquire) && !a.edits.active() {
                        gif = seq;
                        gif_pos = 0;
                        SetTimer(Some(h), 2, gif[0].1, None);
                    }
                }
                for (p, files) in fr.try_iter() {
                    if a.key.0 == p {
                        if let Some(i) = files.iter().position(|v| *v == p) {
                            a.files = files;
                            a.index = i;
                            a.preload()
                        }
                    }
                }
            }
            WM_DROPFILES => {
                let mut files = drops(HDROP(w as _)).into_iter();
                if let Some(p) = files.next() {
                    if a.leave(h) {
                        a.open(p)
                    }
                }
                for p in files {
                    spawn(p)
                }
            }
            WM_CHAR if a.locked => {
                if let Some(ch) = char::from_u32(w as u32) {
                    if !ch.is_control() && a.pass.len() < 512 {
                        a.pass.push(ch)
                    }
                }
            }
            WM_KEYDOWN if a.locked => match w {
                13 => {
                    pdf::password(&a.key.0, std::mem::take(&mut a.pass));
                    a.locked = false;
                    a.load(a.key.clone());
                }
                8 => {
                    a.pass.pop();
                }
                27 => {
                    a.locked = false;
                    a.pass.clear();
                    a.err = "El documento está bloqueado. Vuelve a abrirlo para reintentar.".into()
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                }
            },
            WM_CHAR if a.searching => {
                if let Some(ch) = char::from_u32(w as u32) {
                    if !ch.is_control() && a.query.len() < 256 {
                        a.query.push(ch);
                        a.search_token.fetch_add(1, Ordering::AcqRel);
                        a.search_status = "Intro para buscar".into()
                    }
                }
            }
            WM_KEYDOWN if a.searching => match w {
                27 => {
                    a.searching = false;
                    a.search_token.fetch_add(1, Ordering::AcqRel);
                }
                8 => {
                    a.query.pop();
                    a.search_token.fetch_add(1, Ordering::AcqRel);
                }
                13 if !a.query.is_empty() => {
                    let key = a.key.clone();
                    let q = a.query.clone();
                    let tx = st.clone();
                    let cancel = a.search_token.clone();
                    let token = cancel.fetch_add(1, Ordering::AcqRel) + 1;
                    let window = h.0 as usize;
                    a.search_status = "Buscando…".into();
                    std::thread::spawn(move || {
                        let found = pdf::find(&key, &q, || cancel.load(Ordering::Acquire) != token);
                        let _ = tx.send((token, found));
                        let _ = PostMessageW(Some(HWND(window as _)), READY, WPARAM(0), LPARAM(0));
                    });
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                }
            },
            WM_KEYDOWN if a.movie => {
                let ctrl = GetKeyState(17) < 0;
                let id = match w {
                    32 | 179 => 82,
                    77 => 83,
                    37 if ctrl => 24,
                    39 if ctrl => 25,
                    37 => 85,
                    39 => 86,
                    38 => 88,
                    40 => 87,
                    79 if ctrl => 10,
                    122 => 18,
                    27 if a.fullscreen.is_some() => 18,
                    27 => 1,
                    _ => 0,
                };
                a.video_action(h, id)
            }
            WM_MOUSEWHEEL if a.movie => {
                a.video_action(h, if (w >> 16) as i16 > 0 { 88 } else { 87 })
            }
            WM_KEYDOWN => {
                if matches!(w, 37 | 39 | 187 | 189) {
                    interaction = Some(Instant::now())
                }
                let ctrl = GetKeyState(17) < 0;
                let id = match w {
                    79 if ctrl => 10,
                    83 if ctrl => 11,
                    68 if ctrl && l & (1 << 30) == 0 => 16,
                    70 if ctrl && ext(&a.key.0) == "pdf" => 50,
                    67 if ctrl && (a.selection.is_some() || ext(&a.key.0) == "pdf") => 51,
                    67 if ctrl => 81,
                    80 if ctrl => 14,
                    48 if ctrl => 19,
                    49 if ctrl => 20,
                    82 if ctrl => 21,
                    90 if ctrl && GetKeyState(16) < 0 => 31,
                    90 if ctrl => 30,
                    89 if ctrl => 31,
                    187 | 107 => 6,
                    189 | 109 => 5,
                    122 => 18,
                    37 | 38 => 24,
                    39 | 40 => 25,
                    27 if a.selection.is_some() => {
                        a.selection = None;
                        0
                    }
                    27 if a.fullscreen.is_some() => 18,
                    27 => {
                        a.side = false;
                        a.progress = 0.;
                        a.animation = None;
                        let _ = KillTimer(Some(h), 1);
                        a.editing = false;
                        19
                    }
                    _ => 0,
                };
                a.action(h, id)
            }
            WM_MOUSEWHEEL => {
                let mut p = POINT {
                    x: l as i16 as _,
                    y: (l >> 16) as i16 as _,
                };
                let _ = ScreenToClient(h, &mut p);
                let n = (w >> 16) as i16 as f32 / 120.;
                if a.side && p.x as f32 / d < a.sidebar {
                    a.offset = (a.offset as isize - n.signum() as isize)
                        .clamp(0, a.len().saturating_sub(1) as isize)
                        as usize
                } else if a.layout == 1 && a.multi() && GetKeyState(17) >= 0 && a.frame.is_some() {
                    let distance = (a.area.bottom - a.area.top + 14.).max(1.);
                    let mut shift = a.dy + n * 72.;
                    if (shift.abs() > distance / 2.)
                        && ((shift < 0. && a.pos() + 1 < a.len()) || (shift > 0. && a.pos() > 0))
                    {
                        let prev = a.pos();
                        let zoom = if a.key.2 == 3600 {
                            a.zoom * 2.25
                        } else {
                            a.zoom
                        };
                        let dx = a.dx;
                        a.action(h, if shift < 0. { 25 } else { 24 });
                        if a.pos() != prev {
                            shift -= shift.signum() * distance;
                            a.zoom = zoom;
                            a.dx = dx;
                        }
                    }
                    if a.pos() == 0 {
                        shift = shift.min(0.)
                    }
                    if a.pos() + 1 >= a.len() {
                        shift = shift.max(0.)
                    }
                    a.dy = shift;
                } else if a.multi() && GetKeyState(17) >= 0 {
                    a.action(h, if n > 0. { 24 } else { 25 })
                } else {
                    a.zoom_by(h, 1.15f32.powf(n), p.x as f32 / d, p.y as f32 / d)
                }
            }
            WM_LBUTTONDBLCLK if a.movie && !matches!(hit(), 84 | 89) => {
                let id = hit();
                if matches!(id, 91 | 92) {
                    a.video_action(h, id)
                }
                if id == 0 {
                    a.video_action(h, 82);
                    a.action(h, 18)
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if a.movie => {
                let id = hit();
                if matches!(id, 84 | 89) {
                    if let Some(p) = &mut a.player {
                        p.begin_drag(id, x);
                        p.scrub(x);
                        let _ = SetCapture(h);
                    }
                } else {
                    a.video_action(h, if id == 0 { 82 } else { id })
                }
            }
            WM_MOUSEMOVE if a.movie => {
                a.hover = hit();
                if let Some(p) = &mut a.player {
                    p.wake();
                    if p.dragging != 0 {
                        p.drag_to(x);
                    }
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED if a.movie => {
                if let Some(p) = &mut a.player {
                    p.end_drag();
                }
                if m == WM_LBUTTONUP {
                    let _ = ReleaseCapture();
                }
            }
            WM_RBUTTONUP if a.movie => a.action(h, 10),
            WM_LBUTTONDBLCLK => {
                if hit() == 0 {
                    let id = if a.zoom == 0. { 20 } else { 19 };
                    a.action(h, id)
                }
            }
            WM_LBUTTONDOWN => {
                let id = hit();
                if id >= 100 && ext(&a.key.0) == "pdf" {
                    a.drag_page = Some(id - 100);
                    let _ = SetCapture(h);
                } else if id == 0 || id == 42 {
                    a.tween = None;
                    a.resize = id == 42;
                    a.drag = Some((x, y));
                    let _ = SetCapture(h);
                    a.selection = None;
                    if !a.resize
                        && GetKeyState(16) < 0
                        && contains(a.area, x, y)
                        && !a.edits.active()
                    {
                        a.selecting = true;
                        a.selection = Some(((x, y), (x, y)));
                    } else if !a.resize && a.editing && contains(a.area, x, y) {
                        a.ink.push((x, y))
                    }
                } else {
                    a.action(h, id)
                }
            }
            WM_MOUSEMOVE => {
                let id = hit();
                if let Some((u, v)) = a.drag {
                    if a.selecting {
                        if let Some((_, b)) = &mut a.selection {
                            *b = (
                                x.clamp(a.area.left, a.area.right),
                                y.clamp(a.area.top, a.area.bottom),
                            )
                        }
                    } else if a.resize {
                        a.sidebar = x.clamp(126., 320.)
                    } else if !a.ink.is_empty() {
                        let r = a.area;
                        a.ink
                            .push((x.clamp(r.left, r.right), y.clamp(r.top, r.bottom)))
                    } else {
                        a.dx += x - u;
                        a.dy += y - v
                    }
                    a.drag = Some((x, y))
                } else if a.hover == id {
                    continue;
                }
                if a.hover != id && id != 0 && motion() {
                    a.hover_start = Some(Instant::now());
                    SetTimer(Some(h), 4, 12, None);
                }
                a.hover = id
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                let dest = hit();
                if let Some(source) = a.drag_page.take() {
                    let _ = ReleaseCapture();
                    if m == WM_LBUTTONUP && dest >= 100 {
                        if source == dest - 100 {
                            a.action(h, dest)
                        } else {
                            a.reorder = Some((source, dest - 100));
                            a.action(h, 80)
                        }
                    }
                }

                a.drag = None;
                a.selecting = false;
                if a.ink.len() > 1 {
                    a.edit(99)
                }
                a.ink.clear();
                if m == WM_LBUTTONUP {
                    let _ = ReleaseCapture();
                }
            }
            WM_RBUTTONUP => a.action(h, 7),
            WM_APP => a.action(h, 1),
            WM_SYSCOMMAND if w & 0xfff0 == SC_CLOSE as usize => a.action(h, 1),
            WM_CLOSE => a.action(h, 1),
            _ => {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if a.key.0 != scanned && !scanned.as_os_str().is_empty() {
            scanned.clear()
        }
        let _ = InvalidateRect(Some(h), None, false);
    }
    Ok(())
}
#[cfg(test)]
mod tests;
mod video;
