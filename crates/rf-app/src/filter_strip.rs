//! The choices of the "Filter by" strip beside its name box: buttons for the usual types and the tags, and the rules added with
//! "+ Filter" (`filter_rules`), each a chip that opens its panel (`filter_editor`). They hold for the tab until they are taken back or
//! the strip is closed, from folder to folder; folders are always shown, unless a rule about names or folders leaves them out.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use rf_core::Location;
use rf_core::entry::{Picks, Tagged};
use rf_ui::tokens::icon;
use rf_ui::{Icon, IconName as L, h_flex};

#[path = "filter_editor.rs"]
mod filter_editor;
#[path = "filter_rules.rs"]
mod filter_rules;

use super::Workspace;
use filter_rules::{Clock, Field, Rule};
use crate::fluent_menu::{Item, Menu, MenuIcon};
use crate::icons::{Category, KNOWN_EXTS, category_for_ext};
use crate::t;
use crate::theme::{self, Palette};

/// Tags shown as dots in the strip; more would push the rest out of it.
const TAGS_SHOWN: usize = 12;
/// A longer value of a rule is cut; its tooltip has all of it.
const VALUE_WIDE: f32 = 180.;
/// The types that are 3D models: the icons' categories do not know them, and take some for text.
const MODEL_EXTS: &[&str] = &[
    "glb", "gltf", "fbx", "obj", "stl", "ply", "step", "stp", "iges", "igs", "brep", "dae", "3ds", "3mf", "off", "usd", "usda", "usdc", "usdz", "abc", "wrl",
    "vrml", "blend", "drc", "splat", "spz",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileType {
    Picture,
    Video,
    Sound,
    Model,
    Document,
    Archive,
    Code,
}

impl FileType {
    const ALL: [Self; 7] = [Self::Picture, Self::Video, Self::Sound, Self::Model, Self::Document, Self::Archive, Self::Code];
    /// The types with a button in the strip; the others are in the rule about types.
    const IN_STRIP: usize = 5;

    fn look(self) -> (L, &'static str) {
        match self {
            Self::Picture => (L::Image, t!("Resimler")),
            Self::Video => (L::FileVideoCamera, t!("Videolar")),
            Self::Sound => (L::Music, t!("Sesler")),
            Self::Model => (L::Package, t!("3B modeller")),
            Self::Archive => (L::FileArchive, t!("Arşivler")),
            Self::Code => (L::FileCode, t!("Kod")),
            Self::Document => (L::FileText, t!("Belgeler")),
        }
    }

    fn has(self, ext: &str) -> bool {
        let model = MODEL_EXTS.contains(&ext);
        match self {
            Self::Model => model,
            Self::Picture => !model && category_for_ext(ext) == Category::Image,
            Self::Video => category_for_ext(ext) == Category::Video,
            Self::Sound => category_for_ext(ext) == Category::Audio,
            Self::Archive => category_for_ext(ext) == Category::Archive,
            Self::Code => category_for_ext(ext) == Category::Code,
            Self::Document => !model && matches!(category_for_ext(ext), Category::Document | Category::Spreadsheet | Category::Pdf | Category::Text),
        }
    }
}

/// What a tab's strip was set to.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Choices {
    types: Vec<FileType>,
    tags: Vec<u32>,
    rules: Vec<Rule>,
}

fn exts_of(types: &[FileType]) -> BTreeSet<String> {
    let known = KNOWN_EXTS.iter().chain(MODEL_EXTS);
    known.filter(|e| types.iter().any(|t| t.has(e))).map(|e| e.to_string()).collect()
}

impl Choices {
    /// The choices as the list's filter understands them, for the list of `location`.
    fn picks(&self, location: &Location, tags: &rf_core::tags::TagStore, clock: &Clock) -> Picks {
        let about_tags = !self.tags.is_empty() || self.rules.iter().any(Rule::about_tags);
        // (the store knows only the files that have tags: when the ones without are to be shown, it names those to leave out)
        let untagged = self.wants_tags(&[]);
        Picks {
            exts: exts_of(&self.types),
            rules: self.rules.iter().filter_map(|rule| rule.test(clock)).collect(),
            tagged: about_tags.then(|| self.tagged(location, tags, !untagged)),
            without_tagged: about_tags && untagged,
        }
    }

    /// Whether a file with these tags is one to show: it has one of the strip's tags, and every rule about tags agrees.
    fn wants_tags(&self, has: &[u32]) -> bool {
        (self.tags.is_empty() || self.tags.iter().any(|id| has.contains(id))) && self.rules.iter().filter(|rule| rule.about_tags()).all(|rule| rule.wants_tags(has))
    }

    /// The files with tags that are to be shown, or those that are not. A folder's own files are told by their names; the results of
    /// a search, a tag's page and the like come from many folders.
    fn tagged(&self, location: &Location, tags: &rf_core::tags::TagStore, shown: bool) -> Tagged {
        if let Location::Path(dir) = location {
            let chosen = tags.tagged_in(dir).filter(|item| self.wants_tags(&item.tags) == shown);
            return Tagged::Names(Arc::new(chosen.filter_map(|item| item.path.file_name().map(|n| n.to_string_lossy().to_lowercase())).collect()));
        }
        let chosen = tags.items.values().filter(|item| self.wants_tags(&item.tags) == shown);
        Tagged::Paths(Arc::new(chosen.map(|item| rf_core::navtree::norm(&item.path)).collect()))
    }
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, item: T) {
    match list.iter().position(|x| *x == item) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(item),
    }
}

impl Workspace {
    fn choose(&mut self, f: impl FnOnce(&mut Choices), cx: &mut Context<Self>) {
        self.active_tab().clone().update(cx, |v, _| f(&mut v.choices));
        cx.notify();
    }

    /// Hands the tab's choices to its list. Called with each drawing of the strip: the folder, the tab and the tags change without it.
    pub(super) fn apply_choices(&mut self, cx: &mut Context<Self>) {
        let tab = self.active_tab().clone();
        let made_for = {
            let v = tab.read(cx);
            (v.choices.clone(), v.location().clone())
        };
        // (the tagged files are gone through only when something changed, not with each drawing)
        if tab.read(cx).picks_made_for.as_ref() == Some(&made_for) {
            return;
        }
        let picks = made_for.0.picks(&made_for.1, &cx.global::<crate::tags::Tags>().0, &Clock::read());
        tab.update(cx, |v, cx| {
            v.set_picks(picks, cx);
            v.picks_made_for = Some(made_for);
        });
    }

    fn rule(&self, id: u64, cx: &App) -> Option<Rule> {
        self.active_tab().read(cx).choices.rules.iter().find(|rule| rule.id == id).cloned()
    }

    fn change_rule(&mut self, id: u64, f: impl FnOnce(&mut Rule), cx: &mut Context<Self>) {
        self.choose(
            |c| {
                if let Some(rule) = c.rules.iter_mut().find(|rule| rule.id == id) {
                    f(rule);
                }
            },
            cx,
        );
    }

    /// The strip closed: every tab shows all its files again.
    pub(super) fn clear_choices(&mut self, cx: &mut Context<Self>) {
        let views: Vec<_> = self.tabs.iter().flat_map(|t| [Some(t.left.clone()), t.right.clone()]).flatten().collect();
        for view in views {
            view.update(cx, |v, cx| {
                v.choices = Choices::default();
                v.picks_made_for = None;
                v.set_picks(Picks::default(), cx);
            });
        }
    }

    pub(super) fn render_choices(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let now = self.active_tab().read(cx).choices.clone();
        let mut row = h_flex().flex_wrap().gap_1().items_center();
        for (i, kind) in FileType::ALL.into_iter().enumerate().take(FileType::IN_STRIP) {
            let (sign, name) = kind.look();
            let on = now.types.contains(&kind);
            let button = chip(("filter-type", i).into(), name, on, p, cx).child(Icon::new(sign).size(icon::MD).text_color(if on { p.accent } else { p.text_secondary }));
            row = row.child(button.on_click(cx.listener(move |this, _, _, cx| this.choose(|c| toggle(&mut c.types, kind), cx))));
        }
        let tags: Vec<_> = cx.global::<crate::tags::Tags>().0.defs.iter().take(TAGS_SHOWN).cloned().collect();
        if !tags.is_empty() {
            row = row.child(divider(p));
        }
        for tag in tags {
            let on = now.tags.contains(&tag.id);
            let dot = div().size(px(12.)).rounded_full().bg(crate::tags::color(tag.color));
            let id = tag.id;
            row = row.child(
                chip(("filter-tag", id as usize).into(), crate::i18n::td(&tag.name), on, p, cx)
                    .child(dot)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(|c| toggle(&mut c.tags, id), cx))),
            );
        }
        row = row.child(divider(p));
        let clock = Clock::read();
        for rule in &now.rules {
            row = row.child(self.rule_chip(rule, &clock, p, cx));
        }
        let clear = (now != Choices::default()).then(|| {
            chip("filter-clear".into(), t!("Temizle"), false, p, cx)
                .child(Icon::new(L::X).size(icon::SM).text_color(p.text_secondary))
                .on_click(cx.listener(|this, _, _, cx| this.choose(|c| *c = Choices::default(), cx)))
        });
        // (one piece: the cross does not go to a new line by itself)
        let add = h_flex().gap_1().child(self.add_button(p, cx)).children(clear);
        row.flex_1().min_w_0().child(add).into_any_element()
    }

    fn rule_chip(&self, rule: &Rule, clock: &Clock, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = rule.id;
        let (sign, name) = rule.field.look();
        let on = rule.works(clock);
        let defs = &cx.global::<crate::tags::Tags>().0.defs;
        let value = rule.value(|id| defs.iter().find(|tag| tag.id == id).map(|tag| crate::i18n::td(&tag.name).to_string()));
        let about = format!("{name}: {} {value}", rule.op.label(rule.field));
        let (place, probe) = placed();
        let hover = p.pressed;
        let remove = h_flex()
            .id(("filter-rule-remove", id as usize))
            .role(Role::Button)
            .aria_label(t!("Filtreyi kaldır"))
            .size(px(18.))
            .justify_center()
            .rounded(theme::RADIUS_SM)
            .hover(move |d| d.bg(hover))
            .child(Icon::new(L::X).size(icon::XS).text_color(p.text_secondary))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.choose(|c| c.rules.retain(|rule| rule.id != id), cx);
            }));
        chip(("filter-rule", id as usize).into(), about, on, p, cx)
            .relative()
            .when(!on, |d| d.border_color(p.divider))
            .child(probe)
            .child(Icon::new(sign).size(icon::MD).text_color(if on { p.accent } else { p.text_secondary }))
            .child(div().text_xs().text_color(p.text_secondary).child(name))
            .when(!value.is_empty(), |d| d.child(div().text_xs().max_w(px(VALUE_WIDE)).truncate().child(value)))
            .child(remove)
            .on_click(cx.listener(move |_, _, window, cx| edit(cx.entity().downgrade(), id, place.get(), window, cx)))
    }

    /// The menu of what can be asked. The rule chosen is added at once and its panel opens, with the cursor in its field.
    fn add_button(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let (place, probe) = placed();
        chip("filter-add".into(), t!("Filtre ekle"), false, p, cx)
            .relative()
            .child(probe)
            .child(Icon::new(L::Plus).size(icon::SM).text_color(p.text_secondary))
            .child(div().text_xs().text_color(p.text_secondary).child(t!("Filtre")))
            .on_click(cx.listener(move |_, _, window, cx| {
                let at = place.get();
                let me = cx.entity().downgrade();
                let items = Field::ALL.into_iter().map(|field| {
                    let me = me.clone();
                    let (sign, name) = field.look();
                    Item::action(name, MenuIcon::Lucide(sign), move |window, cx| {
                        let rule = Rule::new(field);
                        let id = rule.id;
                        let _ = me.update(cx, |ws, cx| ws.choose(|c| c.rules.push(rule), cx));
                        // (the new chip stands where the button was)
                        edit(me.clone(), id, at, window, cx);
                    })
                });
                let menu = Menu { quick: Vec::new(), items: items.collect() };
                crate::fluent_menu::show(menu, at, window, cx);
            }))
    }
}

/// Opens a rule's panel after this update: its first frame reads the workspace.
fn edit(me: WeakEntity<Workspace>, id: u64, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| filter_editor::open(me, id, at, window, cx));
}

/// Where a menu or panel under the element that holds the probe goes, known once it is drawn.
fn placed() -> (Rc<Cell<Point<Pixels>>>, impl IntoElement) {
    let place = Rc::new(Cell::new(Point::default()));
    let seen = place.clone();
    let probe = canvas(move |b, _, _| seen.set(b.bottom_left() + point(px(0.), px(4.))), |_, _, _, _| {}).absolute().inset_0();
    (place, probe)
}

fn divider(p: &Palette) -> Div {
    div().w(px(1.)).h(px(18.)).mx_1().bg(p.divider)
}

fn chip(id: ElementId, name: impl Into<SharedString>, on: bool, p: &Palette, cx: &App) -> Stateful<Div> {
    let name = name.into();
    let hover = p.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(name.clone())
        .h(px(28.))
        .min_w(px(28.))
        .px_1p5()
        .gap_1p5()
        .items_center()
        .justify_center()
        .rounded(theme::RADIUS_SM)
        .border_1()
        .border_color(if on { p.accent } else { gpui::transparent_black() })
        .when(on, |d| d.bg(p.selection))
        .hover(move |d| d.bg(hover))
        // (an open menu is not covered by the name of its button)
        .when(!crate::fluent_menu::is_open(cx), |d| d.tooltip(move |_, cx| rf_ui::tooltip::text(&name, cx)))
}

#[cfg(test)]
mod tests {
    use super::filter_rules::{Clock, Field, Op, Rule};
    use super::{Choices, FileType};
    use rf_core::{Entry, EntryKind, Location, entry::Filter};

    fn clock() -> Clock {
        Clock { now: chrono::Local::now(), order: Default::default() }
    }

    fn kept(choices: &Choices, tags: &rf_core::tags::TagStore, name: &str, size: u64) -> bool {
        let filter = Filter { picks: choices.picks(&Location::Path("C:\\a".into()), tags, &clock()), ..Default::default() };
        filter.accepts(&Entry::new(name, EntryKind::File, size, 0, 0, 0))
    }

    fn about_tags(op: Op, tags: &[u32]) -> Rule {
        Rule { op, tags: tags.to_vec(), ..Rule::new(Field::Tags) }
    }

    #[test]
    fn types_add_up_and_the_rules_narrow() {
        let none = rf_core::tags::TagStore::default();
        let mut c = Choices { types: vec![FileType::Sound, FileType::Model], ..Default::default() };
        assert!(kept(&c, &none, "a.wav", 1) && kept(&c, &none, "a.FBX", 1) && kept(&c, &none, "a.step", 1));
        assert!(!kept(&c, &none, "a.png", 1));
        c.rules = vec![Rule { text: "100".into(), ..Rule::new(Field::Size) }, Rule::new(Field::Name)];
        assert!(!kept(&c, &none, "a.wav", 1) && kept(&c, &none, "a.wav", 200 << 20), "a rule not filled in yet does not count");
        c.rules[1].text = "kick".into();
        assert!(!kept(&c, &none, "a.wav", 200 << 20) && kept(&c, &none, "Kick 1.wav", 200 << 20));
    }

    #[test]
    fn a_rule_about_types_takes_single_extensions_and_can_leave_them_out() {
        let none = rf_core::tags::TagStore::default();
        let mut rule = Rule { types: vec![FileType::Archive], exts: ["tres".to_string()].into(), text: ".gd".into(), ..Rule::new(Field::Type) };
        let shown = |rule: &Rule| ["a.zip", "a.TRES", "a.gd", "a.png"].map(|name| kept(&Choices { rules: vec![rule.clone()], ..Default::default() }, &none, name, 1));
        assert_eq!(shown(&rule), [true, true, true, false]);
        rule.op = Op::IsNot;
        assert_eq!(shown(&rule), [false, false, false, true]);
    }

    #[test]
    fn a_tag_counts_for_the_file_in_this_folder() {
        let mut tags = rf_core::tags::TagStore::default();
        let id = tags.add("Good", 0xFF0000);
        tags.toggle(&["C:\\a\\One.wav".into(), "C:\\b\\two.wav".into()], id);
        let c = Choices { tags: vec![id], ..Default::default() };
        assert!(kept(&c, &tags, "One.wav", 1));
        assert!(!kept(&c, &tags, "two.wav", 1));
    }

    #[test]
    fn a_tag_counts_in_every_folder_of_a_search() {
        let mut tags = rf_core::tags::TagStore::default();
        let id = tags.add("Good", 0xFF0000);
        tags.toggle(&["C:\\a\\deep\\One.wav".into()], id);
        let c = Choices { tags: vec![id], ..Default::default() };
        let picks = c.picks(&Location::Search { root: "C:\\a".into(), query: "one".into() }, &tags, &clock());
        let paths = picks.tagged_paths().expect("compared by path");
        assert!(paths.contains(&rf_core::navtree::norm("c:\\A\\deep\\one.wav".as_ref())));
        assert!(!paths.contains(&rf_core::navtree::norm("C:\\a\\other\\One.wav".as_ref())), "a file of the same name without the tag");
    }

    #[test]
    fn every_way_of_asking_about_tags() {
        let mut tags = rf_core::tags::TagStore::default();
        let (good, loud) = (tags.add("Good", 0xFF0000), tags.add("Loud", 0x00FF00));
        tags.toggle(&["C:\\a\\both.wav".into(), "C:\\a\\one.wav".into()], good);
        tags.toggle(&["C:\\a\\both.wav".into()], loud);
        let shown = |c: &Choices| ["both.wav", "one.wav", "none.wav"].map(|name| kept(c, &tags, name, 1));
        let ruled = |op, ids: &[u32]| shown(&Choices { rules: vec![about_tags(op, ids)], ..Default::default() });
        assert_eq!(ruled(Op::Has, &[good, loud]), [true, true, false]);
        assert_eq!(ruled(Op::All, &[good, loud]), [true, false, false]);
        assert_eq!(ruled(Op::HasNot, &[loud]), [false, true, true]);
        assert_eq!(ruled(Op::Empty, &[]), [false, false, true]);
        assert_eq!(ruled(Op::Filled, &[]), [true, true, false]);
        assert_eq!(ruled(Op::Has, &[]), [true, true, true], "no tag chosen yet");
        let both = Choices { tags: vec![good], rules: vec![about_tags(Op::HasNot, &[loud])], ..Default::default() };
        assert_eq!(shown(&both), [false, true, false], "the strip's tag and the rule together");
    }
}
