//! The shelf: a staging list of items collected from different folders, to copy/move/delete
//! them together later (Files' "Shelf pane"). Ordered, unique (case-insensitive on Windows).

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Shelf {
    items: Vec<PathBuf>,
    /// The marked rows (as [`key`]s), and the one a Shift+click counts from.
    selected: HashSet<String>,
    anchor: Option<String>,
}

/// What a click on a row marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Only,
    /// Ctrl: this row changes, the others stay as they are.
    Toggle,
    /// Shift: every row from the last one clicked to this one.
    Range,
}

fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// What the disk says about a path. `Unknown`: it could not tell (no access, a server that does not answer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    File,
    Dir,
    No,
    Unknown,
}

/// Asks the disk. Blocking.
pub fn look(p: &Path) -> Found {
    match std::fs::metadata(p) {
        Ok(m) if m.is_dir() => Found::Dir,
        Ok(_) => Found::File,
        // (a link whose target is gone is still an item of its folder)
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::fs::symlink_metadata(p).is_err() => Found::No,
        Err(_) => Found::Unknown,
    }
}

/// The drive, or the server's share, an absolute path is on. `None` for what is on no disk (a server's address, a phone's item).
fn root_of(p: &Path) -> Option<PathBuf> {
    p.has_root().then(|| p.components().take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir)).collect())
}

/// Which of `items` were deleted or moved away, as `look` finds them ([`look()`], which blocks). An item whose drive or share is not
/// there is not one of them: a USB stick that was pulled out comes back with its files. Such a drive is asked once and not for every
/// item, as a server that is gone takes seconds to say so. An entry inside an archive is there while the archive is.
pub fn missing(items: &[PathBuf], look: impl Fn(&Path) -> Found) -> Vec<PathBuf> {
    let mut roots: HashMap<PathBuf, bool> = HashMap::new();
    let mut out = Vec::new();
    for item in items {
        let Some(root) = root_of(item) else { continue };
        if !*roots.entry(root.clone()).or_insert_with(|| look(&root) == Found::Dir) || look(item) != Found::No {
            continue;
        }
        let holder = item.ancestors().skip(1).map(|a| look(a)).find(|f| *f != Found::No);
        // (the drive is asked again: it may have gone since)
        if holder == Some(Found::Dir) && look(&root) == Found::Dir {
            out.push(item.clone());
        }
    }
    out
}

impl Shelf {
    pub fn items(&self) -> &[PathBuf] {
        &self.items
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn contains(&self, p: &Path) -> bool {
        let k = key(p);
        self.items.iter().any(|i| key(i) == k)
    }
    /// Adds paths not already on the shelf; returns how many were added.
    pub fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> usize {
        let before = self.items.len();
        for p in paths {
            if !self.contains(&p) {
                self.items.push(p);
            }
        }
        self.items.len() - before
    }
    pub fn remove(&mut self, p: &Path) {
        let k = key(p);
        self.items.retain(|i| key(i) != k);
        self.selected.remove(&k);
    }
    /// Puts the items kept from the last time before those added since the start. Returns whether that changed anything.
    pub fn restore(&mut self, kept: Vec<PathBuf>) -> bool {
        let since = std::mem::take(&mut self.items);
        let changed = self.add(kept) > 0;
        self.add(since);
        changed
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.deselect();
    }
    pub fn is_selected(&self, p: &Path) -> bool {
        self.selected.contains(&key(p))
    }
    pub fn selected_len(&self) -> usize {
        self.selected.len()
    }
    pub fn deselect(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
    pub fn select(&mut self, p: &Path, pick: Pick) {
        let k = key(p);
        let at = |k: &str| self.items.iter().position(|i| key(i) == k);
        let Some(to) = at(&k) else { return };
        match pick {
            Pick::Only => self.selected = HashSet::from([k.clone()]),
            Pick::Toggle => {
                if !self.selected.remove(&k) {
                    self.selected.insert(k.clone());
                }
            }
            Pick::Range => {
                // (the anchor stays, so the next Shift+click counts from the same row)
                let from = self.anchor.as_deref().and_then(at).unwrap_or(to);
                self.selected = self.items[from.min(to)..=from.max(to)].iter().map(|i| key(i)).collect();
                if self.anchor.is_some() {
                    return;
                }
            }
        }
        self.anchor = Some(k);
    }
    /// What a drag of the row `grabbed` takes along: every marked row when it is one of them, else that row alone. The grabbed one
    /// comes first and the ones above it last, as in a drag from the file list.
    pub fn dragged_with(&self, grabbed: &Path) -> Vec<PathBuf> {
        if !self.is_selected(grabbed) {
            return vec![grabbed.to_path_buf()];
        }
        let mut out: Vec<PathBuf> = self.items.iter().filter(|i| self.is_selected(i)).cloned().collect();
        let k = key(grabbed);
        if let Some(at) = out.iter().position(|i| key(i) == k) {
            out.rotate_left(at);
        }
        out
    }
    /// After a move: replaces moved items with their new locations.
    pub fn relocate(&mut self, from: &Path, to: &Path) {
        let k = key(from);
        for i in &mut self.items {
            if key(i) == k {
                *i = to.to_path_buf();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_ordered() {
        let mut s = Shelf::default();
        assert_eq!(s.add([PathBuf::from(r"C:\a.txt"), PathBuf::from(r"C:\B")]), 2);
        assert_eq!(s.add([PathBuf::from(r"c:\A.TXT"), PathBuf::from(r"C:\c")]), 1);
        assert_eq!(s.items(), &[PathBuf::from(r"C:\a.txt"), PathBuf::from(r"C:\B"), PathBuf::from(r"C:\c")]);
        s.remove(Path::new(r"c:\b"));
        assert_eq!(s.len(), 2);
        s.relocate(Path::new(r"C:\c"), Path::new(r"D:\c"));
        assert!(s.contains(Path::new(r"d:\C")));
    }

    #[test]
    fn what_was_kept_comes_before_what_was_added_since() {
        let mut s = shelf_of(&["new", "b"]);
        assert!(s.restore(["a", "B"].map(PathBuf::from).to_vec()));
        assert_eq!(s.items(), ["a", "B", "new"].map(PathBuf::from));
        assert!(!s.restore(Vec::new()));
        assert_eq!(s.len(), 3);
    }

    #[cfg(windows)]
    #[test]
    fn only_what_left_its_place_on_a_drive_that_is_there_is_missing() {
        let asked = std::cell::RefCell::new(Vec::new());
        let disk = |p: &Path| {
            asked.borrow_mut().push(p.to_path_buf());
            match p.to_str().unwrap() {
                r"C:\" | r"C:\here" => Found::Dir,
                r"C:\here\a.txt" | r"C:\here\b.zip" => Found::File,
                r"C:\locked\x" => Found::Unknown,
                _ => Found::No,
            }
        };
        let items = [
            r"C:\here\a.txt",
            r"C:\here\gone.txt",
            r"C:\gone folder\c.txt",
            r"C:\here\b.zip\inside.txt",
            r"C:\locked\x",
            r"E:\stick\one",
            r"E:\stick\two",
            r"\\server\share\three",
            "ftp://server/four",
        ]
        .map(PathBuf::from);
        assert_eq!(missing(&items, disk), [r"C:\here\gone.txt", r"C:\gone folder\c.txt"].map(PathBuf::from));
        let asked = asked.borrow();
        assert_eq!(asked.iter().filter(|p| p.starts_with(r"E:\")).count(), 1, "a drive that is gone is asked once");
        assert!(!asked.iter().any(|p| p.starts_with("ftp:")));
    }

    #[test]
    fn the_disk_tells_a_file_from_a_folder_and_from_nothing() {
        let dir = std::env::temp_dir().join(format!("rf-shelf-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, b"a").unwrap();
        let gone = dir.join("gone.txt");
        assert_eq!((look(&dir), look(&file), look(&gone)), (Found::Dir, Found::File, Found::No));
        assert_eq!(missing(&[file.clone(), gone.clone()], look), [gone]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn shelf_of(names: &[&str]) -> Shelf {
        let mut s = Shelf::default();
        s.add(names.iter().map(PathBuf::from));
        s
    }

    fn marked(s: &Shelf) -> Vec<String> {
        s.items().iter().filter(|i| s.is_selected(i)).map(|i| i.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn clicks_mark_rows_as_in_a_file_list() {
        let mut s = shelf_of(&["a", "b", "c", "d"]);
        s.select(Path::new("b"), Pick::Only);
        s.select(Path::new("D"), Pick::Toggle);
        assert_eq!(marked(&s), ["b", "d"]);
        s.select(Path::new("b"), Pick::Range);
        assert_eq!(marked(&s), ["b", "c", "d"]);
        s.select(Path::new("a"), Pick::Range);
        assert_eq!(marked(&s), ["a", "b", "c", "d"], "counted from the same row again");
        s.select(Path::new("c"), Pick::Toggle);
        assert_eq!(marked(&s), ["a", "b", "d"]);
        s.select(Path::new("not there"), Pick::Only);
        assert_eq!(marked(&s), ["a", "b", "d"]);
        s.deselect();
        s.select(Path::new("c"), Pick::Range);
        assert_eq!(marked(&s), ["c"], "nothing to count from: the row itself");
    }

    #[test]
    fn a_drag_takes_the_marked_rows_with_the_grabbed_one_first() {
        let mut s = shelf_of(&["a", "b", "c", "d"]);
        s.select(Path::new("a"), Pick::Only);
        s.select(Path::new("c"), Pick::Toggle);
        s.select(Path::new("d"), Pick::Toggle);
        assert_eq!(s.dragged_with(Path::new("c")), ["c", "d", "a"].map(PathBuf::from));
        assert_eq!(s.dragged_with(Path::new("b")), [PathBuf::from("b")], "a row that is not marked goes alone");
    }

    #[test]
    fn a_row_that_left_is_not_marked_when_it_comes_back() {
        let mut s = shelf_of(&["a", "b"]);
        s.select(Path::new("a"), Pick::Only);
        s.remove(Path::new("A"));
        s.add([PathBuf::from("a")]);
        assert_eq!(s.selected_len(), 0);
        s.select(Path::new("b"), Pick::Only);
        s.clear();
        assert_eq!(s.selected_len(), 0);
    }
}
