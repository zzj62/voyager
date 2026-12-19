use super::*;
use std::sync::atomic::AtomicBool;
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Graphics::DirectX::Direct3D11::IDirect3DSurface,
    Media::{Core::MediaSource, Playback::*},
    Storage::StorageFile,
    Win32::{
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGISurface},
        },
        System::WinRT::Direct3D11::CreateDirect3D11SurfaceFromDXGISurface,
    },
};

pub const FRAME: u32 = WM_APP + 21;
pub const FAILED: u32 = WM_APP + 22;
pub const END: u32 = WM_APP + 23;
pub const OPENED: u32 = WM_APP + 24;
pub fn supported(path: &std::path::Path) -> bool {
    matches!(
        ext(path).as_str(),
        "mp4"
            | "m4v"
            | "mov"
            | "mkv"
            | "avi"
            | "wmv"
            | "webm"
            | "mpg"
            | "mpeg"
            | "3gp"
            | "3g2"
            | "m2ts"
            | "mts"
            | "asf"
    )
}

struct Buffer {
    ctx: ID3D11DeviceContext,
    texture: ID3D11Texture2D,
    read: ID3D11Texture2D,
    surface: IDirect3DSurface,
    size: (u32, u32),
}
impl Buffer {
    unsafe fn new(w: u32, h: u32) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            let result = D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            );
            if result.is_ok() {
                break;
            }
            if driver == D3D_DRIVER_TYPE_WARP {
                result?
            }
        }
        let dev = device.unwrap();
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as _,
            ..Default::default()
        };
        let mut tex = None;
        dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let texture = tex.unwrap();
        let surface =
            CreateDirect3D11SurfaceFromDXGISurface(&texture.cast::<IDXGISurface>()?)?.cast()?;
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as _;
        let mut read = None;
        dev.CreateTexture2D(&desc, None, Some(&mut read))?;
        Ok(Self {
            ctx: context.unwrap(),
            texture,
            read: read.unwrap(),
            surface,
            size: (w, h),
        })
    }
}
pub struct Player {
    player: MediaPlayer,
    session: MediaPlaybackSession,
    buffer: Option<Buffer>,
    queued: Arc<AtomicBool>,
    paused: bool,
    ended: bool,
    last: Instant,
    track: R,
    pub dragging: usize,
    lens: usize,
    grab_offset: f32,
    transition: Option<(Instant, f32)>,
    movement: Option<(Instant, f32, f32)>,
    animate: bool,
    scrub_position: Option<f32>,
    scan: Option<(i32, Instant, f64)>,
    volume_track: R,
}
impl Drop for Player {
    fn drop(&mut self) {
        self.end_drag();
        let _ = self.player.Close();
    }
}
impl Player {
    pub fn open(
        path: &std::path::Path,
        window: usize,
        epoch: usize,
        sound: Option<(f64, bool)>,
    ) -> Result<Self> {
        thread_local! {static INIT:()=media::init();}
        INIT.with(|_| {});
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
        let src = MediaSource::CreateFromStorageFile(&file)?;
        let player = MediaPlayer::new()?;
        player.SetIsVideoFrameServerEnabled(true)?;
        let post =
            move |m| unsafe { PostMessageW(Some(HWND(window as _)), m, WPARAM(epoch), LPARAM(0)) };
        let queued = Arc::new(AtomicBool::new(false));
        let pending = queued.clone();
        player.VideoFrameAvailable(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
            move |_, _| {
                if !pending.swap(true, Ordering::AcqRel) {
                    post(FRAME)?
                }
                Ok(())
            },
        ))?;
        player.MediaFailed(
            &TypedEventHandler::<MediaPlayer, MediaPlayerFailedEventArgs>::new(move |_, _| {
                post(FAILED)
            }),
        )?;
        player.MediaEnded(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
            move |_, _| post(END),
        ))?;
        player.MediaOpened(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
            move |_, _| post(OPENED),
        ))?;
        if let Some((volume, muted)) = sound {
            player.SetVolume(volume)?;
            player.SetIsMuted(muted)?;
        }
        player.SetSource(&src)?;
        let session = player.PlaybackSession()?;
        player.Play()?;
        if std::env::var_os("VP_LOG").is_some() {
            metrics(
                &format!("sound_{:.4}_{}", player.Volume()?, player.IsMuted()?),
                Instant::now(),
            );
        }
        Ok(Self {
            player,
            session,
            buffer: None,
            queued,
            paused: false,
            ended: false,
            last: Instant::now(),
            track: R::default(),
            dragging: 0,
            lens: 0,
            grab_offset: 0.,
            transition: None,
            movement: None,
            animate: unsafe { motion() },
            scrub_position: None,
            scan: None,
            volume_track: R::default(),
        })
    }
    pub fn sound(&self) -> Option<(f64, bool)> {
        Some((self.player.Volume().ok()?, self.player.IsMuted().ok()?))
    }
    pub fn audio_only(&self) -> bool {
        self.session.NaturalVideoWidth() == Ok(0) && self.session.NaturalVideoHeight() == Ok(0)
    }
    pub unsafe fn frame(&mut self, out: &mut Option<Image>) -> Result<()> {
        self.queued.store(false, Ordering::Release);
        let (width, height) = (
            self.session.NaturalVideoWidth()?,
            self.session.NaturalVideoHeight()?,
        );
        if width == 0 || height == 0 {
            return Ok(());
        }
        let ratio = (1920. / width.max(height) as f64).min(1.);
        let (w, h) = (
            ((width as f64 * ratio).round() as u32).max(1),
            ((height as f64 * ratio).round() as u32).max(1),
        );
        if self.buffer.as_ref().map(|b| b.size) != Some((w, h)) {
            self.buffer = Some(Buffer::new(w, h)?)
        }
        let b = self.buffer.as_ref().unwrap();
        // Media Foundation may still be processing the previous sample.
        if let Err(e) = self.player.CopyFrameToVideoSurface(&b.surface) {
            if e.code().0 as u32 == 0xc00d36b5 {
                return Ok(());
            }
            return Err(e);
        }
        let mut data = out
            .take()
            .and_then(|f| Arc::try_unwrap(f).ok())
            .map(|f| f.data)
            .unwrap_or_default();
        data.resize((w * h * 4) as usize, 0);
        b.ctx.CopyResource(&b.read, &b.texture);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        b.ctx
            .Map(&b.read, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() {
            std::ptr::copy_nonoverlapping(
                mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize),
                row.as_mut_ptr(),
                row.len(),
            );
        }
        b.ctx.Unmap(&b.read, 0);
        *out = Some(Arc::new(Frame {
            data,
            w,
            h,
            count: 1,
            full: true,
            original: None,
        }));
        Ok(())
    }
    fn duration(&self) -> f64 {
        self.session.NaturalDuration().unwrap_or_default().Duration as f64 / 1e7
    }
    fn pos(&self) -> f64 {
        if self.ended {
            self.duration()
        } else {
            self.session.Position().unwrap_or_default().Duration as f64 / 1e7
        }
    }
    fn seek(&mut self, t: f64) -> Result<()> {
        self.session.SetPosition(TimeSpan {
            Duration: (t.clamp(0., self.duration()) * 1e7) as i64,
        })?;
        self.ended = false;
        Ok(())
    }
    pub fn wake(&mut self) {
        self.last = Instant::now()
    }
    pub fn finish(&mut self) {
        self.scan = None;
        self.paused = true;
        self.ended = true;
    }
    // Use elapsed time rather than frame counts for reverse and high-speed preview.
    pub fn scan_tick(&mut self) -> bool {
        let Some((rate, start, base)) = self.scan else {
            return false;
        };
        let pos = base + start.elapsed().as_secs_f64() * rate as f64;
        if self.seek(pos).is_err() || pos <= 0. || pos >= self.duration() {
            self.scan = None;
            return false;
        }
        true
    }
    fn save_sound(&self) {
        if let Some(value) = self.sound() {
            sound::save(value)
        }
    }
    pub fn animating(&self) -> bool {
        self.animate
            && (self
                .transition
                .is_some_and(|(t, _)| t.elapsed().as_millis() < 300)
                || self
                    .movement
                    .is_some_and(|(t, _, _)| t.elapsed().as_millis() < 230))
    }
    fn lift(&self) -> f32 {
        let target = if self.dragging == 0 { 0. } else { 1. };
        let Some((at, initial)) = self.transition else {
            return target;
        };
        if !self.animate {
            return target;
        }
        let t = at.elapsed().as_secs_f32();
        if t >= 0.30 {
            return target;
        }
        let spring = (-22. * t).exp() * ((29. * t).cos() + 0.76 * (29. * t).sin());
        (target + (initial - target) * spring).clamp(0., 1.12)
    }
    pub fn begin_drag(&mut self, id: usize, x: f32) {
        let initial = if self.lens == id { self.lift() } else { 0. };
        let (track, fraction) = if id == 89 {
            let (v, muted) = self.sound().unwrap_or((1., false));
            (self.volume_track, if muted { 0. } else { v })
        } else {
            (self.track, self.pos() / self.duration().max(0.001))
        };
        let delta = x - (track.left + (track.right - track.left) * fraction as f32);
        self.grab_offset = if delta.abs() < 11. { delta } else { 0. };
        self.lens = id;
        self.dragging = id;
        self.transition = Some((Instant::now(), initial));
        self.movement = Some((Instant::now(), x, 0.));
    }
    pub fn drag_to(&mut self, x: f32) {
        if let Some((at, last, velocity)) = self.movement {
            let dt = at.elapsed().as_secs_f32().max(0.008);
            let speed = ((x - last) / (dt * 850.)).clamp(-1., 1.);
            self.movement = Some((Instant::now(), x, velocity * 0.35 + speed * 0.65));
        }
        self.scrub(x)
    }
    pub fn end_drag(&mut self) {
        if self.dragging == 0 {
            return;
        }
        if self.dragging == 89 {
            self.save_sound()
        }
        self.transition = Some((Instant::now(), self.lift()));
        self.dragging = 0;
        self.scrub_position = None;
    }
    pub fn scrub(&mut self, x: f32) {
        let x = x - self.grab_offset;
        self.wake();
        if self.dragging == 89 {
            let t = self.volume_track;
            let v = ((x - t.left) / (t.right - t.left).max(1.)).clamp(0., 1.);
            let _ = self.player.SetVolume(v as f64);
            let _ = self.player.SetIsMuted(false);
            return;
        }
        self.scan = None;
        let fraction =
            ((x - self.track.left) / (self.track.right - self.track.left).max(1.)).clamp(0., 1.);
        self.scrub_position = Some(fraction);
        let _ = self.seek(self.duration() * fraction as f64);
    }
    pub fn control(&mut self, id: usize) -> Result<()> {
        self.wake();
        match id {
            91 | 92 => {
                let sign = if id == 91 { -1 } else { 1 };
                let current = self.scan.map_or(0, |s| s.0) * sign;
                let rate = [2, 5, 10, 30, 60]
                    .into_iter()
                    .find(|r| *r > current)
                    .unwrap_or(60);
                self.player.Pause()?;
                self.paused = true;
                self.scan = Some((rate * sign, Instant::now(), self.pos()));
            }
            82 => {
                self.scan = None;
                if self.ended {
                    self.seek(0.)?
                }
                if self.paused {
                    self.player.Play()?
                } else {
                    self.player.Pause()?
                }
                self.paused = !self.paused;
            }
            83 => self.player.SetIsMuted(!self.player.IsMuted()?)?,
            85 | 86 => {
                self.scan = None;
                self.seek(self.pos() + if id == 85 { -5. } else { 5. })?
            }
            87 | 88 => {
                self.player.SetIsMuted(false)?;
                self.player.SetVolume(
                    (self.player.Volume()? + if id == 87 { -0.05 } else { 0.05 }).clamp(0., 1.),
                )?
            }
            _ => {}
        }
        Ok(())
    }
}
fn clock(s: f64) -> String {
    let n = s.max(0.) as u64;
    if n >= 3600 {
        format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
    } else {
        format!("{:02}:{:02}", n / 60, n % 60)
    }
}
impl App {
    pub fn video_error(&mut self, e: Error) {
        self.player = None;
        self.frame = None;
        self.err = "No se puede reproducir este archivo con los códecs de Windows.".into();
        metrics(&format!("video_error_{:x}", e.code().0), Instant::now());
    }
    pub unsafe fn video_action(&mut self, h: HWND, id: usize) {
        if matches!(id, 1..=3 | 10 | 18 | 24 | 25) {
            self.action(h, id)
        } else if let Some(p) = &mut self.player {
            if p.control(id).is_ok() && matches!(id, 83 | 87 | 88) {
                p.save_sound()
            }
            if p.scan.is_some() {
                SetTimer(Some(h), 7, 65, None);
            }
        }
    }
    pub unsafe fn draw_video(&mut self, c: &mut Canvas, w: f32, h: f32) {
        c.pill(rect(0., 0., w, h), 0., 0x070709, 1.);
        if let Some(f) = &self.frame {
            let scale = (w / f.w as f32).min(h / f.h as f32);
            let (sw, sh) = (f.w as f32 * scale, f.h as f32 * scale);
            self.area = rect((w - sw) / 2., (h - sh) / 2., sw, sh);
            let _ = c.video(f, self.area);
        } else {
            c.text(
                rect(8., h / 2. - 24., w - 16., 48.),
                if self.err.is_empty() {
                    "Abriendo vídeo…"
                } else {
                    &self.err
                },
                2,
                0xffffff,
            );
        }
        if self
            .player
            .as_ref()
            .is_some_and(|p| !p.paused && p.dragging == 0 && p.last.elapsed().as_secs_f32() > 2.6)
            && self.hover == 0
        {
            return;
        }
        let top = rect(9., 13., 68., 34.);
        c.glass(top, 17.);
        for (i, col) in [0xff5f57, 0xffbd2e, 0x28c840].iter().enumerate() {
            let x = 22. + i as f32 * 21.;
            let r = rect(x - 10., 20., 20., 20.);
            c.pill(rect(x - 6.5, 23.5, 13., 13.), 6.5, *col, 1.);
            self.buttons.push((r, i + 1));
            if (1..=3).contains(&self.hover) {
                c.text(r, ["×", "−", "+"][i], 2, 0x422622)
            }
        }
        let Some(p) = &mut self.player else {
            let cx = w / 2.;
            c.glass(rect(cx - 113., h - 72., 226., 44.), 22.);
            for (id, x, label, enabled) in [
                (24, cx - 88., "\u{e892}", self.index > 0),
                (25, cx + 88., "\u{e893}", self.index + 1 < self.files.len()),
            ] {
                let r = rect(x - 19., h - 69., 38., 38.);
                c.text(r, label, 1, if enabled { 0xffffff } else { 0x929297 });
                self.buttons.push((r, id));
            }
            let open = rect(cx - 65., h - 69., 130., 38.);
            c.text(open, "Abrir otro archivo", 0, 0xffffff);
            self.buttons.push((open, 10));
            return;
        };
        let width = (w - 28.).min(500.);
        let cx = w * 0.5;
        let x = cx - width / 2.;
        let end = x + width;
        let y = h - 100.;
        let bar = rect(x, y - 33., width, 108.);
        // Consume clicks on the glass without toggling playback.
        self.buttons.push((bar, 90));
        c.glass(bar, 21.);
        if let Some(f) = &self.frame {
            c.frost_round(bar, self.area, f, 21.);
        }
        c.pill(bar, 21., 0x101014, 0.28);
        c.rim(bar, 21., 0.18);
        let fg = 0xf5f4f3;
        let (volume, muted) = p.sound().unwrap_or((1., false));
        let compact = width < 440.;
        let gap = if compact { 37. } else { 42. };
        let pad = if compact { 21. } else { 32. };
        let step = if compact { 29. } else { 38. };
        for (id, center, enabled) in [
            (83, x + pad, true),
            (91, cx - gap, true),
            (82, cx, true),
            (92, cx + gap, true),
            (24, end - pad - step * 2., self.index > 0),
            (25, end - pad - step, self.index + 1 < self.files.len()),
            (18, end - pad, true),
        ] {
            let size = if compact { 29. } else { 37. };
            let r = rect(center - size / 2., y - 19., size, 38.);
            self.buttons.push((r, id));
            if self.hover == id && enabled {
                c.pill(r, 9., 0xffffff, 0.11)
            }
            match id {
                82 if p.paused => {
                    let _ = c.triangle(center + 2., y, 26., 30.);
                }
                82 => {
                    for dx in [-9., 2.] {
                        c.pill(rect(center + dx, y - 12., 7., 24.), 1.8, fg, 0.95)
                    }
                }
                91 | 92 => {
                    for dx in [-6., 6.] {
                        let _ = c.triangle(center + dx, y, if id == 91 { -12. } else { 12. }, 14.5);
                    }
                }
                _ => c.text(
                    r,
                    match id {
                        83 if muted || volume == 0. => "\u{e74f}",
                        83 => "\u{e767}",
                        24 => "\u{e892}",
                        25 => "\u{e893}",
                        18 if self.fullscreen.is_some() => "\u{e73f}",
                        _ => "\u{e740}",
                    },
                    1,
                    if enabled { fg } else { 0x929297 },
                ),
            }
        }
        if let Some((rate, _, _)) = p.scan {
            let center = cx + gap * rate.signum() as f32;
            c.text(
                rect(center - 22., y + 8., 44., 18.),
                &format!("{}×", rate.abs()),
                2,
                fg,
            );
        }
        let lift = p.lift();
        let speed = if p.animate {
            p.movement
                .map_or(0., |(t, _, v)| v * (-16. * t.elapsed().as_secs_f32()).exp())
        } else {
            0.
        };
        let slider = |left: f32, right: f32, cy: f32, fraction: f64, id: usize| {
            let down = if id == p.lens { lift } else { 0. };
            let track = rect(left, cy - 15., right - left, 30.);
            c.glass_slider(
                track,
                fraction,
                down,
                speed * down,
                self.hover == id,
                self.frame.as_deref(),
                self.area,
            );
            track
        };
        p.volume_track = slider(
            x + pad + 25.,
            (x + 121.).min(cx - gap - 32.),
            y,
            if muted { 0. } else { volume },
            89,
        );
        let (pos, dur) = (p.pos(), p.duration());
        let cy = y + 39.;
        let margin = if dur >= 3600. { 92. } else { 74. };
        c.text(
            rect(x + 6., cy - 13., margin - 12., 26.),
            &clock(pos),
            0,
            fg,
        );
        c.text(
            rect(end - margin + 6., cy - 13., margin - 12., 26.),
            &format!("−{}", clock((dur - pos).ceil())),
            0,
            fg,
        );
        p.track = slider(
            x + margin,
            end - margin,
            cy,
            p.scrub_position.map_or(pos / dur.max(0.001), f64::from),
            84,
        );
        for (mut r, id) in [(p.track, 84), (p.volume_track, 89)] {
            r.left -= 10.;
            r.right += 10.;
            self.buttons.push((r, id))
        }
    }
}

#[test]
#[ignore = "Requiere los MP4 generados con tools/movies.py"]
fn playback() -> Result<()> {
    unsafe {
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("test"),
            WS_POPUP,
            0,
            0,
            800,
            450,
            None,
            None,
            None,
            None,
        )?;
        let files: Vec<_> = (1..=2)
            .map(|i| std::path::absolute(format!("target/movies/Vídeo {i:02}.mp4")).unwrap())
            .collect();
        let mut a = App {
            files: files.clone(),
            ..Default::default()
        };
        a.load(Key(files[0].clone(), 0, 0));
        for idx in [0, 1] {
            assert_eq!(a.key.0, files[idx]);
            let mut p = Player::open(&a.key.0, h.0 as usize, idx, None)?;
            let start = Instant::now();
            let mut n = 0;
            while n < 4 {
                assert!(start.elapsed().as_secs() < 8);
                let mut m = MSG::default();
                if PeekMessageW(&mut m, Some(h), FRAME, END, PM_REMOVE).as_bool()
                    && m.wParam.0 == idx
                {
                    assert_eq!(m.message, FRAME);
                    p.frame(&mut a.frame)?;
                    n += 1;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(p.duration() > 7.);
            assert!(a
                .frame
                .as_ref()
                .unwrap()
                .data
                .chunks_exact(4)
                .any(|px| px[2] > 150 && px[3] == 255));
            p.control(82)?;
            std::thread::sleep(std::time::Duration::from_millis(90));
            let pos = p.pos();
            std::thread::sleep(std::time::Duration::from_millis(180));
            assert!((pos - p.pos()).abs() < 0.05);
            p.control(86)?;
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(p.pos() > 4.8);
            p.control(83)?;
            assert!(p.player.IsMuted()?);
            p.control(82)?;
            let last = p.pos();
            std::thread::sleep(std::time::Duration::from_millis(240));
            assert!(p.pos() > last);
            a.player = Some(p);
            let mut c = Canvas::new(h, true, None)?;
            c.prepare_fonts()?;
            c.begin(800, 450, 96., true)?;
            a.draw_video(&mut c, 800., 450.);
            c.rt.EndDraw(None, None)?;
            c.surface.unwrap().snapshot("target/player.png")?;
            let p = a.player.as_mut().unwrap();
            p.control(91)?;
            p.control(91)?;
            assert_eq!(p.scan.unwrap().0, -5);
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert!(p.scan_tick());
            p.control(92)?;
            assert_eq!(p.scan.unwrap().0, 2);
            p.control(82)?;
            assert!(!p.paused && p.scan.is_none());
            p.begin_drag(89, p.volume_track.left);
            p.scrub((p.volume_track.left + p.volume_track.right) / 2.);
            assert!((p.sound().unwrap().0 - 0.5).abs() < 0.01);
            p.end_drag();
            p.begin_drag(84, p.track.left);
            p.drag_to((p.track.left + p.track.right) * 0.5);
            assert!((p.scrub_position.unwrap() - 0.5).abs() < 0.01);
            p.end_drag();
            assert!(p.scrub_position.is_none());
            a.action(h, if idx == 0 { 25 } else { 24 });
            assert!(a.player.is_none());
        }
        assert_eq!(a.key.0, files[0]);
        DestroyWindow(h)?;
        Ok(())
    }
}
