use bk::prelude::*;

type Control = (&'static str, (u32, u32), fn() -> Element);

const CONTROLS: [Control; 49] = [
    ("button", (360, 160), || button().into_element()),
    ("button-styles", (480, 160), || {
        button_styles().into_element()
    }),
    ("icon-button", (320, 140), || icon_button().into_element()),
    ("toggle-button", (320, 140), || {
        toggle_button().into_element()
    }),
    ("menu-button", (320, 240), || menu_button().into_element()),
    ("combo-button", (320, 200), || combo_button().into_element()),
    ("control-group", (320, 140), || {
        control_group().into_element()
    }),
    ("share-link", (320, 220), || share_link().into_element()),
    ("help-link", (320, 140), || help_link().into_element()),
    ("link", (320, 140), || link().into_element()),
    ("switch", (320, 140), || switch().into_element()),
    ("checkbox", (320, 160), || checkbox().into_element()),
    ("toggle-group", (320, 140), || toggle_group().into_element()),
    ("radio-group", (320, 160), || radio_group().into_element()),
    ("segmented-control", (320, 140), || {
        segmented_control().into_element()
    }),
    ("pop-up-button", (320, 200), || {
        pop_up_button().into_element()
    }),
    ("choice-cards", (360, 200), || choice_cards().into_element()),
    ("icon-picker", (360, 200), || icon_picker().into_element()),
    ("palette-picker", (360, 140), || {
        palette_picker().into_element()
    }),
    ("slider", (360, 140), || slider().into_element()),
    ("stepped-slider", (360, 140), || {
        stepped_slider().into_element()
    }),
    ("level-slider", (360, 140), || level_slider().into_element()),
    ("circular-slider", (320, 160), || {
        circular_slider().into_element()
    }),
    ("stepper", (320, 140), || stepper().into_element()),
    ("number-field", (320, 140), || number_field().into_element()),
    ("rating", (320, 140), || rating().into_element()),
    ("text-field", (360, 140), || text_field().into_element()),
    ("secure-field", (360, 140), || secure_field().into_element()),
    ("search-field", (360, 140), || search_field().into_element()),
    ("combo-box", (320, 220), || combo_box().into_element()),
    ("token-field", (360, 140), || token_field().into_element()),
    ("text-editor", (360, 200), || text_editor().into_element()),
    ("date-picker", (320, 140), || date_picker().into_element()),
    ("calendar", (320, 260), || calendar().into_element()),
    ("font-picker", (740, 640), || font_picker().into_element()),
    ("image-well", (320, 200), || image_well().into_element()),
    ("path-control", (420, 140), || path_control().into_element()),
    ("rule-editor", (560, 220), || rule_editor().into_element()),
    ("tab-view", (420, 260), || tab_view().into_element()),
    ("tab-bar", (420, 260), || tab_bar().into_element()),
    ("disclosure-group", (320, 200), || {
        disclosure_group().into_element()
    }),
    ("table", (460, 240), || table().into_element()),
    ("outline", (320, 260), || outline().into_element()),
    ("collection", (420, 240), || collection().into_element()),
    ("context-menu", (320, 220), || context_menu().into_element()),
    ("tooltip", (320, 160), || tooltip().into_element()),
    ("popover", (360, 260), || popover().into_element()),
    ("sheet", (460, 320), || sheet().into_element()),
    ("alert", (460, 320), || alert().into_element()),
];

fn button() -> impl IntoElement {
    let mut saved = use_state(|| 0);
    HStack::new()
        .child(Button::new("Cancel"))
        .child(
            Button::new("Save")
                .style(ButtonStyle::bordered_prominent)
                .on_press(move |_| *saved.write() += 1),
        )
        .child(Text::new(format!("Saved {} times", saved.read())))
}

fn button_styles() -> impl IntoElement {
    HStack::new()
        .child(Button::new("Bordered"))
        .child(Button::new("Prominent").style(ButtonStyle::bordered_prominent))
        .child(Button::new("Glass").style(ButtonStyle::glass))
        .child(Button::new("Borderless").style(ButtonStyle::borderless))
        .child(Button::new("Disabled").disabled(true))
}

fn icon_button() -> impl IntoElement {
    let mut notes = use_state(|| 3);
    HStack::new()
        .child(
            IconButton::new(Symbol::Minus, "Remove a note")
                .disabled(*notes.read() == 0)
                .on_press(move |_| *notes.write() -= 1),
        )
        .child(Text::new(format!("{} notes", notes.read())))
        .child(IconButton::new(Symbol::Plus, "Add a note").on_press(move |_| *notes.write() += 1))
}

fn toggle_button() -> impl IntoElement {
    let mut pinned = use_state(|| true);
    Button::system_image("Pinned", Symbol::Star)
        .toggled(*pinned.read())
        .on_press(move |_| pinned.toggle())
}

fn menu_button() -> impl IntoElement {
    use bk::buttons::MenuButton;
    use bk::menu::MenuItem;

    let mut chosen = use_state(|| "nothing".to_owned());
    VStack::new()
        .child(
            MenuButton::new(
                "Actions",
                vec![
                    MenuItem::action("duplicate", "Duplicate"),
                    MenuItem::action("rename", "Rename…"),
                    MenuItem::Separator,
                    MenuItem::action("trash", "Move to Trash"),
                ],
            )
            .on_activate(move |id| chosen.set(id)),
        )
        .child(Text::new(format!("You chose {}", chosen.read())))
}

fn combo_button() -> impl IntoElement {
    use bk::buttons::ComboButton;
    use bk::menu::MenuItem;

    let mut done = use_state(|| "Nothing sent".to_owned());
    VStack::new()
        .child(
            ComboButton::new("Send", vec![MenuItem::action("later", "Send Later")])
                .on_press(move |_| done.set("Sent".to_owned()))
                .on_activate(move |id| done.set(format!("Menu: {id}"))),
        )
        .child(Text::new(done.read().clone()))
}

fn control_group() -> impl IntoElement {
    use bk::buttons::ControlGroup;

    let mut zoom = use_state(|| 100);
    HStack::new()
        .child(
            ControlGroup::new("Zoom")
                .child(
                    Button::new("Smaller")
                        .style(ButtonStyle::borderless)
                        .on_press(move |_| *zoom.write() -= 10),
                )
                .child(
                    Button::new("Larger")
                        .style(ButtonStyle::borderless)
                        .on_press(move |_| *zoom.write() += 10),
                ),
        )
        .child(Text::new(format!("{} %", zoom.read())))
}

fn share_link() -> impl IntoElement {
    use bk::buttons::ShareLink;

    ShareLink::new("Share", "https://example.com/notes")
}

fn help_link() -> impl IntoElement {
    use bk::buttons::HelpLink;

    let mut asked = use_state(|| false);
    HStack::new()
        .child(HelpLink::new().on_press(move |_| asked.set(true)))
        .maybe_child(asked.read().then(|| Text::new("Here is the help")))
}

fn link() -> impl IntoElement {
    use bk::adornments::Link;

    let mut shown = use_state(|| false);
    VStack::new()
        .child(Link::new("Learn more…").on_press(move |_| shown.set(true)))
        .maybe_child(shown.read().then(|| Text::new("There is more to learn")))
}

fn switch() -> impl IntoElement {
    let wifi = use_state(|| true);
    HStack::new()
        .child(Text::new("Wi-Fi"))
        .child(Switch::new("Wi-Fi", wifi))
        .child(Text::new(if *wifi.read() { "On" } else { "Off" }))
}

fn checkbox() -> impl IntoElement {
    let photos = use_state(|| true);
    let music = use_state(|| false);
    let some = *photos.read() != *music.read();
    let mut all = use_state(|| false);
    use_side_effect(move || {
        let both = *photos.read() && *music.read();
        all.set_if_modified(both);
    });
    VStack::new()
        .cross_align(Alignment::Start)
        .child(Checkbox::new("Copy everything", all).mixed(some))
        .child(Checkbox::new("Photos", photos))
        .child(Checkbox::new("Music", music))
}

fn toggle_group() -> impl IntoElement {
    use bk::compact::{Face, ToggleGroup};

    let bold = use_state(|| true);
    let italic = use_state(|| false);
    let underline = use_state(|| false);
    ToggleGroup::new("Format")
        .item("B", Face::Bold, "Bold", bold)
        .item("I", Face::Italic, "Italic", italic)
        .item("U", Face::Underline, "Underline", underline)
}

fn radio_group() -> impl IntoElement {
    use bk::choices::RadioGroup;

    let size = use_state(|| 1);
    RadioGroup::new("Paper size", size)
        .option("Letter")
        .option("A4")
        .option("A5")
}

fn segmented_control() -> impl IntoElement {
    let period = use_state(|| 1);
    SegmentedControl::new("Period", period)
        .segment("Day")
        .segment("Week")
        .segment("Month")
}

fn pop_up_button() -> impl IntoElement {
    let sort = use_state(|| 0);
    HStack::new().child(Text::new("Sort by")).child(
        PopUpButton::new("Sort by", sort)
            .item("Name")
            .item("Date")
            .separator()
            .item("Size"),
    )
}

fn choice_cards() -> impl IntoElement {
    use bk::choices::ChoiceCards;

    let view = use_state(|| 0);
    let card = |symbol| rect().expanded().center().child(Image::system(symbol));
    ChoiceCards::new("View", view)
        .option("Grid", card(Symbol::SquareGrid))
        .option("List", card(Symbol::ListBullet))
}

fn icon_picker() -> impl IntoElement {
    use bk::choices::IconPicker;

    let icon = use_state(|| Some(1));
    IconPicker::new("Folder symbol", icon).group(
        "Places",
        [
            ("Home", Image::system(Symbol::House)),
            ("Work", Image::system(Symbol::Briefcase)),
            ("Music", Image::system(Symbol::MusicNote)),
            ("Pictures", Image::system(Symbol::Photo)),
        ],
    )
}

fn palette_picker() -> impl IntoElement {
    use bk::choices::PalettePicker;

    let accent = use_state(|| Some(1));
    PalettePicker::accents("Accent color", accent).multicolor("Multicolor")
}

fn slider() -> impl IntoElement {
    let volume = use_state(|| 0.6);
    HStack::new()
        .child(Slider::new("Volume", volume).width(Size::px(180.0)))
        .child(Text::new(format!("{:.0} %", *volume.read() * 100.0)))
}

fn stepped_slider() -> impl IntoElement {
    let speed = use_state(|| 1.0);
    Slider::stepped("Speed", 3, speed).labels(&["Slow", "Normal", "Fast"])
}

fn level_slider() -> impl IntoElement {
    use bk::level::LevelSlider;

    let brightness = use_state(|| 0.7);
    rect().width(Size::px(240.0)).child(
        LevelSlider::new("Brightness", brightness).style(|style| style.fat(Symbol::SunMaxFill)),
    )
}

fn circular_slider() -> impl IntoElement {
    let turn = use_state(|| 0.25);
    HStack::new()
        .child(CircularSlider::new("Angle", turn))
        .child(Text::new(format!("{:.0}°", *turn.read() * 360.0)))
}

fn stepper() -> impl IntoElement {
    use bk::compact::Stepper;

    let guests = use_state(|| 2);
    HStack::new()
        .child(Text::new(format!("{} guests", guests.read())))
        .child(Stepper::new("Guests", guests, 1, 8))
}

fn number_field() -> impl IntoElement {
    let copies = use_state(|| 3.0);
    HStack::new()
        .child(Text::new("Copies"))
        .child(NumberField::new("Copies", copies).range(1.0..=99.0))
}

fn rating() -> impl IntoElement {
    use bk::indicator::RatingIndicator;

    let stars = use_state(|| 4);
    RatingIndicator::new("Rating", stars).editable(true)
}

fn text_field() -> impl IntoElement {
    let name = use_state(|| "Ana".to_owned());
    HStack::new()
        .child(TextField::new(name, "Name").width(Size::px(180.0)))
        .child(Text::new(format!("Hello, {}", name.read())))
}

fn secure_field() -> impl IntoElement {
    use bk::password::PasswordField;

    let password = use_state(PasswordField::default);
    let mut sent = use_state(|| false);
    HStack::new()
        .child(
            SecureField::new(password, "Password")
                .width(Size::px(180.0))
                .on_submit(move |_secret| sent.set(true)),
        )
        .maybe_child(sent.read().then(|| Text::new("Sent")))
}

fn search_field() -> impl IntoElement {
    let query = use_state(String::new);
    SearchField::new(query, "Search").width(Size::px(220.0))
}

fn combo_box() -> impl IntoElement {
    use bk::combo_box::ComboBox;

    let city = use_state(|| "Lisbon".to_owned());
    ComboBox::new(city, "City")
        .item("Lisbon")
        .item("Oslo")
        .item("Rome")
        .width(Size::px(180.0))
}

fn token_field() -> impl IntoElement {
    use bk::token_field::TokenField;

    let tags = use_state(|| vec!["work".to_owned(), "travel".to_owned()]);
    TokenField::new(tags, "Tags").width(Size::px(260.0))
}

fn text_editor() -> impl IntoElement {
    let note = use_state(|| "Buy bread\nCall Ana".to_owned());
    TextEditor::new(note, "Note").height(Size::px(100.0))
}

fn date_picker() -> impl IntoElement {
    use bk::date::{CivilDate, CivilDateTime};
    use bk::date_picker::{DateElements, DatePicker};

    let start = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
    DatePicker::new("Starts", start).elements(DateElements::DateAndTime)
}

fn calendar() -> impl IntoElement {
    use bk::date::{CivilDate, CivilDateTime};
    use bk::date_picker::DatePicker;

    let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
    DatePicker::new("Day", day).graphical()
}

fn font_picker() -> impl IntoElement {
    use bk::font_panel::FontPicker;
    use bk::rich_text::FontChoice;

    let font = use_state(|| FontChoice {
        family: "Inter".to_owned(),
        size: 13.0,
        bold: false,
        italic: false,
    });
    FontPicker::new(font)
}

fn image_well() -> impl IntoElement {
    use bk::image_well::ImageWell;

    let photo = use_state(|| None);
    let chosen = photo.read().is_some();
    VStack::new()
        .child(ImageWell::new("Photo", photo))
        .child(Text::new(if chosen { "A photo" } else { "No photo yet" }))
}

fn path_control() -> impl IntoElement {
    use bk::path_control::PathControl;

    let mut chosen = use_state(|| 2);
    VStack::new()
        .child(
            PathControl::new("Place")
                .item(Symbol::House, "Ana")
                .item(Symbol::Folder, "Documents")
                .item(Symbol::DocText, "Notes.txt")
                .on_select(move |part| chosen.set(part)),
        )
        .child(Text::new(format!("Part {}", *chosen.read() + 1)))
}

fn rule_editor() -> impl IntoElement {
    use bk::rule_editor::{Criterion, Predicate, Rule, RuleEditor, RuleField, RuleKind};

    let fields = vec![
        RuleField {
            label: "Name".into(),
            kind: RuleKind::Text,
        },
        RuleField {
            label: "Kind".into(),
            kind: RuleKind::Choice(vec!["File".into(), "Folder".into()]),
        },
    ];
    let filter = use_state(|| Predicate {
        all: true,
        rules: vec![Criterion::Rule(Rule::new(1, &fields, 1))],
    });
    RuleEditor::new("Filter", fields, filter)
}

fn tab_view() -> impl IntoElement {
    let tab = use_state(|| 0);
    let page = |text| rect().expanded().center().child(Text::new(text));
    TabView::new("Preferences")
        .tab(Symbol::GearShape, "General", page("General settings"))
        .tab(Symbol::Bell, "Alerts", page("Alert settings"))
        .selection(tab)
}

fn tab_bar() -> impl IntoElement {
    let page = |text| rect().expanded().center().child(Text::new(text));
    TabView::new("Library")
        .tab(Symbol::MusicNote, "Songs", page("All the songs"))
        .tab(Symbol::Heart, "Favorites", page("Your favorites"))
        .style(|_| TabViewStyle::tab_bar_only())
}

fn disclosure_group() -> impl IntoElement {
    use bk::views::group::DisclosureGroup;

    let sound = use_state(|| true);
    DisclosureGroup::new("More options")
        .expanded(true)
        .child(
            rect()
                .width(Size::fill())
                .child(Checkbox::new("Play a sound", sound)),
        )
        .width(Size::px(200.0))
}

fn table() -> impl IntoElement {
    use bk::views::table::Table;

    let selected = use_state(|| vec![1]);
    Table::new("Files", ["Name", "Size"])
        .rows(vec![
            vec!["Notes.txt".into(), "4 KB".into()],
            vec!["Photo.png".into(), "2 MB".into()],
            vec!["Song.mp3".into(), "5 MB".into()],
        ])
        .selection(selected)
}

fn outline() -> impl IntoElement {
    use bk::views::tree::{OutlineView, TreeNode};

    let selected = use_state(|| vec![vec![0, 1]]);
    let documents = TreeNode::new("Documents")
        .icon(Image::system(Symbol::Folder))
        .expanded(true)
        .child(TreeNode::new("Letter").icon(Image::system(Symbol::DocText)))
        .child(TreeNode::new("Report").icon(Image::system(Symbol::DocText)));
    let music = TreeNode::new("Music")
        .icon(Image::system(Symbol::Folder))
        .child(TreeNode::new("Song").icon(Image::system(Symbol::MusicNote)));
    OutlineView::new("Files", vec![documents, music]).selection(selected)
}

fn collection() -> impl IntoElement {
    use bk::views::collection::CollectionView;

    let selected = use_state(|| vec![0]);
    CollectionView::new("Documents")
        .items(["Notes", "Invoices", "Plans"])
        .icons(|_| Image::system(Symbol::Document))
        .selection(selected)
}

fn context_menu() -> impl IntoElement {
    use bk::menu::MenuItem;

    let mut chosen = use_state(|| "Right-click me".to_owned());
    rect()
        .expanded()
        .center()
        .child(Text::new(chosen.read().clone()))
        .context_menu(
            vec![
                MenuItem::action("copy", "Copy"),
                MenuItem::action("paste", "Paste"),
            ],
            move |id| chosen.set(format!("You chose {id}")),
        )
}

fn tooltip() -> impl IntoElement {
    Button::new("Save").help("Save the file")
}

fn popover() -> impl IntoElement {
    let mut shown = use_state(|| false);
    let volume = use_state(|| 0.6);
    rect()
        .child(Button::new("Sound").on_press(move |_| shown.set(true)))
        .popover(shown, (220.0, 60.0), move || {
            rect()
                .expanded()
                .center()
                .child(Slider::new("Volume", volume).width(Size::px(180.0)))
                .into()
        })
}

fn sheet() -> impl IntoElement {
    use bk::views::feedback::SheetButtons;

    let mut renaming = use_state(|| false);
    let mut name = use_state(|| "Notes".to_owned());
    let draft = use_state(|| "Notes".to_owned());
    VStack::new()
        .child(Text::new(name.read().clone()))
        .child(Button::new("Rename…").on_press(move |_| renaming.set(true)))
        .sheet(renaming, move || {
            VStack::new()
                .spacing(SPACE_4)
                .child(TextField::new(draft, "Name").auto_focus(true))
                .child(SheetButtons::new(
                    "Cancel",
                    move |_| renaming.set(false),
                    "Rename",
                    move |_| {
                        name.set(draft.read().clone());
                        renaming.set(false);
                    },
                ))
                .into()
        })
}

fn alert() -> impl IntoElement {
    use bk::views::feedback::Alert;

    let mut asking = use_state(|| false);
    let mut files = use_state(|| 3);
    VStack::new()
        .child(Text::new(format!("{} files", files.read())))
        .child(Button::new("Delete…").on_press(move |_| asking.set(true)))
        .alert(asking, move || {
            Alert::new("Delete a file?", "You can't undo this.")
                .destructive()
                .confirm("Delete", move |_| *files.write() -= 1)
        })
}

#[derive(PartialEq)]
struct Shown(usize);

impl Component for Shown {
    fn render(&self) -> impl IntoElement {
        rect()
            .expanded()
            .center()
            .padding(20.0)
            .child(CONTROLS[self.0].2())
    }
}

fn gallery() -> impl IntoElement {
    let selected = use_state(|| 0);
    let sidebar = CONTROLS
        .iter()
        .enumerate()
        .fold(Sidebar::new(), |sidebar, (index, (name, ..))| {
            sidebar.child(SidebarItem::new(*name).tag(selected, index))
        });
    let index = *selected.read();
    SplitView::new(
        sidebar.traffic_lights(true),
        rect()
            .expanded()
            .direction(Direction::Vertical)
            .child(Titlebar::new().title(CONTROLS[index].0).with_sidebar(true))
            .child(rect().key(index).expanded().child(Shown(index))),
    )
}

fn main() -> Result<(), RunError> {
    let name = std::env::args().nth(1);
    let only = CONTROLS
        .iter()
        .position(|control| Some(control.0) == name.as_deref());
    let app = Application::new("com.example.control-gallery");
    match only {
        Some(index) => app
            .window(CONTROLS[index].0, move || Shown(index))
            .options(move |window| window.size(CONTROLS[index].1)),
        None => app.window("Controls", gallery).options(|window| {
            window
                .size((760, 480))
                .window_style(WindowStyle::HiddenTitleBar)
        }),
    }
    .run()
}
