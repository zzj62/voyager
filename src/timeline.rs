use crate::media::Frame;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

const RAM: usize = 32 * 1024 * 1024;
const BLOCK: usize = 256;

#[derive(Clone, Copy)]
struct Shape {
    w: u32,
    h: u32,
    original: Option<(u32, u32)>,
}
impl From<&Frame> for Shape {
    fn from(f: &Frame) -> Self {
        Self {
            w: f.w,
            h: f.h,
            original: f.original,
        }
    }
}
enum Payload {
    Memory(Vec<u8>),
    File { offset: u64, len: u64 },
}
struct Step {
    before: Shape,
    after: Shape,
    payload: Payload,
}

// El cursor separa las acciones ya aplicadas de las que se pueden rehacer.
#[derive(Default)]
pub struct Timeline {
    steps: Vec<Step>,
    cursor: usize,
    saved: usize,
    resident: usize,
    file: Option<File>,
}
impl Timeline {
    pub fn active(&self) -> bool {
        !self.steps.is_empty()
    }
    pub fn dirty(&self) -> bool {
        self.cursor != self.saved
    }
    pub fn saved(&mut self) {
        self.saved = self.cursor
    }
    fn scratch() -> io::Result<File> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("VistaPrevia-{}-{id}.tmp", std::process::id()));
            match File::options()
                .read(true)
                .write(true)
                .create_new(true)
                .share_mode(0)
                .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
                .open(path)
            {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                r => return r,
            }
        }
    }
    pub fn record(&mut self, old: &Frame, new: &Frame) -> io::Result<bool> {
        self.store(old, new, RAM)
    }
    fn store(&mut self, old: &Frame, new: &Frame, limit: usize) -> io::Result<bool> {
        let (a, b) = (&old.data, &new.data);
        // Agrupar bloques contiguos evita guardar una dirección por píxel.
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        let size = a.len().max(b.len());
        let mut bytes = 0;
        for start in (0..size).step_by(BLOCK) {
            let end = (start + BLOCK).min(size);
            if end <= a.len().min(b.len()) && a[start..end] == b[start..end] {
                continue;
            }
            bytes += end - start;
            if let Some(last) = ranges.last_mut().filter(|v| v.1 == start) {
                last.1 = end
            } else {
                ranges.push((start, end))
            }
        }
        if ranges.is_empty() && old.w == new.w && old.h == new.h {
            return Ok(false);
        }
        let len = bytes + 8 * ranges.len();
        let encode = |out: &mut dyn Write| -> io::Result<()> {
            let mut buffer = [0u8; 8192];
            for &(start, end) in &ranges {
                out.write_all(&(start as u32).to_le_bytes())?;
                out.write_all(&((end - start) as u32).to_le_bytes())?;
                for base in (start..end).step_by(buffer.len()) {
                    let n = (end - base).min(buffer.len());
                    for (j, v) in buffer[..n].iter_mut().enumerate() {
                        *v = a.get(base + j).copied().unwrap_or(0)
                            ^ b.get(base + j).copied().unwrap_or(0);
                    }
                    out.write_all(&buffer[..n])?;
                }
            }
            out.flush()
        };
        let payload = if self.resident + len <= limit {
            let mut buf = Vec::with_capacity(len);
            encode(&mut buf)?;
            self.resident += len;
            Payload::Memory(buf)
        } else {
            if self.file.is_none() {
                self.file = Some(Self::scratch()?)
            }
            let file = self.file.as_mut().unwrap();
            let offset = file.seek(SeekFrom::End(0))?;
            let result = encode(&mut BufWriter::with_capacity(131072, &mut *file));
            if let Err(e) = result {
                let _ = file.set_len(offset);
                return Err(e);
            }
            Payload::File {
                offset,
                len: len as u64,
            }
        };
        // Solo se invalida la rama anterior después de guardar el cambio completo.
        for step in self.steps.drain(self.cursor..) {
            if let Payload::Memory(data) = step.payload {
                self.resident -= data.len()
            }
        }
        if self.saved > self.cursor {
            self.saved = usize::MAX
        }
        self.steps.push(Step {
            before: old.into(),
            after: new.into(),
            payload,
        });
        self.cursor += 1;
        Ok(true)
    }
    pub fn move_by(&mut self, current: &Frame, redo: bool) -> io::Result<Option<Frame>> {
        let index = if redo {
            self.cursor
        } else {
            self.cursor.wrapping_sub(1)
        };
        let Some(step) = self.steps.get(index) else {
            return Ok(None);
        };
        let target = if redo { step.after } else { step.before };
        let len = target.w as usize * target.h as usize * 4;
        let mut data = current.data.clone();
        data.resize(len.max(data.len()), 0);
        // XOR es su propia inversa. La misma diferencia sirve en ambas direcciones.
        let mut apply = |r: &mut dyn Read, mut left: usize| -> io::Result<()> {
            let mut buf = [0u8; 8192];
            while left != 0 {
                let mut header = [0; 8];
                r.read_exact(&mut header)?;
                let start = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
                let n = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
                left = left.checked_sub(8 + n).ok_or(io::ErrorKind::InvalidData)?;
                let range = data
                    .get_mut(start..start + n)
                    .ok_or(io::ErrorKind::InvalidData)?;
                for chunk in range.chunks_mut(buf.len()) {
                    r.read_exact(&mut buf[..chunk.len()])?;
                    for (v, d) in chunk.iter_mut().zip(&buf) {
                        *v ^= d
                    }
                }
            }
            Ok(())
        };
        match &step.payload {
            Payload::Memory(bytes) => apply(&mut bytes.as_slice(), bytes.len())?,
            Payload::File { offset, len } => {
                let file = self.file.as_mut().unwrap();
                file.seek(SeekFrom::Start(*offset))?;
                apply(
                    &mut BufReader::with_capacity(131072, file.take(*len)),
                    *len as usize,
                )?;
            }
        }
        data.truncate(len);
        self.cursor = if redo { index + 1 } else { index };
        Ok(Some(Frame {
            data,
            w: target.w,
            h: target.h,
            original: target.original,
            count: current.count,
            full: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(v: u8) -> Frame {
        Frame {
            w: 1024,
            h: 1024,
            original: None,
            count: 1,
            full: true,
            data: vec![v; 4194304],
        }
    }
    #[test]
    fn mixed_storage_roundtrip() {
        let mut t = Timeline::default();
        let mut f = frame(0);
        for n in 1..=42 {
            let next = frame(n);
            assert!(t.record(&f, &next).unwrap());
            f = next
        }
        assert!(t.file.is_some() && t.resident <= RAM);
        for redo in [false, true] {
            for i in 1..=42 {
                f = t.move_by(&f, redo).unwrap().unwrap();
                let expected = if redo { i } else { 42 - i };
                assert!(f.data.iter().all(|v| *v == expected));
            }
            assert!(t.move_by(&f, redo).unwrap().is_none());
        }
    }
    #[test]
    fn failed_read_preserves_cursor() {
        let mut t = Timeline::default();
        let a = frame(1);
        let b = frame(2);
        t.store(&a, &b, 0).unwrap();
        t.file.as_ref().unwrap().set_len(10).unwrap();
        assert!(t.move_by(&b, false).is_err());
        assert_eq!(t.cursor, 1);
    }
}
