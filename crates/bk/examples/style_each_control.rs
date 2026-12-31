use bk::adornments::Link;
use bk::choices::RadioGroup;
use bk::combo_box::ComboBox;
use bk::level::LevelSlider;
use bk::prelude::*;
use bk::views::feedback::Sheet;
use bk::views::table::Table;

fn main() -> Result<(), RunError> {
    Application::new("com.example.styles")
        .theme(
            Theme::tengen()
                .style(|s: TextStyle| TextStyle { font: CALLOUT, ..s })
                .style(|s: BadgeStyle| BadgeStyle {
                    background: StateValue::new(ShapeStyle::Accent),
                    ..s
                })
                .style(|s: SidebarItemStyle| SidebarItemStyle {
                    selected_background: StateValue::new(ShapeStyle::Role(Role::SelectedControl)),
                    selected_label: StateValue::new(ShapeStyle::Role(Role::Label)),
                    shape: Shape::Capsule,
                    ..s
                })
                .style(|s: MenuStyle| MenuStyle {
                    item_radius: 0.0,
                    hover_bg: Palette::current().destructive,
                    ..s
                }),
        )
        .window("Styles", || {
            let remember = use_state(|| false);
            let wifi = use_state(|| true);
            let size = use_state(|| 0);
            let volume = use_state(|| 0.5);
            let query = use_state(String::new);
            let shell = use_state(String::new);
            let mut shown = use_state(|| false);
            let controls = VStack::new()
                .expanded()
                .padding(SPACE_4)
                .spacing(SPACE_2)
                .child(
                    Button::new("Save")
                        .style(ButtonStyle::bordered_prominent)
                        .on_press(move |_| shown.set(true)),
                )
                .child(Button::new("Delete").style(|s| ButtonStyle {
                    background: StateValue::new(ShapeStyle::Role(Role::Destructive)),
                    ..s.bordered_prominent()
                }))
                .child(
                    Checkbox::new("Remember me", remember).style(|s| CheckboxStyle {
                        label_position: Some(Edge::Leading),
                        ..s
                    }),
                )
                .child(Switch::new("Wi-Fi", wifi).style(|s| SwitchStyle {
                    label_position: Some(Edge::Leading),
                    ..s
                }))
                .child(LevelSlider::new("Volume", volume).style(|s| s.fat(Symbol::SpeakerWave)))
                .child(
                    RadioGroup::new("Size", size)
                        .option("Small")
                        .option("Large")
                        .style(|s| RadioGroupStyle {
                            axis: Axis::Horizontal,
                            label_position: Some(Edge::Leading),
                            ..s
                        }),
                )
                .child(
                    ToolbarSearch::new(query, "Search").control_style(|s: SearchFieldStyle| {
                        SearchFieldStyle {
                            shape: Shape::Rectangle,
                            ..s
                        }
                    }),
                )
                .child(
                    ComboBox::new(shell, "Shell")
                        .style(|s| ComboBoxStyle {
                            button: StateValue::new(ShapeStyle::Clear),
                            ..s
                        })
                        .control_style(|s: TextFieldStyle| TextFieldStyle {
                            shape: Shape::Capsule,
                            ..s
                        }),
                )
                .child(Link::new("Learn more…").style(|s| LinkStyle {
                    label:
                        StateValue::new(ShapeStyle::Accent).hovered(ShapeStyle::Role(Role::Label)),
                    ..s
                }))
                .child(
                    VStack::new()
                        .child(Text::new("Saved").foreground_style(ShapeStyle::Accent))
                        .background_style(ShapeStyle::Material(Thickness::Thin))
                        .shadows(vec![ShadowStyle {
                            color: Rgba {
                                a: 0.2,
                                ..Rgba::rgb8(0, 0, 0)
                            },
                            x: 0.0,
                            y: 2.0,
                            blur: 8.0,
                            spread: 0.0,
                            inner: false,
                        }]),
                )
                .child(
                    rect().height(Size::flex(1.0)).child(
                        Form::new()
                            .section(
                                Section::titled("Network").row(Row::value("Status", "Connected")),
                            )
                            .style(|s| FormStyle {
                                shape: Shape::RoundedRectangle {
                                    radius: 16.0,
                                    style: CornerStyle::Continuous,
                                },
                                background: StateValue::new(ShapeStyle::Material(Thickness::Thin)),
                                ..s
                            }),
                    ),
                )
                .child(
                    rect().height(Size::flex(1.0)).child(
                        Table::new("Files", vec!["Name", "Size"])
                            .rows(vec![vec!["notes.txt".into(), "4 KB".into()]])
                            .style(|s| TableStyle {
                                alternate_row_background: StateValue::new(ShapeStyle::Clear),
                                selected_row_background: StateValue::new(ShapeStyle::Role(
                                    Role::SelectedControl,
                                )),
                                selected_label: StateValue::new(ShapeStyle::Role(Role::Label)),
                                ..s
                            }),
                    ),
                );
            rect()
                .expanded()
                .child(Titlebar::new().style(|s| TitlebarStyle {
                    title_alignment: Some(Alignment::Center),
                    hairline: Some(TitlebarStyle::line()),
                    ..s
                }))
                .child(controls)
                .maybe_child((*shown.read()).then(|| {
                    Sheet::new(
                        VStack::new()
                            .padding(SPACE_4)
                            .child(Text::new("Everything is saved"))
                            .child(Button::new("Done").on_press(move |_| shown.set(false))),
                    )
                    .style(|s| SheetStyle {
                        background: StateValue::new(ShapeStyle::Material(Thickness::Regular)),
                        border: None,
                        ..s
                    })
                }))
        })
        .options(|window| {
            window
                .size((640, 640))
                .window_style(WindowStyle::HiddenTitleBar)
        })
        .run()
}
