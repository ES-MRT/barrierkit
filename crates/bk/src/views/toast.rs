use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use accesskit::Live;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Gaps, Position, Size};

use crate::animation::{use_reduced_motion, with_animation};
use crate::controls::Button;
use crate::elements::{HStack, Text, forward_key};
use crate::glass_container::Glass;
use crate::i18n::text;
use crate::menu::measure_text_weight;
use crate::modifiers::{StyleModifiers, ViewModifiers};
use crate::platform::use_owned_timers;
use crate::styles::{
    ButtonStyle, ControlState, Edge, ImageStyle, Role, ShapeStyle, StateValue, Theme, ToastStyle,
    resolve,
};
use crate::symbol::{Image, Symbol};
use crate::transition::{Presence, Transition};

/// A short message with an optional button, shown by a [`ToastQueue`].
#[derive(Clone, PartialEq)]
pub struct Toast {
    id: u64,
    title: Cow<'static, str>,
    button: Option<(Cow<'static, str>, Callback<(), ()>)>,
}

impl Toast {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        thread_local!(static LAST: Cell<u64> = const { Cell::new(0) });
        LAST.set(LAST.get() + 1);
        Self {
            id: LAST.get(),
            title: title.into(),
            button: None,
        }
    }

    /// Its own by default. A toast with the id of a queued one updates it.
    pub fn with_id(mut self, id: u64) -> Self {
        self.id = id;
        self
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Pressing it also dismisses the toast.
    pub fn button(
        mut self,
        title: impl Into<Cow<'static, str>>,
        on_press: impl Into<Callback<(), ()>>,
    ) -> Self {
        self.button = Some((title.into(), on_press.into()));
        self
    }
}

impl<T: Into<Cow<'static, str>>> From<T> for Toast {
    fn from(title: T) -> Self {
        Self::new(title)
    }
}

/// The toasts of a [`Toasts`] view, first the one on screen. Views inside it take it with [`use_toasts`].
#[derive(Clone, Copy, PartialEq)]
pub struct ToastQueue {
    toasts: State<Vec<Toast>>,
}

impl ToastQueue {
    /// Shows `toast` after those that wait, or puts it in the place of the one with its id.
    pub fn show(self, toast: impl Into<Toast>) {
        let toast = toast.into();
        self.change(
            |toasts| match toasts.iter_mut().find(|queued| queued.id == toast.id) {
                Some(queued) => *queued = toast,
                None => toasts.push(toast),
            },
        );
    }

    /// Shows `toast` at once; the toast it interrupts comes back afterwards.
    pub fn interrupt(self, toast: impl Into<Toast>) {
        self.change(|toasts| toasts.insert(0, toast.into()));
    }

    pub fn contains(self, id: u64) -> bool {
        self.toasts.read().iter().any(|toast| toast.id == id)
    }

    pub fn dismiss(self, id: u64) {
        self.change(|toasts| toasts.retain(|toast| toast.id != id));
    }

    pub fn dismiss_all(self) {
        self.change(Vec::clear);
    }

    fn change(mut self, change: impl FnOnce(&mut Vec<Toast>)) {
        change(&mut self.toasts.write());
    }
}

/// The queue of the [`Toasts`] around this view.
pub fn use_toasts() -> ToastQueue {
    use_consume::<ToastQueue>()
}

/// Shows toasts, one at a time, over the bottom of `content` and hands it their queue.
#[derive(PartialEq)]
pub struct Toasts {
    content: Element,
    style: Theme,
    key: DiffKey,
}

impl Toasts {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_element(),
            style: Theme::tengen(),
            key: DiffKey::None,
        }
    }

    pub fn style(mut self, restyle: impl Fn(ToastStyle) -> ToastStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_key!(Toasts);

impl Component for Toasts {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: ToastStyle = resolve(&self.style);
        let toasts = use_state(Vec::new);
        let queue = use_hook(|| {
            provide_context(ToastQueue { toasts });
            ToastQueue { toasts }
        });
        let current = toasts.read().first().cloned();
        // Two places by turns, so a toast that leaves and the one that replaces it move at the same time.
        let place = use_hook(|| Rc::new(Cell::new((0usize, None::<u64>))));
        let (mut taken, last) = place.get();
        let shown = current.as_ref().map(|toast| toast.id);
        if shown != last {
            if shown.is_some() {
                taken = 1 - taken;
            }
            place.set((taken, shown));
            with_animation(style.animation, || ());
        }
        let transition = match *use_reduced_motion().read() {
            true => Transition::OPACITY,
            false => Transition::move_edge(Edge::Bottom).combined(Transition::OPACITY),
        };
        let places = (0..2).map(|index| {
            let toast = current.clone().filter(|_| index == taken).map(|toast| {
                rect().key(toast.id).child(ToastView {
                    toast,
                    queue,
                    style: self.style.clone(),
                })
            });
            rect()
                .key(index)
                .position(Position::new_absolute().bottom(style.margin).left(0.0))
                .layer(Layer::Overlay)
                .width(Size::fill())
                .padding(Gaps::new(0.0, style.margin, 0.0, style.margin))
                .cross_align(Alignment::Center)
                .child(Presence::new(toast).transition(transition))
        });
        rect()
            .expanded()
            .child(self.content.clone())
            .children(places)
    }
}

#[derive(PartialEq)]
struct ToastView {
    toast: Toast,
    queue: ToastQueue,
    style: Theme,
}

impl Component for ToastView {
    fn render(&self) -> impl IntoElement {
        let style: ToastStyle = resolve(&self.style);
        let mut is_hovered = use_state(|| false);
        let (id, queue) = (self.toast.id, self.queue);
        // Starts again with a new title, so an updated toast gets its full time again, and stops under the pointer.
        let timers = use_owned_timers();
        let turn = use_hook(|| Rc::new(Cell::new(0u32)));
        let wanted = (self.toast.title.clone(), *is_hovered.read());
        let duration = Duration::from_millis(style.duration_ms);
        use_side_effect_with_deps(&wanted, move |(_, is_hovered)| {
            let started = turn.get() + 1;
            turn.set(started);
            if !is_hovered {
                let turn = turn.clone();
                timers.after(duration, move || {
                    if turn.get() == started {
                        queue.dismiss(id);
                    }
                });
            }
        });

        let [padding_y, leading, trailing] = style.padding;
        let mut title_width =
            style.max_width - leading - trailing - style.spacing - style.close_width;
        let shape = style.shape;
        let button = self.toast.button.clone().map(|(title, action)| {
            let bezel: ButtonStyle = resolve(&Theme::tengen());
            let weight = FontWeight::from(i32::from(bezel.font.weight));
            let label = measure_text_weight(&title, bezel.font.size as f32, weight);
            title_width -= style.spacing + label.ceil() + 2.0 * bezel.padding_x;
            Button::new(title)
                .style(move |style| ButtonStyle { shape, ..style })
                .on_press(move |_| {
                    action.call(());
                    queue.dismiss(id);
                })
        });
        let ink = style.label.resolve(ControlState::default()).clone();
        HStack::new()
            .max_width(Size::px(style.max_width))
            .on_global_key_down(move |event: Event<KeyboardEventData>| {
                if event.key == Key::Named(NamedKey::Escape) {
                    queue.dismiss(id);
                }
            })
            .cross_align(Alignment::Center)
            .spacing(style.spacing)
            .padding(Gaps::new(padding_y, trailing, padding_y, leading))
            .a11y_role(AccessibilityRole::Status)
            .a11y_alt(&*self.toast.title)
            .on_hover(move |hovered| is_hovered.set(hovered))
            .child(
                Text::new(self.toast.title.clone())
                    .foreground_style(ink)
                    .a11y_builder(|node| node.set_live(Live::Polite))
                    .max_width(Size::px(title_width))
                    .font(style.font)
                    .font_feature(("tnum", 1))
                    .line_limit(2),
            )
            .maybe_child(button)
            .child(
                Button::new(text!("dismiss"))
                    .label(|| {
                        Image::system(Symbol::XMark).style(|style| ImageStyle {
                            foreground: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
                            ..style
                        })
                    })
                    .style(|style| ButtonStyle {
                        padding_x: 0.0,
                        ..style.borderless()
                    })
                    .width(Size::px(style.close_width))
                    .on_press(move |_| queue.dismiss(id)),
            )
            .glass_effect(Glass::REGULAR, shape)
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use std::cell::RefCell;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::app::Application;
    use crate::testing::TestWindow;

    thread_local!(static QUEUE: RefCell<Option<ToastQueue>> = const { RefCell::new(None) });

    #[derive(PartialEq)]
    struct Page;

    impl Component for Page {
        fn render(&self) -> impl IntoElement {
            QUEUE.set(Some(use_toasts()));
            rect()
        }
    }

    fn settle(window: &mut TestingRunner) {
        window.poll_n(Duration::ZERO, 5);
    }

    fn titles(window: &TestingRunner) -> Vec<String> {
        window.run_in(|| {
            let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
            let toasts = queue.toasts.peek();
            toasts.iter().map(|toast| toast.title.to_string()).collect()
        })
    }

    #[test]
    fn a_reader_hears_the_message_of_a_toast_or_a_banner_once() {
        let page = || {
            let banner = crate::views::banner::Banner::new("offline").button("Retry", |()| {});
            Toasts::new(rect().child(banner).child(Page))
        };
        let app = Application::new("com.example.toasts").window("Toasts", page);
        let mut window = TestWindow::new(app, Size2D::new(600.0, 400.0)).runner;
        window.run_in(|| {
            let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
            queue.show(Toast::new("moved").button("Undo", |()| {}));
        });
        settle(&mut window);
        let spoken = window.find_many(|_, element| {
            let live = element.accessibility().builder.live() == Some(Live::Polite);
            live.then(|| Label::try_downcast(element).map(|label| label.text.to_string()))
        });
        assert_eq!(
            spoken,
            [Some("offline".to_owned()), Some("moved".to_owned())]
        );
    }

    #[test]
    fn an_urgent_toast_goes_first_and_escape_dismisses_only_the_one_on_screen() {
        let app = Application::new("com.example.toasts").window("Toasts", || Toasts::new(Page));
        let mut window = TestWindow::new(app, Size2D::new(600.0, 400.0)).runner;
        window.run_in(|| {
            let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
            let first = Toast::new("first");
            let id = first.id();
            queue.show(first);
            queue.show("second");
            queue.interrupt("urgent");
            queue.show(Toast::new("first again").with_id(id));
        });
        settle(&mut window);
        assert_eq!(titles(&window), ["urgent", "first again", "second"]);
        window.press_key(Key::Named(NamedKey::Escape));
        settle(&mut window);
        assert_eq!(titles(&window), ["first again", "second"]);
    }
}
