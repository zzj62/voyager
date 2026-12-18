use super::*;
use gif::{ColorOutput, DecodeOptions, DisposalMethod};
pub type Sequence = Vec<(Image, u32)>;
// Cada fotograma se compone sobre el lienzo lógico antes de aplicar su descarte.
pub fn read(path: &std::path::Path, epoch: &AtomicUsize, id: usize) -> Option<Sequence> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    options.check_frame_consistency(true);
    let mut reader = options
        .read_info(std::io::BufReader::new(std::fs::File::open(path).ok()?))
        .ok()?;
    let (w, h) = (reader.width() as usize, reader.height() as usize);
    if w * h == 0 || w * h > 8000000 {
        return None;
    }
    let mut pixels = vec![0; 4 * w * h];
    let mut frames = vec![];
    while let Some(f) = reader.read_next_frame().ok()? {
        if epoch.load(Ordering::Acquire) != id
            || frames.len() >= 300
            || (frames.len() + 1) * pixels.len() > 80000000
        {
            return None;
        }
        let (x, y, fw, fh) = (
            f.left as usize,
            f.top as usize,
            f.width as usize,
            f.height as usize,
        );
        if x + fw > w || y + fh > h || fw == 0 {
            return None;
        }
        let previous = (f.dispose == DisposalMethod::Previous).then(|| pixels.clone());
        for (i, p) in f.buffer.chunks_exact(4).enumerate() {
            if p[3] != 0 {
                let at = ((y + i / fw) * w + x + i % fw) * 4;
                pixels[at..at + 4].copy_from_slice(&[p[2], p[1], p[0], p[3]])
            }
        }
        frames.push((
            Arc::new(Frame {
                original: None,
                data: pixels.clone(),
                w: w as u32,
                h: h as u32,
                count: 1,
                full: true,
            }),
            (f.delay as u32 * 10).max(20),
        ));
        if let Some(old) = previous {
            pixels = old
        } else if f.dispose == DisposalMethod::Background {
            for j in y..y + fh {
                pixels[(j * w + x) * 4..(j * w + x + fw) * 4].fill(0)
            }
        }
    }
    (frames.len() > 1).then_some(frames)
}
