use bk::prelude::*;

fn main() -> Result<(), RunError> {
    Application::new("com.example.number-field")
        .window("Copies", || {
            let copies = use_state(|| 1.0);
            let scale = use_state(|| 97.5);
            Form::new().section(
                Section::titled("Print")
                    .row(
                        Row::new("Copies")
                            .control(NumberField::new("Copies", copies).range(1.0..=99.0)),
                    )
                    .row(
                        Row::new("Scale").control(
                            NumberField::new("Scale", scale)
                                .range(10.0..=400.0)
                                .step(0.5)
                                .fraction_digits(1),
                        ),
                    )
                    .child(Text::new(
                        "The arrows, the arrow keys and Page Up and Page Down change a number too.",
                    )),
            )
        })
        .run()
}
