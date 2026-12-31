use std::borrow::Cow;
use std::path::Path;

use freya_core::prelude::*;
use torin::prelude::{Area, Size};

use crate::controls::{dimmed, inner_border, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_is_enabled;
use crate::i18n::text;
use crate::interaction::{control_state, use_interaction};
use crate::styles::{ImageWellStyle, LayoutDirection, Painted, Paints, Theme, resolve};
use crate::symbol::Image;

#[derive(PartialEq)]
pub struct ImageWell {
    label: Cow<'static, str>,
    image: State<Option<Image>>,
    style: Theme,
    overrides: Overrides,
}

impl ImageWell {
    /// AppKit's `NSImageView` with `isEditable`: a dropped or chosen picture file becomes `image`, and the app may
    /// put any `Image` there, a file's or pixels in memory.
    pub fn new(label: impl Into<Cow<'static, str>>, image: State<Option<Image>>) -> Self {
        Self {
            label: label.into(),
            image,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ImageWellStyle) -> ImageWellStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

// The types Skia decodes; NSColorPanel's «New from File…» and NSImageView take any image.
pub(crate) const IMAGE_TYPES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| IMAGE_TYPES.contains(&extension.to_ascii_lowercase().as_str()))
}

forward_overrides!(ImageWell);

impl Component for ImageWell {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: ImageWellStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = !use_is_enabled();
        let paints = Paints::current(control_state(interaction, disabled));
        let mut image = self.image;
        let mut area = use_state(Area::default);
        let mut targeted = use_state(|| false);
        let border = if *targeted.read() {
            Some(&style.drop_border)
        } else {
            style.border.as_ref()
        };
        let size = style.size;
        let radius = style
            .shape
            .corner_radius(size, size, LayoutDirection::LeftToRight);
        let inset = style.inset;
        let inner = crate::style::concentric(radius, inset);
        let element = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::Image)
            .a11y_alt(&*self.label)
            .width(Size::px(size))
            .height(Size::px(size))
            .padding(inset)
            .corner_radius(radius)
            .overflow(Overflow::Clip)
            .painted(&paints, &style.background)
            .map(border, |el, border| {
                el.border(inner_border(&paints, border))
            })
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .maybe(!disabled, |el| {
                el.on_global_file_hover(move |event: Event<FileEventData>| {
                    let over = event.file_paths.first().is_none_or(|path| is_image(path))
                        && area.peek().contains(event.cursor.to_f32());
                    targeted.set_if_modified(over);
                })
                .on_global_file_hover_cancelled(move |_| targeted.set_if_modified(false))
                .on_file_drop(move |event: Event<FileEventData>| {
                    targeted.set_if_modified(false);
                    if let Some(path) = event
                        .file_paths
                        .first()
                        .filter(|path| is_image(path))
                        .cloned()
                    {
                        image.set(Some(Image::contents_of_file(path)));
                    }
                })
                // on_press and on_key_down share EventName::KeyDown, so the keyboard half lives here.
                .on_pointer_press(move |event: Event<PointerEventData>| {
                    if event.is_primary() {
                        choose(image);
                    }
                })
                .on_key_down(move |event: Event<KeyboardEventData>| {
                    if event.is_press_event() {
                        choose(image);
                    } else if matches!(
                        event.key,
                        Key::Named(NamedKey::Delete | NamedKey::Backspace)
                    ) {
                        image.set(None);
                    }
                })
            })
            .maybe_child(self.image.read().clone().map(|picture| {
                rect()
                    .expanded()
                    .corner_radius(inner)
                    .overflow(Overflow::Clip)
                    .child(picture.frame(size - 2.0 * inset, size - 2.0 * inset))
            }));
        let root = interaction.focus_ring(
            dimmed(shadowed(element, &style.shadows), style.opacity),
            radius.top_left(),
        );
        self.overrides.apply(root)
    }
}

fn choose(mut image: State<Option<Image>>) {
    spawn(async move {
        if let Some(path) = crate::portal::open_files(text!("choose-image"), false, false)
            .await
            .and_then(|paths| paths.into_iter().next())
            .filter(|path| is_image(path))
        {
            image.set(Some(Image::contents_of_file(path)));
        }
    });
}
