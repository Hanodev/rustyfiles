//! What a setting would do, before it is picked: the row under the pointer, the change its control makes, and that change made on a
//! copy of the settings for the preview beside the list. Nothing is saved by it.
//!
//! WHY the control's own change and not a table of what each setting does: the switch, the list and the picture already know it, so a
//! new setting is shown in the preview as soon as it is drawn on the page.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, InteractiveElement as _, IntoElement as _, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, AnyElement, div, px};
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex};
use rf_ui::tokens::icon;

use crate::settings::{self, Settings};
use crate::settings_nav::{Cat, Sub, cat_of};
use crate::theme::{self, Palette};

/// A change of the settings, as a control makes it.
pub(crate) type Change = Rc<dyn Fn(&mut Settings)>;

/// What the control of one row can do.
#[derive(Clone, Default)]
pub(crate) struct Trial {
    /// The change of a switch that is off (none for one that is on: the preview shows what it does already).
    turn_on: Option<Change>,
    /// The changes of a choice, in the order drawn.
    choices: Vec<Change>,
    /// What a click on the switch runs, for a switch that is off and says no more about itself: run on a copy ([`trying`]).
    click: Option<Click>,
}

pub(crate) type Click = Rc<dyn Fn(&mut Window, &mut App)>;

/// The setting under the pointer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hot {
    pub sub: Sub,
    pub title: SharedString,
    /// The choice of it under the pointer.
    pub choice: Option<usize>,
}

/// What the preview says about a row.
#[derive(Clone, Default)]
struct Known {
    trial: Trial,
    info: Option<SharedString>,
}

thread_local! {
    static HOT: RefCell<Option<Hot>> = const { RefCell::new(None) };
    /// The pointer is over a row, said by the row before the page hears of the same move.
    static OVER_ROW: Cell<bool> = const { Cell::new(false) };
    static KNOWN: RefCell<HashMap<(Sub, SharedString), Known>> = RefCell::new(HashMap::new());
    /// A click changed the setting under the pointer: the preview shows the settings as they are until the pointer moves on.
    static PICKED: Cell<bool> = const { Cell::new(false) };
    /// The copy a click is tried on, while it runs.
    static COPY: RefCell<Option<Settings>> = const { RefCell::new(None) };
    /// The settings a tried click made, for the setting under the pointer.
    static MADE: RefCell<Option<Settings>> = const { RefCell::new(None) };
}

/// Whether a change is being tried now: `settings::update` makes it on the copy and does nothing else.
pub(crate) fn trying() -> bool {
    COPY.with(|c| c.borrow().is_some())
}

pub(crate) fn on_the_copy(change: impl FnOnce(&mut Settings)) {
    COPY.with(|c| {
        if let Some(s) = c.borrow_mut().as_mut() {
            change(s);
        }
    });
}

fn try_click(click: &Click, window: &mut Window, cx: &mut App) -> Option<Settings> {
    COPY.with(|c| *c.borrow_mut() = Some(cx.global::<Settings>().clone()));
    click(window, cx);
    COPY.with(|c| c.borrow_mut().take())
}

/// Whether the pages of `cat` have a preview that follows the pointer.
pub(crate) fn follows(cat: Cat) -> bool {
    matches!(cat, Cat::Tabs | Cat::Files | Cat::Appearance | Cat::Look | Cat::Shell)
}

pub(crate) fn switched(on: bool, set: fn(&mut Settings, bool)) -> Trial {
    Trial { turn_on: (!on).then(|| Rc::new(move |s: &mut Settings| set(s, true)) as Change), ..Default::default() }
}

/// A button that is put somewhere by `change`.
pub(crate) fn turns_on(change: impl Fn(&mut Settings) + 'static) -> Trial {
    Trial { turn_on: Some(Rc::new(change)), ..Default::default() }
}

/// A switch whose click is a closure of its own. Only on the pages of the small window: their switches change settings and nothing
/// else, while one elsewhere may start or stop something.
pub(crate) fn clicked(on: bool, click: Click) -> Trial {
    Trial { click: (!on).then_some(click), ..Default::default() }
}

pub(crate) fn of_choices(choices: Vec<Change>) -> Trial {
    Trial { choices, ..Default::default() }
}

/// The page is about to be drawn anew: what its rows can do is said again.
pub(crate) fn start_page() {
    KNOWN.with(|k| k.borrow_mut().clear());
}

/// Notes what the row `title` of `sub` can do and its explanation.
pub(crate) fn note(sub: Sub, title: &SharedString, trial: Trial, info: Option<SharedString>) {
    if follows(cat_of(sub)) {
        KNOWN.with(|k| k.borrow_mut().insert((sub, title.clone()), Known { trial, info }));
    }
}

pub(crate) fn hot() -> Option<Hot> {
    HOT.with(|h| h.borrow().clone())
}

pub(crate) fn is_hot(sub: Sub, title: &str) -> bool {
    HOT.with(|h| h.borrow().as_ref().is_some_and(|h| h.sub == sub && h.title.as_ref() == title))
}

/// The explanation of the setting under the pointer.
pub(crate) fn info_of(h: &Hot) -> Option<SharedString> {
    KNOWN.with(|k| k.borrow().get(&(h.sub, h.title.clone())).and_then(|k| k.info.clone()))
}

/// The settings the preview is drawn with, and whether they are only tried.
pub(crate) fn shown(s: &Settings) -> (Settings, bool) {
    let mut out = s.clone();
    if let Some(made) = MADE.with(|m| m.borrow().clone()).filter(|_| !PICKED.with(|p| p.get())) {
        return (made, true);
    }
    let change = hot().filter(|_| !PICKED.with(|p| p.get())).and_then(|h| {
        KNOWN.with(|k| {
            let k = k.borrow();
            let trial = &k.get(&(h.sub, h.title.clone()))?.trial;
            match h.choice {
                Some(i) => trial.choices.get(i).cloned(),
                None => trial.turn_on.clone(),
            }
        })
    });
    let tried = change.is_some();
    if let Some(change) = change {
        change(&mut out);
    }
    (out, tried)
}

/// A setting was just changed by a click on it.
pub(crate) fn picked() {
    PICKED.with(|p| p.set(true));
}

fn set_hot(new: Option<Hot>, window: &mut Window, cx: &mut App) {
    if HOT.with(|h| *h.borrow() == new) {
        return;
    }
    PICKED.with(|p| p.set(false));
    HOT.with(|h| *h.borrow_mut() = new.clone());
    let click = new.as_ref().filter(|h| crate::settings_live::shows(h.sub)).and_then(|h| KNOWN.with(|k| k.borrow().get(&(h.sub, h.title.clone())).and_then(|k| k.trial.click.clone())));
    let made = click.and_then(|c| try_click(&c, window, cx));
    MADE.with(|m| *m.borrow_mut() = made);
    crate::settings_live::hovered(new, window, cx);
    window.refresh();
}

/// The pointer moved over the row (or one choice of it).
pub(crate) fn over(sub: Sub, title: SharedString, choice: Option<usize>, window: &mut Window, cx: &mut App) {
    // (with the preview put away there is nothing to show it in)
    let hidden = cx.try_global::<Settings>().is_some_and(|s| s.settings_preview_hidden);
    if hidden || !follows(cat_of(sub)) || OVER_ROW.with(|o| o.replace(true)) {
        return;
    }
    set_hot(Some(Hot { sub, title, choice }), window, cx);
}

/// The pointer moved somewhere on the page: heard after the rows.
pub(crate) fn moved(window: &mut Window, cx: &mut App) {
    if !OVER_ROW.with(|o| o.replace(false)) {
        set_hot(None, window, cx);
    }
}

/// Another page is opened, or Settings is left.
pub(crate) fn forget() {
    HOT.with(|h| *h.borrow_mut() = None);
    MADE.with(|m| *m.borrow_mut() = None);
    PICKED.with(|p| p.set(false));
    OVER_ROW.with(|o| o.set(false));
}

/// The choices of a short list, side by side: each a click away, and shown in the preview under the pointer.
pub(crate) fn segments(id: &'static str, p: &Palette, sub: Sub, labels: Vec<String>, current: usize, changes: Vec<Change>) -> AnyElement {
    let pp = *p;
    h_flex()
        .p(px(2.))
        .gap(px(2.))
        .rounded(theme::RADIUS_SM)
        .border_1()
        .border_color(crate::settings_panes::line(p))
        .children(labels.into_iter().zip(changes).enumerate().map(move |(i, (label, change))| {
            let on = i == current;
            div()
                .id((id, i))
                .role(Role::RadioButton)
                .aria_selected(on)
                .aria_label(label.clone())
                .px(px(9.))
                .h(px(26.))
                .flex()
                .items_center()
                .rounded(theme::RADIUS_SM)
                .text_sm()
                .whitespace_nowrap()
                .cursor_pointer()
                .tab_index(0)
                .when(on, |d| d.bg(pp.accent).text_color(pp.accent_text))
                .when(!on, |d| d.hover(|st| st.bg(pp.hover)))
                .child(label)
                .on_mouse_move(move |_, window, cx| over_choice(sub, id, i, window, cx))
                .on_click(move |_, _, cx| {
                    picked();
                    let change = change.clone();
                    settings::update(cx, move |s| change(s));
                })
        }))
        .into_any_element()
}

thread_local! {
    /// The title of the row each control of a choice stands in, by the control's id (the control is made before its row).
    static ROW_OF: RefCell<HashMap<&'static str, SharedString>> = RefCell::new(HashMap::new());
}

/// The choice `id` stands in the row `title`.
pub(crate) fn belongs(id: &'static str, title: &SharedString) {
    ROW_OF.with(|r| r.borrow_mut().insert(id, title.clone()));
}

pub(crate) fn over_choice(sub: Sub, id: &'static str, i: usize, window: &mut Window, cx: &mut App) {
    if let Some(title) = ROW_OF.with(|r| r.borrow().get(id).cloned()) {
        over(sub, title, Some(i), window, cx);
    }
}

/// Whether a list is short enough to stand side by side in a row.
pub(crate) fn fits(labels: &[String]) -> bool {
    (2..=4).contains(&labels.len()) && labels.iter().map(|l| l.chars().count()).sum::<usize>() + labels.len() * 3 <= 36
}

/// One of a group of switches that say what is shown, as a chip that is ticked.
/// `shown` is its name here, `title` the setting's.
pub(crate) fn chip(id: impl Into<gpui::ElementId>, p: &Palette, sub: Sub, title: SharedString, shown: SharedString, picture: Option<L>, on: bool) -> gpui::Stateful<gpui::Div> {
    let pp = *p;
    let accent = crate::settings_panes::accent_on(p);
    let marked = crate::settings_panes::picked(&title);
    div()
        .id(id)
        .role(Role::Switch)
        .aria_toggled(on.into())
        .aria_label(title.clone())
        .h(px(30.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(theme::RADIUS_SM)
        .border_1()
        .text_sm()
        .whitespace_nowrap()
        .cursor_pointer()
        .tab_index(0)
        .border_color(if on || marked { accent } else { crate::settings_panes::line(p) })
        .when(on, |d| d.bg(pp.accent.opacity(0.14)))
        .when(!on, |d| d.text_color(pp.text_secondary))
        .hover(|st| st.bg(pp.pressed))
        .children(match picture {
            Some(i) => Some(Icon::new(i).size(icon::SM).text_color(if on { pp.text } else { pp.text_secondary })),
            None => on.then(|| Icon::new(L::Check).size(icon::SM).text_color(accent)),
        })
        .child(shown)
        .on_mouse_move(move |_, window, cx| over(sub, title.clone(), None, window, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hovered_switch_is_tried_and_never_saved() {
        let s = Settings { bookmarks_bar: false, ..Default::default() };
        let title: SharedString = "Bookmarks".into();
        start_page();
        note(Sub::AppearanceBars, &title, switched(false, |s, v| s.bookmarks_bar = v), None);
        HOT.with(|h| *h.borrow_mut() = Some(Hot { sub: Sub::AppearanceBars, title, choice: None }));
        PICKED.with(|p| p.set(false));
        let (tried, is_tried) = shown(&s);
        assert!(tried.bookmarks_bar && is_tried);
        assert!(!s.bookmarks_bar);
        // a click makes the preview show what is saved
        picked();
        assert!(!shown(&s).0.bookmarks_bar);
        forget();
        assert!(!shown(&s).1);
    }

    #[test]
    fn a_hovered_choice_is_the_one_tried() {
        let title: SharedString = "Panes".into();
        start_page();
        note(Sub::TwinPane, &title, of_choices(vec![Rc::new(|s| s.dual_pane_vertical = true), Rc::new(|s| s.dual_pane_vertical = false)]), None);
        HOT.with(|h| *h.borrow_mut() = Some(Hot { sub: Sub::TwinPane, title: title.clone(), choice: Some(1) }));
        PICKED.with(|p| p.set(false));
        assert!(!shown(&Settings { dual_pane_vertical: true, ..Default::default() }).0.dual_pane_vertical);
        // the row itself, with no choice under the pointer, tries nothing
        HOT.with(|h| *h.borrow_mut() = Some(Hot { sub: Sub::TwinPane, title, choice: None }));
        assert!(!shown(&Settings::default()).1);
        forget();
    }

    #[test]
    fn only_short_choices_stand_side_by_side() {
        let of = |l: &[&str]| fits(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(of(&["Right", "Left", "Not in use"]));
        assert!(!of(&["Everything"]));
        assert!(!of(&["Filters, arrows move through results", "Jumps to the name"]));
    }
}
