//! The toolbar's buttons in Settings: chips in the bar's own order. A click puts a button on the bar or takes it off, dragging moves
//! it, and a right click has its look and the same moves for the keyboard and for a hand that does not drag.
//!
//! WHY not a row per button: forty rows, each with a list, two arrows and a switch, hid the toolbar's other settings under them.

use gpui::{AnyElement, App, AppContext as _, ClickEvent, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Point, Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px};
use rf_ui::tokens::{icon, space};
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex, v_flex};

use crate::fluent_menu::{self, Item, Menu, MenuIcon};
use crate::settings::{self, Settings};
use crate::settings_nav::Sub;
use crate::settings_view::{button, toolbar_icon_of, toolbar_label};
use crate::t;
use crate::theme::{self, Palette};
use crate::toolbar_layout::{self as bar, GAP, Look, SEP};

/// One of the bar's two lists: the buttons at the left (and what was put past the gap), and the group at the far right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

fn list(s: &Settings, side: Side) -> Vec<String> {
    match side {
        Side::Left => bar::order(&s.toolbar_order, s.windows_file_explorer_theme),
        Side::Right => bar::right_order(&s.toolbar_right_order, s.windows_file_explorer_theme),
    }
}

fn put(s: &mut Settings, side: Side, order: Vec<String>) {
    match side {
        Side::Left => s.toolbar_order = order,
        Side::Right => s.toolbar_right_order = order,
    }
}

fn is_button(name: &str) -> bool {
    name != SEP && name != GAP
}

pub(crate) fn is_on(s: &Settings, key: &str) -> bool {
    if crate::settings_view::toolbar_optional(key) { s.toolbar_extra.iter().any(|k| k == key) } else { !s.toolbar_hidden.iter().any(|k| k == key) }
}

fn set_on(s: &mut Settings, key: &str, on: bool) {
    let optional = crate::settings_view::toolbar_optional(key);
    let list = if optional { &mut s.toolbar_extra } else { &mut s.toolbar_hidden };
    list.retain(|k| k != key);
    // (the optional ones are listed when on, the others when off)
    if on == optional {
        list.push(key.to_string());
    }
}

/// The order with the entry at `from` put where the one at `to` stands: after it when it came from before it, else before it.
fn dragged(mut order: Vec<String>, from: usize, to: usize) -> Vec<String> {
    if from < order.len() && to < order.len() && from != to {
        let name = order.remove(from);
        order.insert(to.min(order.len()), name);
    }
    order
}

/// Takes the entry off the bar: a button is hidden and keeps its place, a line is gone.
fn take_off(s: &mut Settings, side: Side, ix: usize) {
    let order = list(s, side);
    match order.get(ix).map(String::as_str) {
        Some(SEP) => put(s, side, bar::without(&order, ix)),
        Some(name) if is_button(name) => set_on(s, name, false),
        _ => {}
    }
}

/// A chip on its way.
#[derive(Clone)]
struct Dragged {
    side: Side,
    ix: usize,
    name: String,
    at: Point<Pixels>,
    p: Palette,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div().pl(self.at.x).pt(self.at.y).child(
            h_flex()
                .h(px(30.))
                .px(px(10.))
                .gap(px(6.))
                .items_center()
                .rounded(theme::RADIUS_SM)
                .bg(p.accent)
                .text_color(p.accent_text)
                .text_sm()
                .when(is_button(&self.name), |d| d.child(Icon::new(toolbar_icon_of(&self.name)).size(icon::SM).text_color(p.accent_text)))
                .child(word_of(&self.name)),
        )
    }
}

fn word_of(name: &str) -> SharedString {
    match name {
        SEP => t!("Ayırıcı").into(),
        GAP => t!("Sağ taraf").into(),
        key => toolbar_label(key).unwrap_or_default().into(),
    }
}

fn menu(side: Side, ix: usize, name: &str, looks: &[String]) -> Menu {
    let mut items = Vec::new();
    // (the right group's Filter and Preview are pictures only)
    if is_button(name) && (side == Side::Left || matches!(name, "sort" | "view")) {
        let now = bar::look_of(looks, name);
        for (look, word) in [(Look::Auto, t!("Otomatik")), (Look::Icon, t!("Simge")), (Look::Text, t!("Yazı")), (Look::Both, t!("Simge ve yazı"))] {
            let key = name.to_string();
            let run = move |_: &mut Window, cx: &mut App| settings::update(cx, |s| s.toolbar_look = bar::with_look(&s.toolbar_look, &key, look));
            items.push(Item::action(word, MenuIcon::None, run).checked(look == now));
        }
        items.push(Item::Separator);
    }
    for (word, picture, up) in [(t!("Öne taşı"), L::ArrowLeft, true), (t!("Arkaya taşı"), L::ArrowRight, false)] {
        items.push(Item::action(word, MenuIcon::Lucide(picture), move |_, cx| {
            settings::update(cx, |s| {
                let order = bar::moved(&list(s, side), ix, up);
                put(s, side, order);
            })
        }));
    }
    if name != GAP {
        items.push(Item::Separator);
        items.push(Item::action(t!("Kaldır"), MenuIcon::Lucide(L::X), move |_, cx| settings::update(cx, |s| take_off(s, side, ix))));
    }
    Menu { quick: Vec::new(), items }
}

/// The editor: what is on the bar, what else there is, and the two buttons for a line and the usual order.
pub(crate) fn editor(p: &Palette, s: &Settings) -> AnyElement {
    let pp = *p;
    let line = crate::settings_panes::line(p);
    let accent = p.accent;
    let on_bar = |side: Side| {
        list(s, side)
            .into_iter()
            .enumerate()
            .filter(|(_, name)| !is_button(name) || is_on(s, name))
            .map(|(ix, name)| {
                let looks = s.toolbar_look.clone();
                let title = word_of(&name);
                let base = if is_button(&name) {
                    crate::settings_try::chip(SharedString::from(format!("tb-chip-{name}")), &pp, Sub::AppearanceBars, title.clone(), title, Some(toolbar_icon_of(&name)), true)
                } else {
                    div()
                        .id(SharedString::from(format!("tb-chip-{side:?}-{ix}")))
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(7.))
                        .rounded(theme::RADIUS_SM)
                        .border_1()
                        .border_color(line)
                        .text_xs()
                        .text_color(pp.text_secondary)
                        .cursor_pointer()
                        .map(|d| if name == SEP { d.child(div().w(px(2.)).h(px(14.)).rounded_full().bg(pp.text_secondary)) } else { d.child(Icon::new(L::MoveHorizontal).size(icon::SM).text_color(pp.text_secondary)).child(title.clone()) })
                        .tooltip(move |_, cx| rf_ui::tooltip::text(title.clone(), cx))
                };
                let drag = Dragged { side, ix, name: name.clone(), at: Point::default(), p: pp };
                base.on_drag(drag, |d: &Dragged, at, _, cx| cx.new(|_| Dragged { at, ..d.clone() }))
                    .drag_over::<Dragged>(move |st, d: &Dragged, _, _| {
                        // (a line where it will go; the two groups keep their own buttons)
                        if d.side != side {
                            st
                        } else if d.ix < ix {
                            st.border_r_2().border_color(accent)
                        } else {
                            st.border_l_2().border_color(accent)
                        }
                    })
                    .on_drop(move |d: &Dragged, _, cx| {
                        cx.stop_propagation();
                        if d.side == side {
                            let (from, name) = (d.ix, d.name.clone());
                            settings::update(cx, |s| {
                                let order = dragged(list(s, side), from, ix);
                                put(s, side, order);
                                if is_button(&name) {
                                    set_on(s, &name, true);
                                }
                            });
                        }
                    })
                    .on_mouse_down(MouseButton::Right, {
                        let name = name.clone();
                        move |ev, window, cx| {
                            cx.stop_propagation();
                            fluent_menu::show(menu(side, ix, &name, &looks), ev.position, window, cx);
                        }
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        crate::settings_try::picked();
                        settings::update(cx, |s| take_off(s, side, ix));
                    })
                    .into_any_element()
            })
            .collect::<Vec<_>>()
    };
    let more: Vec<AnyElement> = [Side::Left, Side::Right]
        .into_iter()
        .flat_map(|side| list(s, side).into_iter().enumerate().map(move |(ix, name)| (side, ix, name)))
        .filter(|(_, _, name)| is_button(name) && !is_on(s, name))
        .map(|(side, ix, name)| {
            let title = word_of(&name);
            let key = name.clone();
            crate::settings_try::note(Sub::AppearanceBars, &title, crate::settings_try::turns_on(move |s| set_on(s, &key, true)), None);
            let drag = Dragged { side, ix, name: name.clone(), at: Point::default(), p: pp };
            crate::settings_try::chip(SharedString::from(format!("tb-chip-{name}")), &pp, Sub::AppearanceBars, title.clone(), title, Some(toolbar_icon_of(&name)), false)
                .on_drag(drag, |d: &Dragged, at, _, cx| cx.new(|_| Dragged { at, ..d.clone() }))
                .on_click(move |_: &ClickEvent, _, cx| {
                    crate::settings_try::picked();
                    settings::update(cx, |s| set_on(s, &name, true));
                })
                .into_any_element()
        })
        .collect();
    let caption = |text: &'static str| crate::settings_panes::group_name(p, text);
    let shelf = || h_flex().w_full().flex_wrap().gap(px(6.)).p(space::SM).rounded(theme::RADIUS_SM).border_1().border_color(line).min_h(px(48.));
    let row = v_flex()
        .w_full()
        .px(px(crate::settings_panes::INSET))
        .py(space::MD)
        .gap(space::SM)
        .child(crate::settings_panes::group_name(p, t!("Araç çubuğu düğmeleri")))
        .child(shelf().children(on_bar(Side::Left)))
        .child(caption(t!("En sağda")))
        .child(shelf().children(on_bar(Side::Right)))
        .when(!more.is_empty(), |d| d.child(caption(t!("Diğer düğmeler"))))
        .when(!more.is_empty(), |d| {
            d.child(
                shelf()
                    .border_dashed()
                    .children(more)
                    // (dropped here a button leaves the bar)
                    .drag_over::<Dragged>(move |st, _, _, _| st.border_color(accent))
                    .on_drop(|d: &Dragged, _, cx| {
                        let (side, ix) = (d.side, d.ix);
                        settings::update(cx, |s| take_off(s, side, ix));
                    }),
            )
        })
        .child(
            h_flex()
                .flex_wrap()
                .gap(space::SM)
                .child(button("tb-add-sep", p, t!("Ayırıcı ekle"), |_, cx| {
                    settings::update(cx, |s| {
                        // (at the end of the left buttons: past the gap it would stand at the right, out of sight of the click)
                        let mut order = list(s, Side::Left);
                        let at = order.iter().position(|n| n == GAP).unwrap_or(order.len());
                        order.insert(at, SEP.to_string());
                        s.toolbar_order = order;
                    })
                }))
                .child(button("tb-reset-order", p, t!("Varsayılan sıra"), |_, cx| {
                    settings::update(cx, |s| {
                        s.toolbar_order.clear();
                        s.toolbar_right_order.clear();
                    })
                })),
        );
    let title = t!("Araç çubuğu düğmeleri");
    crate::settings_groups::titled(title, crate::settings_view::found_mark(title, p, row).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_view::TOOLBAR_BUTTONS;

    #[test]
    fn a_dragged_button_lands_where_it_was_dropped() {
        let order = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(dragged(order("a b c d"), 0, 2), order("b c a d"));
        assert_eq!(dragged(order("a b c d"), 3, 1), order("a d b c"));
        assert_eq!(dragged(order("a b"), 1, 1), order("a b"));
        assert_eq!(dragged(order("a b"), 5, 0), order("a b"));
    }

    #[test]
    fn every_button_goes_off_and_on_again() {
        let mut s = Settings::default();
        for (key, ..) in TOOLBAR_BUTTONS {
            for on in [false, true, true, false] {
                set_on(&mut s, key, on);
                assert_eq!(is_on(&s, key), on, "{key}");
            }
        }
    }

    #[test]
    fn a_line_is_taken_away_and_a_button_keeps_its_place() {
        let mut s = Settings { toolbar_order: ["cut", "sep", "copy"].map(String::from).into(), ..Default::default() };
        let before = list(&s, Side::Left);
        let cut = before.iter().position(|n| n == "cut").unwrap();
        take_off(&mut s, Side::Left, cut);
        assert!(!is_on(&s, "cut"));
        assert_eq!(list(&s, Side::Left), before);
        let line = before.iter().position(|n| n == SEP).unwrap();
        take_off(&mut s, Side::Left, line);
        assert_eq!(list(&s, Side::Left).len(), before.len() - 1);
    }
}
