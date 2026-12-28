//! What the Shelf remembers (setting `shelf_remember`): the paths on it, in a file of their own beside the settings. Written on every
//! change, so a crash loses nothing. Each window has a Shelf of its own and the one changed last is what the file holds.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

fn file() -> Option<PathBuf> {
    crate::settings::app_dir().map(|d| d.join("shelf.json"))
}

/// The paths kept from the last time (none when there is no file, or none that can be read). Blocking.
pub fn load() -> Vec<PathBuf> {
    file().map(|f| read(&f)).unwrap_or_default()
}

/// Writes `items` on a thread of its own; `None` takes the file away (the setting was turned off).
pub fn save_later(items: Option<Vec<PathBuf>>) {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static WRITTEN: Mutex<u64> = Mutex::new(0);
    let Some(path) = file() else { return };
    let mine = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let mut written = WRITTEN.lock().unwrap_or_else(|p| p.into_inner());
        // (a later change was written first: this older list must not take its place)
        if mine < *written {
            return;
        }
        *written = mine;
        let done = match items {
            Some(items) => write(&path, &items),
            None => std::fs::remove_file(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        };
        if let Err(e) = done {
            log::warn!("shelf: {}: {e}", path.display());
        }
    });
}

fn read(path: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read(path) else { return Vec::new() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        log::warn!("shelf: {}: {e}", path.display());
        Vec::new()
    })
}

fn write(path: &Path, items: &[PathBuf]) -> std::io::Result<()> {
    // (a name that is no valid text cannot be written: that item alone is left out)
    let names: Vec<&str> = items.iter().filter_map(|p| p.to_str()).collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec(&names)?)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::{read, write};
    use std::path::PathBuf;

    #[test]
    fn the_items_come_back_in_their_order_and_a_broken_file_is_an_empty_shelf() {
        let dir = std::env::temp_dir().join(format!("rf-shelf-file-{}", std::process::id()));
        let file = dir.join("shelf.json");
        assert!(read(&file).is_empty());
        let items = [r"D:\çizim ğ.png", r"C:\b", r"\\server\share\a"].map(PathBuf::from);
        write(&file, &items).unwrap();
        assert_eq!(read(&file), items);
        write(&file, &[]).unwrap();
        assert!(read(&file).is_empty());
        std::fs::write(&file, b"[\"C:").unwrap();
        assert!(read(&file).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
