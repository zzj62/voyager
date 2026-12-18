use super::*;
use windows::Win32::{Graphics::Imaging::*, System::Com::*};
const EDGE: u32 = 1024;
type Tile = (u32, u32);
struct Request {
    path: PathBuf,
    key: usize,
    size: (u32, u32),
    cells: Vec<Tile>,
}
#[derive(Default)]
pub struct Tiles {
    epoch: Arc<AtomicUsize>,
    tx: Option<Sender<Request>>,
    rx: Option<Receiver<(usize, Tile, Image)>>,
    cache: Vec<(Tile, Image)>,
    visible: Vec<Tile>,
    source: PathBuf,
}
impl Tiles {
    pub fn reset(&mut self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.cache.clear();
        self.visible.clear();
        self.source.clear();
    }
    fn start(&mut self, h: HWND) {
        let window = h.0 as usize;
        let (tx, rx) = channel::<Request>();
        let (out, back) = channel();
        self.tx = Some(tx);
        self.rx = Some(back);
        let epoch = self.epoch.clone();
        std::thread::spawn(move || {
            init();
            while let Ok(job) = rx.recv() {
                if job.key != epoch.load(Ordering::Acquire) {
                    continue;
                }
                let Ok(src) = (unsafe { source(&job.path, job.size) }) else {
                    continue;
                };
                for cell in job.cells {
                    if job.key != epoch.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(frame) = (unsafe { decode(&src, job.size, cell) }) else {
                        continue;
                    };
                    if job.key == epoch.load(Ordering::Acquire)
                        && out.send((job.key, cell, Arc::new(frame))).is_ok()
                    {
                        unsafe {
                            let _ =
                                PostMessageW(Some(HWND(window as _)), READY, WPARAM(0), LPARAM(0));
                        }
                    }
                }
            }
        });
    }
    pub fn request(
        &mut self,
        h: HWND,
        path: &std::path::Path,
        size: (u32, u32),
        area: R,
        view: (f32, f32),
    ) {
        if self.source != path {
            self.reset();
            self.source = path.into()
        }
        let cells = visible(size, area, view);
        if cells == self.visible {
            return;
        }
        self.visible = cells.clone();
        let key = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        let missing = cells
            .into_iter()
            .filter(|v| !self.cache.iter().any(|(t, _)| t == v))
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return;
        }
        if self.tx.is_none() {
            self.start(h)
        }
        let _ = self.tx.as_ref().unwrap().send(Request {
            path: path.into(),
            size,
            key,
            cells: missing,
        });
    }
    pub unsafe fn paint(&mut self, c: &mut Canvas, size: (u32, u32), area: R, pixel: bool) {
        if let Some(rx) = &self.rx {
            for (id, cell, f) in rx.try_iter() {
                if id == self.epoch.load(Ordering::Acquire) {
                    self.cache.push((cell, f))
                }
            }
        }
        while self.cache.len() > 16 {
            let index = self
                .cache
                .iter()
                .position(|(t, _)| !self.visible.contains(t))
                .unwrap_or(0);
            self.cache.remove(index);
        }
        let sx = (area.right - area.left) / size.0 as f32;
        let sy = (area.bottom - area.top) / size.1 as f32;
        for ((x, y), frame) in &self.cache {
            if !self.visible.contains(&(*x, *y)) {
                continue;
            }
            let r = rect(
                area.left + *x as f32 * sx,
                area.top + *y as f32 * sy,
                frame.w as f32 * sx,
                frame.h as f32 * sy,
            );
            let _ = c.image(frame, r, pixel);
        }
    }
}
fn visible((w, h): (u32, u32), area: R, (vw, vh): (f32, f32)) -> Vec<Tile> {
    let sx = w as f32 / (area.right - area.left);
    let sy = h as f32 / (area.bottom - area.top);
    let x = (-area.left * sx) as u32 / EDGE * EDGE;
    let y = (-area.top * sy) as u32 / EDGE * EDGE;
    let right = (((vw - area.left) * sx).ceil() as u32).min(w);
    let bottom = (((vh - area.top) * sy).ceil() as u32).min(h);
    let mut cells = vec![];
    for j in (y..bottom).step_by(EDGE as usize) {
        for i in (x..right).step_by(EDGE as usize) {
            cells.push((i, j));
            if cells.len() > 16 {
                return vec![];
            }
        }
    }
    cells
}
unsafe fn source(path: &std::path::Path, size: (u32, u32)) -> Result<IWICBitmapSource> {
    let fac: IWICImagingFactory =
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let dec = fac.CreateDecoderFromFilename(
        &HSTRING::from(path.as_os_str()),
        None,
        GENERIC_READ,
        WICDecodeMetadataCacheOnDemand,
    )?;
    let frame = dec.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    frame.GetSize(&mut w, &mut h)?;
    if size != (w, h) {
        return Err(Error::from_hresult(HRESULT(-1)));
    }
    WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &frame)
}
unsafe fn decode(src: &IWICBitmapSource, size: (u32, u32), (x, y): Tile) -> Result<Frame> {
    let w = EDGE.min(size.0 - x);
    let h = EDGE.min(size.1 - y);
    let mut data = vec![0; (w * h * 4) as usize];
    src.CopyPixels(
        &WICRect {
            X: x as _,
            Y: y as _,
            Width: w as _,
            Height: h as _,
        },
        w * 4,
        &mut data,
    )?;
    Ok(Frame {
        w,
        h,
        data,
        original: None,
        count: 1,
        full: true,
    })
}
#[test]
fn bounds() {
    assert_eq!(
        visible(
            (8000, 6000),
            rect(-7500., -5700., 8000., 6000.),
            (980., 710.)
        ),
        vec![(7168, 5120)]
    );
    assert!(visible((8000, 6000), rect(0., 0., 500., 300.), (980., 710.)).is_empty())
}
#[test]
#[ignore = "requiere los JPEG de prueba"]
fn last_tile() {
    init();
    unsafe {
        let src = source(
            &std::path::absolute("target/samples/48/photo.jpg").unwrap(),
            (8000, 6000),
        )
        .unwrap();
        let tile = decode(&src, (8000, 6000), (7168, 5120)).unwrap();
        assert_eq!((tile.w, tile.h), (832, 880));
        assert!(tile.data.iter().any(|&v| v != 0))
    }
}
