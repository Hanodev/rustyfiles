//! Choice cards and preset cards with small previews (notes/settings-redesign/design.md 4.7, step M27): for two to five exclusive
//! looks (Theme, Dock style, Taskbar layout, Dock position, Space opens, Glass) the choices are cards that show what they do,
//! drawn with plain elements (no pictures to ship or load). WHY: a list said "Three islands" and "One bar when a window is
//! maximised" in words only, and people asked which was which (faq-discord §1, the Dock style and the taskbar layout).
//!
//! A pick that changes settings of other homes too (a Glass preset changes up to five, the one-bar style turns on "Reserve room
//! for the Dock") says so under the cards for ten seconds, with an Undo.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px, rgb};
use rf_ui::tokens::{icon, radius};
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex, v_flex};

use crate::settings::{self, Settings};
use crate::t;
use crate::theme::Palette;

/// The card's size (design 4.7). Its name has room for three lines, the most "Start and search in the middle (like Windows 11)" needs: in 92 px one line of a name was cut at the bottom, and a longer
/// name ("Everything at the left (like Windows 10)") showed a few words and "..." (Discord, 2026-12-25).
/// The height is the least one: two lines need more than 112 px leave them, and more again with a larger text size or a taller font,
/// so the card grows with its name instead of cutting the second line (Discord, 2026-12-26).
/// The cards share the row between them: this is the least width of one, and with less room they go on more lines (the user,
/// 2026-12-26: at one width they left the right side of a wide page empty).
const CARD_MIN_W: f32 = 132.;
const CARD_MIN_H: f32 = 112.;
const CARD_GAP: f32 = 8.;
/// The same for a card with a drawing, and how many stand in a row at most.
const DRAWING_MIN_W: f32 = 104.;
const DRAWING_MIN_H: f32 = 78.;
const DRAWINGS_MAX: usize = 5;
/// What a card has around its preview at the left and the right: its padding and its border.
const CARD_PAD: f32 = 7.;
/// The size the previews are drawn for, a card of the least width; a larger one shows them larger, up to `PREVIEW_MAX_H`.
const PREVIEW_W: f32 = 116.;
const PREVIEW_H: f32 = 56.;
const PREVIEW_MAX_H: f32 = 96.;

thread_local! {
    /// The width the page gives a row of cards, written at each drawing of the page (`settings_view::render`). 0: not known yet.
    static ROOM: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
}

/// Notes the page's own width: the column with the settings, its margins, a pane's border and the room at both sides of a row's
/// name (`settings_view::line_room`) taken off.
pub(crate) fn set_page_width(column: f32) {
    ROOM.with(|r| r.set((column - 48. - 2. - 56.).max(0.)));
}

/// How many of `n` tiles of at least `min_w` stand side by side in `room`.
pub(crate) fn columns(room: f32, n: usize, min_w: f32) -> usize {
    if room <= 0. {
        return n.max(1);
    }
    (((room + CARD_GAP) / (min_w + CARD_GAP)) as usize).clamp(1, n.max(1))
}

/// [`columns`] for choice cards: no last line with a single card under a full one (four: two and two, not three and one).
fn card_columns(room: f32, n: usize) -> usize {
    let cols = columns(room, n, CARD_MIN_W);
    if cols > 2 && n % cols == 1 { cols - 1 } else { cols }
}

/// The room a row of tiles has on the page now, see [`set_page_width`].
pub(crate) fn room() -> f32 {
    ROOM.with(|r| r.get())
}

/// A preview's size in its card. The previews are written for `PREVIEW_W` x `PREVIEW_H`; `k` is how much larger this one is, and
/// what is at the left, in the middle or at the right stays there on a card that grew wider than its height did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct View {
    w: f32,
    h: f32,
    k: f32,
}

impl View {
    fn of(room: f32, cols: usize) -> View {
        let card = if room <= 0. { CARD_MIN_W } else { (room - CARD_GAP * (cols - 1) as f32) / cols as f32 };
        let w = (card - 2. * (CARD_PAD + 1.)).max(40.);
        let h = (w * PREVIEW_H / PREVIEW_W).clamp(PREVIEW_H.min(w * PREVIEW_H / PREVIEW_W), PREVIEW_MAX_H);
        View { w, h, k: h / PREVIEW_H }
    }

    fn at(self, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
        bar(x, y * self.k, w * self.k, h * self.k, color)
    }

    /// `x` counted from the left edge.
    fn left(self, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
        self.at(x * self.k, y, w, h, color)
    }

    /// `x` as it is in the narrow preview, kept as far from the middle.
    fn mid(self, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
        self.at(self.w / 2. + (x - PREVIEW_W / 2.) * self.k, y, w, h, color)
    }

    /// `x` as it is in the narrow preview, kept as far from the right edge.
    fn right(self, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
        self.at(self.w - (PREVIEW_W - x) * self.k, y, w, h, color)
    }

    /// From one edge to the other, `inset` away from both.
    fn wide(self, inset: f32, y: f32, h: f32, color: Hsla) -> AnyElement {
        let i = inset * self.k;
        bar(i, y * self.k, self.w - 2. * i, h * self.k, color)
    }
}

/// One card: its name, a tip that says more, its preview, whether it is the current choice, and what picking it does (`None`: a
/// card that only shows where things stand, the presets' "Custom").
pub(crate) struct Card {
    pub label: SharedString,
    pub tip: Option<SharedString>,
    pub preview: Preview,
    pub selected: bool,
    pub pick: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

/// Draws a card's preview at the size its card has.
pub(crate) type Preview = Box<dyn FnOnce(View) -> AnyElement>;

/// Cards side by side over the whole row, on more lines on a narrow pane. `enabled: false` draws them without a pick (a row dimmed by what it needs).
pub(crate) fn cards(id: &'static str, p: &Palette, all: Vec<Card>, enabled: bool) -> AnyElement {
    let cols = card_columns(room(), all.len());
    lay_out(id, p, all, enabled, cols, View::of(room(), cols), false)
}

/// Cards with a drawing in lines ([`Pen`]): smaller, and as wide with two choices as with five, so that they line up down the page.
fn drawings(id: &'static str, p: &Palette, all: Vec<Card>) -> AnyElement {
    let cols = drawing_columns(room(), all.len());
    let view = View::of(room(), cols);
    lay_out(id, p, all, true, cols, View { h: Pen::H, k: Pen::H / PREVIEW_H, ..view }, true)
}

fn drawing_columns(room: f32, n: usize) -> usize {
    let cols = columns(room, DRAWINGS_MAX, DRAWING_MIN_W);
    if cols > 2 && n > cols && n % cols == 1 { cols - 1 } else { cols }
}

fn lay_out(id: &'static str, p: &Palette, cards: Vec<Card>, enabled: bool, cols: usize, view: View, drawn: bool) -> AnyElement {
    let pp = *p;
    // (a grid: every card is as wide as the others, on the last line too, and as tall as the tallest of its line)
    div()
        .grid()
        .grid_cols(cols as u16)
        .gap(px(CARD_GAP))
        .pl(crate::settings_view::line_room())
        .pr(px(if crate::settings_panes::flat() { crate::settings_panes::INSET } else { 16. }))
        .pb_4()
        .children(cards.into_iter().enumerate().map(move |(i, c)| {
            let selected = c.selected;
            // (a long name, which three lines may cut in some language, is said whole in the tip when the card has none of its own)
            let tip = c.tip.clone().or_else(|| (c.label.chars().count() > 36).then(|| c.label.clone()));
            let label = c.label.clone();
            let sub = crate::settings_view::sub_now();
            v_flex()
                .id((id, i))
                .relative()
                .min_w_0()
                .min_h(px(if drawn { DRAWING_MIN_H } else { CARD_MIN_H }))
                .on_mouse_move(move |_, window, cx| crate::settings_try::over_choice(sub, id, i, window, cx))
                .p(px(CARD_PAD))
                .gap_1()
                .items_center()
                .rounded(radius::MEDIUM)
                .when(drawn, |d| d.bg(pp.hover))
                .when(selected, |d| d.border_2().border_color(pp.accent))
                .when(selected && !drawn, |d| d.bg(pp.accent.opacity(0.10)))
                .when(!selected, |d| d.border_1().border_color(pp.border))
                .child(div().w_full().h(px(view.h)).flex_shrink_0().child((c.preview)(view)))
                .child(div().w_full().flex_shrink_0().text_xs().text_center().line_clamp(3).text_ellipsis().child(label.clone()))
                .when(selected && !drawn, |d| d.child(check_badge(&pp)))
                .when_some(tip, |d, tip| d.tooltip(move |_, cx| rf_ui::tooltip::text(tip.clone(), cx)))
                .when_some(c.pick.filter(|_| enabled && !selected), |d, pick| {
                    d.cursor_pointer().hover(move |st| st.bg(pp.hover)).on_click(move |_, window, cx| pick(window, cx))
                })
                .into_any_element()
        }))
        .into_any_element()
}

/// The check in the corner of the chosen card.
fn check_badge(p: &Palette) -> AnyElement {
    div()
        .absolute()
        .top(px(4.))
        .right(px(4.))
        .size(px(16.))
        .rounded_full()
        .bg(p.accent)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(L::Check).size(px(11.)).text_color(p.accent_text))
        .into_any_element()
}

/// Cards for a choice over `T`: the current one marked, a pick written through `set` (as the list it replaces wrote it). `own` are
/// the row's fields: what else a pick changes is said under the cards, with an Undo ([`note_line`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pick_cards<T: Copy + PartialEq + 'static>(
    id: &'static str,
    p: &Palette,
    current: T,
    options: Vec<(T, String)>,
    preview: fn(&Palette, View, T) -> AnyElement,
    enabled: bool,
    own: Vec<&'static str>,
    set: impl Fn(&mut Settings, T) + Copy + 'static,
) -> AnyElement {
    let list = choices(id, p, current, options, preview, own, set);
    v_flex().w_full().child(cards(id, p, list, enabled)).children(note_line(p, id)).into_any_element()
}

/// [`pick_cards`] with drawings in lines.
pub(crate) fn pick_drawings<T: Copy + PartialEq + 'static>(
    id: &'static str,
    p: &Palette,
    current: T,
    options: Vec<(T, String)>,
    drawing: fn(&Palette, View, T) -> AnyElement,
    own: Vec<&'static str>,
    set: impl Fn(&mut Settings, T) + Copy + 'static,
) -> AnyElement {
    let list = choices(id, p, current, options, drawing, own, set);
    v_flex().w_full().child(drawings(id, p, list)).children(note_line(p, id)).into_any_element()
}

fn choices<T: Copy + PartialEq + 'static>(
    id: &'static str,
    p: &Palette,
    current: T,
    options: Vec<(T, String)>,
    preview: fn(&Palette, View, T) -> AnyElement,
    own: Vec<&'static str>,
    set: impl Fn(&mut Settings, T) + Copy + 'static,
) -> Vec<Card> {
    let own: Rc<[&'static str]> = own.into();
    let pp = *p;
    options
        .into_iter()
        .map(|(v, label)| {
            let own = own.clone();
            Card {
                label: label.into(),
                tip: None,
                preview: Box::new(move |view| preview(&pp, view, v)),
                selected: v == current,
                pick: Some(Rc::new(move |window: &mut Window, cx: &mut App| {
                    crate::settings_try::picked();
                    let before = cx.global::<Settings>().clone();
                    settings::update(cx, |s| set(s, v));
                    note_pick(id, before, &own, window, cx);
                })),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- previews

/// A rounded box of the preview's size.
fn frame(bg: impl Into<Hsla>, border: Hsla) -> gpui::Div {
    div().relative().size_full().rounded(radius::SMALL).overflow_hidden().bg(bg.into()).border_1().border_color(border)
}

/// A bar of the given width and height, placed absolutely.
fn bar(left: f32, top: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
    div().absolute().left(px(left)).top(px(top)).w(px(w)).h(px(h)).rounded(px(2.)).bg(color).into_any_element()
}

/// The screen behind the Dock's previews: the theme's own background, a window in it.
fn screen(p: &Palette) -> gpui::Div {
    frame(p.hover, p.border)
}

/// Theme: a window in each look; "Same as Windows" half light, half dark.
pub(crate) fn theme_preview(p: &Palette, v: View, theme: crate::settings::ThemePref) -> AnyElement {
    use crate::settings::ThemePref;
    let light: Hsla = rgb(0xF3F3F3).into();
    let dark: Hsla = rgb(0x202020).into();
    let black: Hsla = rgb(0x000000).into();
    let window = |bg: Hsla, text: Hsla| {
        div()
            .relative()
            .flex_1()
            .h_full()
            .bg(bg)
            .child(v.left(6., 6., 30., 4., text))
            .child(v.left(6., 16., 44., 3., text.opacity(0.6)))
            .child(v.left(6., 24., 36., 3., text.opacity(0.6)))
            .child(div().absolute().right(px(6. * v.k)).bottom(px(6. * v.k)).size(px(6. * v.k)).rounded_full().bg(p.accent))
    };
    let white: Hsla = rgb(0xFFFFFF).into();
    let ink: Hsla = rgb(0x1A1A1A).into();
    let body = match theme {
        ThemePref::System => h_flex().size_full().child(window(light, ink)).child(window(dark, white)),
        ThemePref::Light => h_flex().size_full().child(window(light, ink)),
        ThemePref::Dark => h_flex().size_full().child(window(dark, white)),
        ThemePref::Black => h_flex().size_full().child(window(black, white)),
    };
    frame(light, p.border).child(body).into_any_element()
}

/// A drawing of the window in lines, 96 by 46, in the middle of its card.
struct Pen {
    left: f32,
    k: f32,
    ink: Hsla,
    accent: Hsla,
    all: Vec<AnyElement>,
}

impl Pen {
    const W: f32 = 96.;
    const H: f32 = 46.;
    const LINE: f32 = 1.5;

    fn new(p: &Palette, v: View) -> Pen {
        let k = (v.w / Self::W).min(v.h / Self::H);
        Pen { left: (v.w - Self::W * k) / 2., k, ink: p.text, accent: p.accent, all: Vec::new() }
    }

    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> gpui::Div {
        div().absolute().left(px(self.left + x * self.k)).top(px(y * self.k)).w(px(w * self.k)).h(px(h * self.k))
    }

    fn outline(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        let one = self.at(x, y, w, h).rounded(px(4.)).border(px(Self::LINE)).border_color(self.ink);
        self.all.push(one.into_any_element());
        self
    }

    fn fill(mut self, x: f32, y: f32, w: f32, h: f32, round: f32, color: Hsla) -> Self {
        let one = self.at(x, y, w, h).rounded(px(round)).bg(color);
        self.all.push(one.into_any_element());
        self
    }

    fn across(mut self, x: f32, y: f32, len: f32) -> Self {
        let one = self.at(x, y, len, 0.).h(px(Self::LINE)).bg(self.ink);
        self.all.push(one.into_any_element());
        self
    }

    fn down(mut self, x: f32, y: f32, len: f32, thick: f32) -> Self {
        let one = self.at(x, y, 0., len).w(px(thick)).bg(self.ink);
        self.all.push(one.into_any_element());
        self
    }

    fn done(self) -> AnyElement {
        div().relative().size_full().children(self.all).into_any_element()
    }
}

/// The tabs over the window or in a column at its side.
pub(crate) fn tabs_place_drawing(p: &Palette, v: View, at_the_side: bool) -> AnyElement {
    let pen = Pen::new(p, v);
    let accent = pen.accent;
    if at_the_side {
        pen.fill(9., 5., 24., 11., 2., accent).outline(8., 4., 80., 38.).down(34., 4., 38., 1.5).across(8., 16., 26.).across(8., 28., 26.).done()
    } else {
        pen.fill(9., 5., 24., 10., 2., accent).outline(8., 4., 80., 38.).across(8., 15., 80.).down(34., 4., 11., 1.5).down(60., 4., 11., 1.5).done()
    }
}

/// Inactive tabs: the open tab and two others with what sets them apart.
pub(crate) fn tab_style_drawing(p: &Palette, v: View, style: crate::settings::InactiveTabStyle) -> AnyElement {
    use crate::settings::InactiveTabStyle as Style;
    let mut pen = Pen::new(p, v);
    let accent = pen.accent;
    pen = pen.fill(10., 12., 23., 23., 3., accent);
    for x in [38., 66.] {
        pen = match style {
            Style::Off => pen.across(x + 4., 23., 14.),
            Style::Dividers => pen.across(x + 4., 23., 14.).down(x + 25., 14., 18., 1.),
            Style::ThickDividers => pen.across(x + 4., 23., 14.).down(x + 24., 14., 18., 4.),
            Style::Outlines => pen.outline(x, 12., 23., 23.),
            Style::Pills => pen.fill(x, 15., 23., 14., 7., p.text_secondary.opacity(0.3)).across(x + 6., 22., 11.),
        };
    }
    pen.across(4., 34., 88.).done()
}

/// Two panes, side by side or one over the other.
pub(crate) fn panes_drawing(p: &Palette, v: View, side_by_side: bool) -> AnyElement {
    let pen = Pen::new(p, v).outline(8., 4., 80., 38.);
    if side_by_side {
        pen.down(48., 4., 38., 1.5).across(16., 13., 22.).across(16., 21., 16.).across(16., 29., 20.).across(56., 13., 22.).across(56., 21., 14.).across(56., 29., 20.).done()
    } else {
        pen.across(8., 23., 80.).across(16., 11., 40.).across(16., 17., 26.).across(16., 30., 44.).across(16., 36., 24.).done()
    }
}

/// Grid lines, in the accent colour, over a list.
pub(crate) fn grid_lines_drawing(p: &Palette, v: View, lines: crate::settings::GridLines) -> AnyElement {
    use crate::settings::GridLines as Lines;
    let mut pen = Pen::new(p, v);
    let (accent, thin) = (pen.accent, Pen::LINE / pen.k);
    if matches!(lines, Lines::Horizontal | Lines::Both) {
        pen = pen.fill(9., 16., 78., thin, 0., accent).fill(9., 28.5, 78., thin, 0., accent);
    }
    if matches!(lines, Lines::Vertical | Lines::Both) {
        pen = pen.fill(43., 5., thin, 36., 0., accent).fill(66., 5., thin, 36., 0., accent);
    }
    pen = pen.outline(8., 4., 80., 38.);
    for (y, name) in [(10., 20.), (22., 14.), (34., 18.)] {
        pen = pen.across(15., y, name).across(49., y, 10.).across(72., y, 8.);
    }
    pen.done()
}

/// Dock style, as `dock_page::style_of` numbers it: three islands, one bar while a window is maximised, always one bar, one island.
pub(crate) fn dock_style_preview(p: &Palette, v: View, style: u8) -> AnyElement {
    let island = p.text_secondary.opacity(0.55);
    let mut s = screen(p);
    if style == 3 {
        return s.child(v.mid(16., 44., PREVIEW_W - 32., 8., island)).into_any_element();
    }
    if style == 1 {
        // a maximised window above the bar
        s = s.child(v.wide(0., 0., 40., p.selection));
    }
    if style >= 1 {
        s = s.child(v.wide(2., 43., 10., p.text_secondary.opacity(0.30)));
    }
    s.child(v.left(8., 44., 22., 8., island)).child(v.mid(38., 44., 40., 8., island)).child(v.right(86., 44., 22., 8., island)).into_any_element()
}

/// Taskbar layout, as `dock_page::taskbar_layout_of` numbers it: Start at the left and the apps in the middle, both in the middle,
/// everything at the left.
pub(crate) fn taskbar_preview(p: &Palette, v: View, layout: u8) -> AnyElement {
    let start = p.accent;
    let app = p.text_secondary.opacity(0.7);
    let (start_x, apps_x) = match layout {
        1 => (36., 46.),
        2 => (6., 16.),
        _ => (6., 42.),
    };
    let start = if layout == 1 { v.mid(start_x, 44., 8., 8., start) } else { v.left(start_x, 44., 8., 8., start) };
    let mut s = screen(p).child(v.wide(2., 42., 12., p.text_secondary.opacity(0.25))).child(start);
    for i in 0..4 {
        let x = apps_x + i as f32 * 10.;
        s = s.child(if layout == 2 { v.left(x, 44., 8., 8., app) } else { v.mid(x, 44., 8., 8., app) });
    }
    s.into_any_element()
}

/// Dock position: at the bottom, the top, the left or the right edge (0..3 as the position entry numbers them).
pub(crate) fn position_preview(p: &Palette, v: View, at: u8) -> AnyElement {
    let dock = p.text_secondary.opacity(0.55);
    let bar = match at {
        1 => v.mid(20., 8., 74., 8., dock),
        2 => v.left(6., 10., 8., 42., dock),
        3 => v.right(PREVIEW_W - 14., 10., 8., 42., dock),
        _ => v.mid(20., 44., 74., 8., dock),
    };
    screen(p).child(bar).into_any_element()
}

/// A preview that is the choice's icon (Space opens: three programs, nothing to draw of them).
pub(crate) fn icon_preview(p: &Palette, ic: L) -> AnyElement {
    frame(p.hover, p.border).flex().items_center().justify_center().child(Icon::new(ic).size(icon::LG).text_color(p.text_secondary)).into_any_element()
}

/// Glass preset: the window and the Dock, see-through (stripes behind show), Mica (tinted), or solid.
pub(crate) fn glass_preview(p: &Palette, v: View, preset: Option<crate::glass_preset::Preset>) -> AnyElement {
    use crate::glass_preset::Preset;
    // (what is behind: stripes, two behind the window and one behind the Dock, which a see-through surface lets through)
    let mut s = frame(p.accent.opacity(0.25), p.border).child(v.wide(0., 14., 6., p.accent.opacity(0.6))).child(v.wide(0., 27., 6., p.text.opacity(0.35))).child(v.wide(0., 45., 6., p.accent.opacity(0.6)));
    let (window_glass, dock_glass) = match preset {
        Some(Preset::Everywhere) => (true, true),
        Some(Preset::DockOnly) => (false, true),
        Some(Preset::None) => (false, false),
        None => (true, false),
    };
    let solid = p.window_bg.alpha(1.);
    s = s.child(v.left(8., 4., 70., 36., if window_glass { p.hover.opacity(0.45) } else { solid }));
    s = s.child(v.mid(28., 44., 60., 8., if dock_glass { p.hover.opacity(0.45) } else { solid }));
    s.into_any_element()
}

// ---------------------------------------------------------------- what else a pick changed

struct Note {
    id: &'static str,
    before: Settings,
    fields: Vec<&'static str>,
    at: Instant,
}

thread_local! {
    /// The last pick that changed settings of other homes too, shown under its cards for [`NOTE_FOR`].
    static NOTE: RefCell<Option<Note>> = const { RefCell::new(None) };
}

const NOTE_FOR: Duration = Duration::from_secs(10);

/// The placed fields that differ between two settings, but `own` (the row's own fields).
fn changed_besides(before: &Settings, after: &Settings, own: &[&str]) -> Vec<&'static str> {
    let (a, b) = (toml::Table::try_from(before).unwrap_or_default(), toml::Table::try_from(after).unwrap_or_default());
    crate::settings_spec::PLACEMENT
        .iter()
        .map(|pl| pl.field)
        .filter(|f| !own.contains(f) && a.get(*f) != b.get(*f) && !crate::settings_reset::KEEP_PRIVATE.contains(f))
        .collect()
}

/// After a pick of the cards `id`: remembers what else it changed (nothing: no line), and redraws when the line's time is up.
pub(crate) fn note_pick(id: &'static str, before: Settings, own: &[&str], window: &mut Window, cx: &mut App) {
    let fields = changed_besides(&before, cx.global::<Settings>(), own);
    if fields.is_empty() {
        NOTE.with(|n| *n.borrow_mut() = None);
        return;
    }
    NOTE.with(|n| *n.borrow_mut() = Some(Note { id, before, fields, at: Instant::now() }));
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(NOTE_FOR).await;
            let _ = cx.update(|window, _| window.refresh());
        })
        .detach();
}

/// The words of the line: the changed settings by their titles (three at most, then "…").
fn note_text(fields: &[&'static str]) -> String {
    let mut names: Vec<String> = fields.iter().filter_map(|f| crate::settings_view::row_of_id(f).and_then(|r| r.1)).collect();
    names.dedup();
    let more = names.len() > 3;
    names.truncate(3);
    let mut list = names.join(", ");
    if more {
        list.push_str(", …");
    }
    if fields.len() == 1 {
        t!("Bununla şu da değişti: {list}").replace("{list}", &list)
    } else {
        t!("Bununla {n} ayar değişti: {list}").replace("{n}", &fields.len().to_string()).replace("{list}", &list)
    }
}

/// The line under the cards `id` while its time lasts: what else the pick changed, and an Undo that puts those settings back.
pub(crate) fn note_line(p: &Palette, id: &'static str) -> Option<AnyElement> {
    let text = NOTE.with(|n| n.borrow().as_ref().filter(|n| n.id == id && n.at.elapsed() < NOTE_FOR).map(|n| note_text(&n.fields)))?;
    Some(
        h_flex()
            .pl(crate::settings_view::line_room())
            .pr_4()
            .pb_3()
            .gap_3()
            .items_center()
            .child(div().flex_1().min_w_0().text_xs().text_color(p.text_secondary).whitespace_normal().child(text))
            .child(crate::settings_view::button(("note-undo", 0usize), p, t!("Geri al"), |window, cx| {
                undo_note(cx);
                window.refresh();
            }))
            .into_any_element(),
    )
}

/// Puts back the settings the last pick changed besides its own row (its own row is the user's to pick again).
///
/// Only settings: the Glass preset "Everywhere" also clears the flag that says the graphics card could not draw HyperGlass
/// (`set_glass_no_device(false)`, so the glass is tried once more), and this leaves it cleared. That flag is no setting but what
/// the last try found; it is set again by the next try that fails (`glass.rs`), and an Undo that takes HyperGlass away again does
/// not need it.
fn undo_note(cx: &mut App) {
    let Some(note) = NOTE.with(|n| n.borrow_mut().take()) else { return };
    let before = toml::Table::try_from(&note.before).unwrap_or_default();
    let mut now = toml::Table::try_from(cx.global::<Settings>()).unwrap_or_default();
    for f in &note.fields {
        match before.get(*f) {
            Some(v) => {
                now.insert(f.to_string(), v.clone());
            }
            None => {
                now.remove(*f);
            }
        }
    }
    if let Ok(back) = Settings::parse_lenient_pub(&toml::to_string(&now).unwrap_or_default()) {
        settings::update(cx, move |s| *s = back);
    }
}

#[cfg(test)]
mod tests {
    use super::{View, card_columns, changed_besides, columns, note_text};
    use crate::settings::Settings;

    /// The cards fill the row: side by side where they fit, on even lines where they don't, each at least 132 px wide.
    #[test]
    fn cards_share_the_row() {
        assert_eq!(card_columns(898., 4), 4);
        assert_eq!(card_columns(552., 4), 4);
        // three would fit: two and two instead of three and one
        assert_eq!(card_columns(551., 4), 2);
        assert_eq!(card_columns(450., 3), 3);
        assert_eq!(card_columns(400., 5), 2);
        assert_eq!(card_columns(100., 4), 1);
        assert_eq!(columns(898., 12, 96.), 8);
        // the narrowest card shows the previews as they are written; a wide one larger, but no taller than a card should be
        assert_eq!(View::of(552., 4), View { w: 116., h: 56., k: 1. });
        let wide = View::of(898., 3);
        assert!(wide.w > 270. && wide.h == 96., "{wide:?}");
        // the page not measured yet
        assert_eq!((card_columns(0., 4), View::of(0., 4).k), (4, 1.));
    }

    /// The line names what else a pick changed and leaves out the row's own fields.
    #[test]
    fn a_pick_says_what_else_it_changed() {
        let d = Settings::default();
        let mut s = d.clone();
        s.dock_backdrop_always = true;
        s.dock_reserve = !d.dock_reserve;
        assert_eq!(changed_besides(&d, &s, &["dock_backdrop_always", "dock_maximized_backdrop"]), ["dock_reserve"]);
        crate::dock_page::while_turkish(|| {
            assert!(note_text(&["dock_reserve"]).contains("Dock için ekranda yer ayır"), "{}", note_text(&["dock_reserve"]));
        });
        assert!(changed_besides(&d, &d, &[]).is_empty());
    }
}
