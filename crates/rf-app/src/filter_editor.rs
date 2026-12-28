//! The small panel under a rule of the "Filter by" strip: how it compares, and the field, days, types or tags it compares with.
//! Everything counts at once; the list behind it changes while one types.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use rf_core::Entry;
use rf_ui::input::{InputEvent, InputState};
use rf_ui::tokens::icon;
use rf_ui::{Icon, IconName as L, h_flex, v_flex};

use super::filter_rules::{Clock, Field, Op, Period, Rule, SIZE_UNITS, time_units};
use super::{FileType, toggle};
use crate::t;
use crate::theme::{self, Palette};
use crate::workspace::Workspace;

const WIDTH: f32 = 300.;
/// Extensions offered: those most files of the folder have.
const EXTS_SHOWN: usize = 30;
/// A list of chips taller than this scrolls.
const CHIPS_HIGH: f32 = 160.;
/// A click on a second rule closes the panel of the first, and the flyout takes a click on the same key for that closing alone.
const KEYS: [&str; 6] = ["filter-rule-0", "filter-rule-1", "filter-rule-2", "filter-rule-3", "filter-rule-4", "filter-rule-5"];

type Me = WeakEntity<Workspace>;

struct Fields {
    text: Entity<InputState>,
    until: Entity<InputState>,
    _subs: Vec<Subscription>,
}

#[derive(Clone)]
struct Editor {
    me: Me,
    id: u64,
    fields: Rc<RefCell<Option<Fields>>>,
    ops_open: Rc<Cell<bool>>,
}

/// Opens the panel of rule `id` with its corner at `pos`. (Not from within an update of the workspace: the first frame reads it.)
pub(super) fn open(me: Me, id: u64, pos: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let editor = Editor { me, id, fields: Rc::default(), ops_open: Rc::default() };
    let body: crate::flyout::Body = Rc::new(move |p, window, cx| editor.render(p, window, cx));
    crate::flyout::toggle(KEYS[id as usize % KEYS.len()], pos, WIDTH, body, false, window, cx);
}

/// The extensions of these files, those of the most files first; the ones already chosen are always among them.
fn extensions_of(entries: &[Entry], chosen: &std::collections::BTreeSet<String>) -> Vec<String> {
    let mut files: HashMap<&str, usize> = HashMap::new();
    for e in entries.iter().filter(|e| !e.is_dir() && !e.ext.is_empty()) {
        *files.entry(&*e.ext).or_default() += 1;
    }
    let mut found: Vec<(&str, usize)> = files.into_iter().collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut out: Vec<String> = found.into_iter().take(EXTS_SHOWN).map(|(ext, _)| ext.to_string()).collect();
    out.extend(chosen.iter().filter(|ext| !out.contains(ext)).cloned().collect::<Vec<_>>());
    out
}

fn placeholder(rule: &Rule) -> String {
    match (rule.field, rule.op) {
        (Field::Name, Op::Matches) => r"_v\d+".into(),
        (Field::Name, _) => t!("kelime; başka kelime").into(),
        (Field::Type, _) => "wav, mp3".into(),
        (_, Op::Last) => "7".into(),
        (Field::Size, _) => "10".into(),
        _ => rf_core::format::local_date(&chrono::Local::now()),
    }
}

impl Editor {
    fn change(&self, f: impl FnOnce(&mut Rule), cx: &mut App) {
        let id = self.id;
        let _ = self.me.update(cx, |ws, cx| ws.change_rule(id, f, cx));
    }

    /// What a click on a control does to the rule; the panel is drawn again with it.
    fn act(&self, f: impl Fn(&mut Rule) + 'static) -> impl Fn(&mut Window, &mut App) + 'static {
        let editor = self.clone();
        move |window, cx| {
            editor.change(&f, cx);
            window.refresh();
        }
    }

    fn make_fields(&self, rule: &Rule, window: &mut Window, cx: &mut App) {
        let make = |text: &str, window: &mut Window, cx: &mut App| {
            let (text, hint) = (text.to_string(), placeholder(rule));
            cx.new(|cx| {
                let mut input = InputState::new(window, cx).placeholder(hint).default_value(text);
                // (a menu is a window of its own, and the panel closes when it is no longer the front one)
                input.set_context_menu_enabled(false);
                input
            })
        };
        let (text, until) = (make(&rule.text, window, cx), make(&rule.until, window, cx));
        let panel = window.window_handle();
        let subs = [(&text, false), (&until, true)].map(|(input, is_until)| {
            let editor = self.clone();
            cx.subscribe(input, move |input, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let typed = input.read(cx).value().to_string();
                    editor.change(
                        |rule| {
                            rule.periods.clear();
                            if is_until { rule.until = typed } else { rule.text = typed }
                        },
                        cx,
                    );
                    cx.defer(move |cx| {
                        let _ = panel.update(cx, |_, window, _| window.refresh());
                    });
                }
                InputEvent::PressEnter { .. } => cx.defer(crate::flyout::close),
                _ => {}
            })
        });
        if rule.has_text() {
            let text = text.clone();
            window.defer(cx, move |window, cx| focus_end(&text, window, cx));
        }
        *self.fields.borrow_mut() = Some(Fields { text, until, _subs: subs.into() });
    }

    /// Puts the rule's texts into the fields after something else than typing changed them.
    fn refill(&self, focus: bool, window: &mut Window, cx: &mut App) {
        let rule = self.me.upgrade().and_then(|ws| ws.read(cx).rule(self.id, cx));
        let fields = self.fields.borrow();
        let (Some(rule), Some(fields)) = (rule, fields.as_ref()) else { return };
        for (input, text) in [(&fields.text, &rule.text), (&fields.until, &rule.until)] {
            input.update(cx, |input, cx| {
                input.set_placeholder(placeholder(&rule), window, cx);
                if input.value().as_ref() != text.as_str() {
                    input.set_value(text.clone(), window, cx);
                }
            });
        }
        if focus && rule.has_text() {
            focus_end(&fields.text, window, cx);
        }
        window.refresh();
    }

    fn render(&self, p: &Palette, window: &mut Window, cx: &mut App) -> AnyElement {
        let Some(ws) = self.me.upgrade() else { return div().into_any_element() };
        let Some(rule) = ws.read(cx).rule(self.id, cx) else {
            // (the filter was removed from its chip)
            cx.defer(crate::flyout::close);
            return div().into_any_element();
        };
        if self.fields.borrow().is_none() {
            self.make_fields(&rule, window, cx);
        }
        let body = v_flex().w_full().p_3().gap_2().on_key_down(|ev: &KeyDownEvent, window, cx| {
            if ev.keystroke.key == "tab" {
                cx.stop_propagation();
                if ev.keystroke.modifiers.shift { window.focus_prev(cx) } else { window.focus_next(cx) }
            }
        });
        if rule.field == Field::Kind {
            return body.child(self.op_rows(&rule, p)).into_any_element();
        }
        let body = body.when(rule.field.is_date(), |d| d.child(self.periods(&rule, p)).child(div().h(px(1.)).bg(p.divider)));
        let body = body.child(self.op_button(&rule, p)).when(self.ops_open.get(), |d| d.child(self.op_rows(&rule, p)));
        let body = match rule.field {
            Field::Type => {
                let exts = extensions_of(&ws.read(cx).active_tab().read(cx).entries, &rule.exts);
                body.child(self.text_row(&rule, p)).child(self.types(&rule, p)).when(!exts.is_empty(), |d| d.child(self.exts(&rule, &exts, p)))
            }
            Field::Tags if matches!(rule.op, Op::Empty | Op::Filled) => body,
            Field::Tags => body.child(self.tags(&rule, p, cx)),
            _ => body.child(self.text_row(&rule, p)),
        };
        let unread = !rule.text.trim().is_empty() && !rule.works(&Clock::read()) && !(rule.op == Op::Between && rule.until.trim().is_empty());
        body.when(unread, |d| d.children(self.example(&rule, p))).into_any_element()
    }

    /// What can be typed, once something was typed that cannot be read.
    fn example(&self, rule: &Rule, p: &Palette) -> Option<Div> {
        let today = chrono::Local::now();
        let text = match rule.field {
            Field::Name => t!("Bu ifade tamamlanmamış").to_string(),
            Field::Size => format!("{} 10, 1.5 GB, 500 KB", t!("Örneğin")),
            _ if rule.op == Op::Last => format!("{} 7", t!("Örneğin")),
            _ if rule.field.is_date() => format!("{} {}, {}, {}", t!("Örneğin"), rf_core::format::local_date(&today), today.format("%m/%Y"), today.format("%Y")),
            _ => return None,
        };
        Some(div().text_xs().text_color(p.text_secondary).child(text))
    }

    fn op_button(&self, rule: &Rule, p: &Palette) -> Stateful<Div> {
        let open = self.ops_open.clone();
        let name = rule.op.label(rule.field);
        let hover = p.hover;
        h_flex()
            .id("rule-op")
            .role(Role::Button)
            .aria_label(name)
            .tab_index(0)
            .h(px(30.))
            .px_2()
            .items_center()
            .rounded(theme::RADIUS_SM)
            .text_sm()
            .hover(move |d| d.bg(hover))
            .child(div().flex_1().child(name))
            .child(Icon::new(if self.ops_open.get() { L::ChevronUp } else { L::ChevronDown }).size(icon::SM).text_color(p.text_secondary))
            .on_click(move |_, window, _| {
                open.set(!open.get());
                window.refresh();
            })
    }

    fn op_rows(&self, rule: &Rule, p: &Palette) -> Div {
        let field = rule.field;
        let rows = field.ops().iter().enumerate().map(|(i, &op)| {
            let editor = self.clone();
            let on = rule.op == op;
            let hover = p.hover;
            h_flex()
                .id(("rule-op-row", i))
                .role(Role::Button)
                .aria_label(op.label(field))
                .tab_index(0)
                .h(px(28.))
                .px_2()
                .gap_2()
                .items_center()
                .rounded(theme::RADIUS_SM)
                .text_sm()
                .hover(move |d| d.bg(hover))
                .child(div().w(px(16.)).when(on, |d| d.child(Icon::new(L::Check).size(icon::SM).text_color(p.accent))))
                .child(op.label(field))
                .on_click(move |_, window, cx| {
                    editor.ops_open.set(false);
                    editor.change(|rule| rule.set_op(op), cx);
                    editor.refill(true, window, cx);
                })
        });
        v_flex().w_full().children(rows)
    }

    fn text_row(&self, rule: &Rule, p: &Palette) -> Div {
        let fields = self.fields.borrow();
        let Some(fields) = fields.as_ref() else { return div() };
        let input = |state: &Entity<InputState>| div().flex_1().min_w_0().child(crate::text_menu::input(state).form(p.hover).clear_button(t!("Temizle")));
        let row = h_flex().w_full().gap_2().items_center().child(input(&fields.text));
        let row = row.when(rule.op == Op::Between, |d| d.child(div().text_color(p.text_secondary).child("–")).child(input(&fields.until)));
        let units: Vec<&'static str> = match rule.field {
            Field::Size => SIZE_UNITS.to_vec(),
            _ if rule.op == Op::Last => time_units().to_vec(),
            _ => return row,
        };
        let units = units.into_iter().enumerate().map(|(i, name)| pick(("rule-unit", i).into(), None, name, rule.unit == i, p, self.act(move |rule| rule.unit = i)));
        v_flex().w_full().gap_2().child(row).child(h_flex().gap_1().children(units))
    }

    fn periods(&self, rule: &Rule, p: &Palette) -> Div {
        let picks = Period::ALL.into_iter().enumerate().map(|(i, period)| {
            let editor = self.clone();
            let choose = move |window: &mut Window, cx: &mut App| {
                editor.change(
                    |rule| {
                        // (the typed date gives way: the rule is one or the other)
                        rule.set_op(Op::Is);
                        rule.text.clear();
                        rule.until.clear();
                    },
                    cx,
                );
                editor.refill(false, window, cx);
            };
            let chosen = rule.periods.clone();
            let editor = self.clone();
            pick(("rule-period", i).into(), None, period.label(), rule.periods.contains(&period), p, move |window, cx| {
                choose(window, cx);
                let mut periods = chosen.clone();
                toggle(&mut periods, period);
                editor.change(|rule| rule.periods = periods, cx);
                window.refresh();
            })
            .flex_1()
            .justify_center()
        });
        let mut picks = picks.collect::<Vec<_>>().into_iter();
        let mut rows = v_flex().w_full().gap_1();
        while let Some(first) = picks.next() {
            rows = rows.child(h_flex().w_full().gap_1().child(first).children(picks.next()));
        }
        rows
    }

    fn types(&self, rule: &Rule, p: &Palette) -> Stateful<Div> {
        chips("rule-types").children(FileType::ALL.into_iter().enumerate().map(|(i, kind)| {
            let (sign, name) = kind.look();
            let on = rule.types.contains(&kind);
            let sign = Icon::new(sign).size(icon::SM).text_color(if on { p.accent } else { p.text_secondary }).into_any_element();
            pick(("rule-type", i).into(), Some(sign), name, on, p, self.act(move |rule| toggle(&mut rule.types, kind)))
        }))
    }

    fn exts(&self, rule: &Rule, exts: &[String], p: &Palette) -> Div {
        let picks = exts.iter().enumerate().map(|(i, ext)| {
            let chosen = ext.clone();
            let flip = move |rule: &mut Rule| {
                if !rule.exts.remove(&chosen) {
                    rule.exts.insert(chosen.clone());
                }
            };
            pick(("rule-ext", i).into(), None, ext.clone(), rule.exts.contains(ext), p, self.act(flip))
        });
        let title = div().pt_1().text_xs().text_color(p.text_secondary).child(t!("Bu klasördeki uzantılar"));
        v_flex().w_full().gap_2().child(title).child(chips("rule-exts").children(picks))
    }

    fn tags(&self, rule: &Rule, p: &Palette, cx: &App) -> AnyElement {
        let tags = &cx.global::<crate::tags::Tags>().0.defs;
        if tags.is_empty() {
            return div().px_2().text_xs().text_color(p.text_secondary).child(t!("Henüz etiket yok")).into_any_element();
        }
        let picks = tags.iter().map(|tag| {
            let id = tag.id;
            let dot = div().size(px(10.)).rounded_full().bg(crate::tags::color(tag.color)).into_any_element();
            pick(("rule-tag", id as usize).into(), Some(dot), crate::i18n::td(&tag.name), rule.tags.contains(&id), p, self.act(move |rule| toggle(&mut rule.tags, id)))
        });
        chips("rule-tags").children(picks).into_any_element()
    }
}

fn focus_end(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    input.update(cx, |input, cx| input.focus(window, cx));
}

fn chips(id: &'static str) -> Stateful<Div> {
    h_flex().id(id).w_full().gap_1().flex_wrap().max_h(px(CHIPS_HIGH)).overflow_y_scroll()
}

fn pick(id: ElementId, sign: Option<AnyElement>, name: impl Into<SharedString>, on: bool, p: &Palette, run: impl Fn(&mut Window, &mut App) + 'static) -> Stateful<Div> {
    let name = name.into();
    let hover = p.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(name.clone())
        .tab_index(0)
        .h(px(26.))
        .px_2()
        .gap_1p5()
        .items_center()
        .rounded(theme::RADIUS_SM)
        .border_1()
        .border_color(if on { p.accent } else { p.divider })
        .text_xs()
        .when(on, |d| d.bg(p.selection))
        .hover(move |d| d.bg(hover))
        .children(sign)
        .child(name)
        .on_click(move |_, window, cx| run(window, cx))
}

#[cfg(test)]
mod tests {
    // (named one by one: `gpui::*` would bring its own `#[test]`)
    use super::extensions_of;
    use rf_core::{Entry, EntryKind};

    #[test]
    fn the_folders_extensions_come_by_how_many_files_have_them() {
        let file = |name: &str| Entry::new(name, EntryKind::File, 1, 0, 0, 0);
        let entries = [file("a.png"), file("b.fbx"), file("c.FBX"), file("none"), Entry::new("d.zip", EntryKind::Dir, 0, 0, 0, 0)];
        assert_eq!(extensions_of(&entries, &Default::default()), ["fbx", "png"]);
        assert_eq!(extensions_of(&entries, &["wav".to_string()].into()), ["fbx", "png", "wav"], "one chosen in another folder can be taken back");
    }
}
