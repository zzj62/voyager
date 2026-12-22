use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn location(file: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("VoyagerVistaPrevia")
            .join(file),
    )
}

// Each window runs in a separate process. Readers should only see complete values.
pub fn write(path: &Path, value: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = fs::write(&tmp, value).and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn read_dark(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|s| s.trim() == "dark")
}

fn write_dark(path: &Path, dark: bool) -> io::Result<()> {
    write(path, if dark { "dark" } else { "light" })
}

pub fn dark() -> bool {
    location("theme.txt").is_some_and(|path| read_dark(&path))
}

// A local override affects only video sliders, never the Windows setting.
pub fn slider_motion() -> Option<bool> {
    let pref = fs::read_to_string(location("slider-motion.txt")?).ok()?;
    match pref.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

pub fn save_dark(dark: bool) -> io::Result<()> {
    let path = location("theme.txt").ok_or(io::ErrorKind::NotFound)?;
    write_dark(&path, dark)
}

#[test]
fn theme_roundtrip() {
    let dir = std::env::temp_dir().join(format!("voyager-theme-{}", std::process::id()));
    let path = dir.join("theme.txt");
    assert!(!read_dark(&path));
    for dark in [true, false, true] {
        write_dark(&path, dark).unwrap();
        assert_eq!(read_dark(&path), dark);
    }
    fs::write(&path, "unknown").unwrap();
    assert!(!read_dark(&path));
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
