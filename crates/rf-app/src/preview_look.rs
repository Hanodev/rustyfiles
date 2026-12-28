//! DirectLook's viewers in the preview pane (setting `preview_look`; off by default): the music player with its waveform, the video
//! player, the zooming picture, the text, the table, the archive's tree. Which viewer takes a file and how it opens is
//! `crate::look::pane`; this file keeps the open viewer of the pane's file and gives it its box.
//!
//! A song or a video waits for Play, unless the pane's own "play by themselves" settings are on or Space made the pane big, as Space
//! plays in DirectLook's window too.
//!
//! This is a child module of `preview` (see the `#[path]` line there).

use super::*;
use crate::look::viewer::{InPane, Viewer};
use crate::look::viewers::video::PaneFit;

/// The arrows are held down or pressed quickly: a file is opened only once they rest this long.
const REST: std::time::Duration = std::time::Duration::from_millis(150);

/// The pane's file as DirectLook shows it.
pub(super) struct Look {
    path: PathBuf,
    state: State,
    place: std::rc::Rc<std::cell::Cell<(f64, f64)>>,
    /// Stops the file's reads when it is let go.
    _abort: crate::look::window::LoadAbort,
}

enum State {
    Opening { _task: Task<()> },
    Shown(Box<dyn Viewer>),
    /// No viewer takes it: the pane shows it as it does without the setting.
    Refused,
}

/// What the pane draws in the file's box.
pub(super) enum Part {
    /// Not DirectLook's.
    None,
    Opening,
    Shown { body: AnyElement, kind: Kind },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Music,
    /// A picture or a video.
    Picture,
    /// Text, a table, an archive's tree: something to read, which wants more height.
    Page,
}

/// Whether the pane asks DirectLook's viewers for `e` at all. `real`: its file is on this PC.
fn asks(on: bool, e: &Entry, real: bool) -> bool {
    on && real && e.size > 0 && !e.is_dir() && !e.is_cloud_placeholder() && !own_pdf_for(true, e)
}

impl Preview {
    /// DirectLook's part of this frame for the pane's file `path`; opens it when it is not open yet.
    pub(super) fn look_part(&mut self, path: &Path, e: &Entry, real: Option<&PathBuf>, fit: PaneFit, window: &mut Window, cx: &mut Context<Self>) -> Part {
        let Some(real) = real.filter(|_| asks(cx.global::<crate::settings::Settings>().preview_look, e, !rf_win::sftp::is_sftp(path))) else {
            self.drop_look();
            return Part::None;
        };
        if self.look.as_ref().is_none_or(|l| l.path != path) {
            // (covered by a dialog: a player would come up over it)
            if self.is_hidden() {
                return Part::Opening;
            }
            self.open_look(path, real, cx);
        }
        let cat = self.effective_category(path, e);
        let poster = match &self.look.as_ref().map(|l| &l.state) {
            Some(State::Refused) | None => return Part::None,
            Some(State::Opening { .. }) => return Part::Opening,
            Some(State::Shown(_)) if matches!(cat, Category::Image | Category::Video) => {
                let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let want = pane_picture_px(f32::from(self.look_box.get().map_or(px(0.), |b| b.size.width)) * window.scale_factor());
                self.thumb_or_hold(&dir, e, want, cx)
            }
            Some(State::Shown(_)) => None,
        };
        self.hide_host();
        let Some(Look { state: State::Shown(viewer), .. }) = &mut self.look else { return Part::None };
        if let Some(poster) = &poster {
            viewer.set_poster(poster, cx);
        }
        let media = viewer.media();
        if let Some(media) = &media {
            media.update(cx, |m, _| m.set_fit(fit));
        }
        let kind = match (&media, viewer.name()) {
            (Some(media), _) if !media.read(cx).is_video() => Kind::Music,
            (Some(_), _) | (None, "image") => Kind::Picture,
            _ => Kind::Page,
        };
        let inside = viewer.render(window, cx);
        let p = Palette::for_window(window);
        let body = div()
            .id("preview-look")
            .relative()
            .w_full()
            .when(kind != Kind::Music || fit != PaneFit::Column, |d| d.h_full())
            .overflow_hidden()
            .rounded(theme::RADIUS)
            .bg(p.hover)
            .track_focus(&self.look_focus)
            // The keys stay with the list, so the arrows go on through the files. Text takes them when it is clicked, for Ctrl+C.
            .on_mouse_down(MouseButton::Left, cx.listener(|pv, _, window, cx| {
                if pv.look_viewer().is_some_and(|v| v.name() == "text") && !pv.look_focus.is_focused(window) {
                    pv.look_back = window.focused(cx);
                    window.focus(&pv.look_focus, cx);
                }
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|pv, ev: &MouseDownEvent, window, cx| pv.look_menu(ev.position, window, cx)))
            .on_key_down(cx.listener(|pv, ev: &KeyDownEvent, window, cx| {
                let keys = &ev.keystroke;
                if pv.look_viewer().is_some_and(|v| v.on_key(&keys.key, &keys.modifiers, window, cx)) {
                    cx.stop_propagation();
                } else if !keys.modifiers.modified()
                    && let Some(back) = pv.look_back.take()
                {
                    window.focus(&back, cx);
                    cx.stop_propagation();
                }
            }))
            .child(crate::look::pane::measure(self.look_box.clone(), cx))
            .child(inside)
            .into_any_element();
        Part::Shown { body, kind }
    }

    fn look_viewer(&mut self) -> Option<&mut Box<dyn Viewer>> {
        match &mut self.look.as_mut()?.state {
            State::Shown(viewer) => Some(viewer),
            _ => None,
        }
    }

    fn open_look(&mut self, path: &Path, real: &Path, cx: &mut Context<Self>) {
        self.drop_look();
        let rest = self.stepping.then_some(REST);
        let (file, target) = (real.to_path_buf(), path.to_path_buf());
        let _task = cx.spawn(async move |this, cx| {
            if let Some(rest) = rest {
                cx.background_executor().timer(rest).await;
            }
            let found = cx.background_spawn(async move { crate::look::pane::find(&file) }).await;
            let _ = this.update(cx, |pv, cx| pv.look_found(&target, found, cx));
        });
        let _abort = crate::look::window::LoadAbort::new(real.to_path_buf());
        self.look = Some(Look { path: path.to_path_buf(), state: State::Opening { _task }, place: Default::default(), _abort });
    }

    fn look_found(&mut self, path: &Path, found: Option<crate::look::pane::Found>, cx: &mut Context<Self>) {
        let Some(place) = self.look.as_ref().filter(|l| l.path == path).map(|l| l.place.clone()) else { return };
        let play = self.look_plays(cx);
        let from = self.resume.as_ref().filter(|r| r.0 == path).map(|r| r.1);
        let state = found.map_or(State::Refused, |f| State::Shown(f.open(InPane { play, from, place: place.clone() }, cx)));
        if let Some(look) = &mut self.look {
            // (dropped after this update: it is the task that called)
            let opening = std::mem::replace(&mut look.state, state);
            cx.defer(move |_| drop(opening));
        }
        cx.notify();
    }

    /// Whether the pane's file starts by itself.
    fn look_plays(&self, cx: &App) -> bool {
        let s = cx.global::<crate::settings::Settings>();
        let by_itself = self.target.as_ref().is_some_and(|(path, e)| should_autoplay(self.effective_category(path, e), s.preview_autoplay_video, s.preview_autoplay_audio).is_some());
        !self.is_hidden() && (self.large || by_itself)
    }

    /// The file is let go; where a song or a video was is kept for the next time (`left_at`).
    pub(super) fn drop_look(&mut self) {
        let Some(look) = self.look.take() else { return };
        let (position, duration) = look.place.get();
        match left_at(position, duration) {
            Some(at) => self.resume = Some((look.path, at, duration)),
            None if self.resume.as_ref().is_some_and(|r| r.0 == look.path) && duration > 0. => self.resume = None,
            None => {}
        }
    }

    /// The pane became big, or went back: Space plays, and what it started stops with it.
    pub(super) fn look_resized(&mut self, cx: &mut Context<Self>) {
        let play = self.look_plays(cx);
        if let Some(media) = self.look_viewer().and_then(|v| v.media()) {
            media.update(cx, |m, cx| m.set_playing(play, cx));
        }
    }

    /// The pane is covered, closed, or its window is hidden: a video stops (sound may go on, as with the pane's own player).
    pub(super) fn cover_look(&mut self, cx: &mut Context<Self>) {
        let Some(media) = self.look_viewer().and_then(|v| v.media()) else { return };
        if media.read(cx).in_own_window() {
            self.drop_look();
        } else if media.read(cx).is_video() {
            media.update(cx, |m, cx| m.set_playing(false, cx));
        }
    }

    /// What DirectLook has under "More" for the file: copy, save as PNG, turn, invert.
    fn look_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::fluent_menu::{self, Item, Menu, MenuIcon};
        let items: Vec<Item> = self
            .look_viewer()
            .map(|v| v.more_menu())
            .unwrap_or_default()
            .into_iter()
            .map(|m| Item::action(m.label, MenuIcon::None, move |window, cx| (m.action)(window, cx)))
            .collect();
        if !items.is_empty() {
            fluent_menu::show_context(Menu { quick: Vec::new(), items }, at, window, cx);
            cx.stop_propagation();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::asks;
    use rf_core::Entry;

    fn entry(name: &str, size: u64) -> Entry {
        Entry::new(name, rf_core::EntryKind::File, size, 0, 0, 0)
    }

    #[test]
    fn only_files_with_something_in_them_are_asked_for() {
        assert!(asks(true, &entry("a.mp3", 10), true));
        assert!(!asks(false, &entry("a.mp3", 10), true), "off by default");
        assert!(!asks(true, &entry("a.mp3", 10), false), "on a server");
        assert!(!asks(true, &entry("a.txt", 0), true));
        assert!(!asks(true, &entry("a.pdf", 10), true), "the pane draws a PDF with DirectLook's pages itself");
    }
}
