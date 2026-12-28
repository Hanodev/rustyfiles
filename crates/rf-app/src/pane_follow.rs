//! The second pane shows what is in the folders selected in the first one (setting `second_pane_follows`, off by default): one folder
//! as it is, several as one list with a heading for each (`Location::Folders`).
//!
//! It works for a tab's second pane and for the side pane. The place the pane had is remembered: it comes back when following is
//! switched off, and the saved session and the side pane keep that place, not the folders that happened to be selected.
//!
//! This is a child module of `workspace` (see the `#[path]` line there), so the window file only gets a few small hooks.

use super::*;

/// How long the selection has to rest before the second pane reads its folders: going down a list with the arrow keys would open each
/// one on the way.
const REST: std::time::Duration = std::time::Duration::from_millis(120);

/// A second pane that was taken to selected folders.
struct Followed {
    view: gpui::WeakEntity<FolderView>,
    /// Where it was before.
    before: Location,
    /// The folders it was given. A pane that shows something else was taken there by the user.
    shown: Location,
}

#[derive(Default)]
pub(super) struct PaneFollow {
    /// The first pane and its selection, the second pane they were last looked at for.
    seen: Option<(gpui::EntityId, u64, gpui::EntityId)>,
    followed: Vec<Followed>,
    wait: Option<Task<()>>,
}

/// What the second pane shows for the `selected` items (each with whether it is a folder). None when no folder is among them: the pane
/// stays as it is. `one_list`: the folders are on a disk or a share, and can be read together; else the first one is shown.
fn place_for(selected: Vec<(PathBuf, bool)>, one_list: bool) -> Option<Location> {
    let mut dirs: Vec<PathBuf> = selected.into_iter().filter(|(_, is_dir)| *is_dir).map(|(p, _)| p).collect();
    if dirs.len() > 1 && one_list {
        return Some(Location::Folders(dirs));
    }
    (!dirs.is_empty()).then(|| Location::Path(dirs.swap_remove(0)))
}

/// Whether the folders in a list at `loc` can be read together. Those of a server, a cloud drive or an archive each need a reader of
/// their own.
fn reads_together(loc: &Location) -> bool {
    match loc {
        Location::Path(p) => {
            !rf_core::hyperdrive::is_cloud(p)
                && !rf_win::ftp::is_remote(p)
                && rf_win::network::server_root(p).is_none()
                && !crate::archive_view::is_browsable_path_by_name(p)
        }
        Location::Search { .. } | Location::Tag(_) | Location::Library { .. } => true,
        _ => false,
    }
}

impl Workspace {
    pub(super) fn pane_follows(&self, cx: &App) -> bool {
        self.picker.is_none() && cx.global::<crate::settings::Settings>().second_pane_follows
    }

    /// Where `view` is, or was before it followed the selection.
    pub(super) fn pane_place(&self, view: &Entity<FolderView>, cx: &App) -> Location {
        let here = view.read(cx).location();
        let followed = self.pane_follow.followed.iter().find(|f| f.view == *view && f.shown == *here);
        followed.map_or(here, |f| &f.before).clone()
    }

    /// Switches following on or off. A tab with one pane is split for it.
    pub(super) fn toggle_pane_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_some() {
            return;
        }
        let on = !self.pane_follows(cx);
        crate::settings::update(cx, |s| s.second_pane_follows = on);
        if on {
            if self.tabs[self.active].right.is_none() {
                self.toggle_dual_pane(window, cx);
            }
            // (a new second pane, and a click on the button above it, take the keyboard; the folders are selected in the first)
            self.set_active_pane(false, cx);
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Looks at the first pane's selection, at the start of every frame. Does nothing when it is the one seen last.
    pub(super) fn follow_selection(&mut self, cx: &mut Context<Self>) {
        if !self.pane_follows(cx) {
            self.stop_following(cx);
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some(right) = &tab.right else {
            self.pane_follow.seen = None;
            return;
        };
        let now = (tab.left.entity_id(), tab.left.read(cx).selection_stamp(), right.entity_id());
        if self.pane_follow.seen.replace(now) == Some(now) {
            return;
        }
        self.pane_follow.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |this, cx| this.show_selected_folders(cx));
        }));
    }

    fn show_selected_folders(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active).filter(|_| self.pane_follows(cx)) else { return };
        let Some(view) = tab.right.clone() else { return };
        let left = tab.left.read(cx);
        let Some(to) = place_for(left.selection_shown_with_kind(), reads_together(left.location())) else { return };
        if *view.read(cx).location() == to {
            return;
        }
        let before = self.pane_place(&view, cx);
        self.pane_follow.followed.retain(|f| f.view != view && f.view.upgrade().is_some());
        self.pane_follow.followed.push(Followed { view: view.downgrade(), before, shown: to.clone() });
        // (no step in the pane's history for every folder selected)
        view.update(cx, |v, cx| v.replace_location(to, cx));
    }

    /// Following was switched off: the panes go back to where they were, except one the user took somewhere else.
    fn stop_following(&mut self, cx: &mut Context<Self>) {
        self.pane_follow.wait = None;
        self.pane_follow.seen = None;
        for f in std::mem::take(&mut self.pane_follow.followed) {
            let Some(view) = f.view.upgrade() else { continue };
            view.update(cx, |v, cx| {
                if *v.location() == f.shown {
                    v.replace_location(f.before, cx);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    // (by name: `gpui::*` comes with the glob, and its `test` would stand in for Rust's own)
    use super::{Location, PathBuf, place_for, reads_together};

    fn item(p: &str, is_dir: bool) -> (PathBuf, bool) {
        (PathBuf::from(p), is_dir)
    }

    #[test]
    fn one_selected_folder_opens_as_itself_and_several_as_one_list() {
        let (a, b) = (item(r"C:\Game\Sounds", true), item(r"C:\Game\Textures", true));
        assert_eq!(place_for(vec![a.clone()], true), Some(Location::Path(a.0.clone())));
        assert_eq!(place_for(vec![a.clone(), b.clone()], true), Some(Location::Folders(vec![a.0, b.0])));
    }

    #[test]
    fn files_are_left_out_and_leave_the_pane_alone_when_there_is_no_folder() {
        let (dir, file) = (item(r"C:\Game\Sounds", true), item(r"C:\Game\notes.txt", false));
        assert_eq!(place_for(vec![file.clone(), dir.clone()], true), Some(Location::Path(dir.0)));
        assert_eq!(place_for(vec![file], true), None);
        assert_eq!(place_for(Vec::new(), true), None);
    }

    #[test]
    fn folders_of_a_server_are_not_read_together() {
        assert!(reads_together(&Location::Path(PathBuf::from(r"C:\Game"))));
        assert!(!reads_together(&Location::Path(PathBuf::from("sftp://host/home"))));
        assert!(!reads_together(&Location::Home));
        let (a, b) = (item("sftp://host/a", true), item("sftp://host/b", true));
        assert_eq!(place_for(vec![a.clone(), b], false), Some(Location::Path(a.0)));
    }
}
