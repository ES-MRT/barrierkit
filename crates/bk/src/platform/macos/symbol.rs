use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSFontWeight,
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightHeavy, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSFontWeightThin, NSFontWeightUltraLight,
    NSGraphicsContext, NSImage, NSImageSymbolConfiguration, NSImageSymbolScale,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSPoint, NSRect, NSString};

use crate::symbol::{ImageScale, SymbolMask, SymbolWeight};

fn font_weight(weight: SymbolWeight) -> NSFontWeight {
    // SAFETY: AppKit's weight constants are immutable statics.
    unsafe {
        match weight {
            SymbolWeight::UltraLight => NSFontWeightUltraLight,
            SymbolWeight::Thin => NSFontWeightThin,
            SymbolWeight::Light => NSFontWeightLight,
            SymbolWeight::Regular => NSFontWeightRegular,
            SymbolWeight::Medium => NSFontWeightMedium,
            SymbolWeight::Semibold => NSFontWeightSemibold,
            SymbolWeight::Bold => NSFontWeightBold,
            SymbolWeight::Heavy => NSFontWeightHeavy,
            SymbolWeight::Black => NSFontWeightBlack,
        }
    }
}

fn symbol_scale(scale: ImageScale) -> NSImageSymbolScale {
    match scale {
        ImageScale::Small => NSImageSymbolScale::Small,
        ImageScale::Medium => NSImageSymbolScale::Medium,
        ImageScale::Large => NSImageSymbolScale::Large,
    }
}

pub(super) fn symbol_image(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
}

/// The coverage of the SF symbol, or else the AppKit image, `name` on whole device pixels at `backing`, its frame
/// centered, as the light or the dark scheme draws it.
pub(crate) fn system_symbol(
    name: &str,
    points: f32,
    weight: SymbolWeight,
    scale: ImageScale,
    hierarchical: bool,
    dark: bool,
    backing: f32,
) -> Option<SymbolMask> {
    let size = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        points.into(),
        font_weight(weight),
        symbol_scale(scale),
    );
    let layers = if hierarchical {
        NSImageSymbolConfiguration::configurationWithHierarchicalColor(&NSColor::blackColor())
    } else {
        NSImageSymbolConfiguration::configurationPreferringMonochrome()
    };
    let image = match symbol_image(name) {
        Some(symbol) => symbol
            .imageWithSymbolConfiguration(&size.configurationByApplyingConfiguration(&layers))?,
        // An AppKit control image, such as NSPathControl's NSPathLocationArrow, keeps its own size.
        None => NSImage::imageNamed(&NSString::from_str(name))?,
    };
    let frame = image.size();
    let backing = f64::from(backing);
    let pixels = |points: f64| (points * backing).ceil().max(1.0) as usize;
    let (width, height) = (pixels(frame.width), pixels(frame.height));
    let mut rgba = vec![0u8; width * height * 4];
    // SAFETY: the name is CoreGraphics' own constant.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // AppKit draws nothing into an alpha-only context, so the symbol goes into RGBA and only its alpha is kept.
    // SAFETY: `rgba` holds `width` × `height` premultiplied RGBA pixels and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&srgb),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGContext::scale_ctm(Some(&context), backing, backing);
    let previous = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(
        &NSGraphicsContext::graphicsContextWithCGContext_flipped(&context, false),
    ));
    let origin = NSPoint::new(
        (width as f64 / backing - frame.width) / 2.0,
        (height as f64 / backing - frame.height) / 2.0,
    );
    let draw = || image.drawInRect(NSRect::new(origin, frame));
    // SAFETY: both names are AppKit's own constants.
    let look = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    // The kit's theme may have another look than the system.
    match NSAppearance::appearanceNamed(look) {
        Some(look) => look.performAsCurrentDrawingAppearance(&RcBlock::new(draw)),
        None => draw(),
    }
    NSGraphicsContext::setCurrentContext(previous.as_deref());
    drop(context);
    let cap = image.alignmentRect();
    Some(SymbolMask {
        width: width as u32,
        height: height as u32,
        cap_offset: (cap.origin.y + cap.size.height / 2.0 - frame.height / 2.0) as f32,
        alpha: rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_turns_inside_out_in_the_dark() {
        let mask = |name, dark| {
            let (weight, scale) = (SymbolWeight::Regular, ImageScale::Medium);
            system_symbol(name, 20.0, weight, scale, false, dark, 2.0)
                .unwrap()
                .alpha
        };
        for (name, turns) in [
            ("face.smiling", true),
            ("face.smiling.inverse", true),
            ("star", false),
        ] {
            assert!((mask(name, false) != mask(name, true)) == turns, "{name}");
        }
    }
}
