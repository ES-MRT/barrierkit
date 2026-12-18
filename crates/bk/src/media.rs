use crate::elements::{Overrides, forward_container, forward_key, forward_overrides};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ctdesign::{MEDIA, Rgba};
use freya_core::elements::image::ImageHandle;
use freya_core::prelude::*;
use torin::prelude::{Direction, Gaps, Size};

use crate::controls::{dimmed, shadowed};
pub use crate::glass::{Material, TopGlass};
use crate::interaction::{control_state, use_interaction};
use crate::level::use_pressed_scale;
use crate::style::{Palette, text_style};
use crate::styles::{
    LayoutDirection, MediaButtonStyle, Painted, Paints, RoundButtonStyle, Theme, resolve,
};
use crate::symbol::{Symbol, symbol};
use crate::theme::color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrimEdge {
    Leading,
    Bottom,
}

pub fn ground() -> Rgba {
    crate::backdrop::tinted().map_or_else(
        || Palette::current().window_background,
        |backdrop| backdrop.average(),
    )
}

pub struct Scrim(Rect);

impl Scrim {
    pub fn new(edge: ScrimEdge) -> Self {
        Self(scrim(edge))
    }
}

forward_container!(Scrim);

fn scrim(edge: ScrimEdge) -> Rect {
    let window = ground();
    // Freya measures gradient angles from top to bottom, turning clockwise: 270° runs left to right.
    let (angle, stops) = match edge {
        ScrimEdge::Leading => (270.0, MEDIA.scrim_side),
        ScrimEdge::Bottom => (0.0, MEDIA.scrim_bottom),
    };
    let gradient = stops.iter().fold(
        LinearGradient::new().angle(angle),
        |gradient, &(at, alpha)| gradient.stop((color(Rgba { a: alpha, ..window }), at * 100.0)),
    );
    rect().background(gradient).interactive(Interactive::No)
}

#[derive(PartialEq)]
pub struct MediaButton {
    label: Cow<'static, str>,
    symbol: Option<Symbol>,
    on_press: Option<Callback<(), ()>>,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl MediaButton {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            symbol: None,
            on_press: None,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(MediaButtonStyle) -> MediaButtonStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }
}

forward_overrides!(MediaButton);

forward_key!(MediaButton);

impl Component for MediaButton {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: MediaButtonStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let scale = use_pressed_scale(interaction.pressed(), style.pressed_scale, style.animation);
        let on_press = self.on_press.clone();
        let radius =
            style
                .shape
                .corner_radius(style.height, style.height, LayoutDirection::LeftToRight);
        let font = style.font;
        let button = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(self.label.clone())
            .height(Size::px(style.height))
            .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
            .corner_radius(radius)
            .direction(Direction::Horizontal)
            .spacing(style.icon_gap)
            .center()
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .maybe(scale != 1.0, |el| el.scale(scale))
            .map(on_press, |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .maybe_child(self.symbol.map(|icon| {
                symbol(
                    icon,
                    style.icon_size,
                    paints.color(style.label.resolve(state)),
                )
            }))
            .child(
                label()
                    .text(self.label.clone())
                    .with(|el| text_style(el, font))
                    .max_lines(1)
                    .color(paints.fill(&style.label)),
            );
        let root = interaction.focus_ring(
            dimmed(shadowed(button, &style.shadows), style.opacity),
            radius.top_left(),
        );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct RoundButton {
    symbol: Symbol,
    label: Cow<'static, str>,
    selected: bool,
    on_press: Option<Callback<(), ()>>,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl RoundButton {
    pub fn new(symbol: Symbol, label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            symbol,
            label: label.into(),
            selected: false,
            on_press: None,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(RoundButtonStyle) -> RoundButtonStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_press(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_press = Some(callback.into());
        self
    }
}

forward_overrides!(RoundButton);

forward_key!(RoundButton);

impl Component for RoundButton {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: RoundButtonStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let scale = use_pressed_scale(interaction.pressed(), style.pressed_scale, style.animation);
        let on_press = self.on_press.clone();
        let (fill, ink) = if self.selected {
            (&style.selected, &style.selected_icon)
        } else {
            (&style.background, &style.icon)
        };
        let size = style.size;
        let radius = style
            .shape
            .corner_radius(size, size, LayoutDirection::LeftToRight);
        let button = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(&*self.label)
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(radius)
            .center()
            .painted(&paints, fill)
            .bordered(&paints, style.border.as_ref())
            .maybe(scale != 1.0, |el| el.scale(scale))
            .map(on_press, |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .child(symbol(
                self.symbol,
                style.icon_size,
                paints.color(ink.resolve(state)),
            ));
        let root = interaction.focus_ring(
            dimmed(shadowed(button, &style.shadows), style.opacity),
            radius.top_left(),
        );
        self.overrides.apply(root)
    }
}

const ARTWORK_CACHE_CAPACITY: usize = 32;
// The header gives the size before decoding: a 20 000 × 20 000 scan would take 1.6 GB, as simple's MAX_IMAGE_PIXELS.
const MAX_ARTWORK_PIXELS: u64 = 1 << 26;

type ArtworkKey = (PathBuf, Option<SystemTime>);

thread_local! {
    static ARTWORK_CACHE: RefCell<HashMap<ArtworkKey, ImageHandle>> = RefCell::new(HashMap::new());
}

pub fn use_artwork(path: PathBuf) -> State<Option<ImageHandle>> {
    let mut artwork = use_state(|| cached(&path).1);
    let mut loading = use_state(|| None::<TaskHandle>);
    let path = use_reactive(&path);
    use_hook(move || {
        Effect::create_sync_with_gen(move |generation| {
            let path = path.read().clone();
            let (key, found) = cached(&path);
            if let Some(previous) = loading.write().take() {
                previous.cancel();
            }
            if found.is_none() {
                let load = move || std::fs::read(&path).ok();
                loading.set(Some(load_artwork(artwork, Some(key), load)));
            }
            if generation > 0 {
                artwork.set(found);
            }
        })
    });
    artwork
}

fn cached(path: &Path) -> (ArtworkKey, Option<ImageHandle>) {
    let modified = std::fs::metadata(path)
        .and_then(|file| file.modified())
        .ok();
    let key = (path.to_path_buf(), modified);
    let found = ARTWORK_CACHE.with(|cache| cache.borrow().get(&key).cloned());
    (key, found)
}

type Job = Box<dyn FnOnce() + Send>;
type Worker = std::sync::OnceLock<Option<std::sync::mpsc::Sender<Job>>>;

const WORKERS: usize = 3;

// A grid of covers would otherwise start one thread per cover at once; a few workers keep one slow load from blocking the rest.
fn run_on(worker: &'static Worker, name: &str, job: impl FnOnce() + Send + 'static) {
    let worker = worker.get_or_init(|| {
        let (jobs, queue) = std::sync::mpsc::channel::<Job>();
        let queue = std::sync::Arc::new(std::sync::Mutex::new(queue));
        let started = (0..WORKERS)
            .filter(|index| {
                let queue = queue.clone();
                std::thread::Builder::new()
                    .name(format!("{name}-{index}"))
                    .spawn(move || {
                        std::iter::from_fn(|| queue.lock().ok()?.recv().ok()).for_each(|job| job())
                    })
                    .is_ok()
            })
            .count();
        (started > 0).then_some(jobs)
    });
    if let Some(worker) = worker {
        let _ = worker.send(Box::new(job));
    }
}

fn fetch_in_background(job: impl FnOnce() + Send + 'static) {
    static FETCH: Worker = Worker::new();
    run_on(&FETCH, "barrier-fetch", job);
}

pub(crate) fn decode_in_background(job: impl FnOnce() + Send + 'static) {
    static DECODE: Worker = Worker::new();
    run_on(&DECODE, "barrier-artwork", job);
}

fn load_artwork(
    mut artwork: State<Option<ImageHandle>>,
    key: Option<ArtworkKey>,
    load: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
) -> TaskHandle {
    let (sender, receiver) = futures_channel::oneshot::channel();
    fetch_in_background(move || {
        if sender.is_canceled() {
            return;
        }
        let Some(bytes) = load() else {
            return;
        };
        decode_in_background(move || {
            if sender.is_canceled() {
                return;
            }
            let decoded = freya_engine::prelude::Image::from_encoded(
                freya_engine::prelude::Data::new_copy(&bytes),
            )
            .filter(|image| (image.width() as u64) * (image.height() as u64) <= MAX_ARTWORK_PIXELS)
            .and_then(|image| image.make_raster_image(None, None))
            .map(|image| ImageHandle::new(image, Bytes::new()));
            let _ = sender.send(decoded);
        });
    });
    spawn(async move {
        if let Ok(Some(handle)) = receiver.await {
            if let Some(key) = key {
                remember_artwork(key, handle.clone());
            }
            artwork.set(Some(handle));
        }
    })
}

fn remember_artwork(key: ArtworkKey, handle: ImageHandle) {
    ARTWORK_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= ARTWORK_CACHE_CAPACITY
            && let Some(evicted) = cache.keys().next().cloned()
        {
            cache.remove(&evicted);
        }
        cache.insert(key, handle);
    });
}
