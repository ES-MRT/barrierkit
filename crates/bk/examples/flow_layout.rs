use bk::prelude::*;

const SNAPPY: Animation = Animation::Spring {
    duration_ms: 500,
    bounce: 0.15,
};

fn main() -> Result<(), RunError> {
    Application::new("com.example.flow-layout")
        .window("Tags", || {
            let mut tags = use_state(|| vec!["Rust", "Freya", "Skia", "Metal", "AppKit", "Torin"]);
            let chips = tags
                .read()
                .iter()
                .map(|tag| {
                    let tag = *tag;
                    Button::new(tag)
                        .key(tag)
                        .on_press(move |_| tags.write().retain(|other| *other != tag))
                })
                .collect::<Vec<_>>();
            VStack::new()
                .padding(SPACE_4)
                .spacing(SPACE_4)
                .child(Text::new("Press a tag to remove it."))
                .child(AnimatedLayout::new(FlowLayout::new(SPACE_2), SNAPPY).children(chips))
        })
        .run()
}
