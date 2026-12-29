use ctdesign::{
    ACCENT_MIN_CONTRAST_ON_WINDOW, ButtonKind, Rgba, TITLEBAR, TITLEBAR_CLIENT_HEIGHT,
    TITLEBAR_UTILITY_HEIGHT, TRAFFIC_CLOSE_MINIMIZE_DARKEN, TRAFFIC_GLYPHS, TRAFFIC_PRESS,
    TRAFFIC_UTILITY_ORIGIN, TRAFFIC_ZOOM_LIGHTEN, TrafficLook, TrafficLooks, Triangle,
};

use serde::{Deserialize, Serialize};

use crate::TrafficLightStyle;

pub fn inset(bar_height: u32) -> f64 {
    if bar_height == TITLEBAR_UTILITY_HEIGHT {
        return f64::from(TRAFFIC_UTILITY_ORIGIN);
    }
    f64::from(if bar_height == TITLEBAR_CLIENT_HEIGHT {
        TITLEBAR.buttons.inset_compact
    } else {
        TITLEBAR.buttons.inset
    })
}

pub fn button_rect(index: usize) -> (f64, f64, f64) {
    let diameter = f64::from(TITLEBAR.buttons.diameter);
    let gap = f64::from(TITLEBAR.buttons.spacing);
    let top = (f64::from(TITLEBAR.thickness) - diameter) / 2.0;
    (
        inset(TITLEBAR.thickness) + index as f64 * (diameter + gap),
        top,
        diameter,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct ButtonLayout {
    kinds: [ButtonKind; 3],
    count: usize,
    pub trailing: bool,
}

impl Default for ButtonLayout {
    fn default() -> Self {
        Self::from(String::from("close,minimize,maximize:"))
    }
}

fn kinds_named(side: &str) -> impl Iterator<Item = ButtonKind> + '_ {
    side.split(',').filter_map(|name| match name.trim() {
        "close" => Some(ButtonKind::Close),
        "minimize" => Some(ButtonKind::Minimize),
        "maximize" => Some(ButtonKind::Maximize),
        _ => None,
    })
}

impl From<String> for ButtonLayout {
    fn from(text: String) -> Self {
        let (leading, trailing) = text.split_once(':').unwrap_or((&text, ""));
        let trailing_only =
            kinds_named(leading).next().is_none() && kinds_named(trailing).next().is_some();
        let mut layout = Self {
            kinds: [ButtonKind::Close; 3],
            count: 0,
            trailing: trailing_only,
        };
        for kind in kinds_named(if trailing_only { trailing } else { leading }) {
            if !layout.kinds().contains(&kind) {
                layout.kinds[layout.count] = kind;
                layout.count += 1;
            }
        }
        layout
    }
}

impl From<ButtonLayout> for String {
    fn from(layout: ButtonLayout) -> Self {
        let names = layout.names().collect::<Vec<_>>().join(",");
        match layout.trailing {
            true => format!(":{names}"),
            false => format!("{names}:"),
        }
    }
}

impl ButtonLayout {
    pub fn kinds(&self) -> &[ButtonKind] {
        &self.kinds[..self.count]
    }

    /// The freedesktop and GNOME names of `kinds`, in order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.kinds().iter().map(|kind| match kind {
            ButtonKind::Close => "close",
            ButtonKind::Minimize => "minimize",
            ButtonKind::Maximize => "maximize",
        })
    }

    /// The left edge of the `index`th button of `kinds` in a bar `bar_width` wide.
    pub fn button_x(&self, index: usize, bar_width: f64) -> f64 {
        let (x, _, diameter) = button_rect(index);
        match self.trailing {
            true => bar_width - button_rect(self.count - 1 - index).0 - diameter,
            false => x,
        }
    }

    /// The left and right edges of the buttons together, none when the layout has no buttons.
    pub fn span(&self, bar_width: f64) -> Option<(f64, f64)> {
        let last = self.count.checked_sub(1)?;
        let diameter = button_rect(0).2;
        Some((
            self.button_x(0, bar_width),
            self.button_x(last, bar_width) + diameter,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrafficInput {
    pub focused: bool,
    pub group_hovered: bool,
    pub pressed: Option<ButtonKind>,
    pub zoom_supported: bool,
    pub fullscreen: bool,
    /// A sheet or a modal dialog holds the window: close greys out, the other lights stay.
    pub close_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Close,
    Minimize,
    ZoomEnter,
    ZoomExit,
    Plus,
}

impl Glyph {
    pub fn of(index: usize, fixed_width: bool, fullscreen: bool) -> Self {
        match (index, fixed_width, fullscreen) {
            (0, ..) => Self::Close,
            (1, ..) => Self::Minimize,
            (_, _, true) => Self::ZoomExit,
            (_, true, false) => Self::Plus,
            _ => Self::ZoomEnter,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonVisual {
    pub fill: [Rgba; 4],
    pub ring: [Rgba; 3],
    pub glow: [Rgba; 2],
    pub glyph: Option<Rgba>,
    pub glyph_darker: Rgba,
    pub scale: f32,
    pub dodge: f32,
    pub lit: bool,
}

pub fn visual(looks: &TrafficLooks, input: TrafficInput) -> [ButtonVisual; 3] {
    let lights = [looks.close, looks.minimize, looks.zoom];
    std::array::from_fn(|index| {
        let kind = TITLEBAR.buttons.order[index].kind;
        let admitted = match kind {
            ButtonKind::Maximize => input.zoom_supported,
            ButtonKind::Minimize => !input.fullscreen,
            ButtonKind::Close => !input.close_blocked,
        };
        let lit = admitted && (input.focused || input.group_hovered);
        let pressed = lit && input.pressed == Some(kind);
        let look = if lit { lights[index] } else { looks.inactive };
        ButtonVisual {
            fill: look.fill,
            ring: look.ring,
            glow: look.glow,
            glyph: (lit && input.group_hovered).then_some(look.glyph),
            glyph_darker: look.glyph_darker,
            scale: if pressed { TRAFFIC_PRESS.scale } else { 1.0 },
            dodge: if pressed { TRAFFIC_PRESS.dodge } else { 0.0 },
            lit,
        }
    })
}

/// The three lights tinted for `style`: each keeps the measured structure of `standard` (alpha, the
/// lightness and saturation of every stop relative to its base) with the hue of its tone, and its glyph
/// stays at 3:1 against its fill.
pub fn looks(
    style: TrafficLightStyle,
    standard: &TrafficLooks,
    accent: Rgba,
    dominant: Option<Rgba>,
) -> TrafficLooks {
    let derived = |source: Rgba| {
        [
            source.darken(TRAFFIC_CLOSE_MINIMIZE_DARKEN),
            source.darken(TRAFFIC_CLOSE_MINIMIZE_DARKEN),
            source.lighten(TRAFFIC_ZOOM_LIGHTEN),
        ]
    };
    let tones = match style {
        TrafficLightStyle::Standard => return *standard,
        TrafficLightStyle::Accent => derived(accent),
        TrafficLightStyle::Wallpaper => derived(dominant.unwrap_or(accent)),
    };
    TrafficLooks {
        close: retint(standard.close, tones[0]),
        minimize: retint(standard.minimize, tones[1]),
        zoom: retint(standard.zoom, tones[2]),
        ..*standard
    }
}

fn retint(look: TrafficLook, tone: Rgba) -> TrafficLook {
    let (_, base_saturation, base_lightness) = look.base.to_hsl();
    let (hue, saturation, lightness) = tone.to_hsl();
    let shift = |color: Rgba| {
        let (_, s, l) = color.to_hsl();
        let lightness = if l <= base_lightness {
            lightness * l / base_lightness
        } else {
            lightness + (l - base_lightness) * (1.0 - lightness) / (1.0 - base_lightness)
        };
        let saturation = if base_saturation > 0.0 {
            (s * saturation / base_saturation).min(1.0)
        } else {
            saturation
        };
        Rgba::from_hsl(hue, saturation, lightness, color.a)
    };
    let fill = look.fill.map(shift);
    TrafficLook {
        base: tone,
        fill,
        ring: look.ring.map(shift),
        glow: look.glow.map(shift),
        glyph: legible(shift(look.glyph), fill[1]),
        glyph_darker: Rgba::TRANSPARENT,
    }
}

/// `ink` pushed toward black or white, whichever the `ground` contrasts with, until it reaches the 3:1 of WCAG 2.2 (1.4.11).
fn legible(ink: Rgba, ground: Rgba) -> Rgba {
    let ground = Rgba { a: 1.0, ..ground };
    let darker = ground.relative_luminance() > 0.18;
    let pushed = |step: usize| {
        let amount = step as f32 / 10.0;
        if darker {
            ink.darken(amount)
        } else {
            ink.lighten(amount)
        }
    };
    (0..=10)
        .map(pushed)
        .find(|candidate| candidate.contrast_ratio(ground) >= ACCENT_MIN_CONTRAST_ON_WINDOW)
        .unwrap_or_else(|| pushed(10))
}

/// A corner of a rounded triangle: the path comes in at `enter`, bends toward `vertex` and leaves at `exit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub enter: (f32, f32),
    pub vertex: (f32, f32),
    pub exit: (f32, f32),
}

/// The corners of `triangle` rounded on `TRAFFIC_GLYPHS.zoom_corner`, in order; the outline runs from the exit of the first to its enter.
pub fn rounded(triangle: &Triangle) -> [Corner; 3] {
    let points = triangle.0;
    std::array::from_fn(|at| {
        let vertex = points[at];
        let toward = |end: (f32, f32)| {
            let (dx, dy) = (end.0 - vertex.0, end.1 - vertex.1);
            let length = dx.hypot(dy);
            (dx / length, dy / length)
        };
        let (before, after) = (toward(points[(at + 2) % 3]), toward(points[(at + 1) % 3]));
        let angle = (before.0 * after.0 + before.1 * after.1)
            .clamp(-1.0, 1.0)
            .acos();
        let reach = TRAFFIC_GLYPHS.zoom_corner / (angle / 2.0).tan();
        let along = |(ux, uy): (f32, f32)| (vertex.0 + ux * reach, vertex.1 + uy * reach);
        Corner {
            enter: along(before),
            vertex,
            exit: along(after),
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrafficPointer {
    hovered: bool,
    armed: Option<ButtonKind>,
    over_armed: bool,
}

impl TrafficPointer {
    pub fn on_group_enter(&mut self) -> bool {
        let changed = !self.hovered;
        self.hovered = true;
        changed
    }

    pub fn on_button_enter(&mut self, hit: ButtonKind) -> bool {
        let over_armed = self.armed == Some(hit);
        let changed = self.over_armed != over_armed;
        self.over_armed = over_armed;
        changed
    }

    pub fn on_leave_button(&mut self) -> bool {
        std::mem::take(&mut self.over_armed)
    }

    pub fn on_press(&mut self, hit: Option<ButtonKind>, over_group: bool) -> bool {
        let before = (self.hovered, self.armed, self.over_armed);
        self.hovered = over_group;
        self.armed = hit;
        self.over_armed = hit.is_some();
        before != (self.hovered, self.armed, self.over_armed)
    }

    pub fn on_release(&mut self, hit: Option<ButtonKind>, over_group: bool) -> Option<ButtonKind> {
        let result = (self.armed == hit).then_some(self.armed).flatten();
        self.hovered = over_group;
        self.armed = None;
        self.over_armed = false;
        result
    }

    pub fn on_leave(&mut self) -> bool {
        let changed = self.hovered || self.armed.is_some();
        self.hovered = false;
        self.armed = None;
        self.over_armed = false;
        changed
    }

    pub fn hovered(&self) -> bool {
        self.hovered
    }

    pub fn armed(&self) -> Option<ButtonKind> {
        self.armed
    }

    pub fn pressed_visual(&self) -> Option<ButtonKind> {
        if self.over_armed { self.armed } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_dragged_off_and_back_fires_and_one_from_the_gap_or_released_there_does_not() {
        let close = Some(ButtonKind::Close);
        let mut lights = TrafficPointer::default();
        lights.on_press(close, true);
        lights.on_leave_button();
        assert_eq!(lights.pressed_visual(), None);
        lights.on_button_enter(ButtonKind::Close);
        assert_eq!(lights.pressed_visual(), close);
        assert_eq!(lights.on_release(close, true), close);

        lights.on_press(close, true);
        lights.on_leave_button();
        assert_eq!(lights.on_release(None, true), None);
        lights.on_button_enter(ButtonKind::Close);
        assert_eq!(lights.pressed_visual(), None);
        assert_eq!(lights.on_release(close, true), None);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn a_dialog_greys_out_close_alone_even_under_the_pointer() {
        let looks = ctdesign::TRAFFIC_LIGHTS_LIGHT;
        let input = TrafficInput {
            focused: true,
            group_hovered: true,
            pressed: Some(ButtonKind::Close),
            zoom_supported: true,
            close_blocked: true,
            ..TrafficInput::default()
        };
        let lights = visual(&looks, input);
        assert_eq!(lights.map(|light| light.lit), [false, true, true]);
        assert_eq!(lights[0].scale, 1.0);
    }

    #[test]
    fn a_gnome_layout_keeps_its_side_and_order_and_drops_what_is_not_a_window_button() {
        let leading = ButtonLayout::from(String::from("close,minimize,maximize:"));
        assert!(!leading.trailing);
        assert_eq!(
            leading.kinds(),
            [
                ButtonKind::Close,
                ButtonKind::Minimize,
                ButtonKind::Maximize
            ]
        );
        let trailing = ButtonLayout::from(String::from("appmenu:minimize,maximize,close"));
        assert!(trailing.trailing);
        assert_eq!(
            trailing.kinds(),
            [
                ButtonKind::Minimize,
                ButtonKind::Maximize,
                ButtonKind::Close
            ]
        );
        assert_eq!(String::from(trailing), ":minimize,maximize,close");
        let only_close = ButtonLayout::from(String::from("icon:close,close"));
        assert_eq!(only_close.kinds(), [ButtonKind::Close]);
        assert_eq!(ButtonLayout::from(String::new()).span(400.0), None);
    }

    #[test]
    fn trailing_buttons_mirror_the_leading_ones_against_the_right_edge() {
        let leading = ButtonLayout::default();
        let trailing = ButtonLayout::from(String::from(":close,minimize,maximize"));
        let (left, right) = leading.span(400.0).unwrap();
        assert_eq!(trailing.span(400.0), Some((400.0 - right, 400.0 - left)));
        assert_eq!(leading.button_x(0, 400.0), button_rect(0).0);
        assert!(trailing.button_x(0, 400.0) < trailing.button_x(2, 400.0));
    }
}
