//! The live preview beside the settings of the window's parts and of the file list: a small rustyfiles window with made-up files that
//! follows the settings, shows the one under the pointer before it is picked, and plays a short demo for one that is about clicking
//! or opening. It can be clicked itself: its tabs, its folders and its sidebar do what the settings say.
//!
//! What happens in it is in [`scene`], what is shown for which setting in [`demos`]; this file draws it and runs the clock.

mod demos;
mod files;
mod scene;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::VecDeque;
use std::time::Duration;

use gpui::{Animation, AnimationExt as _, AnyElement, App, Bounds, Div, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement, Pixels, Point, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, Window, canvas, div, point, relative};
use rf_ui::tokens::{self, space, typography};
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex, v_flex};

use crate::settings::{InactiveTabStyle, Settings, SidebarRecyclePlace, ToolbarIconSize};
use crate::settings_nav::Sub;
use crate::settings_panes::{accent_on, line};
use crate::settings_try::Hot;
use crate::t;
use crate::theme::{self, Palette};
use scene::{Act, BIN, DOCUMENTS, DOWNLOADS, From, HOME, MUSIC, PICTURES, PROJECTS, Place, SETTINGS, Scene, Spot, Step};

/// The part of the page in view, as the preview needs it: the section's key and the page its settings belong to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Part {
    pub key: &'static str,
    pub sub: Sub,
}

struct Live {
    part: Option<Part>,
    scene: Option<Scene>,
    /// Where the pointer was before its last move: it glides from there.
    from: Point<Pixels>,
    moves: usize,
}

thread_local! {
    static LIVE: RefCell<Live> = const { RefCell::new(Live { part: None, scene: None, from: Point { x: gpui::px(0.), y: gpui::px(0.) }, moves: 0 }) };
    /// Which demo is running: one that finds another number here stops.
    static RUN: Cell<u64> = const { Cell::new(0) };
    static SPOTS: RefCell<HashMap<Spot, Bounds<Pixels>>> = RefCell::new(HashMap::new());
    /// How far the sidebar and Home are scrolled, each with the setting it was scrolled for.
    static SIDE: (ScrollHandle, RefCell<Option<SharedString>>) = (ScrollHandle::new(), RefCell::new(None));
    static HOME_PAGE: (ScrollHandle, RefCell<Option<SharedString>>) = (ScrollHandle::new(), RefCell::new(None));
}

/// Settings about a section that has another name.
const ABOUT: &[(&str, &str)] = &[
    ("Açık klasörü izle", "Klasör ağacı"),
    ("Ağ sürücüleri Ağ bölümünde", "Ağ"),
    ("Son kullanılanlarda indirilen ve kopyalanan dosyalar", "Son kullanılanlar"),
];

/// Adds a section's name to `rows`, and notes where it stands.
macro_rules! section {
    ($rows:ident, $marks:ident, $head:ident, $name:expr) => {{
        let name = $name;
        $marks.push((name, $rows.len()));
        $rows.push($head(name));
    }};
}

/// The last row of the section the setting `title` is about: scrolled to, the whole section is in view.
fn end_of(title: &str, marks: &[(&str, usize)], rows: usize) -> Option<usize> {
    let name = ABOUT.iter().find(|(t, _)| crate::i18n::t(t) == title).map_or(title, |(_, name)| crate::i18n::t(name));
    let at = marks.iter().position(|(n, _)| *n == name)?;
    Some(marks.get(at + 1).map_or(rows, |next| next.1) - 1)
}

/// Brings the section of the setting under the pointer into view: there is more in the sidebar and in Home than the small window has
/// room for, and a section that was turned on under its edge looked like nothing happened.
fn bring(side: bool, marks: &[(&str, usize)], rows: usize) -> ScrollHandle {
    (if side { &SIDE } else { &HOME_PAGE }).with(|(scroll, led)| {
        let title = crate::settings_try::hot().map(|h| h.title);
        if title.is_some() && *led.borrow() != title {
            // (from the top each time: else a section above keeps its name out of view)
            scroll.set_offset(point(px(0.), px(0.)));
            if let Some(ix) = title.as_deref().and_then(|t| end_of(t, marks, rows)) {
                scroll.scroll_to_item(ix);
            }
            *led.borrow_mut() = title;
        }
        scroll.clone()
    })
}

thread_local! {
    /// How much larger than drawn here the pictures are shown.
    static ZOOM: Cell<f32> = const { Cell::new(1.) };
}

/// Sets how much larger the pictures drawn after this are: on a wide page the small window has more room, and at one size its words
/// stood lost in it.
pub(crate) fn set_zoom(zoom: f32) {
    ZOOM.with(|z| z.set(zoom));
}

/// The pictures' own measure. (Named as the toolkit's, which it takes the place of in the files that draw them.)
pub(crate) fn px(v: f32) -> Pixels {
    gpui::px(v * ZOOM.with(|z| z.get()))
}

/// How long the pointer takes to a spot, and how long a press shows.
const GLIDE: Duration = Duration::from_millis(420);
const PRESS: Duration = Duration::from_millis(150);
/// The pointer rests on a setting this long before its demo starts: crossing the list plays nothing.
const REST: Duration = Duration::from_millis(250);

/// Whether `sub` is shown with this window.
pub(crate) fn shows(sub: Sub) -> bool {
    use crate::settings_nav::Cat;
    matches!(crate::settings_nav::cat_of(sub), Cat::Tabs | Cat::Files)
}

/// Settings is left or another page opened.
pub(crate) fn forget() {
    RUN.with(|r| r.set(r.get() + 1));
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        l.part = None;
        l.scene = None;
    });
}

/// Another setting is under the pointer: its demo starts from a fresh window; none puts the section's own window back.
pub(crate) fn hovered(hot: Option<Hot>, window: &mut Window, cx: &mut App) {
    let run = RUN.with(|r| {
        r.set(r.get() + 1);
        r.get()
    });
    let Some(hot) = hot.filter(|h| shows(h.sub)) else {
        LIVE.with(|l| l.borrow_mut().scene = None);
        return;
    };
    let fresh = demos::start(hot.sub);
    LIVE.with(|l| l.borrow_mut().scene = Some(fresh));
    let Some(title) = demos::TITLES.iter().copied().find(|t| crate::i18n::t(t) == hot.title.as_ref()) else { return };
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(REST).await;
            let Ok(steps) = cx.update(|_, cx| demos::steps(title, &crate::settings_try::shown(cx.global::<Settings>()).0)) else { return };
            // (with animations off the end is shown at once: what the setting does, without the movement)
            let still = !crate::settings::animations();
            let mut left: VecDeque<Step> = steps.into();
            while let Some(step) = left.pop_front() {
                if RUN.with(|r| r.get()) != run {
                    return;
                }
                let wait = match &step {
                    Step::Move(_) => GLIDE,
                    Step::Press => PRESS,
                    Step::Do(_) => Duration::ZERO,
                    Step::Wait(ms) => Duration::from_millis(*ms),
                };
                let pressed = step == Step::Press;
                if cx.update(|window, cx| {
                    apply(step, cx);
                    window.refresh();
                }).is_err() {
                    return;
                }
                if !still && !wait.is_zero() {
                    cx.background_executor().timer(wait).await;
                }
                if pressed {
                    let _ = cx.update(|window, _| {
                        LIVE.with(|l| if let Some(s) = l.borrow_mut().scene.as_mut() { s.pressed = false });
                        window.refresh();
                    });
                    if !still {
                        cx.background_executor().timer(Duration::from_millis(60)).await;
                    }
                }
            }
        })
        .detach();
}

fn apply(step: Step, cx: &App) {
    let s = crate::settings_try::shown(cx.global::<Settings>()).0;
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let old = l.scene.as_ref().and_then(|s| s.pointer).map(place_of);
        let Some(scene) = l.scene.as_mut() else { return };
        match step {
            Step::Move(spot) => {
                scene.pointer = Some(spot);
                l.from = old.unwrap_or_else(|| {
                    let b = SPOTS.with(|s| s.borrow().get(&Spot::Frame).copied()).unwrap_or_default();
                    point(b.size.width * 0.6, b.size.height * 0.85)
                });
                l.moves += 1;
            }
            Step::Press => scene.pressed = true,
            Step::Do(act) => scene.act(act, &s),
            Step::Wait(_) => {}
        }
    });
}

/// A click in the small window itself.
fn click(act: Act, window: &mut Window, cx: &mut App) {
    RUN.with(|r| r.set(r.get() + 1));
    let s = crate::settings_try::shown(cx.global::<Settings>()).0;
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let start = l.part.map(|p| demos::start(p.sub));
        if let Some(scene) = l.scene.get_or_insert_with(|| start.unwrap_or_else(|| Scene::new(&[DOCUMENTS]))).into() {
            let scene: &mut Scene = scene;
            scene.pointer = None;
            scene.note = None;
            scene.act(act, &s);
        }
    });
    window.refresh();
}

/// Where a spot is in the small window: a little inside it, as a hand would click.
fn place_of(spot: Spot) -> Point<Pixels> {
    SPOTS.with(|s| {
        let s = s.borrow();
        let frame = s.get(&Spot::Frame).copied().unwrap_or_default();
        let b = s.get(&spot).copied().unwrap_or(frame);
        point(b.left() - frame.left() + (b.size.width / 2.).min(px(40.)), b.top() - frame.top() + b.size.height / 2.)
    })
}

/// Notes where `spot` is drawn.
fn spot(spot: Spot) -> impl IntoElement {
    canvas(move |b, _, _| SPOTS.with(|s| { s.borrow_mut().insert(spot, b); }), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
}

const TEXT: f32 = 10.5;

fn word(text: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(text.into())
}

fn picture(icon: L, size: f32, color: Hsla) -> AnyElement {
    div().flex_shrink_0().child(Icon::new(icon).size(px(size)).text_color(color)).into_any_element()
}

fn icon_of(place: Place) -> L {
    match place {
        HOME => L::House,
        PICTURES => L::Image,
        MUSIC => L::Music,
        SETTINGS => L::Settings,
        BIN => L::Trash,
        _ => L::Folder,
    }
}

/// The preview: the small window, and under it the setting it shows now.
pub(crate) fn preview(part: Part, p: &Palette, saved: &Settings, height: f32) -> AnyElement {
    let hot = crate::settings_try::hot().filter(|h| shows(h.sub));
    let (s, tried) = crate::settings_try::shown(saved);
    // (the window of the setting under the pointer, wherever the page is scrolled to)
    let part = hot.as_ref().map_or(part, |h| Part { key: crate::settings_groups::key_of(h.sub, &h.title).unwrap_or(part.key), sub: h.sub });
    let scene = LIVE.with(|l| {
        let mut l = l.borrow_mut();
        if l.part != Some(part) {
            l.part = Some(part);
            if hot.is_none() {
                l.scene = None;
            }
        }
        l.scene.clone().unwrap_or_else(|| demos::start(part.sub))
    });
    SPOTS.with(|s| s.borrow_mut().retain(|k, _| *k == Spot::Frame || scene.pointer.is_some()));
    let words = hot.as_ref().map(|h| (h.title.clone(), crate::settings_try::info_of(h)));
    v_flex()
        .w_full()
        .gap(space::SM)
        .child(small_window(p, &s, &scene, part, height))
        .child(
            v_flex()
                .w_full()
                // (room for the longest: what is under the pointer never moves the window over it)
                .min_h(gpui::px(64.))
                .gap(space::XXS)
                .map(|d| match words {
                    Some((title, info)) => d
                        .child(
                            h_flex()
                                .gap(space::SM)
                                .items_center()
                                .child(typography::LABEL.apply(div()).min_w_0().text_color(p.text).child(title))
                                .when(tried, |d| d.child(div().flex_shrink_0().px(gpui::px(7.)).py(gpui::px(1.)).rounded_full().bg(p.accent.opacity(0.16)).text_xs().text_color(accent_on(p)).child(t!("Yalnızca önizleme")))),
                        )
                        .children(info.map(|i| typography::CAPTION.apply(div()).whitespace_normal().line_clamp(4).text_color(p.text_secondary).child(i))),
                    None => d.child(typography::CAPTION.apply(div()).text_color(p.text_secondary).child(t!("Ne yaptığını görmek için bir ayarın üzerine gelin."))),
                }),
        )
        .into_any_element()
}

fn small_window(p: &Palette, s: &Settings, w: &Scene, part: Part, height: f32) -> AnyElement {
    let frame = div()
        .relative()
        .w_full()
        .h(gpui::px(height))
        .overflow_hidden()
        .rounded(theme::RADIUS)
        .border(if w.came_forward { px(2.) } else { tokens::BORDER })
        .border_color(if w.came_forward { p.accent } else { line(p) })
        .bg(p.card_bg)
        .text_size(px(TEXT))
        .text_color(p.text)
        .child(spot(Spot::Frame));
    if w.closed {
        return frame.flex().items_center().justify_center().text_color(p.text_secondary).child(t!("Pencere kapandı")).into_any_element();
    }
    let side_tabs = s.vertical_tabs;
    let main = v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .when(!side_tabs, |d| d.child(tabs(p, s, w)))
        .child(address(p, s, w))
        .when(s.bookmarks_bar, |d| d.child(bookmarks(p, w)))
        .child(
            h_flex().w_full().flex_1().min_h_0().items_start().child(sidebar(p, s, w)).child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(p.content_bg)
                    .when(has_toolbar(s, w), |d| d.child(toolbar(p, s, w.place() == HOME)))
                    .child(content(p, s, w, part)),
            ),
        );
    frame
        .child(h_flex().size_full().items_start().bg(p.window_bg).when(side_tabs, |d| d.child(tabs(p, s, w))).child(main))
        .children(w.drives.then(|| drives_menu(p)))
        .children(w.tab_card.then(|| tab_card(p, w)))
        .children(w.new_window.map(|place| second_window(p, place)))
        .children(w.note.map(|text| note(p, text)))
        .children(w.pointer.map(|to| pointer(p, to, w.pressed)))
        .into_any_element()
}

fn floating(p: &Palette) -> Div {
    // (opaque whatever the theme: it stands over the small window's words)
    div().absolute().rounded(theme::RADIUS_SM).bg(p.content_bg.blend(p.card_bg).alpha(1.)).border_1().border_color(line(p)).shadow_md()
}

fn note(p: &Palette, text: &'static str) -> AnyElement {
    div()
        .absolute()
        .bottom(px(10.))
        .left_0()
        .w_full()
        .flex()
        .justify_center()
        .child(div().px(px(11.)).py(px(5.)).rounded_full().bg(p.accent).text_color(p.accent_text).text_size(px(11.)).child(crate::i18n::t(text)))
        .into_any_element()
}

fn pointer(p: &Palette, to: Spot, pressed: bool) -> AnyElement {
    let (from, moves) = LIVE.with(|l| (l.borrow().from, l.borrow().moves));
    let to = place_of(to);
    let arrow = div()
        .absolute()
        .size(px(16.))
        .when(pressed, |d| d.child(div().absolute().left(px(-9.)).top(px(-9.)).size(px(22.)).rounded_full().bg(p.accent.opacity(0.35)).border_1().border_color(p.accent)))
        .child(Icon::new(L::MousePointer).size(px(16.)).text_color(p.text));
    if !crate::settings::animations() {
        return arrow.left(to.x).top(to.y).into_any_element();
    }
    arrow
        .with_animation(ElementId::NamedInteger("live-pointer".into(), moves as u64), Animation::new(GLIDE - Duration::from_millis(40)).with_easing(gpui::ease_in_out), move |el, t| {
            el.left(from.x + (to.x - from.x) * t).top(from.y + (to.y - from.y) * t)
        })
        .into_any_element()
}

fn second_window(p: &Palette, place: Place) -> AnyElement {
    floating(p)
        .right(px(14.))
        .bottom(px(14.))
        .w(relative(0.52))
        .h(relative(0.46))
        .overflow_hidden()
        .border_color(p.accent)
        .child(h_flex().h(px(22.)).px(px(8.)).gap(px(4.)).items_center().bg(p.accent.opacity(0.14)).child(picture(icon_of(place), 10., p.accent)).child(word(crate::i18n::t(place))))
        .child(div().p(px(8.)).text_color(p.text_secondary).child(t!("Yeni pencere")))
        .into_any_element()
}

fn drives_menu(p: &Palette) -> AnyElement {
    let at = place_of(Spot::Drive);
    floating(p)
        .left((at.x - px(20.)).max(px(0.)))
        .top(at.y + px(12.))
        .w(px(120.))
        .p(px(4.))
        .children(["C:", "D:", "E:"].map(|d| h_flex().h(px(20.)).px(px(6.)).gap(px(6.)).items_center().child(picture(L::HardDrive, 10., p.text_secondary)).child(d)))
        .into_any_element()
}

fn tab_card(p: &Palette, w: &Scene) -> AnyElement {
    let at = place_of(Spot::Tab(w.active));
    let other = w.tab().other.unwrap_or(PICTURES);
    floating(p).left((at.x - px(20.)).max(px(0.))).top(at.y + px(14.)).px(px(8.)).py(px(4.)).flex().gap(px(6.)).items_center().child(picture(L::Columns2, 10., p.text_secondary)).child(crate::i18n::t(other)).into_any_element()
}

fn tabs(p: &Palette, s: &Settings, w: &Scene) -> AnyElement {
    let side = s.vertical_tabs;
    let narrow = side && s.vertical_tabs_collapsed;
    let style = s.inactive_tab_style;
    let active_fill = if p.tab_active.a < 0.05 { p.text.opacity(0.1) } else { p.tab_active };
    let count = w.tabs.len();
    let tab = |(i, tab): (usize, &scene::Tab)| {
        let on = i == w.active;
        let name = crate::i18n::t(tab.place);
        let title = match tab.other {
            Some(other) if s.dual_pane_tab_titles => format!("{name} | {}", crate::i18n::t(other)),
            _ if s.tab_shows_path && !matches!(tab.place, HOME | SETTINGS | BIN) => format!("C:\\Users\\Mia\\{name}"),
            _ => name.to_string(),
        };
        h_flex()
            .id(("live-tab", i))
            .relative()
            .h(px(22.))
            .px(px(7.))
            .gap(px(5.))
            .items_center()
            .rounded(px(5.))
            .cursor_pointer()
            .map(|d| if side { d.w_full() } else if s.tabs_fit_names { d.flex_shrink_0().max_w(px(150.)) } else { d.flex_1().min_w_0().max_w(px(112.)) })
            .when(narrow, |d| d.justify_center())
            .when(on, |d| d.bg(active_fill))
            .when(!on && style == InactiveTabStyle::Pills, |d| d.bg(p.text.opacity(0.07)))
            .when(!on && style == InactiveTabStyle::Outlines, |d| d.border_1().border_color(p.text.opacity(0.25)))
            .child(spot(Spot::Tab(i)))
            .when(!on && i + 1 < count && i + 1 != w.active && !side && matches!(style, InactiveTabStyle::Dividers | InactiveTabStyle::ThickDividers), |d| {
                let thick = if style == InactiveTabStyle::ThickDividers { 2. } else { 1. };
                d.child(div().absolute().right(px(-2.)).top(px(5.)).h(px(12.)).w(px(thick)).bg(p.text.opacity(0.35)))
            })
            .when(s.tab_title_centered && !side, |d| d.child(div().flex_1()))
            .child(picture(icon_of(tab.place), 11., if on { p.accent } else { p.text_secondary }))
            .when(!narrow, |d| {
                d.child(word(title).when(!s.tab_title_centered || side, |d| d.flex_1()))
                    .when(s.tab_title_centered && !side, |d| d.child(div().flex_1()))
                    .when(s.tab_terminal_button && on, |d| d.child(picture(L::SquareTerminal, 9., p.text_secondary)))
                    .when(s.tab_close_buttons, |d| {
                        d.child(
                            div()
                                .id(("live-tab-x", i))
                                .relative()
                                .flex_shrink_0()
                                .child(spot(Spot::Close(i)))
                                .child(picture(L::X, 9., p.text_secondary))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    click(Act::Close(i), window, cx);
                                }),
                        )
                    })
            })
            .on_click(move |_, window, cx| click(Act::Switch(i), window, cx))
            .into_any_element()
    };
    let plus = div()
        .id("live-plus")
        .relative()
        .size(px(20.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|d| d.bg(p.hover))
        .child(spot(Spot::Plus))
        .child(picture(L::Plus, 11., p.text_secondary))
        .on_click(|_, window, cx| click(Act::Plus, window, cx));
    let all = w.tabs.iter().enumerate().map(tab).collect::<Vec<_>>();
    if side {
        return v_flex().w(px(if narrow { 32. } else { 104. })).h_full().flex_shrink_0().p(px(4.)).gap(px(3.)).bg(p.titlebar_bg).children(all).child(plus).into_any_element();
    }
    h_flex()
        .w_full()
        .flex_shrink_0()
        .px(px(6.))
        .pt(px(if s.tabs_reach_top { 0. } else { 5. }))
        .pb(px(3.))
        .gap(px(3.))
        .items_center()
        .bg(p.titlebar_bg)
        .children(all)
        .child(plus)
        .into_any_element()
}

fn address(p: &Palette, s: &Settings, w: &Scene) -> AnyElement {
    let place = w.place();
    let special = matches!(place, HOME | SETTINGS | BIN);
    let shown = |place: Place| match (s.address_real_names, place) {
        (true, DOCUMENTS) => "Documents",
        (true, PICTURES) => "Pictures",
        (true, MUSIC) => "Music",
        (true, DOWNLOADS) => "Downloads",
        _ => crate::i18n::t(place),
    };
    let typing = w.typed.is_some();
    let next = || picture(L::ChevronRight, 8., p.text_tertiary);
    h_flex()
        .w_full()
        .h(px(28.))
        .flex_shrink_0()
        .px(px(6.))
        .gap(px(6.))
        .items_center()
        .child(picture(L::ArrowLeft, 11., p.text_secondary))
        .child(picture(L::ArrowUp, 11., p.text_secondary))
        .child(
            h_flex()
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(20.))
                .px(px(7.))
                .gap(px(4.))
                .items_center()
                .rounded(px(5.))
                .border_1()
                .border_color(if typing { p.accent } else { line(p) })
                .child(spot(Spot::Address))
                .map(|d| match w.typed {
                    Some(text) => d.child(text).child(div().w(px(1.)).h(px(11.)).bg(p.text)),
                    None if special => d.child(picture(icon_of(place), 10., p.text_secondary)).child(crate::i18n::t(place)),
                    None => d
                        .child(div().relative().flex_shrink_0().child(spot(Spot::Drive)).child("C:"))
                        .child(next())
                        .child(if s.address_real_names { "Users" } else { t!("Kullanıcılar") })
                        .child(next())
                        .child("Mia")
                        .child(next())
                        .child(word(shown(place))),
                }),
        )
        .child(
            h_flex()
                .w(px(72.))
                .h(px(20.))
                .px(px(6.))
                .gap(px(4.))
                .items_center()
                .rounded(px(5.))
                .border_1()
                .border_color(if w.search.is_some() || w.filter.is_some() { p.accent } else { line(p) })
                .child(picture(L::Search, 9., p.text_secondary))
                .children(w.search.or(w.filter).map(word)),
        )
        .when(s.toolbar_extra.iter().any(|k| k == "settings"), |d| d.child(picture(L::Settings, 11., p.text_secondary)))
        .into_any_element()
}

fn bookmarks(p: &Palette, w: &Scene) -> AnyElement {
    h_flex()
        .w_full()
        .h(px(20.))
        .flex_shrink_0()
        .px(px(8.))
        .gap(px(10.))
        .items_center()
        .children([PROJECTS, MUSIC, DOWNLOADS].into_iter().enumerate().map(|(i, place)| {
            h_flex()
                .id(("live-book", i))
                .relative()
                .gap(px(4.))
                .items_center()
                .cursor_pointer()
                .when(w.drop_room && place == DOWNLOADS, |d| d.pl(px(46.)))
                .when(w.drop_room && place == PROJECTS, |d| d.opacity(0.4))
                .child(spot(Spot::Bookmark(place)))
                .child(picture(L::Bookmark, 9., p.text_secondary))
                .child(crate::i18n::t(place))
                .on_click(move |_, window, cx| click(Act::Open(place, From::Bookmarks), window, cx))
        }))
        .into_any_element()
}

fn has_toolbar(s: &Settings, w: &Scene) -> bool {
    let on_home = if s.windows_file_explorer_theme { s.commandbar_on_home_explorer_look } else { s.commandbar_on_home };
    s.show_toolbar && (w.place() != HOME || on_home)
}

fn toolbar(p: &Palette, s: &Settings, faint: bool) -> AnyElement {
    use crate::toolbar_layout::{GAP, SEP, look_of, order, right_order, tidy};
    let size = match s.toolbar_icon_size {
        ToolbarIconSize::Small => 10.,
        ToolbarIconSize::Medium => 12.,
        ToolbarIconSize::Large => 14.,
    };
    let height = match s.command_bar_height {
        0 => 28.,
        h => f32::from(h) * 0.64,
    };
    let on = |key: &str| if crate::settings_view::toolbar_optional(key) { s.toolbar_extra.iter().any(|k| k == key) } else { !s.toolbar_hidden.iter().any(|k| k == key) };
    let color = if s.toolbar_accent_icons { p.accent } else { p.text_secondary };
    let button = |key: &str| {
        let look = look_of(&s.toolbar_look, key);
        h_flex()
            .flex_shrink_0()
            .gap(px(4.))
            .items_center()
            .when(look.icon(), |d| d.child(picture(crate::settings_view::toolbar_icon_of(key), size, color)))
            .when(look.word_shown(key == "new"), |d| d.children(crate::settings_view::toolbar_label(key)))
            .into_any_element()
    };
    let names = order(&s.toolbar_order, s.windows_file_explorer_theme);
    let row = |part: &[String]| {
        tidy(part.iter().filter(|n| *n == SEP || on(n)).map(|n| (n != SEP).then(|| button(n))).collect())
            .into_iter()
            .map(|b| b.unwrap_or_else(|| div().flex_shrink_0().w(px(1.)).h(px(12.)).bg(line(p)).into_any_element()))
            .collect::<Vec<_>>()
    };
    let gap = names.iter().position(|n| n == GAP).unwrap_or(names.len());
    let right = right_order(&s.toolbar_right_order, s.windows_file_explorer_theme);
    h_flex()
        .w_full()
        .h(px(height))
        .flex_shrink_0()
        .px(px(9.))
        .gap(px(9.))
        .items_center()
        .border_b_1()
        .border_color(line(p))
        .when(faint, |d| d.opacity(0.45))
        .child(h_flex().flex_1().min_w_0().overflow_hidden().gap(px(9.)).items_center().children(row(&names[..gap])))
        .children(row(names.get(gap + 1..).unwrap_or_default()))
        .children(row(&right))
        .into_any_element()
}

fn sidebar(p: &Palette, s: &Settings, w: &Scene) -> AnyElement {
    let shown = |k: &str| !s.sidebar_hidden.iter().any(|h| h == k);
    let row_h: f32 = if s.sidebar_extra_compact { 14. } else if s.sidebar_compact { 16. } else if s.sidebar_medium { 18. } else { 21. };
    let size: f32 = match s.sidebar_icon_px {
        0..=17 => 10.,
        18..=21 => 12.5,
        _ => 15.,
    };
    let rail = s.sidebar_rail;
    let text = TEXT * if s.sidebar_text_percent == 0 { 1. } else { f32::from(s.sidebar_text_percent) / 100. };
    let now = w.place();
    let count = Cell::new(0usize);
    let place = |place: Place| {
        count.set(count.get() + 1);
        let on = place == now;
        h_flex()
            .id(("live-side", count.get()))
            .relative()
            .w_full()
            .h(px(row_h.max(size + 3.)))
            .flex_shrink_0()
            .px(px(6.))
            .gap(px(6.))
            .items_center()
            .rounded(px(4.))
            .cursor_pointer()
            .when(rail, |d| d.justify_center())
            .when(on, |d| d.bg(p.selection))
            .when(!on, |d| d.hover(|d| d.bg(p.hover)))
            .child(spot(Spot::Side(place)))
            .child(picture(icon_of(place), size, p.accent))
            .when(!rail, |d| d.child(word(crate::i18n::t(place)).flex_1()))
            .on_click(move |_, window, cx| click(Act::Open(place, if matches!(place, BIN | SETTINGS) { From::Pages } else { From::Sidebar }), window, cx))
            .into_any_element()
    };
    let head = |name: &str| {
        if rail {
            return div().h(px(5.)).flex_shrink_0().into_any_element();
        }
        div().pt(px(5.)).pb(px(1.)).px(px(6.)).flex_shrink_0().text_size(px(9.)).text_color(p.text_tertiary).child(name.to_string()).into_any_element()
    };
    let thing = |icon: L, name: String, indent: f32| {
        h_flex()
            .w_full()
            .h(px(row_h.max(size + 3.)))
            .flex_shrink_0()
            .pl(px(6. + if rail { 0. } else { indent }))
            .pr(px(6.))
            .gap(px(6.))
            .items_center()
            .when(rail, |d| d.justify_center())
            .child(picture(icon, size, p.accent))
            .when(!rail, |d| d.child(word(name).flex_1()))
    };
    let drive = |icon: L, letter: &str, full: f32, usb: bool| {
        let numbers = if s.sidebar_drive_free { t!("{x} boş").replace("{x}", &format!("{} GB", ((1. - full) * 500.) as u32)) } else { format!("{} / 500 GB", (full * 500.) as u32) };
        let row = thing(icon, letter.to_string(), 0.).when(usb && s.sidebar_eject_button && !rail, |d| d.child(picture(L::Eject, 9., p.text_secondary)));
        v_flex()
            .w_full()
            .flex_shrink_0()
            .child(row)
            .when(s.sidebar_drive_bars && !rail, |d| {
                d.child(div().ml(px(12. + size)).mr(px(8.)).mb(px(2.)).h(px(3.)).rounded_full().bg(p.text.opacity(0.15)).child(div().h_full().w(relative(full)).rounded_full().bg(p.accent)))
            })
            .when(s.sidebar_drive_space && !rail, |d| d.child(div().pl(px(12. + size)).text_size(px(8.5)).text_color(p.text_secondary).child(numbers)))
            .into_any_element()
    };
    let mut marks: Vec<(&str, usize)> = Vec::new();
    let mut rows: Vec<AnyElement> = vec![place(HOME)];
    section!(rows, marks, head, if s.projects_on { t!("Projeler") } else { t!("Sabitlenenler") });
    if !s.sidebar_user_folders {
        rows.push(place(DOCUMENTS));
    }
    rows.push(place(PICTURES));
    let bin = shown("recycle");
    if bin && s.sidebar_recycle_place == SidebarRecyclePlace::Pinned {
        rows.push(place(BIN));
    }
    if s.sidebar_user_folders {
        section!(rows, marks, head, t!("Kullanıcı klasörleri"));
        rows.push(place(DOCUMENTS));
        rows.push(place(MUSIC));
        rows.push(place(DOWNLOADS));
    }
    if s.sidebar_groups_on {
        section!(rows, marks, head, t!("Klasör grupları"));
        rows.push(thing(L::Folder, t!("İş").to_string(), 0.).into_any_element());
    }
    if s.sidebar_recent > 0 {
        section!(rows, marks, head, t!("Son klasörler"));
        rows.push(thing(L::Clock, crate::i18n::t(PROJECTS).to_string(), 0.).into_any_element());
        if s.sidebar_recent > 5 {
            rows.push(thing(L::Clock, crate::i18n::t(MUSIC).to_string(), 0.).into_any_element());
        }
    }
    if s.show_libraries {
        section!(rows, marks, head, t!("Kütüphaneler"));
        rows.push(thing(L::Library, t!("Resimler").to_string(), 0.).into_any_element());
    }
    if shown("drives") {
        section!(rows, marks, head, t!("Sürücüler"));
        rows.push(drive(L::HardDrive, "C:", 0.62, false));
        rows.push(drive(L::Usb, "E:", 0.24, true));
        if !s.sidebar_network_drives_apart {
            rows.push(drive(L::Network, "Z:", 0.4, false));
        }
    }
    if shown("devices") {
        section!(rows, marks, head, t!("Cihazlar"));
        rows.push(thing(L::Usb, "Pixel".to_string(), 0.).into_any_element());
    }
    if shown("cloud") {
        section!(rows, marks, head, t!("Bulut ve Linux"));
        rows.push(thing(L::Cloud, "OneDrive".to_string(), 0.).into_any_element());
    }
    if shown("network") {
        section!(rows, marks, head, t!("Ağ"));
        rows.push(thing(L::Network, "NAS".to_string(), 0.).into_any_element());
        if s.sidebar_network_drives_apart {
            rows.push(drive(L::Network, "Z:", 0.4, false));
        }
    }
    if shown("tags") {
        section!(rows, marks, head, t!("Etiketler"));
        rows.push(
            h_flex()
                .h(px(row_h))
                .flex_shrink_0()
                .px(px(7.))
                .gap(px(6.))
                .items_center()
                .when(rail, |d| d.justify_center())
                .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(gpui::rgb(0xE8_4A_4A)))
                .when(!rail, |d| d.child(t!("Kırmızı")))
                .into_any_element(),
        );
    }
    if s.sidebar_tree {
        let open = s.sidebar_tree_follow && matches!(now, PICTURES | DOCUMENTS);
        section!(rows, marks, head, t!("Klasör ağacı"));
        rows.push(thing(L::HardDrive, "C:".to_string(), 0.).into_any_element());
        if open {
            rows.push(thing(L::Folder, "Mia".to_string(), 9.).into_any_element());
            rows.push(thing(icon_of(now), crate::i18n::t(now).to_string(), 18.).bg(p.selection).rounded(px(4.)).into_any_element());
        }
    }
    if bin && s.sidebar_recycle_place == SidebarRecyclePlace::List {
        rows.push(place(BIN));
    }
    let foot = (bin && s.sidebar_recycle_place == SidebarRecyclePlace::Bottom).then(|| div().w_full().pt(px(3.)).border_t_1().border_color(line(p)).child(place(BIN)));
    v_flex()
        .w(px(if rail { 34. } else { 116. }))
        .h_full()
        .flex_shrink_0()
        .p(px(4.))
        .bg(p.sidebar_bg)
        .text_size(px(text))
        .child(v_flex().id("live-sidebar").w_full().flex_1().min_h_0().overflow_y_scroll().track_scroll(&bring(true, &marks, rows.len())).children(rows))
        .children(foot)
        .into_any_element()
}

fn content(p: &Palette, s: &Settings, w: &Scene, part: Part) -> AnyElement {
    let tab = w.tab();
    let Some(other) = tab.other else {
        return div().relative().w_full().flex_1().min_h_0().overflow_hidden().child(pane(p, s, w, part, tab.place, true, 0)).into_any_element();
    };
    let split = if s.dual_pane_split.is_finite() { s.dual_pane_split.clamp(0.25, 0.75) } else { 0.5 };
    let one = |place: Place, right: bool| {
        let active = w.second == right;
        let share = if right { 1. - split } else { split };
        v_flex()
            .id(("live-pane", usize::from(right)))
            .relative()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .map(|d| if s.dual_pane_vertical { d.h_full().w(relative(share)) } else { d.w_full().h(relative(share)) })
            .when(right && s.dual_pane_vertical, |d| d.border_l_1())
            .when(right && !s.dual_pane_vertical, |d| d.border_t_1())
            .border_color(line(p))
            .when(s.dual_pane_paths || s.pane_nav_buttons, |d| {
                d.child(
                    h_flex()
                        .h(px(20.))
                        .flex_shrink_0()
                        .px(px(7.))
                        .gap(px(5.))
                        .items_center()
                        .bg(p.toolbar_bg)
                        .text_color(if active { p.text } else { p.text_secondary })
                        .when(s.pane_nav_buttons, |d| d.child(picture(L::ArrowLeft, 9., p.text_secondary)).child(picture(L::ArrowUp, 9., p.text_secondary)))
                        .when(s.dual_pane_paths, |d| d.child(picture(icon_of(place), 9., p.text_secondary)).child(word(format!("C:\\…\\{}", crate::i18n::t(place))))),
                )
            })
            .child(div().relative().w_full().flex_1().min_h_0().child(pane(p, s, w, part, place, active, usize::from(right))))
            .when(!active, |d| d.opacity(0.75))
            .on_click(move |_, window, cx| {
                LIVE.with(|l| {
                    if let Some(scene) = l.borrow_mut().scene.as_mut() {
                        scene.second = right;
                    }
                });
                let _ = &cx;
                window.refresh();
            })
            .into_any_element()
    };
    let (a, b) = (one(tab.place, false), one(other, true));
    if s.dual_pane_vertical { h_flex().w_full().flex_1().min_h_0().items_start().child(a).child(b).into_any_element() } else { v_flex().w_full().flex_1().min_h_0().child(a).child(b).into_any_element() }
}

fn pane(p: &Palette, s: &Settings, w: &Scene, part: Part, place: Place, active: bool, ix: usize) -> AnyElement {
    match place {
        HOME => home(p, s, w),
        BIN => div().size_full().flex().items_center().justify_center().text_color(p.text_secondary).child(t!("Geri Dönüşüm Kutusu boş")).into_any_element(),
        SETTINGS => v_flex().p(px(12.)).gap(px(8.)).text_color(p.text_secondary).child(t!("Ayarlar")).children((0..4).map(|i| div().h(px(14.)).w(relative(0.9 - i as f32 * 0.1)).rounded(px(3.)).bg(p.hover))).into_any_element(),
        _ => files::list(p, s, w, part, place, active, ix),
    }
}

fn home(p: &Palette, s: &Settings, _: &Scene) -> AnyElement {
    let shown = |k: &str| !s.home_hidden.iter().any(|h| h == k);
    let head = |name: &str| div().pt(px(7.)).pb(px(4.)).text_size(px(10.)).text_color(p.text_secondary).child(name.to_string()).into_any_element();
    let tiles = |all: Vec<(L, String)>| {
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .children(all.into_iter().map(|(icon, name)| h_flex().h(px(24.)).px(px(8.)).gap(px(6.)).items_center().rounded(px(5.)).bg(p.tile_bg).border_1().border_color(line(p)).child(picture(icon, 11., p.accent)).child(name)))
            .into_any_element()
    };
    let drives = |all: &[(L, &str, f32)]| {
        let bar = |full: f32| div().w(px(66.)).h(px(4.)).rounded_full().bg(p.text.opacity(0.15)).child(div().h_full().w(relative(full)).rounded_full().bg(p.accent));
        let one = |&(icon, name, full): &(L, &str, f32)| {
            let free = format!("{} GB", ((1. - full) * 500.) as u32);
            if s.home_drives_list {
                h_flex().w_full().h(px(19.)).gap(px(8.)).items_center().child(picture(icon, 11., p.text_secondary)).child(div().w(px(44.)).child(name.to_string())).child(bar(full)).child(div().text_color(p.text_secondary).child(free))
            } else {
                h_flex().px(px(9.)).py(px(6.)).gap(px(8.)).items_center().rounded(px(5.)).bg(p.tile_bg).border_1().border_color(line(p)).child(picture(icon, 14., p.accent)).child(v_flex().gap(px(4.)).child(name.to_string()).child(bar(full)))
            }
        };
        h_flex().w_full().flex_wrap().gap(px(if s.home_drives_list { 0. } else { 6. })).children(all.iter().map(one)).into_any_element()
    };
    let mut marks: Vec<(&str, usize)> = Vec::new();
    let mut rows: Vec<AnyElement> = vec![div().text_size(px(14.)).child(if s.home_as_this_pc { t!("Bu bilgisayar") } else { t!("Ana Sayfa") }).into_any_element()];
    if shown("quick") {
        section!(rows, marks, head, t!("Hızlı Erişim"));
        rows.push(tiles(vec![(L::Folder, t!("Belgeler").into()), (L::Image, t!("Resimler").into()), (L::Music, t!("Müzik").into())]));
    }
    if shown("drives") {
        let (local, usb, net) = ((L::HardDrive, "C:", 0.62), (L::Usb, "E:", 0.24), (L::Network, "Z:", 0.4));
        if s.home_split_drives {
            for (key, name, one) in [("drives_local", t!("Yerel diskler"), local), ("drives_removable", t!("Çıkarılabilir sürücüler"), usb), ("drives_network", t!("Ağ sürücüleri"), net)] {
                if shown(key) {
                    section!(rows, marks, head, name);
                    rows.push(drives(&[one]));
                }
            }
        } else {
            section!(rows, marks, head, t!("Sürücüler"));
            rows.push(drives(&[local, usb, net]));
        }
    }
    if shown("devices") {
        section!(rows, marks, head, t!("Cihazlar"));
        rows.push(tiles(vec![(L::Usb, "Pixel".into())]));
    }
    if shown("network") {
        section!(rows, marks, head, t!("Ağ konumları"));
        rows.push(tiles(vec![(L::Network, "NAS".into())]));
    }
    if shown("tags") {
        section!(rows, marks, head, t!("Etiketler"));
        rows.push(tiles(vec![(L::Tag, t!("Kırmızı").into())]));
    }
    if shown("recent") {
        section!(rows, marks, head, t!("Son kullanılanlar"));
        let mut recent = vec!["notes.txt", "budget.xlsx"];
        if s.recent_arrivals {
            recent.insert(0, "download.zip");
        }
        rows.extend(recent.into_iter().map(|n| h_flex().h(px(18.)).gap(px(6.)).items_center().child(picture(L::FileText, 10., p.text_secondary)).child(n).into_any_element()));
    }
    v_flex().id("live-home").size_full().overflow_y_scroll().track_scroll(&bring(false, &marks, rows.len())).px(px(12.)).py(px(9.)).children(rows).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hovered_section_is_scrolled_to_its_end() {
        let t = crate::i18n::t;
        let marks = [(t("Sürücüler"), 3), (t("Ağ"), 7), (t("Klasör ağacı"), 9)];
        assert_eq!(end_of(t("Sürücüler"), &marks, 11), Some(6));
        assert_eq!(end_of(t("Açık klasörü izle"), &marks, 11), Some(10));
        assert_eq!(end_of("something else", &marks, 11), None);
    }
}
