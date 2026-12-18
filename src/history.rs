use super::*;
use sha2::{Digest, Sha256};
fn record(path: &std::path::Path) -> Option<PathBuf> {
    if cfg!(test) || std::env::var_os("VP_LOG").is_some() || ext(path) != "pdf" {
        return None;
    }
    let digest = Sha256::digest(path.as_os_str().as_encoded_bytes());
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("VoyagerVistaPrevia/Reading")
            .join(format!("{digest:x}.page")),
    )
}
pub fn resume(p: &std::path::Path) -> u32 {
    let Some(f) = record(p) else { return 0 };
    let Ok(v) = std::fs::read(f) else { return 0 };
    v.try_into().map(u32::from_le_bytes).unwrap_or_default()
}
pub fn remember(key: &Key) {
    let Some(f) = record(&key.0) else { return };
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(f, key.1.to_le_bytes());
}
pub fn recent(path: PathBuf) {
    if cfg!(test) || std::env::var_os("VP_LOG").is_some() {
        return;
    }
    std::thread::spawn(move || unsafe {
        let p = HSTRING::from(path.as_os_str());
        SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(p.as_ptr().cast()));
    });
}
