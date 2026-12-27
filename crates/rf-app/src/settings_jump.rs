//! The buttons over a page's list, one per section: a click scrolls the list there, and the one of the section in view is lit.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

use gpui::{AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, point, px};
use rf_ui::tokens::{icon, space};
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex};

use crate::settings_nav::Sub;
use crate::theme::Palette;

/// A section of the page shown.
#[derive(Clone)]
pub(crate) struct Section {
    pub key: &'static str,
    pub name: SharedString,
    pub icon: L,
    pub sub: Sub,
    /// It folds: a click opens it too.
    pub folds: bool,
}

thread_local! {
    /// How far down the list each section begins, as painted last.
    static TOPS: RefCell<HashMap<&'static str, Pixels>> = RefCell::new(HashMap::new());
    /// The section a button led to, and where the list stood then: it stays lit until the list is scrolled on, though a short last
    /// section never reaches the top.
    static LED: Cell<Option<(&'static str, Pixels)>> = const { Cell::new(None) };
    /// Which glide is running: a later one, or a turn of the wheel, ends it.
    static GLIDE: Cell<u64> = const { Cell::new(0) };
}

/// The room left over a section that was jumped to.
const ROOM: Pixels = px(4.);
const GLIDE_STEPS: u32 = 14;

pub(crate) fn forget() {
    LED.with(|l| l.set(None));
    GLIDE.with(|g| g.set(g.get() + 1));
    TOPS.with(|t| t.borrow_mut().clear());
}

/// Notes where the section begins that this stands in.
pub(crate) fn mark(key: &'static str, scroll: &ScrollHandle) -> impl IntoElement {
    let scroll = scroll.clone();
    canvas(
        move |b, window, _| {
            let top = b.top() - scroll.bounds().top() - scroll.offset().y;
            let old = TOPS.with(|t| t.borrow_mut().insert(key, top));
            // (the buttons were drawn before the list was laid out: once more when that moved a section)
            if old.is_none_or(|o| (o - top).abs() > px(1.)) {
                window.refresh();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The section in view: the last one that begins above the list's top edge (or a little under it).
fn in_view(tops: &[(&'static str, Pixels)], scrolled: Pixels) -> Option<&'static str> {
    tops.iter().filter(|(_, top)| *top <= scrolled + px(48.)).max_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1))).or(tops.iter().min_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1)))).map(|t| t.0)
}

pub(crate) fn active(all: &[Section], scroll: &ScrollHandle) -> Option<&'static str> {
    let y = scroll.offset().y;
    if let Some((key, _)) = LED.with(|l| l.get()).filter(|(key, at)| (*at - y).abs() < px(1.) && all.iter().any(|s| s.key == *key)) {
        return Some(key);
    }
    let tops: Vec<_> = TOPS.with(|t| all.iter().filter_map(|s| t.borrow().get(s.key).map(|top| (s.key, *top))).collect());
    in_view(&tops, -y).or(all.first().map(|s| s.key))
}

/// Scrolls the list to a section; at once when animations are off.
fn go(key: &'static str, scroll: &ScrollHandle, window: &mut Window, cx: &mut App) {
    let Some(top) = TOPS.with(|t| t.borrow().get(key).copied()) else { return };
    let from = scroll.offset();
    let to = -(top - ROOM).max(px(0.)).min(scroll.max_offset().y.abs());
    LED.with(|l| l.set(Some((key, to))));
    let run = GLIDE.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    if !crate::settings::animations() || (to - from.y).abs() < px(2.) {
        scroll.set_offset(point(from.x, to));
        window.refresh();
        return;
    }
    let scroll = scroll.clone();
    window
        .spawn(cx, async move |cx| {
            let mut last = from.y;
            for i in 1..=GLIDE_STEPS {
                cx.background_executor().timer(Duration::from_millis(15)).await;
                // (the wheel was turned meanwhile: the list is the person's again)
                if GLIDE.with(|g| g.get()) != run || (scroll.offset().y - last).abs() > px(1.) {
                    return;
                }
                let t = 1. - (1. - i as f32 / GLIDE_STEPS as f32).powi(3);
                last = from.y + (to - from.y) * t;
                scroll.set_offset(point(from.x, last));
                if cx.update(|window, _| window.refresh()).is_err() {
                    return;
                }
            }
        })
        .detach();
}

/// The row of buttons.
pub(crate) fn bar(p: &Palette, all: &[Section], scroll: &ScrollHandle) -> AnyElement {
    let now = active(all, scroll);
    let pp = *p;
    h_flex()
        .w_full()
        .flex_wrap()
        .gap(space::XS)
        .children(all.iter().cloned().map(|s| {
            let on = now == Some(s.key);
            let scroll = scroll.clone();
            h_flex()
                .id(SharedString::from(format!("jump-{}", s.key)))
                .role(Role::Button)
                .aria_label(s.name.clone())
                .h(px(30.))
                .px(px(10.))
                .gap(px(6.))
                .items_center()
                .rounded_full()
                .text_sm()
                .whitespace_nowrap()
                .cursor_pointer()
                .tab_index(0)
                .when(on, |d| d.bg(pp.accent.opacity(0.16)))
                .when(!on, |d| d.text_color(pp.text_secondary).hover(|st| st.bg(pp.hover)))
                .child(Icon::new(s.icon).size(icon::SM).text_color(if on { crate::settings_panes::accent_on(p) } else { pp.text_secondary }))
                .child(s.name.clone())
                .on_click(move |_, window, cx| {
                    if s.folds {
                        crate::settings_view::unfold_and_aim(s.sub);
                        window.refresh();
                    } else {
                        go(s.key, &scroll, window, cx);
                    }
                })
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lit_button_is_the_section_at_the_top() {
        let tops = [("a", px(0.)), ("b", px(400.)), ("c", px(900.))];
        assert_eq!(in_view(&tops, px(0.)), Some("a"));
        assert_eq!(in_view(&tops, px(340.)), Some("a"));
        assert_eq!(in_view(&tops, px(396.)), Some("b"));
        assert_eq!(in_view(&tops, px(5000.)), Some("c"));
        assert_eq!(in_view(&[], px(0.)), None);
    }
}
