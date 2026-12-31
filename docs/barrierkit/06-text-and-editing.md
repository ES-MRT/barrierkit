# 6. Text and editing

**Goal:** add an editable text area, style its text and check its spelling.
**Scope:** multi-line editing, rich text, the font panel, spelling, token fields and the rule
editor. One-line fields are in [5](05-controls.md#text-fields); menus and popovers in
[7](07-menus-and-popovers.md); the portals in [13](13-app.md).
**Reader:** anyone who builds an editor, a notes app or a filter.
**Input:** a window with state ([2](02-first-app.md)). **Output:** an editor with styled text and
spell checking.

## Steps

1. Keep the text and its styles in the app:

   ```rust
   let notes = use_state(String::new);
   let styles = use_state(Vec::<StyleRun>::new);
   ```

2. Add the [editor](#text-editor):
   `TextEditor::new(notes, "Notes").styles(styles).height(Size::px(200.0))`.
3. Style the text with the keys of [Rich text](#rich-text) or the [font panel](#font-panel).
4. On Linux, install a Hunspell dictionary for the app language ([Spelling](#spelling)).

Ctrl in the shortcuts below is ⌘ on macOS ([Shortcuts](07-menus-and-popovers.md#shortcuts)).

## Edit menu

A secondary click on `TextField`, `SearchField`, `ComboBox`, `TokenField` or `TextEditor` opens
the edit menu: Undo, Redo, Cut, Copy, Paste and Select All. Each item focuses the field and
sends it its shortcut (Ctrl+Z, Y, X, C, V, A), so it acts on the field's own selection and
history. With the focus in a field, those shortcuts go to the field before the app's menu.

| Field | Cut and Copy | Undo and Redo |
|---|---|---|
| `TextEditor` | Disabled without a selection | Follow the editor's history |
| One-line fields | Always enabled: Freya's `Input` does not expose its selection | Always enabled |

On a misspelled word in `TextField` or `TextEditor`, the menu starts with the
[spelling](#spelling) items.

## Text editor

`text_editor::TextEditor` edits several lines with `freya-edit`. It looks like an `NSTextView`
in a bordered scroll view (`TEXT_EDITOR`) and always draws the system face. A selection covers the whole width of every
line it goes past. The placeholder has no paint, because SwiftUI's `TextEditor` draws none: give `placeholder` a color
in `TextEditorStyle` to show it.

| Method | Default | Effect |
|---|---|---|
| `TextEditor::new(value, placeholder)` | — | `value: State<String>` receives every edit |
| `.height(Size)` | fill | The text scrolls inside this height |
| `.styles(State<Vec<StyleRun>>)` | plain text | Turns on [rich text](#rich-text) |
| `.selection(State<Range<usize>>)` | none | The selected character range, empty for the caret, as SwiftUI's `TextEditor(text:selection:)`; the app sets it to place the caret and reads the user's moves from it |

| Key | Effect |
|---|---|
| Enter | New line |
| Escape | Drops the focus |
| Ctrl+Z | Undo |
| Ctrl+Y or Shift+Ctrl+Z | Redo |
| Ctrl+F | Opens the [find bar](#find-bar) |
| Ctrl+B, Ctrl+I, Ctrl+U | Toggle bold, italic or underline on the selection (with `styles`) |
| Ctrl+T | Opens the font panel for the selection (with `styles`) |

- A focused editor with a border draws an accent ring; with the style's `border: None` it draws
  none.
- An undo takes back a run of typing: letters that follow each other within
  `TEXT_EDITOR.typing_undo_ms`, as in a `TextField` and a `TextView`.
- When the app replaces `value`, the editor clears the selection and starts a new undo history.

**Style:** `TextEditorStyle`; its find bar takes `SearchFieldStyle`, `IconButtonStyle` and
`ButtonStyle` ([styles]).

### Find bar

Ctrl+F opens a bar above the text, as SwiftUI's `findNavigator`: a `SearchField`, the counter
(«2 of 3» or «Not Found»), previous and next buttons and Done. ↑, ↓ and Enter move between
matches; the current match is selected and scrolled into view.

`find_matches(text, query)` returns the matches as `(start, end)` character indices. It ignores
case, does not overlap and returns nothing for an empty query.

## Rich text

Module `rich_text`. The text stays in the `State<String>`; the styles live beside it as runs in
character indices.

| Type | Fields |
|---|---|
| `RunStyle` | `bold`, `italic`, `underline`, `strikethrough`, `link: Option<String>`, `family: Option<String>`, `size: Option<f32>`, `foreground_style: Option<ShapeStyle>`; `Default` is plain |
| `StyleRun` | `range: Range<usize>`, `style: RunStyle` |
| `FontChoice` | `family`, `size`, `bold`, `italic` |
| `Emphasis` | `Bold`, `Italic`, `Underline` |

```rust
let styles = use_state(|| vec![StyleRun {
    range: 0..5,
    style: RunStyle { bold: true, ..RunStyle::default() },
}]);
```

| Behavior | Rule |
|---|---|
| Typing | Runs move with the text. Typed text takes the style of the previous character, not its link |
| Ctrl+B, Ctrl+I, Ctrl+U | Removes the emphasis if the whole selection has it; adds it otherwise |
| Links | Accent and underlined. A click opens the link through the `OpenURI` portal |
| Fonts | `family` and `size` replace `BODY` for their run |
| Color | `foreground_style` paints its run, as `AttributedString.foregroundColor`; a link keeps the accent |

The pure functions behind it work on any runs:

| Function | Returns |
|---|---|
| `char_styles(runs, length)` | One `RunStyle` per character |
| `runs_from(styles)` | Runs that merge equal neighbors and skip plain text |
| `restyle_after_edit(runs, old, new)` | Runs moved after an edit from `old` to `new` |
| `toggle(runs, length, range, Emphasis)` | Runs with the emphasis toggled on `range` |
| `font_at(runs, length, index)` | The `FontChoice` at a character; `BODY` when unset |
| `apply_font(runs, length, range, &FontChoice)` | Runs with that font on `range` |
| `link_at(runs, index)` | The link at a character, if any |
| `markdown(source)` | The plain text and the runs of inline Markdown |

Not built, because Freya 0.5.4 has no span background, decoration style or
`ParagraphStyle` options: a span background, underline styles and colours,
baseline shift, kerning, paragraph attributes (alignment, indents, tabs),
lists, tables and RTF or HTML import and export.

## Text runs

`Text` takes SwiftUI's inline forms. Each is a `Text` again, so it keeps the layout and style
modifiers.

| Form | Result |
|---|---|
| `Text::new("a") + Text::new("b").bold(true)` | One paragraph of two runs. Each keeps what its author set; what neither set, such as a `foreground_style` on the sum, reaches both |
| ``Text::markdown("**b** *i* ~~s~~ `c` [t](https://x.org)")`` | Bold, italic, struck, monospaced and a link in the system's link color that opens through the `OpenURI` portal. A lone mark (`2 * 3`), `snake_case` and `\*` stay literal |
| `.text_selection(true)` | The reader selects with the pointer and copies |

```rust
// ✗ Text::new never reads Markdown
Text::new("**Done**")
// ✓
Text::markdown("**Done**")
```

Limits:

- Markdown is inline only: no headings, lists, images or line breaks.
- `.environment(OpenUrlAction::new(|url| ..))` over a `Text` takes its pressed links instead of the
  portal, as SwiftUI's `.environment(\.openURL, ..)` ([`open_url.rs`](../../crates/bk/examples/open_url.rs)).

  ![A window that says which link was pressed](assets/pieces/open-url.png)
- A link in a selectable text does not open.
- A sum takes the line height and paragraph options of the `Text` it starts from; a layout
  modifier of an operand is dropped, as in SwiftUI.
- A run has one decoration, so a link or an underline hides a strikethrough.
- SwiftUI deprecates `Text + Text` for string interpolation; Rust has no interpolation of views,
  so the kit keeps `+`.

Example: recipe
[42](../../.claude/skills/barrierkit-app/recipes.md#42-text-with-runs-markdown-and-selection).

## Font panel

Module `font_panel`, after `NSFontPanel`. `FontPicker::new(State<FontChoice>)` is a button with
the family and size; it opens the panel in a [popover](07-menus-and-popovers.md) and writes the
`State` on each change. On macOS it opens AppKit's `NSFontPanel` through the shared
`NSFontManager` (ADR 0118), which draws the collections, typefaces and preview itself; the
columns below are the kit's panel on Linux.

| Column | Content |
|---|---|
| Collection | All Fonts, Recently Used (this session), Fixed Width |
| Family | The system fonts and those added with `register_font` ([4](04-appearance-and-tokens.md#fonts)) |
| Typeface | Regular, and Italic, Bold and Bold Italic when the family has them |
| Size | `FONT_PANEL.sizes`; a field above takes any positive size |

```rust
FontPicker::new(font)
```

| Helper | Returns |
|---|---|
| `faces(&[FontStyle])` | The `(bold, italic)` pairs to list; Regular always |
| `parse_size(typed)` | `Some(size)` for a finite number above 0 |
| `remember(&mut recent, family)` | Moves the family to the front without duplicates |

**Style:** `ButtonStyle`; the rows of its panel take `OutlineViewStyle` ([styles]).

## Spelling

`TextField` and `TextEditor` check spelling with the system checker: `NSSpellChecker` on
macOS, and on Linux [spellbook](https://github.com/helix-editor/spellbook), which reads
Hunspell dictionaries (`.aff` and `.dic`).

1. On macOS the system checker picks the language from the word, as in other Mac apps. Its
   guesses try the user's preferred spelling languages in order until one has guesses.
2. On Linux the kit picks the dictionary from the app languages (`i18n::languages`,
   [17](17-languages.md)): the exact tag (`en_US`) first, then the first dictionary of the same
   language in sorted order.
3. It searches as Hunspell does: `DICPATH`, then `hunspell/` and `myspell/` under
   `XDG_DATA_HOME` and `XDG_DATA_DIRS`. On NixOS, install for example `hunspellDicts.en_US`.
4. The first field loads it on a separate thread. Without a dictionary nothing is marked.
5. Misspelled words get a row of red dots (`SPELLING.dot`). Words with digits are skipped.
6. A secondary click on one puts its guesses («No Guesses Found» when none) at the top of the
   edit menu, then Ignore Spelling and Learn Spelling.
7. Ignore accepts the word until the app quits. Learn adds it to the system's learned words on
   macOS (`NSSpellChecker.learnWord`). On Linux it appends it to Enchant's personal list,
   `$XDG_CONFIG_HOME/enchant/<dictionary>.dic`, shared with GTK and GNOME apps
   ([enchant(5)](https://man.archlinux.org/man/enchant.5.en)). The kit rereads the list when it
   changes, and never writes to a list it cannot read.

| Function | Returns |
|---|---|
| `words(text)` | Character ranges of the words; an apostrophe between letters joins them |
| `misspelled(text, known)` | The word ranges for which `known(word)` is false |
| `word_at(text, index)` | The word range that contains or touches `index` |
| `replace_chars(text, range, with)` | The text with that character range replaced |
| `dictionary_name(names, tag)` | The Linux dictionary for a language tag, as in step 2 |
| `personal_words(list)` | The words of a personal list, without blanks or `#` lines |

## Text replacements

On Linux, `TextField` replaces a word with the text Malaysia's Keyboard settings give it
(`text-substitutions` in the `keyboard` domain) when a space or a punctuation mark is typed
right after it, as AppKit's text system does with `NSSpellChecker.userReplacementsDictionary`.

1. Only text typed at the end of the field counts; a word typed in the middle stays.
2. `SecureField`, `SearchField` and `TextEditor` never replace.
3. The field reads the list when it appears. macOS does not read the system's list yet.

## Token field

`token_field::TokenField::new(State<Vec<String>>, placeholder)` keeps tags as capsules before a
text input, as `NSTokenField`. `.width(Size)` sets its width (default fill). While it has the focus it draws the
same focus ring as a [text field](05-controls.md#text-fields), and without tokens its text starts where a text field's
does; with the style's `border: None` it draws none.

| Input | Effect |
|---|---|
| Enter or `,` | Turns the typed text into a token |
| Backspace on empty input | Selects the last token; a second press removes it |
| ← → on empty input | Walk the tokens |
| Click on a token | Selects it |
| Backspace or Delete with a token selected | Removes it |

| Item | What it is |
|---|---|
| `commit_token(&mut tokens, draft)` | Trims spaces and a trailing comma and pushes the token; `false` if empty |
| `TokenKey` | `Backspace`, `Delete`, `Left`, `Right` |
| `token_selection(chosen, count, key)` | `(next selection, removed index)` for a key |

**Style:** `TokenFieldStyle`, also for the tokens of a `SearchField` ([styles]).

## Rule editor

`rule_editor::RuleEditor::new(label, fields, State<Predicate>)` edits a filter as rows of field,
operator and value, as `NSPredicateEditor`, and writes every change into the state.

```rust
let fields = vec![
    RuleField { label: "Name".into(), kind: RuleKind::Text },
    RuleField { label: "Kind".into(), kind: RuleKind::Choice(vec!["File".into(), "Folder".into()]) },
];
let predicate = use_state(|| Predicate { all: true, rules: vec![] });
RuleEditor::new("Filter", fields, predicate)
```

| Part | Behavior |
|---|---|
| Header | «Match All / Any of the following are true», and + at the end |
| Rule row | One level inside its header: field and operator `PopUpButton`s, then a `TextField` or, for `Choice`, a `PopUpButton`; − and + at the end. A line runs under each row |
| + | Adds a rule in the next row, the first one of the group when the row is a header; with Alt held, a compound rule with its own All/Any |
| − | Removes the row; an empty group goes too. The last top-level rule stays |

| Type | What it is |
|---|---|
| `RuleField { label, kind }` | A field the user can filter on |
| `RuleKind` | `Text`, `Number` or `Choice(Vec<Cow<'static, str>>)`; `Clone`, not `Copy` |
| `Operator` | `Contains`, `BeginsWith`, `EndsWith`, `Is`, `IsNot`, `Greater`, `Less` |
| `operators(&kind)` | Text: the first five; Number: `Is`, `IsNot`, `Greater`, `Less`; Choice: `Is`, `IsNot` |
| `Rule { id, field, operator, value }` | One condition. `Rule::new(id, fields, field)` takes the first operator and choice; `matches(&kind, actual)` compares numbers as numbers and text without case |
| `Criterion` | `Rule(Rule)` or `Group { id, predicate }` |
| `Predicate { all, rules }` | All or any of its criteria. `evaluate(fields, value_of)` checks an item; an empty «any» matches. Also `rule(id)`, `remove(id)`, `insert_after(id, fields, compound)` |

```rust
let shown = predicate.read().evaluate(&FIELDS, &|field| match field {
    0 => file.name.clone(),
    _ => file.kind.clone(),
});
```

**Style:** `RuleEditorStyle`; its rows take `PopUpButtonStyle`, `TextFieldStyle` and
`ButtonStyle`, all `ControlSize::Small`, so `.control_style(|s: PopUpButtonStyle| ..)` on the editor reaches them
([styles]).

Next: [7. Menus and popovers](07-menus-and-popovers.md).

[styles]: ../../.claude/skills/barrierkit-app/styles.md#which-controls-take-a-style
