use super::*;
use std::{
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
pub fn animation_candidate(p: &std::path::Path) -> bool {
    if ext(p) != "png" {
        return true;
    }
    let mut buf = [0; 4096];
    let Ok(mut file) = std::fs::File::open(p) else {
        return false;
    };
    let n = file.read(&mut buf).unwrap_or_default();
    buf[..n].windows(4).any(|s| s == b"acTL")
}
pub fn read(p: &std::path::Path, mut emit: impl FnMut(Frame, u32) -> bool) -> Option<()> {
    #[cfg(test)]
    let exe = std::path::absolute("dist/vista-codecs.exe").ok()?;
    #[cfg(not(test))]
    let exe = std::env::current_exe()
        .ok()?
        .with_file_name("vista-codecs.exe");
    let mut child = Command::new(exe)
        .arg(p)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let (tx, rx) = sync_channel(1);
    std::thread::spawn(move || {
        let mut total = 0usize;
        for _ in 0..300 {
            let mut meta = [0u8; 12];
            if pipe.read_exact(&mut meta).is_err() {
                break;
            }
            let mut words = meta
                .chunks_exact(4)
                .map(|p| u32::from_le_bytes(p.try_into().unwrap()));
            let (w, h, delay) = (
                words.next().unwrap(),
                words.next().unwrap(),
                words.next().unwrap(),
            );
            if w == 0 || h == 0 || w.max(h) > 16384 {
                break;
            }
            let n = w as usize * h as usize * 4;
            total += n;
            if total > 128000000 {
                break;
            }
            let mut data = vec![0; n];
            if pipe.read_exact(&mut data).is_err() {
                break;
            }
            if tx
                .send((
                    Frame {
                        w,
                        h,
                        data,
                        original: None,
                        count: 1,
                        full: true,
                    },
                    delay,
                ))
                .is_err()
            {
                break;
            }
        }
    });
    let mut seen = false;
    while let Ok((f, delay)) = rx.recv_timeout(std::time::Duration::from_secs(12)) {
        seen = true;
        if !emit(f, delay) {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    seen.then_some(())
}
#[test]
#[ignore = "requiere el proceso auxiliar compilado"]
fn formats() {
    for (name, count) in [
        ("test.svg", 1),
        ("test.webp", 1),
        ("test.apng", 2),
        ("test.psd", 1),
    ] {
        let p = std::path::absolute(format!("target/samples/pdf-tests/{name}")).unwrap();
        let mut n = 0;
        read(&p, |f, _| {
            n += 1;
            assert!(f.data[2] > 200 || n == 2);
            true
        })
        .unwrap();
        assert_eq!(n, count);
    }
}
