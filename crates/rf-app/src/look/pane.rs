//! DirectLook's viewers in the preview pane (Settings › Preview pane › "DirectLook in the preview pane"; off by default). The pane is a
//! part of the window and changes its file with every step in the list, so the file is looked at and opened off the UI thread, and the
//! viewer is told that it is in the pane (`InPane`).

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use gpui::*;

use super::viewer::{InPane, Loaded, Probe, Viewer};

/// The viewers the pane has, the first that takes a file shows it. Without those that it does better itself or must not show:
/// - a PDF: the pane draws it with DirectLook's pages already (`pdf::pane_view`);
/// - a font: its viewer loads it into the program, which here is rustyfiles itself, and every font walked past would stay in it;
/// - the bytes of an unknown file: the pane's thumbnail, or its Windows preview handler, says more.
fn viewers() -> Vec<Box<dyn Viewer>> {
    let mut all = super::viewers::all();
    all.retain(|v| !matches!(v.name(), "pdf" | "font" | "hex"));
    all.sort_by_key(|v| std::cmp::Reverse(v.priority()));
    all
}

/// A file read off the UI thread, and which viewer takes it.
pub struct Found {
    which: usize,
    probe: Probe,
    loaded: Option<Loaded>,
}

/// Reads as much of `path` as its viewer needs to open; none when no viewer of the pane takes it. Blocking.
pub fn find(path: &Path) -> Option<Found> {
    let probe = Probe::read(path);
    let all = viewers();
    let which = all.iter().position(|v| v.can_handle(&probe))?;
    let loaded = all[which].loader().map(|load| load(&probe));
    Some(Found { which, probe, loaded })
}

impl Found {
    pub fn open(self, pane: InPane, cx: &mut App) -> Box<dyn Viewer> {
        // (the viewers read DirectLook's settings, which rustyfiles itself only has once something asked for them)
        super::config::get(cx);
        let mut viewer = viewers().swap_remove(self.which);
        viewer.in_pane(pane);
        if let Some(loaded) = self.loaded {
            viewer.take_loaded(loaded);
        }
        viewer.prepare(&self.probe, cx);
        viewer
    }
}

/// Fills a viewer's box and keeps its place in the window in `place`; the viewer is drawn again when that changed.
pub fn measure<V: 'static>(place: Rc<Cell<Option<Bounds<Pixels>>>>, cx: &Context<V>) -> impl IntoElement {
    let view = cx.entity_id();
    canvas(
        move |bounds, window, cx| {
            if place.replace(Some(bounds)) != Some(bounds) {
                // (after the frame: a notify while it is drawn is lost)
                window.defer(cx, move |_, cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::find;

    fn viewer_of(name: &str, bytes: &[u8]) -> Option<&'static str> {
        let dir = std::env::temp_dir().join(format!("rf-look-pane-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        let found = find(&path).map(|f| super::viewers()[f.which].name());
        let _ = std::fs::remove_file(&path);
        found
    }

    #[test]
    fn the_pane_takes_what_directlook_shows() {
        assert_eq!(viewer_of("a.png", b"\x89PNG\r\n\x1a\n"), Some("image"));
        assert_eq!(viewer_of("a.mp3", b"ID3"), Some("video"));
        assert_eq!(viewer_of("a.zip", b"PK\x03\x04"), Some("archive"));
        assert_eq!(viewer_of("a.csv", b"a,b\n1,2\n"), Some("csv"));
        assert_eq!(viewer_of("a.md", b"# a"), Some("markdown"));
        assert_eq!(viewer_of("a.rs", b"fn main() {}"), Some("text"));
    }

    #[test]
    fn the_pane_keeps_what_it_does_itself() {
        assert_eq!(viewer_of("a.pdf", b"%PDF-1.7\0\0\x01\x02\x03"), None);
        assert_eq!(viewer_of("a.ttf", b"\0\x01\0\0\0\x0f\0\x80\0\x03\0\x70"), None);
        assert_eq!(viewer_of("a.dat", b"\0\0\0\x01\x02\x03\0\0\0\x07"), None);
    }
}
