use ctappearance::ColorScheme;
use ctappearance::backdrop::ink_on;
use ctdesign::{
    AVATAR_GRADIENTS_DARK, AVATAR_GRADIENTS_LIGHT, AVATAR_INK, Font, HEADLINE, Rgba, SETTINGS,
};

use crate::style::Palette;
use crate::styles::{
    ControlStyle, Gradient, GradientColorSpace, Role, ShadowStyle, Shape, ShapeStyle, StateValue,
};

#[derive(Clone, Debug)]
pub struct AvatarStyle {
    /// Tengen: `size`: `SETTINGS.account_avatar`, a square.
    pub size: f32,
    /// Tengen: `Circle`.
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `font` `HEADLINE`.
    pub font: Font,
}

impl AvatarStyle {
    /// White initials on the gradient of `name`, as Contacts gives each person a color.
    pub fn tinted(self, name: &str) -> Self {
        let [top, bottom] = Self::gradient_of(name).map(ShapeStyle::Color);
        let gradient = Gradient::new(0.0, vec![(top, 0.0), (bottom, 1.0)])
            .color_space(GradientColorSpace::Device);
        Self {
            background: StateValue::new(ShapeStyle::Gradient(gradient)),
            label: StateValue::new(ShapeStyle::Color(AVATAR_INK)),
            ..self
        }
    }

    /// The top and the bottom color that a name always gets.
    pub fn gradient_of(name: &str) -> [Rgba; 2] {
        let gradients = match crate::theme::resolved().scheme {
            ColorScheme::Light => AVATAR_GRADIENTS_LIGHT,
            _ => AVATAR_GRADIENTS_DARK,
        };
        let index = index_of(name, gradients.top.len());
        [gradients.top[index], gradients.bottom[index]]
    }
}

/// The same for a name at every launch, which a `Hasher` does not promise.
fn index_of(name: &str, count: usize) -> usize {
    let hash = name.bytes().fold(5381u32, |hash, byte| {
        hash.wrapping_mul(33) ^ u32::from(byte)
    });
    hash as usize % count
}

impl ControlStyle for AvatarStyle {
    fn tengen() -> Self {
        Self {
            size: SETTINGS.account_avatar as f32,
            shape: Shape::Circle,
            background: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            label: StateValue::new(ShapeStyle::Color(ink_on(
                Palette::current().secondary_label,
            ))),
            border: None,
            shadows: Vec::new(),
            font: HEADLINE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::index_of;

    #[test]
    fn a_name_keeps_its_color() {
        assert_eq!(index_of("", 12), 5381 % 12);
        assert_eq!(index_of("A", 12), ((5381 * 33) ^ 65) % 12);
    }
}
