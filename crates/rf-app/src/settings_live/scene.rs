//! The small window's state and what happens in it: tabs open, close and change as the settings say. No drawing and no real file here.

use crate::settings::{LastTabClose, NewTabOpens, Settings, StartupPref};

/// A place of the small window, by the source text of its name.
pub(super) type Place = &'static str;

pub(super) const HOME: Place = "Ana Sayfa";
pub(super) const DOCUMENTS: Place = "Belgeler";
pub(super) const PICTURES: Place = "Resimler";
pub(super) const MUSIC: Place = "Müzik";
pub(super) const DOWNLOADS: Place = "İndirilenler";
pub(super) const PROJECTS: Place = "Projeler";
pub(super) const SETTINGS: Place = "Ayarlar";
pub(super) const BIN: Place = "Geri Dönüşüm Kutusu";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tab {
    pub place: Place,
    /// Opened with +, and nothing done in it yet.
    pub fresh: bool,
    /// The folder of its other pane.
    pub other: Option<Place>,
}

impl Tab {
    pub(super) const fn at(place: Place) -> Tab {
        Tab { place, fresh: false, other: None }
    }
}

/// What the pointer of a demo goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Spot {
    Frame,
    Tab(usize),
    Close(usize),
    Plus,
    Address,
    Drive,
    Side(Place),
    Bookmark(Place),
    File(&'static str),
    /// The empty room under the files.
    Empty,
}

/// Where a folder is opened from: each has its own "in a new tab" setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    List,
    Sidebar,
    Bookmarks,
    Pages,
    /// A command that says "in a new tab" by itself.
    NewTab,
    /// Another program.
    Outside,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Act {
    Open(Place, From),
    Plus,
    Close(usize),
    Switch(usize),
    Select(&'static str),
    Say(&'static str),
    Quiet,
    Type(&'static str),
    Filter(&'static str),
    Search(&'static str),
    OneTab,
    Shut,
    Start,
    Launch,
    Session,
    Up,
    Drives,
    TabCard,
    Dual(Place),
    CloseDual,
    Reveal,
    DropRoom,
    Box,
    HoverCard(&'static str),
    Scrub(f32),
    PlaySound,
    Loading(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Step {
    Move(Spot),
    Press,
    Do(Act),
    Wait(u64),
}

/// The small window.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Scene {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// The pane at the right (or below) is the one in use.
    pub second: bool,
    pub selected: Option<&'static str>,
    pub typed: Option<&'static str>,
    pub filter: Option<&'static str>,
    pub search: Option<&'static str>,
    pub note: Option<&'static str>,
    pub closed: bool,
    pub new_window: Option<Place>,
    pub came_forward: bool,
    pub drives: bool,
    pub tab_card: bool,
    pub drop_room: bool,
    pub boxed: bool,
    pub hover_card: Option<&'static str>,
    pub scrub: Option<f32>,
    pub playing: bool,
    pub loading: bool,
    pub pointer: Option<Spot>,
    pub pressed: bool,
}

/// The most tabs that fit: the oldest one behind goes.
const MOST_TABS: usize = 5;

impl Scene {
    pub(super) fn new(places: &[Place]) -> Scene {
        Scene {
            tabs: places.iter().map(|p| Tab::at(p)).collect(),
            active: 0,
            second: false,
            selected: Some("notes"),
            typed: None,
            filter: None,
            search: None,
            note: None,
            closed: false,
            new_window: None,
            came_forward: false,
            drives: false,
            tab_card: false,
            drop_room: false,
            boxed: false,
            hover_card: None,
            scrub: None,
            playing: false,
            loading: false,
            pointer: None,
            pressed: false,
        }
    }

    pub(super) fn with_other(mut self, other: Place) -> Scene {
        self.tabs[0].other = Some(other);
        self
    }

    pub(super) fn tab(&self) -> Tab {
        self.tabs.get(self.active).copied().unwrap_or(Tab::at(HOME))
    }

    pub(super) fn place(&self) -> Place {
        let tab = self.tab();
        if self.second { tab.other.unwrap_or(tab.place) } else { tab.place }
    }

    fn go(&mut self, place: Place) {
        let second = self.second;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            match &mut tab.other {
                Some(other) if second => *other = place,
                _ => tab.place = place,
            }
            tab.fresh = false;
        }
        self.typed = None;
    }

    fn add(&mut self, tab: Tab, front: bool, beside: bool) {
        if self.tabs.len() == MOST_TABS {
            let gone = if self.active == 0 { 1 } else { 0 };
            self.tabs.remove(gone);
            self.active -= usize::from(gone < self.active);
        }
        let at = if beside { self.active + 1 } else { self.tabs.len() };
        self.tabs.insert(at, tab);
        if front {
            self.active = at;
            self.second = false;
        }
    }

    pub(super) fn open(&mut self, place: Place, from: From, s: &Settings) {
        let new_tab = match from {
            From::List => s.open_folders_in_new_tab,
            From::Sidebar => s.sidebar_in_new_tab,
            From::Bookmarks => s.bookmarks_in_new_tab,
            From::Pages => s.pages_in_new_tab,
            From::NewTab => true,
            From::Outside if s.launch_in_new_window => {
                self.new_window = Some(place);
                return;
            }
            From::Outside => true,
        };
        if !new_tab {
            return self.go(place);
        }
        if s.reuse_existing_tab {
            if let Some(i) = self.tabs.iter().position(|t| t.place == place) {
                self.active = i;
                return;
            }
        }
        let front = s.focus_new_tab || matches!(from, From::Outside | From::Pages);
        self.add(Tab::at(place), front, s.new_tabs_beside);
    }

    fn plus(&mut self, s: &Settings) {
        let place = match s.new_tab_opens {
            NewTabOpens::Home => HOME,
            NewTabOpens::Current => self.place(),
            // (with no folder chosen yet a new tab opens Home)
            NewTabOpens::Folder if s.new_tab_folder.is_empty() => HOME,
            NewTabOpens::Folder => DOWNLOADS,
        };
        if s.reuse_new_tab && s.new_tab_opens != NewTabOpens::Current {
            if let Some(i) = self.tabs.iter().position(|t| t.fresh) {
                self.active = i;
                return;
            }
        }
        let other = s.dual_pane_new_tabs.then_some(place);
        self.add(Tab { place, fresh: true, other }, true, s.new_tabs_beside);
        self.typed = s.new_tab_address.then_some("");
    }

    fn close(&mut self, i: usize, s: &Settings) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs.len() > 1 {
            self.tabs.remove(i);
            if self.active > i || self.active == self.tabs.len() {
                self.active -= 1;
            }
        } else if s.last_tab_close == LastTabClose::Home {
            self.tabs = vec![Tab::at(HOME)];
        } else {
            self.closed = true;
        }
    }

    fn close_dual(&mut self, s: &Settings) {
        use crate::settings::DualPaneClose as C;
        let left_goes = match s.dual_pane_close {
            C::Right => false,
            C::Left => true,
            C::Inactive => self.second,
        };
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if let Some(other) = tab.other.take().filter(|_| left_goes) {
                tab.place = other;
            }
        }
        self.second = false;
    }

    pub(super) fn act(&mut self, act: Act, s: &Settings) {
        match act {
            Act::Open(place, from) => self.open(place, from, s),
            Act::Plus => self.plus(s),
            Act::Close(i) => self.close(i, s),
            Act::Switch(i) if i < self.tabs.len() => {
                self.active = i;
                self.typed = None;
            }
            Act::Switch(_) => {}
            Act::Select(name) => self.selected = Some(name),
            Act::Say(text) => self.note = Some(text),
            Act::Quiet => self.note = None,
            Act::Type(text) => self.typed = Some(text),
            Act::Filter(text) => self.filter = Some(text),
            Act::Search(text) => self.search = Some(text),
            Act::OneTab => {
                self.tabs.truncate(1);
                self.active = 0;
            }
            Act::Shut => self.closed = true,
            Act::Start => {
                let places: Vec<Place> = match s.startup {
                    StartupPref::Continue => vec![DOCUMENTS, PICTURES, MUSIC],
                    StartupPref::NewTab => vec![HOME],
                    StartupPref::Pages => vec![PROJECTS, DOWNLOADS],
                };
                *self = Scene::new(&places);
            }
            Act::Launch if s.reuse_window_on_launch => self.came_forward = true,
            Act::Launch => self.new_window = Some(HOME),
            Act::Session if s.sessions_in_this_window => {
                self.tabs = vec![Tab::at(MUSIC), Tab::at(PROJECTS)];
                self.active = 0;
            }
            Act::Session => self.new_window = Some(MUSIC),
            Act::Up => {
                let from = self.place();
                self.go(if from == PROJECTS { DOCUMENTS } else { HOME });
                self.selected = (from == PROJECTS && s.select_previous_on_up).then_some("projects");
            }
            Act::Drives => self.drives = true,
            Act::TabCard => self.tab_card = true,
            Act::Dual(other) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.other = Some(other);
                }
            }
            Act::CloseDual => self.close_dual(s),
            Act::Reveal => {
                let other = (s.dual_pane_new_tabs && !s.reveal_single_pane).then_some(DOWNLOADS);
                self.add(Tab { place: DOWNLOADS, fresh: false, other }, true, false);
            }
            Act::DropRoom => self.drop_room = true,
            Act::Box => self.boxed = true,
            Act::HoverCard(name) => self.hover_card = Some(name),
            Act::Scrub(at) => self.scrub = Some(at),
            Act::PlaySound => self.playing = true,
            Act::Loading(on) => self.loading = on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> Scene {
        Scene::new(&[DOCUMENTS, PICTURES, MUSIC])
    }

    fn places(s: &Scene) -> Vec<Place> {
        s.tabs.iter().map(|t| t.place).collect()
    }

    #[test]
    fn a_new_tab_opens_where_and_what_the_settings_say() {
        let mut s = Settings { new_tabs_beside: false, new_tab_opens: NewTabOpens::Home, reuse_new_tab: false, ..Default::default() };
        let mut w = three();
        w.act(Act::Plus, &s);
        assert_eq!((places(&w), w.active), (vec![DOCUMENTS, PICTURES, MUSIC, HOME], 3));
        s.new_tabs_beside = true;
        s.new_tab_opens = NewTabOpens::Current;
        let mut w = three();
        w.act(Act::Plus, &s);
        assert_eq!((places(&w), w.active), (vec![DOCUMENTS, DOCUMENTS, PICTURES, MUSIC], 1));
        s.reuse_new_tab = true;
        s.new_tab_opens = NewTabOpens::Home;
        let mut w = three();
        w.act(Act::Plus, &s);
        w.act(Act::Switch(0), &s);
        w.act(Act::Plus, &s);
        assert_eq!((w.tabs.len(), w.active), (4, 1));
    }

    #[test]
    fn a_folder_opens_in_place_or_in_a_tab() {
        let mut s = Settings { sidebar_in_new_tab: false, reuse_existing_tab: false, focus_new_tab: false, new_tabs_beside: false, ..Default::default() };
        let mut w = three();
        w.act(Act::Open(PICTURES, From::Sidebar), &s);
        assert_eq!(places(&w), [PICTURES, PICTURES, MUSIC]);
        s.sidebar_in_new_tab = true;
        let mut w = three();
        w.act(Act::Open(PICTURES, From::Sidebar), &s);
        assert_eq!((w.tabs.len(), w.active), (4, 0));
        s.reuse_existing_tab = true;
        let mut w = three();
        w.act(Act::Open(PICTURES, From::Sidebar), &s);
        assert_eq!((w.tabs.len(), w.active), (3, 1));
    }

    #[test]
    fn closing_tabs_keeps_one_in_front() {
        let mut s = Settings { last_tab_close: LastTabClose::Window, ..Default::default() };
        let mut w = three();
        w.act(Act::Switch(2), &s);
        w.act(Act::Close(2), &s);
        assert_eq!(w.active, 1);
        w.act(Act::Close(0), &s);
        assert_eq!((places(&w), w.active), (vec![PICTURES], 0));
        w.act(Act::Close(0), &s);
        assert!(w.closed);
        s.last_tab_close = LastTabClose::Home;
        let mut w = Scene::new(&[MUSIC]);
        w.act(Act::Close(0), &s);
        assert!(!w.closed && places(&w) == [HOME]);
    }

    #[test]
    fn many_new_tabs_never_lose_the_one_in_front() {
        let s = Settings::default();
        let mut w = three();
        for _ in 0..20 {
            w.act(Act::Plus, &s);
            assert!(w.tabs.len() <= MOST_TABS && w.active < w.tabs.len());
        }
    }

    #[test]
    fn the_pane_the_setting_names_goes() {
        use crate::settings::DualPaneClose as C;
        for (close, second, stays) in [(C::Right, true, DOCUMENTS), (C::Left, false, PICTURES), (C::Inactive, true, PICTURES), (C::Inactive, false, DOCUMENTS)] {
            let s = Settings { dual_pane_close: close, ..Default::default() };
            let mut w = Scene::new(&[DOCUMENTS]).with_other(PICTURES);
            w.second = second;
            w.act(Act::CloseDual, &s);
            assert_eq!((w.tab().place, w.tab().other), (stays, None));
        }
    }
}
