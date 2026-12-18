#![windows_subsystem = "console"]
use image::{AnimationDecoder, ImageDecoder};
use std::fs::File;
use std::io::{BufReader, Read, Seek, Write};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn main() {
    if run().is_err() {
        std::process::exit(1)
    }
}
fn emit(w: u32, h: u32, delay: u32, mut data: Vec<u8>, premultiplied: bool) -> Result<()> {
    if data.len() != w as usize * h as usize * 4 {
        return Err("longitud inválida".into());
    }
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2);
        if !premultiplied {
            let a = p[3] as u16;
            for c in &mut p[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8
            }
        }
    }
    let mut out = std::io::stdout().lock();
    for n in [w, h, delay] {
        out.write_all(&n.to_le_bytes())?
    }
    out.write_all(&data)?;
    Ok(())
}
fn run() -> Result<()> {
    let path = std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("ruta")?);
    let mut file = BufReader::new(File::open(&path)?);
    let ext = path
        .extension()
        .ok_or("extensión")?
        .to_string_lossy()
        .to_ascii_lowercase();
    match ext.as_str() {
        "svg" => {
            let mut text = String::new();
            file.take(8_388_609).read_to_string(&mut text)?;
            if text.len() > 8_388_608 || text.contains("<!ENTITY") {
                return Err("SVG fuera de límites".into());
            }
            let mut opts = resvg::usvg::Options::default();
            opts.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
            opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
            let tree = resvg::usvg::Tree::from_str(&text, &opts)?;
            let size = tree.size();
            let ratio = (2800. / size.width().max(size.height())).min(4.);
            let (w, h) = (
                (size.width() * ratio).ceil() as u32,
                (size.height() * ratio).ceil() as u32,
            );
            let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or("dimensiones")?;
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::from_scale(ratio, ratio),
                &mut pm.as_mut(),
            );
            emit(w, h, 0, pm.take(), true)
        }
        "webp" => {
            let dec = image::codecs::webp::WebPDecoder::new(file)?;
            let (w, h) = dec.dimensions();
            if w.max(h) > 12000 || w as u64 * h as u64 > 32000000 {
                return Err("dimensiones".into());
            }
            let img = image::DynamicImage::from_decoder(dec)?.into_rgba8();
            emit(w, h, 0, img.into_raw(), false)
        }
        "png" | "apng" => {
            let mut limit = image::Limits::default();
            limit.max_image_width = Some(8192);
            limit.max_image_height = Some(8192);
            limit.max_alloc = Some(128000000);
            let dec = image::codecs::png::PngDecoder::with_limits(file, limit)?;
            if !dec.is_apng()? {
                return Err("sin animación".into());
            }
            let mut bytes = 0;
            for frame in dec.apng()?.into_frames().take(300) {
                let f = frame?;
                let (n, d) = f.delay().numer_denom_ms();
                let buf = f.into_buffer();
                bytes += buf.len();
                if bytes > 80000000 {
                    return Err("demasiados cuadros".into());
                }
                emit(
                    buf.width(),
                    buf.height(),
                    (n / d.max(1)).max(20),
                    buf.into_raw(),
                    false,
                )?;
            }
            Ok(())
        }
        "psd" => psd(&mut file),
        _ => Err("formato".into()),
    }
}
fn word(r: &mut impl Read) -> Result<u16> {
    let mut b = [0; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_be_bytes(b))
}
fn long(r: &mut impl Read) -> Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
}
fn psd(r: &mut (impl Read + Seek)) -> Result<()> {
    if long(r)? != 0x38425053 || word(r)? != 1 {
        return Err("firma".into());
    }
    r.seek_relative(6)?;
    let channels = word(r)?;
    let h = long(r)?;
    let w = long(r)?;
    if !(3..=56).contains(&channels)
        || w == 0
        || h == 0
        || w.max(h) > 16000
        || w as u64 * h as u64 > 32000000
        || word(r)? != 8
        || word(r)? != 3
    {
        return Err("se requiere RGB 8".into());
    }
    for _ in 0..3 {
        let n = long(r)?;
        r.seek_relative(n as i64)?;
    }
    let mode = word(r)?;
    if mode > 1 {
        return Err("compresión".into());
    }
    let mut sizes = vec![];
    if mode == 1 {
        for _ in 0..h * channels as u32 {
            sizes.push(word(r)?)
        }
    }
    let mut out = vec![255; (w * h * 4) as usize];
    let mut row = vec![0; w as usize];
    for ch in 0..3 {
        for j in 0..h as usize {
            if mode == 0 {
                r.read_exact(&mut row)?
            } else {
                let mut line = r.take(sizes[ch * h as usize + j] as u64);
                let mut i = 0;
                while i < row.len() {
                    let mut b = [0];
                    line.read_exact(&mut b)?;
                    let code = b[0] as i8;
                    if code == -128 {
                        continue;
                    }
                    let n = 1 + code.unsigned_abs() as usize;
                    if i + n > row.len() {
                        return Err("RLE".into());
                    }
                    if code >= 0 {
                        line.read_exact(&mut row[i..i + n])?
                    } else {
                        line.read_exact(&mut b)?;
                        row[i..i + n].fill(b[0])
                    }
                    i += n;
                }
                std::io::copy(&mut line, &mut std::io::sink())?;
            }
            for (i, &v) in row.iter().enumerate() {
                out[(j * w as usize + i) * 4 + ch] = v
            }
        }
    }
    emit(w, h, 0, out, false)
}
