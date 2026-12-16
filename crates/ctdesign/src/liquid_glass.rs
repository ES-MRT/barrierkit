use crate::{
    GLASS_TOOLGROUP_REDUCED_DARK, GLASS_TOOLGROUP_REDUCED_RIM_DARK,
    GLASS_TOOLGROUP_RIM_ANGLE_POWER, GLASS_TOOLGROUP_RIM_DARK, GlassLook, GlassRim, GlassScale,
    GlassSet, GlassTint, LIQUID_GLASS_UNION, RIM_ANGLE_BIN, RIM_BINS, RIM_COARSE_STEP,
    RIM_FINE_BINS, RIM_FINE_STEP, RIM_REFERENCE, RIM_SHADOW_FROM, RIM_START,
};

// A deep-blur share this small is the rounding of the rule's zero, at 64 pt: no blur, so the glass is small.
const NO_BLUR: f32 = 1e-3;

fn rule(rule: [f32; 4], shorter: f32) -> f32 {
    (rule[0] * shorter + rule[1]).clamp(rule[2].min(rule[3]), rule[2].max(rule[3]))
}

fn lerp(table: &[f32], at: f32) -> f32 {
    let at = at.clamp(0.0, (table.len() - 1) as f32);
    let below = at.floor() as usize;
    let above = (below + 1).min(table.len() - 1);
    table[below] + (table[above] - table[below]) * (at - below as f32)
}

fn along_knots([at_0, at_half, at_1]: [f32; 3], amount: f32) -> f32 {
    match amount <= 0.5 {
        true => at_0 + (at_half - at_0) * amount * 2.0,
        false => at_half + (at_1 - at_half) * (amount - 0.5) * 2.0,
    }
}

fn rim_center(bin: usize) -> f32 {
    let coarse_start = RIM_START + RIM_FINE_BINS as f32 * RIM_FINE_STEP;
    match bin.checked_sub(RIM_FINE_BINS) {
        None => RIM_START + (bin as f32 + 0.5) * RIM_FINE_STEP,
        Some(coarse) => coarse_start + (coarse as f32 + 0.5) * RIM_COARSE_STEP,
    }
}

impl GlassSet {
    /// The set for a shape whose shorter side is `shorter` points: the size rules, measured on the active look, adapt it
    /// and the rim; the other looks keep what was measured at 200 x 160.
    pub fn adapted(&self, shorter: f32) -> Self {
        Self {
            active: self.active.adapted(&self.scale, shorter),
            rim: self.rim.adapted(&self.scale, shorter),
            ..*self
        }
    }
}

impl GlassLook {
    /// The active look of a shape whose shorter side is `shorter` points, by the size rules of `scale`; a shape with no
    /// deep blur (64 pt and under) has no tone delta. Between 64 and 160 pt the delta is not measured: it is whole.
    pub fn adapted(&self, scale: &GlassScale, shorter: f32) -> Self {
        let mut adapted = *self;
        adapted.refraction = [
            rule(scale.refraction_amount, shorter),
            rule(scale.refraction_height, shorter),
        ];
        let deep = rule(scale.blur_opacity_0, shorter);
        adapted.blur_opacity[0] = if deep < NO_BLUR { 0.0 } else { deep };
        adapted.blur_opacity[1] = rule(scale.blur_opacity_1, shorter);
        adapted.blur_distance[0] = rule(scale.blur_distance_0, shorter);
        adapted.max_luma = rule(scale.max_luma, shorter);
        if adapted.blur_opacity[0] == 0.0 {
            adapted.tone_delta = [0.0; 9];
        }
        adapted
    }
}

impl GlassTint {
    /// The share of the gray fill over the glass at the slider's `amount`.
    pub fn fill_alpha_at(&self, amount: f32) -> f32 {
        along_knots(self.fill_alpha, amount.clamp(0.0, 1.0))
    }

    /// `look` at the Liquid Glass slider's `amount` (0 clear to 1 tinted), on a shape whose shorter side is `shorter`
    /// points; `scale` gives the cap's size rule and the blur fill joins the blur (docs/research/macos-liquid-glass.md,
    /// section 13).
    pub fn applied(
        &self,
        look: &GlassLook,
        scale: &GlassScale,
        amount: f32,
        shorter: f32,
    ) -> GlassLook {
        let amount = amount.clamp(0.0, 1.0);
        if amount == 0.0 {
            return *look;
        }
        let [slope, offset, _, highest] = scale.max_luma;
        let gray = along_knots(self.fill_rgb, amount);
        let shifts = [
            [0.0; 9],
            self.tone_shift_t25,
            self.tone_shift_t50,
            self.tone_shift_t75,
            self.tone_shift_t100,
        ];
        let shift = |index: usize| lerp(&shifts.map(|table| table[index]), amount * 4.0);
        GlassLook {
            blur: lerp(
                &[along_knots(self.blur, amount), self.blur_fill_radius],
                along_knots(self.blur_fill_opacity, amount),
            ),
            blur_opacity: match self.blur_opacity[3] > 0.0 {
                true => self.blur_opacity,
                false => look.blur_opacity,
            },
            max_luma: rule(
                [slope, offset, along_knots(self.max_luma, amount), highest],
                shorter,
            ),
            fill: crate::Rgba {
                r: gray,
                g: gray,
                b: gray,
                a: self.fill_alpha_at(amount),
            },
            tone_delta: std::array::from_fn(|index| look.tone_delta[index] + shift(index)),
            ..*look
        }
    }
}

impl GlassRim {
    /// The rim of a toolbar capsule in a key window, Dark, as a table: `GLASS_TOOLGROUP_RIM_DARK` on its first rows inside,
    /// weighted by sin(angle)^`GLASS_TOOLGROUP_RIM_ANGLE_POWER` from the side; nothing outside, where the outline token is.
    pub fn toolbar_group_dark() -> Self {
        let angle_1 = std::array::from_fn(|bin| {
            let from_side = (bin as f32 + 0.5) * RIM_ANGLE_BIN;
            from_side
                .to_radians()
                .sin()
                .powf(GLASS_TOOLGROUP_RIM_ANGLE_POWER)
        });
        let distance_1 = std::array::from_fn(|bin| {
            let depth = -rim_center(bin);
            match depth.ceil() as usize {
                row @ 1..=3 if depth > 0.0 => GLASS_TOOLGROUP_RIM_DARK[row - 1] * 255.0,
                _ => 0.0,
            }
        });
        Self {
            angle_1,
            angle_2: [0.0; 12],
            distance_1,
            distance_2: [0.0; RIM_BINS],
        }
    }

    /// The rim of a toolbar capsule under Reduce Transparency, Dark: Finder's light inner line,
    /// `GLASS_TOOLGROUP_REDUCED_RIM_DARK` over the fill, on the first point inside at every angle.
    pub fn toolbar_group_reduced_dark() -> Self {
        let line = (GLASS_TOOLGROUP_REDUCED_RIM_DARK.r - GLASS_TOOLGROUP_REDUCED_DARK.r) * 255.0;
        Self {
            angle_1: [1.0; 12],
            angle_2: [0.0; 12],
            distance_1: std::array::from_fn(|bin| {
                if (-1.0..0.0).contains(&rim_center(bin)) {
                    line
                } else {
                    0.0
                }
            }),
            distance_2: [0.0; RIM_BINS],
        }
    }

    /// The table for a shape whose shorter side is `shorter` points: its shadow weakens by the shadow-opacity rule; clear, whose rule is 0, has none.
    pub fn adapted(&self, scale: &GlassScale, shorter: f32) -> Self {
        let reference = rule(scale.shadow_opacity, RIM_REFERENCE);
        let weight = if reference > 0.0 {
            rule(scale.shadow_opacity, shorter) / reference
        } else {
            0.0
        };
        let mut adapted = *self;
        let shadow = (0..RIM_BINS).filter(|&bin| rim_center(bin) >= RIM_SHADOW_FROM);
        for bin in shadow {
            adapted.distance_1[bin] *= weight;
            adapted.distance_2[bin] *= weight;
        }
        adapted
    }

    /// Levels of 255 added to every channel at signed `distance` (negative inside) and the normal's `angle` in degrees.
    /// Past the last bin, where the captures end, the table fades to 0 over one more bin.
    pub fn levels(&self, distance: f32, angle: f32) -> f32 {
        let folded = 90.0 - ((angle.rem_euclid(180.0)) - 90.0).abs();
        let angle_at = (folded / RIM_ANGLE_BIN - 0.5).clamp(0.0, 11.0);
        let centers: [f32; RIM_BINS] = std::array::from_fn(rim_center);
        let last = centers[RIM_BINS - 1];
        if distance < centers[0] - 0.25 || distance >= last + RIM_COARSE_STEP {
            return 0.0;
        }
        let fade = ((last + RIM_COARSE_STEP - distance) / RIM_COARSE_STEP).min(1.0);
        let at = centers
            .windows(2)
            .position(|pair| distance < pair[1])
            .unwrap_or(RIM_BINS - 2);
        let t = ((distance - centers[at]) / (centers[at + 1] - centers[at])).clamp(0.0, 1.0);
        [
            (&self.distance_1, &self.angle_1),
            (&self.distance_2, &self.angle_2),
        ]
        .iter()
        .map(|(profile, angles)| {
            lerp(*angles, angle_at) * (profile[at] + (profile[at + 1] - profile[at]) * t)
        })
        .sum::<f32>()
            * fade
    }
}

/// The signed distance of two shapes of a glass container `spacing` points apart, joined.
pub fn smooth_union(a: f32, b: f32, spacing: f32) -> f32 {
    let k = spacing * LIQUID_GLASS_UNION;
    if k <= 0.0 {
        return a.min(b);
    }
    let blend = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - blend * blend * k * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LIQUID_GLASS_CLEAR_LIGHT, LIQUID_GLASS_REGULAR_DARK};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_regular_glass_of_160_points_keeps_the_full_lens_and_blur() {
        let set = LIQUID_GLASS_REGULAR_DARK;
        let look = set.active.adapted(&set.scale, 160.0);
        assert_eq!(look.refraction, [-60.0, 20.0]);
        assert!(close(look.blur_opacity[0], 0.8) && close(look.blur_opacity[1], 0.4));
        assert_eq!(look.blur_distance[0], -80.0);
        assert_eq!(look.max_luma, 0.45);
    }

    #[test]
    fn a_regular_glass_of_40_points_has_a_shallow_lens_and_no_deep_blur() {
        let set = LIQUID_GLASS_REGULAR_DARK;
        let look = set.active.adapted(&set.scale, 40.0);
        assert_eq!(look.refraction, [-20.0, 10.0]);
        assert_eq!(look.blur_opacity[0], 0.0);
        assert_eq!(look.max_luma, 0.6);
    }

    #[test]
    fn a_small_rim_keeps_its_edge_and_weakens_its_shadow_and_clear_has_none() {
        let set = LIQUID_GLASS_REGULAR_DARK;
        let small = set.rim.adapted(&set.scale, 36.0);
        assert_eq!(small.levels(0.0, 90.0), set.rim.levels(0.0, 90.0));
        assert!(small.levels(3.0, 90.0).abs() < set.rim.levels(3.0, 90.0).abs() / 10.0);
        assert_eq!(set.rim.adapted(&set.scale, 200.0), set.rim);
        let clear = LIQUID_GLASS_CLEAR_LIGHT;
        assert_eq!(clear.rim.adapted(&clear.scale, 36.0).levels(3.0, 90.0), 0.0);
    }

    #[test]
    fn the_rim_bins_are_centred_on_the_measured_layout() {
        assert_eq!(rim_center(0), -7.75);
        assert_eq!(rim_center(23), 3.75);
        assert_eq!(rim_center(24), 5.0);
        assert_eq!(rim_center(RIM_BINS - 1), 25.0);
    }

    #[test]
    fn a_glass_of_64_points_is_small_and_one_just_larger_blurs() {
        let set = LIQUID_GLASS_REGULAR_DARK;
        let at = |shorter: f32| set.active.adapted(&set.scale, shorter);
        assert_eq!(at(64.0).blur_opacity[0], 0.0);
        assert_eq!(at(64.0).tone_delta, [0.0; 9]);
        assert!(at(66.0).blur_opacity[0] > 0.0);
        assert_eq!(at(66.0).tone_delta, set.active.tone_delta);
    }

    #[test]
    fn the_rim_fades_to_nothing_past_its_last_bin() {
        let rim = LIQUID_GLASS_REGULAR_DARK.rim;
        let edge = rim.levels(25.0, 90.0);
        let half = rim.levels(26.0, 90.0);
        assert!((half - edge / 2.0).abs() < 1e-4, "{edge} {half}");
        assert_eq!(rim.levels(27.0, 90.0), 0.0);
    }

    #[test]
    fn the_toolbar_rim_lights_its_top_rows_and_not_its_ends_or_outside() {
        let rim = GlassRim::toolbar_group_dark();
        let top = rim.levels(-0.5, 90.0);
        assert!(
            (top - GLASS_TOOLGROUP_RIM_DARK[0] * 255.0).abs() < 1.0,
            "{top}"
        );
        assert!((rim.levels(-1.5, 90.0) - GLASS_TOOLGROUP_RIM_DARK[1] * 255.0).abs() < 1.0);
        assert!(rim.levels(-0.5, 0.0) < 0.1);
        assert_eq!(rim.levels(1.0, 90.0), 0.0);
        assert_eq!(rim.levels(-4.0, 90.0), 0.0);
    }

    #[test]
    fn the_reduced_toolbar_rim_is_one_point_inside_at_every_angle() {
        let rim = GlassRim::toolbar_group_reduced_dark();
        let line = (GLASS_TOOLGROUP_REDUCED_RIM_DARK.r - GLASS_TOOLGROUP_REDUCED_DARK.r) * 255.0;
        assert!((rim.levels(-0.5, 0.0) - line).abs() < 0.01);
        assert!((rim.levels(-0.5, 90.0) - line).abs() < 0.01);
        assert_eq!(rim.levels(-1.5, 90.0), 0.0);
        assert_eq!(rim.levels(0.5, 90.0), 0.0);
    }

    #[test]
    fn shapes_far_apart_keep_their_distance_and_touching_ones_dip_by_a_quarter_of_k() {
        assert_eq!(smooth_union(3.0, 20.0, 10.0), 3.0);
        assert!(close(smooth_union(0.0, 0.0, 10.0), -2.0));
        assert_eq!(smooth_union(1.0, 2.0, 0.0), 1.0);
    }
}
