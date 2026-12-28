//! Videos and 3D models in the grid that move with the pointer (Settings › Appearance, off by default): sliding over a video's tile
//! goes through its pictures from the first to the last, sliding over a model's turns it once around.
//!
//! A video's pictures come from the thumbnail helper's process (`video_thumb::frame`), a model's from F3D (`f3d::turn`). Nothing runs
//! while the pointer is still: each move asks for the picture at its place, one at a time, always the one asked for last.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::*;
use rf_core::Entry;

use crate::theme::Palette;

/// The pointer rests this long before anything is opened, so that crossing the grid costs nothing.
const REST: Duration = Duration::from_millis(140);
/// Places along a video's tile.
const STEPS: f32 = 120.0;
/// Turned models kept, for coming back to one (2 to 14 MB each at the usual tile sizes).
const MODELS_KEPT: usize = 4;
const BAR: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Video,
    Model,
}

type Pictures = Vec<Arc<RenderImage>>;

struct Hovered {
    path: PathBuf,
    kind: Kind,
    view: EntityId,
    serial: u64,
    /// Rested on: from now on moves ask for pictures.
    open: bool,
    /// The tile's picture box: its left edge and width.
    drawn: Rc<Cell<(f32, f32)>>,
    /// Pixels a video's picture is made for.
    side: Rc<Cell<u32>>,
    pointer: f32,
    /// Where the pointer was when a model could first be turned: there it stands as in its thumbnail.
    from: f32,
    shown: Option<(i32, Arc<RenderImage>)>,
    busy: bool,
    /// The file gives no pictures: its thumbnail stays.
    none: bool,
    turn: Pictures,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    hovered: Option<Hovered>,
    serial: u64,
    models: Vec<(ModelKey, Pictures)>,
}
impl Global for State {}

/// The file, when it was changed, and the pictures' size.
type ModelKey = (PathBuf, Option<std::time::SystemTime>, u32);

pub fn kind_of(e: &Entry) -> Option<Kind> {
    if e.is_dir() || e.is_cloud_placeholder() {
        return None;
    }
    if crate::f3d::turns(&e.ext) {
        return Some(Kind::Model);
    }
    (crate::icons::category(e) == crate::icons::Category::Video && crate::video_thumb::handles(Path::new(&*e.name))).then_some(Kind::Video)
}

/// The tile of `path` with the picture at the pointer over `visual`; `visual` as it is for a tile the pointer is not on.
pub fn over(path: &Path, visual: AnyElement, width: Pixels, height: Pixels, p: &Palette, cx: &mut App) -> AnyElement {
    let Some(h) = cx.default_global::<State>().hovered.as_ref().filter(|h| h.path == path) else { return visual };
    let (drawn, side) = (h.drawn.clone(), h.side.clone());
    let picture = h.shown.as_ref().map(|(_, im)| im.clone());
    let place = (h.kind == Kind::Video && picture.is_some()).then(|| h.step() as f32 / STEPS);
    let measure = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            drawn.set((f32::from(bounds.origin.x), f32::from(bounds.size.width)));
            side.set((f32::from(bounds.size.width.max(bounds.size.height)) * window.scale_factor()).ceil() as u32);
        },
    )
    .absolute()
    .size_full();
    let accent = p.accent;
    let path = path.to_path_buf();
    div()
        .relative()
        .w(width)
        .h(height)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(measure)
        .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| pointer_moved(&path, f32::from(ev.position.x), cx))
        .map(|d| match picture {
            Some(im) => d.child(img(im).size_full().object_fit(ObjectFit::Contain)),
            None => d.child(visual),
        })
        .when_some(place, |d, place| {
            d.child(
                div().absolute().left_0().bottom_0().w_full().h(px(BAR)).rounded_full().bg(gpui::black().opacity(0.45)).child(
                    div().h_full().w(relative(place)).rounded_full().bg(accent),
                ),
            )
        })
        .into_any_element()
}

/// The pointer came onto a tile, at `x` in the window.
pub fn enter(path: PathBuf, kind: Kind, x: f32, view: EntityId, cx: &mut App) {
    if cx.default_global::<State>().hovered.as_ref().is_some_and(|h| h.path == path) {
        return;
    }
    stop(cx);
    let st = cx.default_global::<State>();
    st.serial += 1;
    let serial = st.serial;
    st.hovered = Some(Hovered {
        path,
        kind,
        view,
        serial,
        open: false,
        drawn: Rc::default(),
        side: Rc::default(),
        pointer: x,
        from: x,
        shown: None,
        busy: false,
        none: false,
        turn: Vec::new(),
        cancel: Arc::default(),
    });
    cx.notify(view);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(REST).await;
        cx.update(|cx| {
            let Some(h) = current(serial, cx) else { return };
            h.open = true;
            match h.kind {
                Kind::Video => next_frame(serial, cx),
                Kind::Model => read_turn(serial, cx),
            }
        });
    })
    .detach();
}

/// The pointer left a tile.
pub fn leave(path: &Path, cx: &mut App) {
    if cx.default_global::<State>().hovered.as_ref().is_some_and(|h| h.path == path) {
        stop(cx);
    }
}

/// The tile is its thumbnail again, until the pointer comes onto one the next time.
pub fn stop(cx: &mut App) {
    let Some(h) = cx.default_global::<State>().hovered.take() else { return };
    h.cancel.store(true, Ordering::Relaxed);
    // (a model's pictures are the kept ones: `keep` lets those go)
    if h.kind == Kind::Video {
        release(h.shown.map(|(_, im)| im), cx);
    }
    cx.notify(h.view);
}

fn current(serial: u64, cx: &mut App) -> Option<&mut Hovered> {
    cx.default_global::<State>().hovered.as_mut().filter(|h| h.serial == serial)
}

fn pointer_moved(path: &Path, x: f32, cx: &mut App) {
    let Some(h) = cx.default_global::<State>().hovered.as_mut().filter(|h| h.path == path) else { return };
    h.pointer = x;
    if !h.open {
        return;
    }
    let serial = h.serial;
    match h.kind {
        Kind::Video => next_frame(serial, cx),
        Kind::Model => turn_to_pointer(serial, cx),
    }
}

impl Hovered {
    /// The picture the pointer asks for.
    fn step(&self) -> i32 {
        let (left, width) = self.drawn.get();
        match self.kind {
            Kind::Video => video_step(self.pointer, left, width),
            Kind::Model => model_step(self.pointer - self.from, width),
        }
    }
}

fn video_step(x: f32, left: f32, width: f32) -> i32 {
    if width <= 0.0 {
        return 0;
    }
    (((x - left) / width).clamp(0.0, 1.0) * STEPS).round() as i32
}

/// One tile's width is once around. The model follows the hand: its front goes the way the pointer goes.
fn model_step(moved: f32, width: f32) -> i32 {
    if width <= 0.0 {
        return 0;
    }
    let turn = crate::f3d::TURN as i32;
    (-(moved / width * turn as f32).round() as i32).rem_euclid(turn)
}

fn next_frame(serial: u64, cx: &mut App) {
    let Some(h) = current(serial, cx) else { return };
    let step = h.step();
    if h.busy || h.none || h.shown.as_ref().is_some_and(|(s, _)| *s == step) {
        return;
    }
    h.busy = true;
    let (path, side, place) = (h.path.clone(), h.side.get().clamp(96, 1024), step as f32 / STEPS);
    cx.spawn(async move |cx| {
        let got = cx.background_spawn(async move { crate::video_thumb::frame(&path, side, place).and_then(|b| crate::image_cache::to_render_image(&b)) }).await;
        cx.update(|cx| {
            let Some(h) = current(serial, cx) else { return };
            h.busy = false;
            h.none = got.is_none();
            let view = h.view;
            let Some(im) = got else { return };
            let old = h.shown.replace((step, im));
            release(old.map(|(_, im)| im), cx);
            cx.notify(view);
            // (the pointer may have gone on meanwhile)
            next_frame(serial, cx);
        });
    })
    .detach();
}

fn read_turn(serial: u64, cx: &mut App) {
    let Some(h) = current(serial, cx) else { return };
    let (path, cancel, side) = (h.path.clone(), h.cancel.clone(), h.side.get().clamp(96, 384));
    cx.spawn(async move |cx| {
        let of = path.clone();
        let changed = cx.background_spawn(async move { std::fs::metadata(&of).and_then(|m| m.modified()).ok() }).await;
        let key: ModelKey = (path, changed, side);
        let kept = cx.update(|cx| cx.default_global::<State>().models.iter().find(|(k, _)| *k == key).map(|(_, t)| t.clone()));
        let turn = match kept {
            Some(turn) => turn,
            None => {
                let of = key.0.clone();
                let read = cx.background_spawn(async move { crate::f3d::turn(&of, side, &cancel).map(|t| t.into_iter().map(picture).collect::<Pictures>()) }).await;
                let Some(turn) = read else { return };
                turn
            }
        };
        cx.update(|cx| {
            keep(key, turn.clone(), cx);
            let Some(h) = current(serial, cx) else { return };
            h.turn = turn;
            h.from = h.pointer;
            turn_to_pointer(serial, cx);
        });
    })
    .detach();
}

fn picture(mut p: image::RgbaImage) -> Arc<RenderImage> {
    crate::icon_theme::to_bgra(p.as_mut());
    Arc::new(RenderImage::new(vec![image::Frame::new(p)]))
}

fn turn_to_pointer(serial: u64, cx: &mut App) {
    let Some(h) = current(serial, cx) else { return };
    let step = h.step();
    if h.shown.as_ref().is_some_and(|(s, _)| *s == step) {
        return;
    }
    let Some(im) = h.turn.get(step as usize).cloned() else { return };
    h.shown = Some((step, im));
    let view = h.view;
    cx.notify(view);
}

/// Keeps a model's turn, the last used one last.
fn keep(key: ModelKey, turn: Pictures, cx: &mut App) {
    let st = cx.default_global::<State>();
    st.models.retain(|(k, _)| *k != key);
    st.models.push((key, turn));
    if st.models.len() > MODELS_KEPT {
        let (_, old) = st.models.remove(0);
        release(old, cx);
    }
}

/// Takes pictures out of the windows' atlases, once the update that may still draw them is over (see `ImageCache::release_evicted`).
fn release(pictures: impl IntoIterator<Item = Arc<RenderImage>>, cx: &mut App) {
    let pictures: Pictures = pictures.into_iter().collect();
    if pictures.is_empty() {
        return;
    }
    cx.defer(move |cx| {
        for im in pictures {
            cx.drop_image(im, None);
        }
    });
}

#[cfg(test)]
mod tests {
    // (named one by one: `gpui::*` would bring its own `#[test]`)
    use super::{Kind, STEPS, kind_of, model_step, video_step};
    use crate::f3d::TURN;

    #[test]
    fn a_video_goes_from_edge_to_edge() {
        assert_eq!(video_step(100.0, 100.0, 200.0), 0);
        assert_eq!(video_step(200.0, 100.0, 200.0), (STEPS / 2.0) as i32);
        assert_eq!(video_step(900.0, 100.0, 200.0), STEPS as i32);
        assert_eq!(video_step(150.0, 0.0, 0.0), 0, "not drawn yet");
    }

    #[test]
    fn a_model_turns_once_over_a_tile_both_ways() {
        let turn = TURN as i32;
        assert_eq!(model_step(0.0, 200.0), 0);
        assert_eq!(model_step(200.0, 200.0), 0);
        assert_eq!(model_step(50.0, 200.0), turn * 3 / 4);
        assert_eq!(model_step(-50.0, 200.0), turn / 4);
    }

    #[test]
    fn only_videos_and_models_move() {
        let file = |name: &str| rf_core::Entry::new(name, rf_core::EntryKind::File, 1, 0, 0, 0);
        assert_eq!(kind_of(&file("a.mp4")), Some(Kind::Video));
        assert_eq!(kind_of(&file("a.FBX")), Some(Kind::Model));
        assert_eq!(kind_of(&file("a.png")), None);
        assert_eq!(kind_of(&rf_core::Entry::new("a.glb", rf_core::EntryKind::Dir, 0, 0, 0, 0)), None);
    }
}
