use std::{
    path::PathBuf,
    sync::mpsc::*,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
};
use windows::{
    core::*,
    Data::Pdf::*,
    Graphics::Imaging::*,
    Media::Ocr::*,
    Storage::{StorageFile, Streams::*},
};
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Key(pub PathBuf, pub u32, pub u32);
pub struct Frame {
    pub original: Option<(u32, u32)>,
    pub data: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub count: u32,
    pub full: bool,
}
pub type Job = (usize, Key, bool);
pub type Reply = (Key, bool, Result<Arc<Frame>>);
pub fn init() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
}
pub fn worker(
    epoch: Arc<AtomicUsize>,
    wake: impl Fn() + Send + 'static,
) -> (Sender<Job>, Receiver<Reply>) {
    let (tx, rx) = channel::<Job>();
    let (a, b) = channel();
    thread::spawn(move || {
        init();
        let mut pdf = None;
        let mut fast = crate::pdf::Reader::default();
        while let Ok((id, k, bg)) = rx.recv() {
            let current = || epoch.load(Ordering::Acquire) == id;
            if !current() {
                continue;
            }
            let send = |r| {
                if current() && a.send((k.clone(), bg, r)).is_ok() {
                    wake()
                }
            };
            if ext(&k.0) == "pdf" {
                if let Some(f) = fast.render(&k) {
                    send(Ok(Arc::new(f)));
                    continue;
                } else if crate::pdf::needs_password() {
                    send(Err(Error::from_hresult(HRESULT(0x80070056u32 as i32))));
                    continue;
                }
            } else {
                pdf = None;
                fast = crate::pdf::Reader::default();
            }
            if let Err(e) = decode(&k, &mut pdf, |f| {
                send(Ok(Arc::new(f)));
                current()
            }) {
                send(Err(e))
            }
        }
    });
    (tx, b)
}
fn decode(
    k: &Key,
    cache: &mut Option<(PathBuf, PdfDocument)>,
    mut emit: impl FnMut(Frame) -> bool,
) -> Result<()> {
    if matches!(ext(&k.0).as_str(), "psd" | "svg" | "webp" | "apng")
        && crate::codec::read(&k.0, |f, _| {
            emit(f);
            false
        })
        .is_some()
    {
        return Ok(());
    }
    if unsafe { direct(k, &mut emit) }.unwrap_or(false) {
        return Ok(());
    }
    let file = || StorageFile::GetFileFromPathAsync(&HSTRING::from(k.0.as_os_str()))?.join();
    let mut count = 1;
    let d = if ext(&k.0) == "pdf" {
        if cache.as_ref().map(|p| &p.0) != Some(&k.0) {
            *cache = Some((
                k.0.clone(),
                PdfDocument::LoadFromFileAsync(&file()?)?.join()?,
            ))
        }
        let doc = &cache.as_ref().unwrap().1;
        count = doc.PageCount()?;
        let page = doc.GetPage(k.1)?;
        let s = page.Size()?;
        let o = PdfPageRenderOptions::new()?;
        o.SetDestinationWidth(
            ((s.Width / s.Width.max(s.Height)) * if k.2 == 0 { 1600 } else { k.2 } as f32).max(1.)
                as u32,
        )?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &o)?.join()?;
        page.Close()?;
        stream.Seek(0)?;
        BitmapDecoder::CreateAsync(&stream)?.join()?
    } else {
        let d = BitmapDecoder::CreateAsync(&file()?.OpenReadAsync()?.join()?)?.join()?;
        if matches!(ext(&k.0).as_str(), "tif" | "tiff") {
            count = d.FrameCount()?
        }
        d
    };
    let f = d
        .GetFrameAsync(if ext(&k.0) == "pdf" { 0 } else { k.1 })?
        .join()?;
    let (w, h) = (f.PixelWidth()?, f.PixelHeight()?);
    if w == 0 || h == 0 || w.max(h) > 200000 || w as u64 * h as u64 > 600000000 {
        return Err(Error::from_hresult(HRESULT(0x80070057u32 as i32)));
    }
    let cap = ((if k.2 == 180 { 180. } else { 5600. }) / w.max(h) as f64)
        .min((32000000. / (w as f64 * h as f64)).sqrt())
        .min(1.);
    for scale in [1536. / w.max(h) as f64, cap] {
        if scale != cap && (scale > 0.42 || scale >= cap) {
            continue;
        }
        let t = BitmapTransform::new()?;
        let mut x = ((w as f64 * scale) as u32).max(1);
        let mut y = ((h as f64 * scale) as u32).max(1);
        t.SetScaledWidth(x)?;
        t.SetScaledHeight(y)?;
        let data = f
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Bgra8,
                BitmapAlphaMode::Premultiplied,
                &t,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?
            .DetachPixelData()?;
        if f.OrientedPixelWidth()? != w {
            std::mem::swap(&mut x, &mut y)
        }
        if data.len() != x as usize * y as usize * 4 {
            return Err(Error::from_hresult(HRESULT(-1)));
        }
        if !emit(Frame {
            original: None,
            data: data.to_vec(),
            w: x,
            h: y,
            count,
            full: scale == cap,
        }) || scale == cap
        {
            break;
        }
    }
    Ok(())
}
pub fn ext(p: &std::path::Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn ocr(f: &Frame) -> Result<String> {
    let w = DataWriter::new()?;
    w.WriteBytes(&f.data)?;
    let b = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &w.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        f.w as i32,
        f.h as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    Ok(OcrEngine::TryCreateFromUserProfileLanguages()?
        .RecognizeAsync(&b)?
        .join()?
        .Text()?
        .to_string())
}
pub fn save(f: &Frame, path: &std::path::Path) -> Result<()> {
    use windows::Win32::Storage::FileSystem::*;
    let stream = InMemoryRandomAccessStream::new()?;
    let enc = BitmapEncoder::CreateAsync(
        if matches!(ext(path).as_str(), "jpg" | "jpeg") {
            BitmapEncoder::JpegEncoderId()?
        } else {
            BitmapEncoder::PngEncoderId()?
        },
        &stream,
    )?
    .join()?;
    enc.SetPixelData(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
        f.w,
        f.h,
        96.,
        96.,
        &f.data,
    )?;
    enc.FlushAsync()?.join()?;
    let n = stream.Size()? as u32;
    let r = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    r.LoadAsync(n)?.join()?;
    let mut data = vec![0; n as usize];
    r.ReadBytes(&mut data)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    use std::io::Write;
    let mut out = std::fs::File::create_new(&tmp)?;
    out.write_all(&data)?;
    out.sync_all()?;
    drop(out);
    unsafe {
        MoveFileExW(
            &HSTRING::from(tmp.as_os_str()),
            &HSTRING::from(path.as_os_str()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
}

// Decodificación directa para archivos sin metadatos de orientación o de color.
unsafe fn direct(k: &Key, emit: &mut impl FnMut(Frame) -> bool) -> Result<bool> {
    use std::io::Read;
    use windows::Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*};
    if !matches!(
        ext(&k.0).as_str(),
        "png" | "jpg" | "jpeg" | "jpe" | "jfif" | "jif" | "jfi" | "bmp" | "dib"
    ) {
        return Ok(false);
    }
    let mut head = [0; 65536];
    let n = std::fs::File::open(&k.0)?.read(&mut head)?;
    if head[..n]
        .windows(4)
        .any(|s| matches!(s, b"Exif" | b"eXIf" | b"iCCP" | b"ICC_"))
    {
        return Ok(false);
    }
    let fac: IWICImagingFactory =
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let d = fac.CreateDecoderFromFilename(
        &HSTRING::from(k.0.as_os_str()),
        None,
        GENERIC_READ,
        WICDecodeMetadataCacheOnDemand,
    )?;
    let frame = d.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    frame.GetSize(&mut w, &mut h)?;
    if w == 0 || h == 0 || w.max(h) > 200000 || w as u64 * h as u64 > 600000000 {
        return Ok(false);
    }
    // Solicita al decodificador JPEG la escala DCT más cercana antes de convertir el color.
    let mut shown = false;
    if k.2 == 0 && w.max(h) >= 3200 && matches!(ext(&k.0).as_str(), "jpg" | "jpeg") {
        if let Ok(source) = frame.cast::<IWICBitmapSourceTransform>() {
            let (mut x, mut y) = (w.div_ceil(4), h.div_ceil(4));
            let mut format = GUID_WICPixelFormat24bppBGR;
            if source.GetClosestSize(&mut x, &mut y).is_ok()
                && x > 0
                && y > 0
                && x.max(y) <= 2500
                && source.GetClosestPixelFormat(&mut format).is_ok()
                && format == GUID_WICPixelFormat24bppBGR
            {
                let mut data = vec![255u8; x as usize * y as usize * 4];
                if source
                    .CopyPixels(
                        std::ptr::null(),
                        x,
                        y,
                        &format,
                        WICBitmapTransformRotate0,
                        x * 3,
                        &mut data,
                    )
                    .is_ok()
                {
                    for i in (0..(x * y) as usize).rev() {
                        let p = [data[i * 3], data[i * 3 + 1], data[i * 3 + 2], 255];
                        data[i * 4..i * 4 + 4].copy_from_slice(&p)
                    }
                    if !emit(Frame {
                        original: None,
                        data,
                        w: x,
                        h: y,
                        count: 1,
                        full: false,
                    }) {
                        return Ok(true);
                    }
                    shown = true;
                }
            }
        }
    }
    let max = if k.2 == 180 { 180 } else { 5600 };
    let cap = (max as f64 / w.max(h) as f64).min(1.);
    for scale in [1536. / w.max(h) as f64, cap] {
        if scale != cap && (shown || scale > 0.42 || scale >= cap) {
            continue;
        }
        let x = ((w as f64 * scale) as u32).max(1);
        let y = ((h as f64 * scale) as u32).max(1);
        let src = if scale == 1. {
            WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &frame)?
        } else {
            let s = fac.CreateBitmapScaler()?;
            s.Initialize(&frame, x, y, WICBitmapInterpolationModeFant)?;
            WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &s)?
        };
        let mut data = vec![0; x as usize * y as usize * 4];
        src.CopyPixels(std::ptr::null(), x * 4, &mut data)?;
        if !emit(Frame {
            original: if scale == cap && cap < 1. && k.2 == 0 && ext(&k.0) != "png" {
                Some((w, h))
            } else {
                None
            },
            data,
            w: x,
            h: y,
            count: 1,
            full: scale == cap,
        }) || scale == cap
        {
            break;
        }
    }
    Ok(true)
}
