use crate::preferences;
use std::{fs, io, path::Path};

pub type Sound = (f64, bool);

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
    preferences::write(path, &format!("{v} {mute}"))
}

pub fn load() -> Option<Sound> {
    read(&preferences::location("volume.txt")?)
}
pub fn save(sound: Sound) {
    if let Some(path) = preferences::location("volume.txt") {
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
