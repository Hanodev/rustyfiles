//! The made-up files of the small window: which are shown, in which order, and how they look in each view.

use gpui::{AnyElement, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, div, relative, rgb};
use rf_core::SortKey;
use rf_ui::{FluentBuilder as _, IconName as L, h_flex, v_flex};

use super::scene::{Act, From, HOME, PICTURES, PROJECTS, Place, Scene, Spot};
use super::{Part, click, floating, picture, spot, word};
use crate::settings::{ClickPref, DefaultView, GridLines, HeatStyle, PlaceholderIconsPref, Settings, SizeUnit};
use super::px;
use crate::settings_panes::line;
use crate::t;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Folder,
    Text,
    Sheet,
    Picture,
    Pixels,
    Video,
    Sound,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sample {
    pub key: &'static str,
    name: &'static str,
    kind: Kind,
    bytes: u64,
    /// Changed so many days ago.
    days: u32,
    hidden: bool,
    system: bool,
}

const fn f(key: &'static str, name: &'static str, kind: Kind, bytes: u64, days: u32) -> Sample {
    Sample { key, name, kind, bytes, days, hidden: false, system: false }
}

const ALL: [Sample; 18] = [
    f("projects", "Projects", Kind::Folder, 5_300_000_000, 2),
    f("photos", "Photos", Kind::Folder, 1_200_000_000, 40),
    Sample { hidden: true, ..f("config", ".config", Kind::Folder, 48_000, 90) },
    f("beach", "beach.jpg", Kind::Picture, 3_400_000, 0),
    f("budget", "budget.xlsx", Kind::Sheet, 84_000, 3),
    Sample { hidden: true, system: true, ..f("desktop", "desktop.ini", Kind::Text, 282, 400) },
    f("notes", "notes.txt", Kind::Text, 12_600, 0),
    f("song", "song.mp3", Kind::Sound, 8_200_000, 200),
    f("sprite", "sprite.png", Kind::Pixels, 1_900, 12),
    f("trip", "trip.mp4", Kind::Video, 248_000_000, 5),
    f("site", "Website.url", Kind::Link, 220, 900),
    // (after the others by name: the demos click on the first ones, which a low window shows too)
    f("weekend", "weekend.mp4", Kind::Video, 96_000_000, 45),
    f("winter", "winter.jpg", Kind::Picture, 4_900_000, 62),
    f("wishlist", "wishlist.txt", Kind::Text, 1_400, 18),
    f("work", "work.xlsx", Kind::Sheet, 126_000, 6),
    f("workout", "workout.mp3", Kind::Sound, 41_000_000, 9),
    f("yoga", "yoga.txt", Kind::Text, 3_100, 31),
    f("zoo", "zoo.jpg", Kind::Picture, 2_700_000, 120),
];

fn starts_with_dot(x: &Sample) -> bool {
    x.name.starts_with('.')
}

/// The files that are shown with these settings, in their order.
pub(super) fn shown(s: &Settings, w: &Scene) -> Vec<Sample> {
    let mut all: Vec<Sample> = ALL
        .into_iter()
        .filter(|x| {
            let hidden = if starts_with_dot(x) { !s.show_hidden && !s.show_dot_files } else { x.hidden && !s.show_hidden };
            let by_name = s.hide_names && rf_core::entry::matches_patterns(&s.hide_name_list, x.name);
            let filtered = w.filter.is_some_and(|t| !x.name.to_lowercase().contains(t));
            !hidden && !(x.system && !s.show_system_files) && !by_name && !filtered
        })
        .collect();
    let key = s.default_sort;
    all.sort_by(|a, b| {
        let order = match key {
            SortKey::Modified => b.days.cmp(&a.days),
            // (each was made a while before it was changed last)
            SortKey::Created => (b.days * 2).cmp(&(a.days * 2)),
            SortKey::Size => a.bytes.cmp(&b.bytes),
            SortKey::Type => type_word(a).cmp(type_word(b)),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        let order = if s.default_sort_desc { order.reverse() } else { order };
        if s.folders_first && (key == SortKey::Name || !s.folders_first_by_name_only) {
            let first = (b.kind == Kind::Folder).cmp(&(a.kind == Kind::Folder));
            let first = if s.folders_follow_sort && s.default_sort_desc { first.reverse() } else { first };
            first.then(order)
        } else {
            order
        }
    });
    all
}

fn type_word(x: &Sample) -> &'static str {
    match x.kind {
        Kind::Folder => t!("Klasör"),
        Kind::Text => "TXT",
        Kind::Sheet => "XLSX",
        Kind::Picture => "JPG",
        Kind::Pixels => "PNG",
        Kind::Video => "MP4",
        Kind::Sound => "MP3",
        Kind::Link => t!("Kısayol"),
    }
}

/// The heading a file stands under when the list is in groups.
fn group_of(x: &Sample, group: usize) -> Option<String> {
    let age = || {
        match x.days {
            0 => t!("Bugün"),
            1..=7 => t!("Bu hafta"),
            8..=31 => t!("Bu ay"),
            32..=365 => t!("Bu yıl"),
            _ => t!("Daha eski"),
        }
        .to_string()
    };
    match group {
        0 => None,
        1 => Some(x.name.trim_start_matches('.').chars().take(1).collect::<String>().to_uppercase()),
        2 => Some(type_word(x).to_string()),
        4 => Some(if x.kind == Kind::Folder { t!("Klasör").to_string() } else if x.bytes < 1_000_000 { "< 1 MB".into() } else { "> 1 MB".into() }),
        6 => Some(if x.days > 365 { "2024".into() } else { "2026".into() }),
        9 => Some(if x.key == "beach" { t!("Kırmızı").to_string() } else { "—".into() }),
        _ => Some(age()),
    }
}

/// A file's name as the settings show it.
pub(super) fn name_of(name: &str, link: bool, folder: bool, s: &Settings) -> String {
    let cut = !folder && (!s.show_extensions || (link && s.hide_shortcut_extensions));
    match name.rsplit_once('.') {
        Some((stem, _)) if cut && !stem.is_empty() => stem.to_string(),
        _ => name.to_string(),
    }
}

/// A size as the size column writes it.
pub(super) fn size_word(bytes: u64, unit: SizeUnit) -> String {
    let of = |per: f64, name: &str| {
        let n = bytes as f64 / per;
        if n < 10. { format!("{n:.2} {name}") } else { format!("{n:.0} {name}") }
    };
    match unit {
        SizeUnit::Auto => rf_core::format::size(bytes),
        SizeUnit::Bytes => format!("{bytes} B"),
        SizeUnit::Kb => of(1024., "KB"),
        SizeUnit::Mb => of(1024. * 1024., "MB"),
        SizeUnit::Gb => of(1024. * 1024. * 1024., "GB"),
    }
}

fn size_shown(x: &Sample, s: &Settings, unit: SizeUnit) -> String {
    if x.kind == Kind::Folder && !s.calculate_folder_sizes {
        return String::new();
    }
    // (on the disk a folder takes whole clusters: a little more)
    let bytes = if x.kind == Kind::Folder && s.folder_size_on_disk { x.bytes + x.bytes / 12 } else { x.bytes };
    size_word(bytes, unit)
}

fn heat(x: &Sample) -> Hsla {
    rgb(match x.days {
        0 => 0xE84A4A,
        1..=7 => 0xF29A2E,
        8..=31 => 0xE5C32E,
        32..=365 => 0x43B85C,
        366..=1800 => 0x3B8BE8,
        _ => 0xA869E0,
    })
    .into()
}

fn icon_of(x: &Sample) -> L {
    match x.kind {
        Kind::Folder => L::Folder,
        Kind::Picture | Kind::Pixels => L::Image,
        Kind::Video => L::Play,
        Kind::Sound => L::Music,
        Kind::Link => L::Link,
        _ => L::FileText,
    }
}

/// What the settings' part of the page is about decides the view, unless the default view itself is being chosen.
fn view_for(part: Part, s: &Settings) -> DefaultView {
    match part.key {
        "files-thumbnails" | "files-grid" => DefaultView::Grid,
        "files-columns" => DefaultView::Columns,
        "files-sorting" => s.default_view,
        _ => DefaultView::Details,
    }
}

pub(super) fn list(p: &Palette, s: &Settings, w: &Scene, part: Part, place: Place, active: bool, ix: usize) -> AnyElement {
    let files = shown(s, w);
    let body = match view_for(part, s) {
        // (a folder of pictures opens in the grid, any other in Details)
        DefaultView::Grid => grid(p, s, w, &files, active, ix),
        DefaultView::Adaptive if place == PICTURES => grid(p, s, w, &files, active, ix),
        DefaultView::Columns => columns(p, s, &files),
        DefaultView::List => plain(p, s, w, &files, active, ix, false),
        DefaultView::Cards => plain(p, s, w, &files, active, ix, true),
        _ => details(p, s, w, &files, active, ix),
    };
    v_flex()
        .size_full()
        .relative()
        .child(body)
        .children((w.boxed && active).then(|| div().absolute().left(relative(0.12)).top(px(46.)).w(relative(0.5)).h(px(58.)).bg(p.accent.opacity(0.18)).border_1().border_color(p.accent)))
        .children(w.hover_card.filter(|_| active).and_then(|key| ALL.iter().find(|x| x.key == key)).map(|x| hover_card(p, s, x)))
        .into_any_element()
}

fn hover_card(p: &Palette, s: &Settings, x: &Sample) -> AnyElement {
    let folder = x.kind == Kind::Folder;
    let size = if folder && !s.folder_size_on_hover { None } else { Some(size_word(x.bytes, SizeUnit::Auto)) };
    floating(p)
        .left(relative(0.3))
        .bottom(px(16.))
        .p(px(8.))
        .child(
            v_flex()
                .gap(px(3.))
                .child(name_of(x.name, false, folder, s))
                .child(div().text_color(p.text_secondary).child(format!("{}: {}", t!("Değiştirme tarihi"), t!("Bugün"))))
                .children(size.map(|z| div().text_color(p.text_secondary).child(format!("{}: {z}", t!("Boyut")))))
                .when(folder && s.folder_contents_on_hover, |d| d.child(div().text_color(p.text_secondary).child("plan.txt, logo.png, …"))),
        )
        .into_any_element()
}

/// The parts of a file that are the same in every view: its picture's icon, its fill, and what a click on it does.
fn pressed(x: Sample, s: &Settings, id: &'static str, n: usize) -> gpui::Stateful<Div> {
    let folder = x.kind == Kind::Folder;
    let opens = folder && matches!(s.single_click, ClickPref::Folders | ClickPref::Always);
    div().id((id, n)).relative().cursor_pointer().child(spot(Spot::File(x.key))).on_click(move |ev, window, cx| {
        cx.stop_propagation();
        if folder && (opens || ev.click_count() == 2) {
            click(Act::Open(PROJECTS, From::List), window, cx);
        } else {
            click(Act::Select(x.key), window, cx);
        }
    })
}

fn fill(p: &Palette, s: &Settings, x: &Sample, selected: bool) -> Option<Hsla> {
    if selected {
        return Some(if s.selection_accent > 0 { p.accent.opacity(f32::from(s.selection_accent.min(100)) / 100.) } else { p.selection });
    }
    (s.heatmap && s.heatmap_style == HeatStyle::Row).then(|| heat(x).opacity(0.2))
}

fn small_icon(p: &Palette, s: &Settings, x: &Sample, size: f32) -> AnyElement {
    let color = if x.kind == Kind::Folder { p.accent } else { p.text_secondary };
    div()
        .relative()
        .flex_shrink_0()
        .child(picture(icon_of(x), size, color))
        .when(x.kind == Kind::Link && !s.hide_shortcut_arrows, |d| d.child(div().absolute().left(px(-2.)).bottom(px(-2.)).child(picture(L::ArrowUpRight, size * 0.55, p.text))))
        .when(s.show_overlays && matches!(x.key, "budget" | "projects"), |d| d.child(div().absolute().right(px(-3.)).bottom(px(-2.)).size(px((size * 0.45).max(5.))).rounded_full().bg(rgb(0x43B85C))))
        .into_any_element()
}

fn check(p: &Palette, on: bool) -> AnyElement {
    picture(if on { L::SquareCheck } else { L::Square }, 10., if on { p.accent } else { p.text_tertiary })
}

fn up_row(p: &Palette, h: f32) -> AnyElement {
    h_flex().h(px(h)).flex_shrink_0().px(px(8.)).gap(px(6.)).items_center().child(picture(L::FolderUp, 11., p.text_secondary)).child("..").into_any_element()
}

/// The files with a heading before each group.
fn grouped(files: &[Sample], s: &Settings, group: usize) -> Vec<(Option<String>, Vec<Sample>)> {
    let _ = s;
    let mut out: Vec<(Option<String>, Vec<Sample>)> = Vec::new();
    for x in files {
        let name = group_of(x, group);
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, of)) => of.push(*x),
            None => out.push((name, vec![*x])),
        }
    }
    out
}

fn details(p: &Palette, s: &Settings, w: &Scene, files: &[Sample], active: bool, ix: usize) -> AnyElement {
    let row_h = (crate::folder_view::ROW_SIZES[usize::from(s.default_row_size.min(4))] * 0.58 - if s.compact_items { 4. } else { 0. }).max(13.);
    let two = w.tab().other.is_some();
    let c = &s.columns;
    let heat_column = s.heatmap && s.heatmap_style == HeatStyle::Column;
    // (what fits beside the name; the columns the person has on, in the list's own order)
    let wide = |on: bool| on && !(two && s.dual_pane_vertical);
    type Cell = (&'static str, f32, fn(&Sample, &Settings) -> String);
    let mut cells: Vec<Cell> = Vec::new();
    for (on, name, width, text) in [
        (wide(c.modified), t!("Değiştirme tarihi"), 62., (|x, _| days_word(x.days)) as fn(&Sample, &Settings) -> String),
        (wide(c.created), t!("Oluşturma tarihi"), 62., |x, _| days_word(x.days * 2)),
        (wide(c.kind), t!("Tür"), 44., |x, _| type_word(x).to_string()),
        (c.size, t!("Boyut"), 58., |x, s| size_shown(x, s, s.size_column_unit)),
        (wide(c.duration), t!("Süre"), 34., |x, _| match x.kind { Kind::Video => "2:14", Kind::Sound => "3:52", _ => "" }.to_string()),
        (wide(c.tags), t!("Etiketler"), 44., |x, _| if x.key == "beach" { t!("Kırmızı").to_string() } else { String::new() }),
        (wide(c.git), "Git", 26., |x, _| if x.key == "notes" { "M" } else { "" }.to_string()),
        (wide(c.sync), t!("Eşitleme durumu"), 34., |x, _| if x.key == "budget" { "✓" } else { "" }.to_string()),
        (wide(c.git_message), t!("Son commit mesajı"), 60., |x, _| if x.key == "notes" { "Fix typo" } else { "" }.to_string()),
        (wide(c.git_author), t!("Commit yazarı"), 34., |x, _| if x.key == "notes" { "Mia" } else { "" }.to_string()),
        (wide(c.git_date), t!("Commit tarihi"), 50., |x, _| if x.key == "notes" { days_word(0) } else { String::new() }),
        (wide(c.git_hash), t!("Commit kimliği"), 44., |x, _| if x.key == "notes" { "4f2a9c1" } else { "" }.to_string()),
    ] {
        if on {
            cells.push((name, width, text));
        }
    }
    // (a small window has room for a few: the ones added last would press the name away)
    let mut room = 210.;
    cells.retain(|c| {
        room -= c.1;
        room > -10.
    });
    let lines_across = matches!(s.grid_lines, GridLines::Horizontal | GridLines::Both);
    let lines_down = matches!(s.grid_lines, GridLines::Vertical | GridLines::Both);
    let grid_line = p.text.opacity(0.14);
    let cell = move |text: AnyElement, width: f32| {
        div().w(px(width)).h_full().flex_shrink_0().flex().items_center().px(px(4.)).overflow_hidden().whitespace_nowrap().when(lines_down, |d| d.border_l_1().border_color(grid_line)).child(text)
    };
    let fills = s.name_column_fills;
    let name_cell = move |d: Div| if fills { d.flex_1().min_w_0() } else { d.w(px(116.)).min_w(px(60.)).flex_shrink(1.) };
    let head = h_flex()
        .w_full()
        .h(px(20.))
        .flex_shrink_0()
        .px(px(6.))
        .items_center()
        .text_size(px(9.5))
        .text_color(p.text_secondary)
        .border_b_1()
        .border_color(line(p))
        .child(name_cell(div()).child(t!("Ad")))
        .children(cells.iter().map(|(name, width, _)| cell(word(*name).into_any_element(), *width)))
        .when(heat_column, |d| d.child(cell(word(t!("Yaş")).into_any_element(), 40.)));
    let mut rows: Vec<AnyElement> = Vec::new();
    if s.parent_row {
        rows.push(up_row(p, row_h));
    }
    let mut n = 0;
    for (heading, of) in grouped(files, s, crate::settings_view::group_ix(&s.default_group)) {
        if let Some(h) = heading {
            rows.push(div().pt(px(5.)).pb(px(2.)).px(px(8.)).flex_shrink_0().text_size(px(9.5)).text_color(p.accent).child(h).into_any_element());
        }
        for x in of {
            n += 1;
            let selected = active && w.selected == Some(x.key);
            let name = name_of(x.name, x.kind == Kind::Link, x.kind == Kind::Folder, s);
            // (only the name and the icon are filled when they alone select)
            let whole = !s.details_name_only;
            let back = fill(p, s, &x, selected);
            rows.push(
                pressed(x, s, if ix == 0 { "live-row" } else { "live-row-b" }, n)
                    .w_full()
                    .h(px(row_h))
                    .flex_shrink_0()
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .when(s.alternating_rows && n % 2 == 0, |d| d.bg(p.text.opacity(0.05)))
                    .when(lines_across, |d| d.border_b_1().border_color(grid_line))
                    .when_some(back.filter(|_| whole || !selected), |d, c| d.bg(c))
                    .when(x.hidden, |d| d.opacity(0.55))
                    .child(
                        name_cell(div()).h_full().flex().items_center().child(
                            h_flex()
                                .min_w_0()
                                .gap(px(6.))
                                .items_center()
                                .rounded(px(3.))
                                .when_some(back.filter(|_| selected && !whole), |d, c| d.bg(c))
                                .when(s.show_checkboxes, |d| d.child(check(p, selected)))
                                .child(small_icon(p, s, &x, (row_h * 0.62).clamp(9., 17.)))
                                .child(word(name)),
                        ),
                    )
                    .children(cells.iter().map(|(_, width, text)| cell(word(text(&x, s)).text_color(p.text_secondary).into_any_element(), *width)))
                    .when(heat_column, |d| d.child(cell(div().px(px(4.)).rounded(px(3.)).bg(heat(&x).opacity(0.35)).child(days_word(x.days)).into_any_element(), 40.)))
                    .into_any_element(),
            );
        }
    }
    v_flex().size_full().child(head).child(under(s, w, rows, ix)).into_any_element()
}

/// The list, with the room under its last file.
fn under(s: &Settings, _: &Scene, rows: Vec<AnyElement>, ix: usize) -> AnyElement {
    v_flex()
        .id(("live-list", ix))
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .children(rows)
        .child(
            div()
                .id(("live-empty", ix))
                .relative()
                .w_full()
                .flex_1()
                .min_h(px(if s.scroll_past_end { 150. } else { 26. }))
                .child(spot(Spot::Empty))
                .on_click({
                    let up = s.double_click_up;
                    move |ev, window, cx| {
                        if up && ev.click_count() == 2 {
                            click(Act::Up, window, cx);
                        }
                    }
                }),
        )
        .into_any_element()
}

fn days_word(days: u32) -> String {
    match days {
        0 => t!("Bugün").to_string(),
        d if d < 365 => t!("{x} gün").replace("{x}", &d.to_string()),
        d => t!("{x} yıl").replace("{x}", &(d / 365).max(1).to_string()),
    }
}

/// The picture of a file in the grid, in a box `size` wide.
fn thumbnail(p: &Palette, s: &Settings, w: &Scene, x: &Sample, size: f32) -> AnyElement {
    let icon = |d: Div| d.child(small_icon(p, s, x, size * 0.62));
    let framed = || div().relative().size(px(size)).flex().items_center().justify_center();
    let has_picture = matches!(x.kind, Kind::Picture | Kind::Pixels | Kind::Video) || x.key == "photos";
    let hides_folder = x.kind == Kind::Folder && s.hide_folder_thumbnails;
    let badge = |d: Div| {
        d.when(s.thumb_app_badge && x.kind != Kind::Folder, |d| {
            d.child(div().absolute().right(px(1.)).bottom(px(1.)).size(px((size * 0.26).max(9.))).rounded(px(3.)).bg(p.accent).flex().items_center().justify_center().child(picture(L::Image, (size * 0.17).max(6.), p.accent_text)))
        })
    };
    if x.kind == Kind::Sound && s.show_thumbnails && s.sound_waves {
        let played = if w.playing { 0.55 } else { 0. };
        const WAVE: [f32; 14] = [0.2, 0.45, 0.8, 0.55, 0.3, 0.65, 1., 0.7, 0.4, 0.75, 0.5, 0.85, 0.35, 0.2];
        let bars = WAVE.iter().enumerate().map(|(i, h)| {
            let on = (i as f32 / WAVE.len() as f32) < played;
            div().w(px((size / 30.).max(1.5))).h(px(size * 0.6 * h)).rounded_full().bg(if on { p.accent } else { p.text.opacity(0.45) })
        });
        return badge(framed().child(h_flex().gap(px((size / 60.).max(1.))).items_center().children(bars))).into_any_element();
    }
    if !s.show_thumbnails || !has_picture || hides_folder || w.loading {
        let windows = w.loading && s.windows_placeholder_icons != PlaceholderIconsPref::Off;
        return icon(framed()).when(windows, |d| d.child(div().absolute().right(px(2.)).top(px(2.)).child(picture(L::AppWindow, size * 0.22, p.accent)))).into_any_element();
    }
    if x.key == "photos" {
        // (a folder's picture: its own shape with a file's picture looking out)
        return framed()
            .child(picture(L::Folder, size * 0.9, p.accent))
            .child(div().absolute().left(relative(0.28)).top(relative(0.36)).child(landscape(size * 0.46, size * 0.3, 0.3)))
            .into_any_element();
    }
    if x.kind == Kind::Pixels {
        let side = if s.thumb_real_size { size * 0.3 } else { size * 0.82 };
        return badge(framed().child(pixels(side, s.thumb_sharp_pixels))).into_any_element();
    }
    let at = w.scrub.filter(|_| x.kind == Kind::Video).unwrap_or(0.3);
    let art = div().relative().child(landscape(size * 0.96, size * 0.66, at));
    let video = x.kind == Kind::Video && s.video_badge && w.scrub.is_none();
    let mark = |k: f32| div().size(px(size * k)).rounded_full().bg(gpui::black().opacity(0.6)).flex().items_center().justify_center().child(picture(L::Play, size * k * 0.55, gpui::white()));
    let art = art
        .when(video && !s.video_badge_corner, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(mark(0.36))))
        .when(video && s.video_badge_corner, |d| d.child(div().absolute().left(px(3.)).bottom(px(3.)).child(mark(0.2))))
        .when_some(w.scrub.filter(|_| x.kind == Kind::Video), |d, at| d.child(div().absolute().left_0().bottom_0().h(px(3.)).w(relative(at)).bg(p.accent)));
    badge(framed().child(art)).into_any_element()
}

/// A picture of hills under a sun; `at` moves the sun across it (another moment of the video).
fn landscape(w: f32, h: f32, at: f32) -> AnyElement {
    div()
        .relative()
        .w(px(w))
        .h(px(h))
        .rounded(px(3.))
        .overflow_hidden()
        .bg(rgb(0x6FB7E8))
        .child(div().absolute().left(relative(0.08 + at * 0.7)).top(relative(0.14)).size(px(h * 0.26)).rounded_full().bg(rgb(0xFFE08A)))
        .child(div().absolute().left(relative(-0.15)).top(relative(0.55)).w(relative(0.8)).h(relative(0.9)).rounded_full().bg(rgb(0x4C9A62)))
        .child(div().absolute().left(relative(0.4)).top(relative(0.66)).w(relative(0.9)).h(relative(0.9)).rounded_full().bg(rgb(0x357A4C)))
        .into_any_element()
}

/// A tiny picture enlarged: with hard edges, or washed into its neighbours.
fn pixels(side: f32, sharp: bool) -> AnyElement {
    const ART: [&str; 6] = [".rrrr.", "rrwwrr", "rwrrwr", "rrrrrr", ".wwww.", ".w..w."];
    let one = side / 6.;
    v_flex()
        .size(px(side))
        .children(ART.iter().map(|row| {
            h_flex().children(row.chars().map(|c| {
                let color: Hsla = match c {
                    'r' => rgb(0xE8505B).into(),
                    'w' => rgb(0xFFF1D6).into(),
                    _ => gpui::transparent_black(),
                };
                div().size(px(one)).bg(if sharp { color } else { color.opacity(color.a * 0.6) }).when(!sharp, |d| d.rounded(px(one / 2.)))
            }))
        }))
        .into_any_element()
}

fn grid(p: &Palette, s: &Settings, w: &Scene, files: &[Sample], active: bool, ix: usize) -> AnyElement {
    const TILE: [f32; 8] = [42., 50., 62., 80., 104., 134., 166., 200.];
    let size = TILE[usize::from(s.default_grid_size.min(7))];
    let gap = if s.compact_items { 2. } else { 8. };
    let lines = s.tile_name_lines.clamp(2, 4);
    let mut n = 0;
    let mut rows: Vec<AnyElement> = Vec::new();
    for (heading, of) in grouped(files, s, crate::settings_view::group_ix(&s.default_group)) {
        if let Some(h) = heading {
            rows.push(div().pt(px(5.)).px(px(8.)).flex_shrink_0().text_size(px(9.5)).text_color(p.accent).child(h).into_any_element());
        }
        let tiles: Vec<AnyElement> = of
            .into_iter()
            .map(|x| {
                n += 1;
                let selected = active && w.selected == Some(x.key);
                // (one long name, or the lines of a name would show nothing)
                let long = if x.key == "budget" { "budget for the summer trip to the coast.xlsx" } else { x.name };
                let name: SharedString = name_of(long, x.kind == Kind::Link, x.kind == Kind::Folder, s).into();
                pressed(x, s, if ix == 0 { "live-tile" } else { "live-tile-b" }, n)
                    .map(|d| if s.grid_fill_width { d.flex_1().min_w(px(size + 12.)) } else { d.w(px(size + 12.)).flex_shrink_0() })
                    .p(px(3.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(if s.compact_items { 0. } else { 3. }))
                    .rounded(px(5.))
                    .when_some(fill(p, s, &x, selected), |d, c| d.bg(c))
                    .when(x.hidden, |d| d.opacity(0.55))
                    .child(thumbnail(p, s, w, &x, size))
                    .child(div().w_full().text_center().text_size(px(9.5)).line_clamp(usize::from(lines)).text_ellipsis().child(name))
                    .when(s.tile_size_line, |d| d.child(div().text_size(px(8.5)).text_color(p.text_secondary).child(size_shown(&x, s, SizeUnit::Auto))))
                    .when(s.show_checkboxes, |d| d.child(div().absolute().left(px(3.)).top(px(3.)).child(check(p, selected))))
                    .into_any_element()
            })
            .collect();
        rows.push(h_flex().w_full().flex_shrink_0().flex_wrap().items_start().p(px(6.)).gap(px(gap)).when(s.grid_center, |d| d.justify_center()).children(tiles).into_any_element());
    }
    v_flex().size_full().when(s.parent_row, |d| d.child(up_row(p, 18.))).child(under(s, w, rows, ix)).into_any_element()
}

/// The List and Cards views: names (with their type and size on a card) that fill rows.
fn plain(p: &Palette, s: &Settings, w: &Scene, files: &[Sample], active: bool, ix: usize, cards: bool) -> AnyElement {
    let tiles = files.iter().enumerate().map(|(n, x)| {
        let selected = active && w.selected == Some(x.key);
        pressed(*x, s, if cards { "live-card" } else { "live-name" }, n + ix * 100)
            .w(relative(0.48))
            .h(px(if cards { 34. } else { 18. }))
            .px(px(6.))
            .flex()
            .gap(px(6.))
            .items_center()
            .rounded(px(4.))
            .when(cards, |d| d.border_1().border_color(line(p)))
            .when_some(fill(p, s, x, selected), |d, c| d.bg(c))
            .child(small_icon(p, s, x, if cards { 18. } else { 11. }))
            .child(
                v_flex()
                    .min_w_0()
                    .child(word(name_of(x.name, x.kind == Kind::Link, x.kind == Kind::Folder, s)))
                    .when(cards, |d| d.child(word(format!("{}  {}", type_word(x), size_shown(x, s, SizeUnit::Auto))).text_size(px(8.5)).text_color(p.text_secondary))),
            )
    });
    let rows = vec![h_flex().w_full().flex_shrink_0().flex_wrap().p(px(6.)).gap(px(4.)).children(tiles).into_any_element()];
    under(s, w, rows, ix)
}

fn columns(p: &Palette, s: &Settings, files: &[Sample]) -> AnyElement {
    let one = |rows: Vec<(L, String, bool)>| {
        v_flex().flex_1().min_w_0().h_full().p(px(4.)).border_r_1().border_color(line(p)).children(rows.into_iter().map(|(icon, name, on)| {
            h_flex()
                .h(px(20.))
                .px(px(5.))
                .gap(px(5.))
                .items_center()
                .rounded(px(3.))
                .when(on, |d| d.bg(p.selection))
                .child(picture(icon, 10., if icon == L::Folder { p.accent } else { p.text_secondary }))
                .child(word(name).flex_1())
                .when(icon == L::Folder, |d| d.child(picture(L::ChevronRight, 8., p.text_tertiary)))
        }))
    };
    let folder = |name: &str, on: bool| (L::Folder, name.to_string(), on);
    let mine: Vec<_> = files.iter().map(|x| (icon_of(x), name_of(x.name, x.kind == Kind::Link, x.kind == Kind::Folder, s), x.key == "projects" && !s.column_view_open_unselected)).collect();
    h_flex()
        .size_full()
        .items_start()
        .when(!s.column_view_start_at_folder, |d| d.child(one(vec![folder("Mia", true)])).child(one(vec![folder(crate::i18n::t(super::DOCUMENTS), true), folder(crate::i18n::t(PICTURES), false), folder(crate::i18n::t(HOME), false)])))
        .child(one(mine))
        .when(!s.column_view_open_unselected || s.column_view_keep_open, |d| d.child(one(vec![(L::FileText, "plan.txt".into(), false), (L::Image, "logo.png".into(), false)])))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &Settings) -> Vec<&'static str> {
        shown(s, &Scene::new(&[super::super::DOCUMENTS])).into_iter().map(|x| x.key).collect()
    }

    fn plain_settings() -> Settings {
        Settings {
            show_hidden: false,
            show_system_files: false,
            show_dot_files: false,
            hide_names: false,
            default_sort: SortKey::Name,
            default_sort_desc: false,
            folders_first: true,
            folders_first_by_name_only: false,
            folders_follow_sort: false,
            ..Default::default()
        }
    }

    #[test]
    fn hidden_files_come_with_their_settings() {
        let mut s = plain_settings();
        assert!(!keys(&s).contains(&"config") && !keys(&s).contains(&"desktop"));
        s.show_dot_files = true;
        assert!(keys(&s).contains(&"config"));
        s.show_hidden = true;
        assert!(!keys(&s).contains(&"desktop"));
        s.show_system_files = true;
        assert!(keys(&s).contains(&"desktop"));
        s.hide_names = true;
        s.hide_name_list = "*.mp3; notes*".into();
        assert!(!keys(&s).contains(&"song") && !keys(&s).contains(&"notes"));
    }

    #[test]
    fn folders_stand_where_the_sorting_puts_them() {
        let mut s = plain_settings();
        assert_eq!(keys(&s)[..2], ["photos", "projects"]);
        s.default_sort_desc = true;
        assert_eq!(keys(&s)[..2], ["projects", "photos"]);
        s.folders_follow_sort = true;
        assert_eq!(keys(&s).last(), Some(&"photos"));
        s.folders_follow_sort = false;
        s.default_sort = SortKey::Size;
        s.default_sort_desc = false;
        s.folders_first_by_name_only = true;
        assert_eq!(keys(&s).last(), Some(&"projects"));
    }

    #[test]
    fn names_and_sizes_are_written_as_the_settings_say() {
        let mut s = Settings { show_extensions: true, hide_shortcut_extensions: true, ..Default::default() };
        assert_eq!(name_of("notes.txt", false, false, &s), "notes.txt");
        assert_eq!(name_of("Website.url", true, false, &s), "Website");
        s.show_extensions = false;
        assert_eq!(name_of("notes.txt", false, false, &s), "notes");
        assert_eq!(name_of(".config", false, true, &s), ".config");
        assert_eq!(size_word(2048, SizeUnit::Kb), "2.00 KB");
        assert_eq!(size_word(2048, SizeUnit::Bytes), "2048 B");
    }
}
