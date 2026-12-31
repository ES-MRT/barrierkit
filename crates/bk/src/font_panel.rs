mod popover;

use freya_engine::prelude::{FontStyle, Slant};
use torin::prelude::Area;

use freya_core::prelude::*;

use crate::controlled::commit;
use crate::controls::Button;
use crate::elements::{Overrides, forward_overrides};
use crate::rich_text::FontChoice;
use crate::styles::{ButtonStyle, Theme};

fn remember(recent: &mut Vec<String>, family: &str) {
    recent.retain(|name| name != family);
    recent.insert(0, family.to_owned());
}

fn parse_size(typed: &str) -> Option<f32> {
    typed
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|size| size.is_finite() && *size > 0.0)
}

const FACES: [(bool, bool); 4] = [(false, false), (false, true), (true, false), (true, true)];

fn faces(styles: &[FontStyle]) -> Vec<(bool, bool)> {
    FACES
        .into_iter()
        .filter(|&(bold, italic)| {
            !bold && !italic
                || styles.iter().any(|style| {
                    (*style.weight() >= 600) == bold && (style.slant() != Slant::Upright) == italic
                })
        })
        .collect()
}

pub(crate) fn show_font_panel(
    anchor: Area,
    initial: FontChoice,
    on_change: Callback<FontChoice, ()>,
) {
    if !crate::platform::font_panel::show(&initial, &on_change) {
        popover::show(anchor, initial, on_change);
    }
}

#[derive(PartialEq)]
pub struct FontPicker {
    font: State<FontChoice>,
    style: Theme,
    overrides: Overrides,
}

impl FontPicker {
    pub fn new(font: State<FontChoice>) -> Self {
        Self {
            font,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ButtonStyle) -> ButtonStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(FontPicker);

impl Component for FontPicker {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let mut area = use_state(Area::default);
        let bound = self.font;
        let font = bound.read().clone();
        let mut button = Button::new(format!("{} {}", font.family, font.size));
        button.style = self.style.clone();
        let root = rect()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .child(button.on_press(move |_| {
                show_font_panel(
                    *area.peek(),
                    font.clone(),
                    // The panel outlives the picker: a pick after its window closed must not write a dropped State.
                    Callback::new(move |picked| {
                        if bound.try_peek().is_some() {
                            commit(bound, picked);
                        }
                    }),
                );
            }));
        self.overrides.apply(root)
    }
}
