use ctdesign::{
    GLASS_OVERFLOW_EDGE_BOUNCE, GLASS_OVERFLOW_EDGE_MS, GLASS_OVERFLOW_GLYPH_SCALE_CURVE,
    GLASS_OVERFLOW_GLYPH_SCALE_MS, GLASS_OVERFLOW_GLYPH_SLIDE, GLASS_OVERFLOW_GLYPH_SLIDE_CURVE,
    GLASS_OVERFLOW_GLYPH_SLIDE_MS, GLASS_TOOLGROUP_MORPH_BOUNCE, GLASS_TOOLGROUP_MORPH_MS,
    GLASS_TOOLGROUP_RETURN_GLYPH_MS, SETTINGS, cubic_bezier,
};

use super::*;
use crate::animation::use_animated_own;
use crate::elements::forward_key;
use crate::styles::Animation;
use crate::titlebar::WindowToolbarStyle;

// The toolbar's «»» group, whose glass the compositor moves on Finder's overflow spring.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct OverflowGlass(pub(crate) bool);

// Items come back as the toolbar search field closes: Finder grows their glyphs in (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md §1).
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct ToolbarReturning(pub(crate) bool);

// A lone toolbar item merging into the opening search field, drawn at this fraction of its room.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct ToolbarSqueeze(pub(crate) Option<f32>);

fn overflow_glyph_scale(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = GLASS_OVERFLOW_GLYPH_SCALE_CURVE;
    cubic_bezier(x1, y1, x2, y2, progress)
}

fn overflow_glyph_slide(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = GLASS_OVERFLOW_GLYPH_SLIDE_CURVE;
    cubic_bezier(x1, y1, x2, y2, progress)
}

#[derive(PartialEq)]
pub struct ToolGroup {
    children: Vec<Element>,
    squeezes: Vec<f32>,
    probe: Option<&'static str>,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl Default for ToolGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolGroup {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            squeezes: Vec::new(),
            probe: None,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ToolGroupStyle) -> ToolGroupStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub(crate) fn themed(self, style: Theme) -> Self {
        Self { style, ..self }
    }

    pub(crate) fn squeezes(self, squeezes: Vec<f32>) -> Self {
        Self { squeezes, ..self }
    }

    /// SwiftUI's `controlGroupStyle(.navigation)`: back and forward, divided as Finder's pair (white at 25 % in Dark).
    pub fn navigation(self) -> Self {
        self.style(|style| ToolGroupStyle {
            separator: Some(StateValue::new(ShapeStyle::Color(
                crate::theme::resolved()
                    .toolgroup
                    .palette
                    .navigation_separator,
            ))),
            ..style
        })
    }
}

impl ChildrenExt for ToolGroup {
    fn children_mut(&mut self) -> &mut Vec<Element> {
        &mut self.children
    }
}

forward_key!(ToolGroup);

impl ProbeExt for ToolGroup {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

forward_overrides!(ToolGroup);

impl Component for ToolGroup {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let overflow = crate::environment::use_environment::<OverflowGlass>().0;
        let returning = crate::environment::use_environment::<ToolbarReturning>().0;
        let squeezed = crate::environment::use_environment::<ToolbarSqueeze>()
            .0
            .unwrap_or(1.0);
        let mut fresh = use_state(|| true);
        use_after_side_effect(move || fresh.set(false));
        let appearing = (overflow || returning) && *fresh.read();
        let factors: Vec<f32> = (0..self.children.len())
            .map(|i| squeezed * self.squeezes.get(i).copied().unwrap_or(1.0))
            .collect();
        let squeezing = factors.iter().any(|factor| *factor < 1.0);
        crate::compact::use_toolbar_items_or(WindowToolbarStyle::Unified);
        crate::compact::use_toolbar_item_alone(self.children.len() == 1);
        let style: ToolGroupStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let vertical = style.axis == Axis::Vertical;
        let (length, thickness) = style.item_size;
        let (slot_width, slot_height) = if vertical {
            (thickness, length)
        } else {
            (length, thickness)
        };
        let (along, across) = style.separator_size;
        let (separator_width, separator_height) = if vertical {
            (across, along)
        } else {
            (along, across)
        };

        let padding = match factors[..] {
            [factor] => factor * style.padding_alone.max((thickness - length) / 2.0),
            _ => style.padding,
        };
        let count = self.children.len() as f32;
        let separators = if style.separator.is_some() {
            count - 1.0
        } else {
            0.0
        };
        let extent = 2.0 * padding
            + factors.iter().map(|factor| factor * length).sum::<f32>()
            + separators
                * if vertical {
                    separator_height
                } else {
                    separator_width
                };
        let thickness = if squeezing {
            thickness.min(extent)
        } else {
            thickness
        };
        // Finder's «»» capsule splits off the Search circle beside it; any other edge moves as a member joins or leaves.
        let (edge_target, edge_ms, edge_bounce) = if overflow {
            let split = 2.0 * extent + SETTINGS.toolbar_item_gap as f32;
            (
                if appearing { split } else { extent },
                GLASS_OVERFLOW_EDGE_MS,
                GLASS_OVERFLOW_EDGE_BOUNCE,
            )
        } else {
            (
                extent,
                GLASS_TOOLGROUP_MORPH_MS,
                GLASS_TOOLGROUP_MORPH_BOUNCE,
            )
        };
        // A squeezed member follows the search field's own spring, frame by frame.
        let shown_along = use_animated_own(
            edge_target,
            if squeezing {
                Animation::None
            } else {
                Animation::Spring {
                    duration_ms: u64::from(edge_ms),
                    bounce: edge_bounce,
                }
            },
        );
        let joined = use_animated_own(
            if appearing { 0.0 } else { count },
            if overflow {
                Animation::Custom {
                    duration_ms: u64::from(GLASS_OVERFLOW_GLYPH_SCALE_MS),
                    curve: overflow_glyph_scale,
                }
            } else if returning {
                Animation::Ease {
                    duration_ms: u64::from(GLASS_TOOLGROUP_RETURN_GLYPH_MS),
                }
            } else {
                Animation::None
            },
        );
        let slide = use_animated_own(
            if overflow && appearing {
                GLASS_OVERFLOW_GLYPH_SLIDE
            } else {
                0.0
            },
            Animation::Custom {
                duration_ms: u64::from(GLASS_OVERFLOW_GLYPH_SLIDE_MS),
                curve: overflow_glyph_slide,
            },
        );

        let last = self.children.len().saturating_sub(1);
        let items = self
            .children
            .iter()
            .cloned()
            .enumerate()
            .flat_map(|(i, child)| {
                let grown = (joined - i as f32).clamp(0.0, 1.0);
                let factor = factors[i];
                let (slot_width, slot_height) = if vertical {
                    (slot_width, slot_height * factor)
                } else {
                    (slot_width * factor, slot_height)
                };
                let scale = grown.min(factor);
                let slot = rect()
                    .width(Size::px(slot_width))
                    .height(Size::px(slot_height))
                    .center()
                    .maybe(scale < 1.0, |slot| slot.scale(scale))
                    .maybe(scale < 1.0 && !overflow, |slot| slot.opacity(scale))
                    .maybe(slide != 0.0, |slot| slot.offset_x(slide))
                    .child(child)
                    .into_element();
                let separator = style
                    .separator
                    .as_ref()
                    .filter(|_| i != last)
                    .map(|separator| {
                        rect()
                            .width(Size::px(separator_width))
                            .height(Size::px(separator_height))
                            .background(paints.fill(separator))
                            .into_element()
                    });
                std::iter::once(slot).chain(separator)
            });

        let root = if vertical {
            rect()
                .direction(Direction::Vertical)
                .width(Size::px(thickness))
                .padding(Gaps::new(padding, 0.0, padding, 0.0))
        } else {
            rect()
                .direction(Direction::Horizontal)
                .height(Size::px(thickness))
                .padding(Gaps::new(0.0, padding, 0.0, padding))
        };
        let corner_radius = style.shape.corner_radius(thickness, thickness, ambient());
        let root = root
            .cross_align(Alignment::Center)
            .children(items)
            .map(self.probe, ProbeExt::probe);
        if crate::glass::native_glass() {
            // The native glass draws its HAIRLINE rim outside its frame, and the group's size includes the rim.
            let glass_size = if vertical {
                (thickness, shown_along)
            } else {
                (shown_along, thickness)
            };
            let glass_size = (glass_size.0 - 2.0 * HAIRLINE, glass_size.1 - 2.0 * HAIRLINE);
            let (width, height) = if vertical {
                (Size::px(thickness), Size::auto())
            } else {
                (Size::auto(), Size::px(thickness))
            };
            let glass = rect()
                .width(width)
                .height(height)
                .corner_radius(corner_radius)
                .child(crate::platform::backdrop::Declared::glass(
                    style
                        .shape
                        .corner_radius(glass_size.0, glass_size.1, ambient())
                        .top_left(),
                    glass_size,
                    (HAIRLINE, HAIRLINE),
                    crate::platform::backdrop::GlassLook {
                        toolbar: true,
                        overflow,
                        ..Default::default()
                    },
                ))
                .child(root);
            return self.overrides.apply(dimmed(glass, style.opacity));
        }
        let root = root
            .painted(&paints, &style.background)
            .bordered(&paints, style.border.as_ref())
            .corner_radius(corner_radius);
        self.overrides
            .apply(dimmed(shadowed(root, &style.shadows), style.opacity))
    }
}

#[cfg(feature = "testing")]
#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;

    use super::*;

    #[test]
    fn a_lone_item_is_never_narrower_than_it_is_tall() {
        let size = |bar, glass: bool, factor| {
            let lone = move || {
                crate::compact::use_toolbar_items_or(bar);
                crate::environment::use_provide_environment(ToolbarSqueeze(factor));
                ToolGroup::new()
                    .style(|style: ToolGroupStyle| ToolGroupStyle {
                        item_size: (20.0, style.item_size.1),
                        ..style
                    })
                    .child(rect())
                    .probe("lone")
            };
            let (mut window, ()) = TestingRunner::new(
                lone,
                (200.0, 60.0).into(),
                move |runner| {
                    runner.provide_root_context(move || {
                        crate::platform::backdrop::NativeGlass(glass)
                    });
                },
                1.0,
            );
            window.sync_and_update();
            window.find(|node, element| {
                (element.accessibility().builder.author_id() == Some("lone"))
                    .then(|| node.layout().area.size.to_tuple())
            })
        };
        for (bar, side) in [
            (WindowToolbarStyle::Unified, 38.0),
            (WindowToolbarStyle::UnifiedCompact, 26.0),
            (WindowToolbarStyle::Expanded, 30.0),
        ] {
            for glass in [false, true] {
                assert_eq!(size(bar, glass, None), Some((side, side)));
                assert_eq!(size(bar, glass, Some(0.5)), Some((side / 2.0, side / 2.0)));
            }
        }
    }

    #[test]
    fn the_ends_of_a_group_are_round_however_narrow_its_slots() {
        let pair = || {
            ToolGroup::new()
                .style(|style: ToolGroupStyle| ToolGroupStyle {
                    item_size: (20.0, 38.0),
                    ..style
                })
                .child(rect())
                .child(rect())
        };
        let (mut window, ()) = TestingRunner::new(pair, (200.0, 60.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        let radius = window.find(|_, element| {
            let style = element.style();
            (!style.borders.is_empty()).then(|| style.corner_radius.top_left())
        });
        assert_eq!(radius, Some(19.0));
    }
}
