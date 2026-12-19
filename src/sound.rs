use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub type Sound = (f64, bool);

fn location() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("VoyagerVistaPrevia/volume.txt"))
}

fn read(path: &Path) -> Option<Sound> {
    let data = fs::read_to_string(path).ok()?;
    let (level, mute) = data.trim().split_once(' ')?;
    let v = level.parse::<f64>().ok()?;
    if !(0.0..=1.0).contains(&v) {
        return None;
    }
    Some((v, mute.parse().ok()?))
}

fn write(path: &Path, (v, mute): Sound) -> io::Result<()> {
    if !(0.0..=1.0).contains(&v) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?
    }
    // Independent windows can update their volume without partially overwriting another value.
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, format!("{v} {mute}"))?;
    let result = fs::rename(&tmp, path);
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn load() -> Option<Sound> {
    read(&location()?)
}
pub fn save(sound: Sound) {
    if let Some(path) = location() {
        let _ = write(&path, sound);
    }
}

#[test]
fn roundtrip() {
    let file = std::env::temp_dir().join(format!("voyager-sound-{}.txt", std::process::id()));
    for value in [(0.357, true), (0., false), (1., false), (0.37, false)] {
        write(&file, value).unwrap();
        assert_eq!(read(&file), Some(value));
    }
    for bad in [
        "NaN true",
        "1.2 false",
        "-0.1 false",
        "0.25",
        "0.3 unknown",
        "",
    ] {
        fs::write(&file, bad).unwrap();
        assert_eq!(read(&file), None);
    }
    fs::remove_file(file).unwrap();
}
