# Examples

89 small programs, one for each thing people build. Each page says what the program
is for, shows it running on [Malaysia](https://github.com/ES-MRT/malaysia), tells you
what to press, and explains how it works and what to change.

## Run an example

In the folder of BarrierKit (on Linux, inside `nix develop`):

```sh
cargo run -p bk --example counter
```

To start an app from one:

1. Find the nearest program in the tables below.
2. Copy its file from [`crates/bk/examples/`](../../../crates/bk/examples/) to the
   `src/main.rs` of [your app](../02-first-app.md#steps).
3. Change the id in `Application::new`: it is the name of your app for the system.
4. Change only what you need, and build after each step.

The programs write their texts and a few colors in the code, to be short. A real app
[translates its texts](../17-languages.md) and takes its colors from
[the palette](../04-appearance-and-tokens.md).

## Start here

These pages teach the ideas that every other program uses. Read the first two in order.

| Page | Programs |
|---|---|
| [Start an app](start.md) | [`hello_world`](start.md#show-text-in-a-window), [`counter`](start.md#count-with-a-button), [`toggle`](start.md#turn-something-on-and-off), [`rows_and_columns`](start.md#put-views-in-rows-and-columns), [`reusable_view`](start.md#make-a-view-of-your-own) |
| [Keep and share values](state.md) | [`binding`](state.md#share-a-value-with-a-child-view), [`callback`](state.md#tell-the-parent-that-something-happened), [`value_binding`](state.md#use-a-value-that-lives-elsewhere), [`for_each`](state.md#draw-a-list-of-things), [`if_else`](state.md#show-one-view-or-another), [`environment`](state.md#give-a-value-to-everything-below), [`observable`](state.md#share-a-model), [`focus_state`](state.md#move-the-keyboard-to-a-field), [`disabled`](state.md#turn-off-a-group-of-controls), [`app_storage`](state.md#remember-a-setting) |
| [Programs translated from SwiftUI](translated.md) | [`swift_counter`](translated.md#a-counter), [`swift_components`](translated.md#views-of-your-own), [`swift_form`](translated.md#a-form), [`swift_lists`](translated.md#lists), [`swift_styles`](translated.md#styles) |

## What people press and read

| Page | Programs |
|---|---|
| [Interactive elements](interactive-elements.md) | [`control_gallery`](interactive-elements.md), [`color_picker`](interactive-elements.md#color-picker): **every control with its picture and its code** |
| [Use controls](controls.md) | [`button_label`](controls.md#put-a-symbol-in-a-button), [`combo_button`](controls.md#offer-other-ways-to-do-the-same-thing), [`pop_up_buttons`](controls.md#choose-one-from-a-menu), [`number_field`](controls.md#type-a-number-or-step-it), [`settings_form`](controls.md#make-a-settings-form), [`control_sizes`](controls.md#make-controls-bigger-or-smaller), [`control_modifiers`](controls.md#add-space-and-a-help-text), [`keyboard_shortcut`](controls.md#press-a-button-from-the-keyboard) |
| [Change how things look](styling.md) | [`styled_control`](styling.md#restyle-one-control-a-group-or-the-app), [`style_each_control`](styling.md#see-every-control-with-a-style-of-its-own) |
| [Text and symbols](text.md) | [`text_runs`](text.md#mix-styles-in-one-line), [`open_url`](text.md#handle-a-link-yourself), [`named_symbols`](text.md#use-any-symbol-by-its-name), [`canvas_text`](text.md#move-letters-one-by-one) |
| [Lists and tables](lists.md) | [`list_rows`](lists.md#draw-each-row-your-way), [`visible_rows`](lists.md#show-a-hundred-thousand-rows), [`scroll_position`](lists.md#scroll-to-a-place), [`search_files`](lists.md#search-files-by-name) |
| [Tell the person something](messages.md) | [`presentations`](messages.md#ask-before-deleting), [`popups`](messages.md#open-a-popover-or-a-sheet-yourself), [`toasts`](messages.md#say-it-is-done-and-offer-to-undo), [`bottom_sheet`](messages.md#slide-a-sheet-over-a-page) |

## The shape of an app

| Page | Programs |
|---|---|
| [Windows](windows.md) | [`window_designs`](windows.md#see-every-kind-of-window), [`custom_window`](windows.md#draw-your-own-title-bar), [`hidden_title_bar`](windows.md#let-a-picture-fill-the-window), [`titlebar_over_gradient`](windows.md#put-buttons-over-a-picture), [`document_window`](windows.md#let-a-page-scroll-under-the-title), [`full_screen`](windows.md#know-when-the-window-is-in-full-screen), [`scenes`](windows.md#open-more-windows), [`settings_window`](windows.md#open-a-settings-window), [`hud_panel`](windows.md#float-a-panel-over-a-photo) |
| [Toolbars and sidebars](toolbars-and-sidebars.md) | [`tasks_list`](toolbars-and-sidebars.md#add-buttons-to-the-title-bar), [`toolbar_items`](toolbars-and-sidebars.md#say-what-each-button-is-for), [`notes_sidebar`](toolbars-and-sidebars.md#add-a-sidebar), [`sidebar_badge`](toolbars-and-sidebars.md#mark-a-row-of-the-sidebar), [`three_columns`](toolbars-and-sidebars.md#show-three-columns), [`inspector`](toolbars-and-sidebars.md#show-details-at-the-right), [`navigation_stack`](toolbars-and-sidebars.md#go-into-a-page-and-back), [`pages`](toolbars-and-sidebars.md#swipe-through-pages) |
| [Arrange a window](layout.md) | [`layout_grid`](layout.md#line-up-names-and-values), [`layout_layers`](layout.md#put-views-on-top-of-others), [`flow_layout`](layout.md#wrap-tags-and-move-them), [`right_to_left`](layout.md#turn-an-interface-around-for-arabic-or-hebrew), [`accessibility`](layout.md#describe-a-window-to-a-screen-reader) |
| [Files, clipboard and menus](files-and-menus.md) | [`file_dialogs`](files-and-menus.md#ask-for-a-file), [`documents`](files-and-menus.md#open-and-save-a-document), [`pasteboard`](files-and-menus.md#copy-paste-and-drag), [`actions`](files-and-menus.md#put-a-command-in-the-menu-bar), [`folder_task`](files-and-menus.md#count-the-files-of-a-folder), [`stopwatch`](files-and-menus.md#measure-time) |

## Drawing and motion

| Page | Programs |
|---|---|
| [Draw shapes, charts and shaders](drawing.md) | [`shapes`](drawing.md#draw-shapes), [`mesh_gradient`](drawing.md#paint-a-mesh-gradient), [`chart_3d`](drawing.md#show-a-chart-in-three-dimensions), [`canvas_pointer`](drawing.md#draw-where-the-pointer-is), [`now_playing`](drawing.md#animate-a-small-drawing), [`shader_passes`](drawing.md#write-a-shader), [`compositing_group`](drawing.md#fade-several-views-as-one) |
| [Make things move](motion.md) | [`with_animation`](motion.md#open-and-close-a-detail), [`transitions`](motion.md#show-and-hide-with-an-animation), [`content_transition`](motion.md#change-a-badge), [`keyframes`](motion.md#play-an-animation-of-several-steps), [`springs`](motion.md#move-a-ball-on-a-spring), [`gestures`](motion.md#answer-to-taps-holds-and-drags) |
| [Glass](glass.md) | [`glass_effect`](glass.md#put-glass-behind-a-view), [`glass_container`](glass.md#join-buttons-in-one-glass), [`glass_toolbar`](glass.md#let-the-content-pass-under-a-toolbar), [`glass_window`](glass.md#put-glass-over-a-list) |

## See also

- [Tools for AI agents](../ai-tools.md): let an agent write from these programs
- [Glossary](../20-glossary.md): the name of everything
- [Demos](https://github.com/ES-MRT/demos): two larger apps, one with the kit and one
  with SwiftUI
