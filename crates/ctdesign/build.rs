use std::path::PathBuf;
use std::{env, fs};

use serde_json::Value;

#[path = "build/tengen.rs"]
mod tengen;

use tengen::{Look, Tengen, entries, families, float, parse_color, rgba};

const THEMES: [(&str, &str); 3] = [
    ("LIGHT", "light"),
    ("DARK", "dark"),
    ("DARK_TINT", "dark-tint"),
];

const CONSTANTS: &str = r"
TITLEBAR_CLIENT_HEIGHT u32 size.titlebar-h
TITLEBAR_UTILITY_HEIGHT u32 size.titlebar-utility-h
TRAFFIC_UTILITY_SIZE f32 components.window.traffic-lights.utility.size
TRAFFIC_UTILITY_ORIGIN f32 components.window.traffic-lights.utility.origin
PANEL_GLOW_DEPTH f32 size.panel-glow-depth
FRAME_LINE_WIDTH f32 size.frame-line-width
TITLEBAR_DOUBLE_CLICK DoubleClick components.window.titlebar.double-click
WINDOW_CORNER WindowCorner components.window.corner
CORNER_SMOOTHING f32 components.corner.smoothing
NAVIGATION_PARALLAX f32 components.navigation.parallax
NAVIGATION_DIM f32 components.navigation.dim
SCROLL_POCKET_BLUR f32 components.scroll-pocket.blur
SCROLL_POCKET_SCALE_LIGHT f32 components.scroll-pocket.scale-light
SCROLL_POCKET_OFFSET_LIGHT f32 components.scroll-pocket.offset-light
SCROLL_POCKET_SCALE_DARK f32 components.scroll-pocket.scale-dark
SCROLL_POCKET_OFFSET_DARK f32 components.scroll-pocket.offset-dark
CORNER_CONCENTRIC_REGION f32 components.corner.concentric-region
CORNER_WINDOW CornerShape components.corner.window
CORNER_SHEET CornerShape components.corner.sheet
CORNER_ALERT CornerShape components.corner.alert
CORNER_MENU CornerShape components.corner.menu
CORNER_TOOLTIP CornerShape components.corner.tooltip
CORNER_SEARCH_SUGGESTIONS CornerShape components.corner.search-suggestions
CORNER_CONTROL_CENTER CornerShape components.corner.control-center
CORNER_CONTROLS CornerControls components.corner.controls
WINDOW_RESIZE WindowResize components.window edge=resize-edge corner=resize-corner
SIDEBAR_INSERTION_LINE f32 components.window.sidebar.insertion-line
DIALOG_PADDING f32 components.dialog.padding
DIALOG_ALERT_WIDTH f32 components.dialog.alert-width
DIALOG_ALERT_MAX_WIDTH f32 components.dialog.alert-max-width
DIALOG_ALERT_PADDING f32 components.dialog.alert-padding
DIALOG_ALERT_TEXT_INSET f32 components.dialog.alert-text-inset
DIALOG_ALERT_SPACING f32 components.dialog.alert-spacing
DIALOG_ALERT_LINE_HEIGHT u32 components.dialog.alert-line-height
DIALOG_ALERT_ICON f32 components.dialog.alert-icon
DIALOG_ALERT_ICON_GAP f32 components.dialog.alert-icon-gap
DIALOG_ALERT_STACK_SPACING f32 components.dialog.alert-stack-spacing
DIALOG_ALERT_HELP_SIZE f32 components.dialog.alert-help-size
DIALOG_ALERT_HELP_INSET f32 components.dialog.alert-help-inset
DIALOG_ALERT_BADGE f32 components.dialog.alert-badge
DIALOG_ALERT_CAUTION_TOP Rgba components.dialog.alert-caution-top
DIALOG_ALERT_CAUTION_BOTTOM Rgba components.dialog.alert-caution-bottom
DIALOG_ALERT_CAUTION_RIM_TOP Rgba components.dialog.alert-caution-rim-top
DIALOG_ALERT_CAUTION_RIM_BOTTOM Rgba components.dialog.alert-caution-rim-bottom
DIALOG_ALERT_CAUTION_RIM f32 components.dialog.alert-caution-rim
DIALOG_ALERT_CAUTION_SIZE f32 components.dialog.alert-caution-size
DIALOG_ALERT_CAUTION_AT [f32;2] components.dialog.alert-caution-at
DIALOG_BUTTON_WIDTH f32 components.dialog.button-width
BUTTON_DESTRUCTIVE_FILL f32 components.button.destructive-fill
DIALOG_SHEET_WIDTH u32 components.dialog.sheet-width
DIALOG_SHEET_HEIGHT u32 components.dialog.sheet-height
DIALOG_SOLID_LIGHT Rgba components.dialog.solid-light
DIALOG_SOLID_DARK Rgba components.dialog.solid-dark
DIALOG_SOLID_SCRIM_LIGHT Rgba components.dialog.solid-scrim-light
POPUP WindowStyle components.shell.menu.panel corner_radius=radius superellipse_exponent=components.window.corner.exponent
MENU_SEPARATOR_INK_MIX f32 components.shell.menu.separator.tint-ink-mix
LAYER_FACTOR_BG_SUNKEN f32 appearance.layer-factors.bg-sunken
LAYER_FACTOR_CONTROL f32 appearance.layer-factors.bg-control
LAYER_FACTOR_LINE f32 appearance.layer-factors.line
LAYER_FACTOR_SURFACE f32 appearance.layer-factors.bg-surface
LAYER_FACTOR_RAISED f32 appearance.layer-factors.bg-raised
SLIDER SliderMetrics components.slider
CHECKBOX CheckboxMetrics components.checkbox
SWITCH SwitchMetrics components.switch transition_ms=transition press_ms=press
SEGMENTED SegmentedMetrics components.segmented
FOCUS_RING FocusRingMetrics components.focus-ring
BUTTON ButtonMetrics components.button
TEXT_FIELD TextFieldMetrics components.text-field
SEARCH_FIELD SearchFieldMetrics components.search-field
TEXT_EDITOR TextEditorMetrics components.text-editor
ACCENT_RULE AccentRule components.settings.accent-rule
PROGRESS ProgressMetrics components.progress
    indeterminate_ms=indeterminate.duration spinner_ms=spinner.duration spinner_frames=spinner.frames fill_ms=fill.duration fill_curve=fill.curve
TOOLTIP TooltipMetrics components.tooltip delay_ms=delay
FULLSCREEN_GLASS FullscreenGlassMetrics components.window.titlebar.fullscreen-glass
FULLSCREEN_BAR FullscreenBarMetrics components.window.titlebar.fullscreen-bar
BACKDROP BackdropMetrics components.backdrop
BACKDROP_SCENES BackdropScenes components.backdrop-scenes
SYMBOL SymbolMetrics components.symbol
SYMBOL_SCALE_SIZE [f32;3] components.symbol.scale-size
SYMBOL_WEIGHT_STROKE_SMALL [f32;9] components.symbol.weight-stroke-small
SYMBOL_WEIGHT_STROKE_MEDIUM [f32;9] components.symbol.weight-stroke-medium
SYMBOL_WEIGHT_STROKE_LARGE [f32;9] components.symbol.weight-stroke-large
SYMBOL_HIERARCHY [f32;3] components.symbol.hierarchy
ICON_STYLE IconStyleMetrics components.icon-style
ICON_PLATE IconPlateMetrics components.icon-plate
ICON_PLATE_LOBE_DARK IconPlateLook components.icon-plate.lobe-dark
ICON_PLATE_LOBE_LIGHT IconPlateLook components.icon-plate.lobe-light
ICON_PLATE_GRAPHITE IconPlateLook components.icon-plate.graphite
ICON_PLATE_SILVER IconPlateLook components.icon-plate.silver
ICON_PLATE_CLEAR IconPlateLook components.icon-plate.clear
ICON_PLATE_CLEAR_DARK IconPlateLook components.icon-plate.clear-dark
ICON_PLATE_TINTED IconPlateLook components.icon-plate.tinted
ICON_PLATE_TINTED_DARK IconPlateLook components.icon-plate.tinted-dark
LEVEL_RING_RADII [f32;4] components.level-indicator.ring-radii
LEVEL_BOTTOM [f32;4] components.level-indicator.bottom
ICON_LOGO_CLEAR IconLogoEnds components.icon-logo.clear
ICON_LOGO_CLEAR_DARK IconLogoEnds components.icon-logo.clear-dark
ICON_LOGO_TINTED IconLogoEnds components.icon-logo.tinted
ICON_LOGO_TINTED_DARK IconLogoEnds components.icon-logo.tinted-dark
SLIDER_FAT SliderFatMetrics components.slider.fat
SLIDER_KEY_STEP f32 components.slider.keyboard-step
ICON_BUTTON IconButtonMetrics components.icon-button
CHART ChartMetrics components.chart
STEPPER StepperMetrics components.stepper
HELP_LINK HelpLinkMetrics components.help-link
COMBO_BOX ComboBoxMetrics components.combo-box
POPOVER PopoverMetrics components.popover
GROUP_BOX GroupBoxMetrics components.group-box
COLOR_PICKER ColorPickerMetrics components.color-picker
COLOR_PANEL ColorPanelMetrics components.color-panel
CIRCULAR_SLIDER CircularSliderMetrics components.circular-slider
TOKEN_FIELD TokenFieldMetrics components.token-field
DATE_PICKER DatePickerMetrics components.date-picker
PATH_CONTROL PathControlMetrics components.path-control
ICON_PICKER IconPickerMetrics components.icon-picker
TAG_DOTS TagDotsMetrics components.tag-dots
THUMBNAIL_PAGE ThumbnailPageMetrics components.thumbnail-page
DISCLOSURE DisclosureMetrics components.disclosure
FONT_PANEL FontPanelMetrics components.font-panel
SPELLING SpellingMetrics components.spelling
DRAG DragMetrics components.drag
IMAGE_WELL ImageWellMetrics components.image-well
LEVEL_INDICATOR LevelIndicatorMetrics components.level-indicator
GAUGE GaugeMetrics components.gauge
TOOLBAR_SEARCH_WIDTH f32 components.toolbar-search-width
TOOLBAR_SEARCH_MIN_WIDTH f32 components.toolbar-search-min-width
TOOLBAR_SEARCH_OPEN_WIDTH f32 components.toolbar-search-open-width
TOOLBAR_SEARCH_SHARE f32 components.toolbar-search-share
TOOLBAR_PALETTE_CELL_WIDTH f32 components.toolbar-palette.cell-width
TOOLBAR_PALETTE_CELL_HEIGHT f32 components.toolbar-palette.cell-height
TOOLBAR_PALETTE_ROW_GAP f32 components.toolbar-palette.row-gap
TOOLBAR_PALETTE_PADDING_X f32 components.toolbar-palette.padding-x
TOOLBAR_PALETTE_PADDING_TOP f32 components.toolbar-palette.padding-top
TOOLBAR_PALETTE_ITEMS_INSET f32 components.toolbar-palette.items-inset
TOOLBAR_PALETTE_CELL_GAP f32 components.toolbar-palette.cell-gap
TOOLBAR_PALETTE_SHEET_WIDTH f32 components.toolbar-palette.sheet-width
TOOLBAR_PALETTE_SHEET_HEIGHT f32 components.toolbar-palette.sheet-height
TOOLBAR_PALETTE_SPACE f32 components.toolbar-palette.space
TOOLBAR_PALETTE_FLEXIBLE_SPACE_WIDTH f32 components.toolbar-palette.flexible-space-width
TOOLBAR_PALETTE_IN_BAR_OPACITY f32 components.toolbar-palette.in-bar-opacity
TOOLBAR_PALETTE_IN_BAR_LABEL_OPACITY f32 components.toolbar-palette.in-bar-label-opacity
TOOLBAR_PALETTE_CELL_DARK Rgba components.toolbar-palette.cell-dark
TOOLBAR_PALETTE_SEARCH_WIDTH f32 components.toolbar-palette.search-width
TOOLBAR_PALETTE_VEIL_DARK Rgba components.toolbar-palette.veil-dark
TOOLBAR_PALETTE_DONE_WIDTH f32 components.toolbar-palette.done-width
TOOLBAR_ICON_AND_LABEL_HEIGHT f32 components.toolbar-display.icon-and-label-height
TOOLBAR_LABEL_SIZE f32 components.toolbar-display.label-size
TOOLBAR_LABEL_GAP f32 components.toolbar-display.label-gap
TOOLBAR_PILL_HEIGHT f32 components.toolbar-display.pill-height
TOOLBAR_PILL_PADDING_X f32 components.toolbar-display.pill-padding-x
GLASS_TOOLGROUP_MORPH_MS u32 components.glass.toolgroup.morph-ms
GLASS_TOOLGROUP_MORPH_BOUNCE f32 components.glass.toolgroup.morph-bounce
GLASS_TOOLGROUP_PRESSED_OFFSET f32 components.glass.toolgroup.pressed-offset
GLASS_TOOLGROUP_RETURN_GLYPH_MS u32 components.glass.toolgroup.return-glyph-ms
GLASS_TOOLGROUP_CONTAINER_SPACING f32 components.glass.toolgroup.container-spacing
GLASS_TOOLGROUP_TONE_DARK [f32;2] components.glass.toolgroup.tone-dark
GLASS_TOOLGROUP_OUTLINE_DARK [f32;4] components.glass.toolgroup.outline-dark
GLASS_TOOLGROUP_INACTIVE_DARK [f32;2] components.glass.toolgroup.inactive-dark
GLASS_TOOLGROUP_INACTIVE_OUTLINE_DARK [f32;4] components.glass.toolgroup.inactive-outline-dark
GLASS_TOOLGROUP_RIM_DARK [f32;3] components.glass.toolgroup.rim-dark
GLASS_TOOLGROUP_RIM_ANGLE_POWER f32 components.glass.toolgroup.rim-angle-power
GLASS_TOOLGROUP_REDUCED_DARK Rgba components.glass.toolgroup.reduced-dark
GLASS_TOOLGROUP_REDUCED_OUTLINE_DARK Rgba components.glass.toolgroup.reduced-outline-dark
GLASS_TOOLGROUP_REDUCED_RIM_DARK Rgba components.glass.toolgroup.reduced-rim-dark
GLASS_TOOLGROUP_REDUCED_LIGHT Rgba components.glass.toolgroup.reduced-light
GLASS_TOOLGROUP_REDUCED_OUTLINE_LIGHT Rgba components.glass.toolgroup.reduced-outline-light
GLASS_INTERACTION_HOVERED_DARK [f32;2] components.glass.interaction.hovered-dark
GLASS_INTERACTION_HOVERED_LIGHT [f32;2] components.glass.interaction.hovered-light
GLASS_INTERACTION_PRESSED_DARK [f32;2] components.glass.interaction.pressed-dark
GLASS_INTERACTION_PRESSED_LIGHT [f32;2] components.glass.interaction.pressed-light
GLASS_INTERACTION_RELEASE_SETTLE_MS u32 components.glass.interaction.release-settle-ms
GLASS_SEARCH_GLYPH_IN_MS u32 components.glass.search.glyph-in-ms
GLASS_SEARCH_GLYPH_IN_BOUNCE f32 components.glass.search.glyph-in-bounce
GLASS_OVERFLOW_EDGE_MS u32 components.glass.overflow.edge-ms
GLASS_OVERFLOW_EDGE_BOUNCE f32 components.glass.overflow.edge-bounce
GLASS_OVERFLOW_GLYPH_SCALE_MS u32 components.glass.overflow.glyph-scale-ms
GLASS_OVERFLOW_GLYPH_SCALE_CURVE [f32;4] components.glass.overflow.glyph-scale-curve
GLASS_OVERFLOW_GLYPH_SLIDE f32 components.glass.overflow.glyph-slide
GLASS_OVERFLOW_GLYPH_SLIDE_MS u32 components.glass.overflow.glyph-slide-ms
GLASS_OVERFLOW_GLYPH_SLIDE_CURVE [f32;4] components.glass.overflow.glyph-slide-curve
GLASS_OVERFLOW_MENU_OFFSET [f32;2] components.glass.overflow.menu-offset
GLASS_MENU_PULL_DOWN_OFFSET [f32;2] components.glass.menu.pull-down-offset
GLASS_MENU_CLOSE_MS u32 components.glass.menu.close-ms
GLASS_MENU_CLOSE_CURVE [f32;4] components.glass.menu.close-curve
GLASS_MENU_CHOICE_CLOSE_MS u32 components.glass.menu.choice-close-ms
GLASS_MENU_CHOICE_CLOSE_CURVE [f32;4] components.glass.menu.choice-close-curve
GLASS_MENU_CHOICE_BLINK_DELAY_MS u32 components.glass.menu.choice-blink-delay-ms
GLASS_MENU_CHOICE_CLOSE_DELAY_MS u32 components.glass.menu.choice-close-delay-ms
GLASS_MENU_CHOICE_BLINK_MS u32 components.glass.menu.choice-blink-ms
GLASS_MENU_SHADOW_ALPHA f32 components.glass.menu.shadow-alpha
GLASS_MENU_SHADOW_DECAY f32 components.glass.menu.shadow-decay
GLASS_MENU_RIM_DARK [f32;5] components.glass.menu.rim-dark
GLASS_MENU_OUTLINE_DARK [f32;4] components.glass.menu.outline-dark
GLASS_MENU_REDUCED_OUTLINE_DARK Rgba components.glass.menu.reduced-outline-dark
GLASS_MENU_REDUCED_HIGHLIGHT_DARK Rgba components.glass.menu.reduced-highlight-dark
GLASS_POPOVER_APPEAR_MS u32 components.glass.popover.appear-ms
GLASS_POPOVER_APPEAR_BOUNCE f32 components.glass.popover.appear-bounce
GLASS_POPOVER_DISMISS_MS u32 components.glass.popover.dismiss-ms
GLASS_POPOVER_DISMISS_BOUNCE f32 components.glass.popover.dismiss-bounce
GLASS_POPOVER_RIM_DARK [f32;2] components.glass.popover.rim-dark
GLASS_POPOVER_OUTLINE_DARK [f32;2] components.glass.popover.outline-dark
GLASS_SHEET_FADE_IN_MS u32 components.glass.sheet.fade-in-ms
GLASS_SHEET_OFFSET f32 components.glass.sheet.offset
GLASS_SHEET_SLIDE_IN_MS u32 components.glass.sheet.slide-in-ms
GLASS_SHEET_SLIDE_IN_CURVE [f32;4] components.glass.sheet.slide-in-curve
GLASS_SHEET_FADE_OUT_MS u32 components.glass.sheet.fade-out-ms
GLASS_SHEET_FADE_OUT_CURVE [f32;4] components.glass.sheet.fade-out-curve
GLASS_SHEET_SLIDE_OUT_MS u32 components.glass.sheet.slide-out-ms
GLASS_SHEET_SLIDE_OUT_CURVE [f32;4] components.glass.sheet.slide-out-curve
GLASS_SHEET_DIM_MS u32 components.glass.sheet.dim-ms
GLASS_SHEET_RESIZE_MS u32 components.glass.sheet.resize-ms
GLASS_SHEET_RESIZE_CURVE [f32;4] components.glass.sheet.resize-curve
GLASS_ALERT_START_SCALE f32 components.glass.alert.start-scale
GLASS_ALERT_PEAK_SCALE f32 components.glass.alert.peak-scale
GLASS_ALERT_SCALE_START_MS u32 components.glass.alert.scale-start-ms
GLASS_ALERT_PEAK_MS u32 components.glass.alert.peak-ms
GLASS_ALERT_SCALE_IN_CURVE [f32;4] components.glass.alert.scale-in-curve
GLASS_ALERT_PRESENT_MS u32 components.glass.alert.present-ms
GLASS_ALERT_FADE_IN_MS u32 components.glass.alert.fade-in-ms
GLASS_ALERT_FADE_IN_CURVE [f32;4] components.glass.alert.fade-in-curve
GLASS_ALERT_DISMISS_MS u32 components.glass.alert.dismiss-ms
GLASS_ALERT_DISMISS_CURVE [f32;4] components.glass.alert.dismiss-curve
GLASS_TAB_BAR_CLOSE_MS u32 components.glass.tab-bar.close-ms
GLASS_INSPECTOR_INACTIVE_DARK Rgba components.glass.inspector.inactive-dark
GLASS_SIDEBAR_TINT_K_DARK [f32;3] components.glass.sidebar.tint-k-dark
GLASS_SIDEBAR_TINT_NEUTRAL_DARK [f32;3] components.glass.sidebar.tint-neutral-dark
GLASS_SIDEBAR_REDUCED_LINE_LIGHT Rgba components.glass.sidebar.reduced-line-light
GLASS_SIDEBAR_REDUCED_LINE_DARK Rgba components.glass.sidebar.reduced-line-dark
GLASS_STATUS_BAR_HEIGHT f32 components.glass.status-bar.height
GLASS_STATUS_BAR_RESIZE_MS u32 components.glass.status-bar.resize-ms
GLASS_STATUS_BAR_RESIZE_CURVE [f32;4] components.glass.status-bar.resize-curve
GLASS_PATH_BAR_HEIGHT f32 components.glass.path-bar.height
KNOB_HELD_SHADOW_LIGHT BoxShadow shadow.knob-held-light
KNOB_HELD_SHADOW_DARK BoxShadow shadow.knob-held-dark
GLASS_MENU_DARK_SHADOW BoxShadow shadow.menu-dark
GLASS_POPOVER_LIGHT_SHADOW BoxShadow shadow.popover-light
GLASS_POPOVER_DARK_SHADOW BoxShadow shadow.popover-dark
GLASS_SHEET_LIGHT_SHADOW BoxShadow shadow.sheet-light
GLASS_SHEET_DARK_SHADOW BoxShadow shadow.sheet-dark
GLASS_ALERT_LIGHT_SHADOW BoxShadow shadow.alert-light
GLASS_ALERT_DARK_SHADOW BoxShadow shadow.alert-dark
GLASS_ALERT_SHEET_LIGHT_SHADOW BoxShadow shadow.alert-sheet-light
GLASS_ALERT_SHEET_DARK_SHADOW BoxShadow shadow.alert-sheet-dark
TOOLBAR_SEARCH_EXPAND_MS u32 components.toolbar-search-motion.expand-ms
TOOLBAR_SEARCH_EXPAND_BOUNCE f32 components.toolbar-search-motion.expand-bounce
TOOLBAR_SEARCH_COLLAPSE_MS u32 components.toolbar-search-motion.collapse-ms
TOOLBAR_SEARCH_COLLAPSE_BOUNCE f32 components.toolbar-search-motion.collapse-bounce
TOOLBAR_SEARCH_INK_WIDTH f32 components.toolbar-search-motion.ink-width
TOOLBAR_SEARCH_GLYPH_MS u32 components.toolbar-search-motion.glyph-ms
TOOLBAR_SEARCH_GLYPH_BOUNCE f32 components.toolbar-search-motion.glyph-bounce
TOOLBAR_SEARCH_RING_MS u32 components.toolbar-search-motion.ring-ms
BADGE BadgeMetrics components.badge
MEDIA MediaMetrics components.media
MATERIAL MaterialMetrics components.material
SCROLL_EDGE ScrollEdgeMetrics components.scroll-edge
SCROLL_BAR ScrollBarMetrics components.scroll-bar hide_delay_ms=hide-delay fade_in_ms=fade-in fade_out_ms=fade-out
GESTURE GestureMetrics components.gesture tap_interval_ms=tap-interval long_press_ms=long-press-duration
SCROLL_PHYSICS ScrollPhysicsMetrics components.scroll-physics velocity_window_ms=velocity-window
SCROLL_FLING_POWER i32 components.scroll-physics.fling-power
SCROLL_SETTLED_OVER f32 components.scroll-physics.settled-over
SCROLL_SETTLED_SPEED f32 components.scroll-physics.settled-speed
LIST_SECTION ListSectionMetrics components.list-section
LIST_GROUP ListGroupMetrics components.list-group
    separator_inset=separator.inset-left header_padding=section-header.padding
SPACE_1 f32 space.1
SPACE_2 f32 space.2
SPACE_3 f32 space.3
SPACE_4 f32 space.4
SPLIT_VIEW SplitViewMetrics components.split-view
SPLIT_PANES SplitPanesMetrics components.split-panes
TABLE TableMetrics components.table
COLLECTION CollectionMetrics components.collection
TAB_VIEW TabViewMetrics components.tab-view
TOOLBAR_TABS ToolbarTabsMetrics components.toolbar-tabs
    padding=container.padding gap=container.gap icon=tab.icon
    icon_gap=tab.gap font_size=tab.font.size font_weight=tab.font.weight
ACCENT_MIN_CONTRAST_ON_WINDOW f32 appearance.contrast.accent-on-window
ON_ACCENT_MIN_CONTRAST f32 appearance.contrast.on-accent
ACCENT_CHROMA_GAIN f32 appearance.modes.accent.chroma-gain
WALLPAPER_TINTING_SIDEBAR f32 appearance.wallpaper-tinting.sidebar
WALLPAPER_TINTING_SIDEBAR_LIFT f32 appearance.wallpaper-tinting.sidebar-lift
WALLPAPER_TINTING_TARGET f32 appearance.wallpaper-tinting.target
TEXT_SIZES [f32;6] appearance.accessibility.text-sizes
MENU_DARK_INK_ABOVE f32 components.shell.menu.dark-ink-above
TRAFFIC_RING_WIDTH f32 components.window.traffic-lights.ring-width
TRAFFIC_MARGIN f32 components.window.traffic-lights.margin
TRAFFIC_GLYPH_FADE_MS u64 components.window.traffic-lights.glyph-fade-ms
TRAFFIC_CLOSE_MINIMIZE_DARKEN f32
    components.window.traffic-lights.styles.accent.close-minimize-darken
TRAFFIC_ZOOM_LIGHTEN f32 components.window.traffic-lights.styles.accent.zoom-lighten
TRAFFIC_GLYPHS TrafficGlyphs components.window.traffic-lights.glyphs
    close=close.segments minimize=minimize.segments zoom=zoom.triangles
    zoom_exit=zoom-exit.triangles plus=plus.segments
TRAFFIC_PRESS TrafficPress components.window.traffic-lights.pressed
TRAFFIC_RELAX_MS u32 components.window.traffic-lights.relax-ms
TRAFFIC_RELAX_CURVE [f32;4] components.window.traffic-lights.relax-curve
TRAFFIC_RELEASE_OUTSIDE_MS u32 components.window.traffic-lights.release-outside-ms
TRAFFIC_RELEASE_OUTSIDE_CURVE [f32;4] components.window.traffic-lights.release-outside-curve
BODY Font font.styles.body
LARGE_TITLE Font font.styles.display
TITLE Font font.styles.title-1
TITLE_2 Font font.styles.title-2
HEADLINE Font font.styles.headline
CALLOUT Font font.styles.callout
CAPTION Font font.styles.caption
TITLE_3 Font font.styles.title-3
TOOLBAR_TITLE Font font.styles.toolbar-title
UTILITY_TITLE Font font.styles.utility-title
TOOLBAR_TITLE_SUBTITLED Font font.styles.toolbar-title-subtitled
ABOUT_NAME Font font.styles.about-name
SUBHEADLINE Font font.styles.subheadline
FOOTNOTE Font font.styles.footnote
CAPTION_2 Font font.styles.caption-2
MONO Font font.styles.mono
TEXT_LINE_HEIGHT f32 font.line-height-scale
SHADOW ShadowStyle shadow.layers.light
SHADOW_DARK ShadowStyle shadow.layers.dark
WINDOW_SHADOW_LIGHT WindowShadow shadow.window.light
WINDOW_SHADOW_DARK WindowShadow shadow.window.dark
WINDOW_SHADOW_SPREAD f32 shadow.window.spread
KNOB_SHADOW ShadowLayer shadow.slint.knob y_offset=offset-y opacity==1.0
SIDEBAR SidebarMetrics components.window.sidebar width=size.sidebar-w padding_x=padding-x
    rim_width=rim-width traffic_x=traffic-x traffic_y=traffic-y app_icon=item.app-icon
    chevron=section.chevron
GLASS GlassMetrics components.window.sidebar.glass chroma_light=chroma.light
    chroma_dark=chroma.dark chroma_cap_light=chroma-cap.light chroma_cap_dark=chroma-cap.dark
    lightness_light=lightness.light lightness_dark=lightness.dark
    blur_passes_light=blur-passes.light blur_passes_dark=blur-passes.dark
    edge_intensity_light=edge.intensity.light edge_intensity_dark=edge.intensity.dark
    edge_span_light=edge.span.light edge_span_dark=edge.span.dark
    edge_chroma_light=edge.chroma.light edge_chroma_dark=edge.chroma.dark
    edge_lightness_light=edge.lightness.light edge_lightness_dark=edge.lightness.dark
    edge_cap_light=edge.cap.light edge_cap_dark=edge.cap.dark
    shadow_opacity=shadow.opacity
    rim_opacity=rim.opacity rim_lift_light=rim.lift.light rim_lift_dark=rim.lift.dark
    rim_lift_edge_light=rim.lift-edge.light rim_lift_edge_dark=rim.lift-edge.dark
    rim_chroma=rim.chroma rim_cap=rim.cap
    edge_offset=edge.offset content_span=content.span content_opacity=content.opacity
    shadow_span=shadow.span shadow_tint=shadow.tint
    shadow_lightness=shadow.lightness
TOOLGROUP ToolgroupMetrics components.window.toolgroup
MENU_POPOVER MenuPopoverMetrics components.menu-popover
DURATION_BASE u64 duration.base
DURATION_FAST_MS u64 duration.fast
DURATION_SLOW_MS u64 duration.slow
DURATION_LIST_ROW_MS u64 duration.list-row
DURATION_DISCLOSURE_MS u64 duration.disclosure
DURATION_OUTLINE_EXPAND_MS u64 duration.outline-expand
THEME_FADE_WAIT_MS u64 duration.wait-max
LOCK_FADE_MS u64 duration.lock-fade
LOCK_SETTLE_MS u64 duration.lock-settle
SPRING_SHEET_MS u64 spring.sheet-duration
SPRING_PUSH_MS u64 spring.push-duration
DESKTOP_SWITCH_OMEGA f32 spring.desktop-switch-omega
DESKTOP_SWITCH_DAMPING f32 spring.desktop-switch-damping
DESKTOP_GAP f32 spring.desktop-gap
DESKTOP_GAP_COLOR Rgba spring.desktop-gap-color
DESKTOP_BACKGROUND Rgba spring.desktop-background
CURSOR_FALLBACK_SIZE i32 cursor.fallback-size
CURSOR_FALLBACK_COLOR Rgba cursor.fallback-color
CURSOR_SHAKE_SCALE f32 cursor.shake-scale
CURSOR_SHAKE_OMEGA f32 cursor.shake-omega
CURSOR_SHAKE_DAMPING f32 cursor.shake-damping
CURSOR_SHAKE_MIN_STEP f32 cursor.shake-min-step
CURSOR_SHAKE_MIN_SWING f32 cursor.shake-min-swing
CURSOR_SHAKE_MAX_SWING_MS u64 cursor.shake-max-swing-ms
CURSOR_SHAKE_REVERSALS u32 cursor.shake-reversals
SCREENSHOT_DIM Rgba screenshot.dim
SCREENSHOT_IDLE_DIM Rgba screenshot.idle-dim
SCREENSHOT_BORDER Rgba screenshot.border
SCREENSHOT_BORDER_WIDTH i32 screenshot.border-width
EXPANSION_OMEGA f32 spring.expansion-omega
EXPANSION_DAMPING f32 spring.expansion-damping
FULL_SCREEN_OMEGA f32 spring.full-screen-omega
FULL_SCREEN_DAMPING f32 spring.full-screen-damping
TILE_OMEGA f32 spring.tile-omega
TILE_DAMPING f32 spring.tile-damping
WINDOW_CLOSE_OMEGA f32 spring.window-close-omega
WINDOW_CLOSE_DAMPING f32 spring.window-close-damping
TRAFFIC_LEAVE_OMEGA f32 spring.traffic-leave-omega
TRAFFIC_LEAVE_DAMPING f32 spring.traffic-leave-damping
SPACES_STRIP_EXPAND_OMEGA f32 spring.spaces-strip-expand-omega
SPACES_STRIP_EXPAND_DAMPING f32 spring.spaces-strip-expand-damping
SPACES_STRIP_ENTRY_OMEGA f32 spring.spaces-strip-entry-omega
SPACES_STRIP_ENTRY_DAMPING f32 spring.spaces-strip-entry-damping
SPACES_STRIP_EXIT_OMEGA f32 spring.spaces-strip-exit-omega
SPACES_STRIP_EXIT_DAMPING f32 spring.spaces-strip-exit-damping
EXPANSION_DROP_OMEGA f32 spring.expansion-drop-omega
EXPANSION_DROP_DAMPING f32 spring.expansion-drop-damping
THEME_SHADOW_OPACITY f32 shadow.theme.opacity
SPACES_STRIP_SHADOW BoxShadow shadow.spaces-strip
EXPANSION_MARGIN_SIDE i32 components.expansion.margin-side
EXPANSION_MARGIN_TOP i32 components.expansion.margin-top
EXPANSION_MARGIN_BOTTOM i32 components.expansion.margin-bottom
EXPANSION_HOVER_RING_WIDTH i32 components.expansion.hover-ring-width
EXPANSION_HOVER_RING_OFFSET i32 components.expansion.hover-ring-offset
EXPANSION_DRAG_FLOOR_SCALE f32 components.expansion.drag-floor-scale
EXPANSION_WINDOW_GAP f32 components.expansion.window-gap
EXPANSION_WINDOW_GAP_MIN f32 components.expansion.window-gap-min
EXPANSION_LONE_INSET f32 components.expansion.lone-inset
EXPANSION_LONE_HEIGHT_INSET f32 components.expansion.lone-height-inset
EXPANSION_REVEAL_EDGE i32 components.expansion.reveal-edge
EXPANSION_TITLE_FONT Font components.expansion.title-font
EXPANSION_TITLE_HEIGHT i32 components.expansion.title-height
EXPANSION_TITLE_PADDING i32 components.expansion.title-padding
EXPANSION_TITLE_COLOR Rgba components.expansion.title-color
EXPANSION_TITLE_FILL Rgba components.expansion.title-fill
EXPANSION_CAPTION_COLOR Rgba components.expansion.caption-color
EXPANSION_GRID_GAP i32 components.expansion.grid-gap
FULL_SCREEN_BACKGROUND Rgba components.full-screen.background
SWIPE_DISTANCE_VERTICAL f64 components.swipe.distance-vertical
SWIPE_DISTANCE_HORIZONTAL f64 components.swipe.distance-horizontal
SWIPE_LOCK_DISTANCE f64 components.swipe.lock-distance
SWIPE_HISTORY_MS u64 components.swipe.history-ms
SWIPE_FLING_VELOCITY f64 components.swipe.fling-velocity
SWIPE_DECELERATION f64 components.swipe.deceleration
SPLIT_DIVIDER_WIDTH i32 components.full-screen-split.divider-width
SPLIT_HANDLE_WIDTH i32 components.full-screen-split.handle-width
SPLIT_HANDLE_HEIGHT i32 components.full-screen-split.handle-height
SPLIT_MIN_TILE i32 components.full-screen-split.min-tile
SPLIT_HANDLE_ACTIVE Rgba components.full-screen-split.handle-active
SPLIT_HANDLE_INACTIVE Rgba components.full-screen-split.handle-inactive
MATERIAL_SIDEBAR_BLUR f32 components.material-sidebar.blur
MATERIAL_SIDEBAR_TINT_LIGHT Rgba components.material-sidebar.tint-light
MATERIAL_SIDEBAR_SATURATION_LIGHT f32 components.material-sidebar.saturation-light
MATERIAL_SIDEBAR_CAP_LIGHT f32 components.material-sidebar.cap-light
MATERIAL_SIDEBAR_INACTIVE_LIGHT Rgba components.material-sidebar.inactive-light
MATERIAL_SIDEBAR_REDUCED_LIGHT Rgba components.material-sidebar.reduced-light
MATERIAL_SIDEBAR_TINT_DARK Rgba components.material-sidebar.tint-dark
MATERIAL_SIDEBAR_SATURATION_DARK f32 components.material-sidebar.saturation-dark
MATERIAL_SIDEBAR_FLOOR_DARK f32 components.material-sidebar.floor-dark
MATERIAL_SIDEBAR_INACTIVE_DARK Rgba components.material-sidebar.inactive-dark
MATERIAL_SIDEBAR_REDUCED_DARK Rgba components.material-sidebar.reduced-dark
MATERIAL_SIDEBAR_EDGE_NEAR_LIGHT f32 components.material-sidebar.edge-near-light
MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT f32 components.material-sidebar.edge-near-length-light
MATERIAL_SIDEBAR_EDGE_FAR_LIGHT f32 components.material-sidebar.edge-far-light
MATERIAL_SIDEBAR_EDGE_NEAR_DARK f32 components.material-sidebar.edge-near-dark
MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK f32 components.material-sidebar.edge-near-length-dark
MATERIAL_SIDEBAR_EDGE_FAR_DARK f32 components.material-sidebar.edge-far-dark
MATERIAL_SIDEBAR_EDGE_FAR_REACH f32 components.material-sidebar.edge-far-reach
MATERIAL_SIDEBAR_BLEED_NEAR f32 components.material-sidebar.bleed-near
MATERIAL_SIDEBAR_BLEED_FAR f32 components.material-sidebar.bleed-far
MATERIAL_SIDEBAR_BLEED_REACH f32 components.material-sidebar.bleed-reach
MATERIAL_SIDEBAR_BLEED_SATURATION_LIGHT f32 components.material-sidebar.bleed-saturation-light
MATERIAL_SIDEBAR_BLEED_SATURATION_DARK f32 components.material-sidebar.bleed-saturation-dark
MATERIAL_MENU_BLUR f32 components.material-menu.blur
MATERIAL_MENU_SATURATION_LIGHT f32 components.material-menu.saturation-light
MATERIAL_MENU_SATURATION_DARK f32 components.material-menu.saturation-dark
MATERIAL_MENU_TINT_LIGHT Rgba components.material-menu.tint-light
MATERIAL_MENU_TINT_DARK Rgba components.material-menu.tint-dark
MATERIAL_MENU_CAP_LIGHT f32 components.material-menu.cap-light
MATERIAL_MENU_CAP_DARK f32 components.material-menu.cap-dark
MATERIAL_MENU_FLOOR_LIGHT f32 components.material-menu.floor-light
MATERIAL_MENU_FLOOR_DARK f32 components.material-menu.floor-dark
MATERIAL_MENU_INACTIVE_LIGHT Rgba components.material-menu.inactive-light
MATERIAL_MENU_INACTIVE_DARK Rgba components.material-menu.inactive-dark
MATERIAL_MENU_REDUCED_LIGHT Rgba components.material-menu.reduced-light
MATERIAL_MENU_REDUCED_DARK Rgba components.material-menu.reduced-dark
MATERIAL_MENU_REDUCED_CONTRAST_LIGHT Rgba components.material-menu.reduced-contrast-light
MATERIAL_MENU_REDUCED_CONTRAST_DARK Rgba components.material-menu.reduced-contrast-dark
MATERIAL_POPOVER_BLUR f32 components.material-popover.blur
MATERIAL_POPOVER_SATURATION_LIGHT f32 components.material-popover.saturation-light
MATERIAL_POPOVER_SATURATION_DARK f32 components.material-popover.saturation-dark
MATERIAL_POPOVER_TINT_LIGHT Rgba components.material-popover.tint-light
MATERIAL_POPOVER_TINT_DARK Rgba components.material-popover.tint-dark
MATERIAL_POPOVER_CAP_LIGHT f32 components.material-popover.cap-light
MATERIAL_POPOVER_CAP_DARK f32 components.material-popover.cap-dark
MATERIAL_POPOVER_FLOOR_LIGHT f32 components.material-popover.floor-light
MATERIAL_POPOVER_FLOOR_DARK f32 components.material-popover.floor-dark
MATERIAL_POPOVER_INACTIVE_LIGHT Rgba components.material-popover.inactive-light
MATERIAL_POPOVER_INACTIVE_DARK Rgba components.material-popover.inactive-dark
MATERIAL_POPOVER_REDUCED_LIGHT Rgba components.material-popover.reduced-light
MATERIAL_POPOVER_REDUCED_DARK Rgba components.material-popover.reduced-dark
MATERIAL_POPOVER_REDUCED_CONTRAST_LIGHT Rgba components.material-popover.reduced-contrast-light
MATERIAL_POPOVER_REDUCED_CONTRAST_DARK Rgba components.material-popover.reduced-contrast-dark
MATERIAL_TOOL_TIP_BLUR f32 components.material-tool-tip.blur
MATERIAL_TOOL_TIP_SATURATION_LIGHT f32 components.material-tool-tip.saturation-light
MATERIAL_TOOL_TIP_SATURATION_DARK f32 components.material-tool-tip.saturation-dark
MATERIAL_TOOL_TIP_TINT_LIGHT Rgba components.material-tool-tip.tint-light
MATERIAL_TOOL_TIP_TINT_DARK Rgba components.material-tool-tip.tint-dark
MATERIAL_TOOL_TIP_CAP_LIGHT f32 components.material-tool-tip.cap-light
MATERIAL_TOOL_TIP_CAP_DARK f32 components.material-tool-tip.cap-dark
MATERIAL_TOOL_TIP_FLOOR_LIGHT f32 components.material-tool-tip.floor-light
MATERIAL_TOOL_TIP_FLOOR_DARK f32 components.material-tool-tip.floor-dark
MATERIAL_TOOL_TIP_INACTIVE_LIGHT Rgba components.material-tool-tip.inactive-light
MATERIAL_TOOL_TIP_INACTIVE_DARK Rgba components.material-tool-tip.inactive-dark
MATERIAL_TOOL_TIP_REDUCED_LIGHT Rgba components.material-tool-tip.reduced-light
MATERIAL_TOOL_TIP_REDUCED_DARK Rgba components.material-tool-tip.reduced-dark
MATERIAL_TOOL_TIP_REDUCED_CONTRAST_LIGHT Rgba components.material-tool-tip.reduced-contrast-light
MATERIAL_TOOL_TIP_REDUCED_CONTRAST_DARK Rgba components.material-tool-tip.reduced-contrast-dark
MATERIAL_SHEET_BLUR f32 components.material-sheet.blur
MATERIAL_SHEET_SATURATION_LIGHT f32 components.material-sheet.saturation-light
MATERIAL_SHEET_SATURATION_DARK f32 components.material-sheet.saturation-dark
MATERIAL_SHEET_CAP_LIGHT f32 components.material-sheet.cap-light
MATERIAL_SHEET_CAP_DARK f32 components.material-sheet.cap-dark
MATERIAL_SHEET_FLOOR_LIGHT f32 components.material-sheet.floor-light
MATERIAL_SHEET_FLOOR_DARK f32 components.material-sheet.floor-dark
MATERIAL_SHEET_TINT_LIGHT Rgba components.material-sheet.tint-light
MATERIAL_SHEET_TINT_DARK Rgba components.material-sheet.tint-dark
MATERIAL_SHEET_INACTIVE_LIGHT Rgba components.material-sheet.inactive-light
MATERIAL_SHEET_INACTIVE_DARK Rgba components.material-sheet.inactive-dark
MATERIAL_SHEET_REDUCED_LIGHT Rgba components.material-sheet.reduced-light
MATERIAL_SHEET_REDUCED_DARK Rgba components.material-sheet.reduced-dark
MATERIAL_SHEET_REDUCED_CONTRAST_LIGHT Rgba components.material-sheet.reduced-contrast-light
MATERIAL_SHEET_REDUCED_CONTRAST_DARK Rgba components.material-sheet.reduced-contrast-dark
MATERIAL_HUD_WINDOW_BLUR f32 components.material-hud-window.blur
MATERIAL_HUD_WINDOW_SATURATION_LIGHT f32 components.material-hud-window.saturation-light
MATERIAL_HUD_WINDOW_SATURATION_DARK f32 components.material-hud-window.saturation-dark
MATERIAL_HUD_WINDOW_TINT_LIGHT Rgba components.material-hud-window.tint-light
MATERIAL_HUD_WINDOW_TINT_DARK Rgba components.material-hud-window.tint-dark
MATERIAL_HUD_WINDOW_CAP_LIGHT f32 components.material-hud-window.cap-light
MATERIAL_HUD_WINDOW_CAP_DARK f32 components.material-hud-window.cap-dark
MATERIAL_HUD_WINDOW_FLOOR_LIGHT f32 components.material-hud-window.floor-light
MATERIAL_HUD_WINDOW_FLOOR_DARK f32 components.material-hud-window.floor-dark
MATERIAL_HUD_WINDOW_INACTIVE_LIGHT Rgba components.material-hud-window.inactive-light
MATERIAL_HUD_WINDOW_INACTIVE_DARK Rgba components.material-hud-window.inactive-dark
MATERIAL_HUD_WINDOW_REDUCED_LIGHT Rgba components.material-hud-window.reduced-light
MATERIAL_HUD_WINDOW_REDUCED_DARK Rgba components.material-hud-window.reduced-dark
MATERIAL_HUD_WINDOW_REDUCED_CONTRAST_LIGHT Rgba components.material-hud-window.reduced-contrast-light
MATERIAL_HUD_WINDOW_REDUCED_CONTRAST_DARK Rgba components.material-hud-window.reduced-contrast-dark
MATERIAL_ALERT_TINT_DARK Rgba components.material-alert.tint-dark
MATERIAL_INSPECTOR_BLUR f32 components.material-inspector.blur
MATERIAL_INSPECTOR_SATURATION f32 components.material-inspector.saturation
MATERIAL_INSPECTOR_TINT_LIGHT Rgba components.material-inspector.tint-light
MATERIAL_INSPECTOR_TINT_DARK Rgba components.material-inspector.tint-dark
MATERIAL_INSPECTOR_INACTIVE_LIGHT Rgba components.material-inspector.inactive-light
MATERIAL_INSPECTOR_REDUCED_LIGHT Rgba components.material-inspector.reduced-light
MATERIAL_INSPECTOR_REDUCED_DARK Rgba components.material-inspector.reduced-dark
LIQUID_GLASS_REGULAR_LIGHT GlassSet components.liquid-glass.regular.light
LIQUID_GLASS_REGULAR_DARK GlassSet components.liquid-glass.regular.dark
LIQUID_GLASS_CLEAR_LIGHT GlassSet components.liquid-glass.clear.light
LIQUID_GLASS_CLEAR_DARK GlassSet components.liquid-glass.clear.dark
LIQUID_GLASS_LENS GlassLens components.liquid-glass.lens
LIQUID_GLASS_BLUR_CAP f32 components.liquid-glass.blur-cap
LIQUID_GLASS_UNION f32 components.liquid-glass.union
LIQUID_GLASS_SHADOW_OFFSET [f32;2] components.liquid-glass.shadow-offset
LIQUID_GLASS_SHADOW_COLOR_REGULAR Rgba components.liquid-glass.shadow-color.regular
LIQUID_GLASS_SHADOW_COLOR_CLEAR Rgba components.liquid-glass.shadow-color.clear
LIQUID_GLASS_TINT_REGULAR_LIGHT GlassTint components.liquid-glass.tint.regular.light
LIQUID_GLASS_TINT_REGULAR_DARK GlassTint components.liquid-glass.tint.regular.dark
LIQUID_GLASS_TINT_CLEAR_LIGHT GlassTint components.liquid-glass.tint.clear.light
LIQUID_GLASS_TINT_CLEAR_DARK GlassTint components.liquid-glass.tint.clear.dark
SPACES_STRIP_HEIGHT i32 components.spaces-strip.height
SPACES_STRIP_EXPANDED_HEIGHT i32 components.spaces-strip.expanded-height
SPACES_STRIP_TINT Rgba components.spaces-strip.tint
SPACES_STRIP_BLUR f32 components.spaces-strip.blur
SPACES_STRIP_SATURATION f32 components.spaces-strip.saturation
SPACES_STRIP_CAP f32 components.spaces-strip.cap
SPACES_STRIP_LINE Rgba components.spaces-strip.line
SPACES_THUMBNAIL_HEIGHT i32 components.spaces-strip.thumbnail-height
SPACES_THUMBNAIL_TOP i32 components.spaces-strip.thumbnail-top
SPACES_THUMBNAIL_GAP i32 components.spaces-strip.thumbnail-gap
SPACES_LABEL_CELL i32 components.spaces-strip.label-cell
SPACES_LABEL_PILL_HEIGHT i32 components.spaces-strip.label-pill-height
SPACES_LABEL_PILL_TOP i32 components.spaces-strip.label-pill-top
SPACES_LABEL_PILL_RADIUS f32 components.spaces-strip.label-pill-radius
SPACES_LABEL_PILL_LIFT f32 components.spaces-strip.label-pill-lift
SPACES_LABEL_FONT Font components.spaces-strip.label-font
SPACES_EXPANDED_LABEL_FONT Font components.spaces-strip.expanded-label-font
SPACES_LABEL_GAP i32 components.spaces-strip.label-gap
SPACES_LABEL_COLOR Rgba components.spaces-strip.label-color
SPACES_RING_WIDTH i32 components.spaces-strip.ring-width
SPACES_RING_GAP i32 components.spaces-strip.ring-gap
SPACES_RING_COLOR_DARK Rgba components.spaces-strip.ring-color-dark
SPACES_ADD_SIZE i32 components.spaces-strip.add-size
SPACES_ADD_STROKE i32 components.spaces-strip.add-stroke
SPACES_ADD_INSET f32 components.spaces-strip.add-inset
SPACES_ADD_EXPANDED_CENTER f32 components.spaces-strip.add-expanded-center
SPACES_ADD_COLOR Rgba components.spaces-strip.add-color
SPACES_ADD_PREVIEW_REACH i32 components.spaces-strip.add-preview-reach
SPACES_CLOSE_SIZE i32 components.spaces-strip.close-size
SPACES_CLOSE_COLOR Rgba components.spaces-strip.close-color
SPACES_CLOSE_CROSS_COLOR Rgba components.spaces-strip.close-cross-color
SPACES_CLOSE_CROSS_SIZE i32 components.spaces-strip.close-cross-size
SPACES_CLOSE_CROSS_STROKE f32 components.spaces-strip.close-cross-stroke
SPACES_CLOSE_DELAY_MS u64 components.spaces-strip.close-delay-ms
SPACES_CLOSE_PRESSED_COLOR Rgba components.spaces-strip.close-pressed-color
SPACES_STRIP_ENTRY_DELAY_MS u64 components.spaces-strip.entry-delay-ms
SPACES_SPLIT_PLACEHOLDER_LEFT Rgba components.spaces-strip.split-placeholder-left
SPACES_SPLIT_PLACEHOLDER_RIGHT Rgba components.spaces-strip.split-placeholder-right
SPACES_SPLIT_PLACEHOLDER_PLUS Rgba components.spaces-strip.split-placeholder-plus
SPACES_SPLIT_LABEL_FADE_MS u64 components.spaces-strip.split-label-fade-ms
WINDOW_CASCADE_STEP i32 components.window.cascade-step
WINDOW_CENTER_TOP f32 components.window.center-top
WINDOW_TILE_MARGIN i32 components.window.tile-margin
WINDOW_ZOOM_LONGEST_S f32 components.window.zoom.longest-s
WINDOW_ZOOM_SECONDS_PER_LOG f32 components.window.zoom.seconds-per-log
WINDOW_ZOOM_LOG_STEP f32 components.window.zoom.log-step
WINDOW_CLOSE_SCALE f32 components.window.close-scale
MENUBAR_HEIGHT i32 components.shell.menubar.height
MENUBAR_INSET_X f32 components.shell.menubar.inset-x
MENUBAR_ITEM_PADDING_X f32 components.shell.menubar.item-padding-x
MENUBAR_MENU_GAP f32 components.shell.menubar.menu-gap
MENUBAR_DARK_INK_ABOVE f32 components.shell.menubar.dark-ink-above
MENUBAR_INK_OVER_LIGHT Rgba components.shell.menubar.ink-over-light
MENUBAR_INK_OVER_DARK Rgba components.shell.menubar.ink-over-dark
MENUBAR_TITLE_OPEN_OUTSET_X f32 components.shell.menubar.title-open.outset-x
MENUBAR_TITLE_OPEN_OVER_LIGHT Rgba components.shell.menubar.title-open.over-light
MENUBAR_TITLE_OPEN_OVER_DARK Rgba components.shell.menubar.title-open.over-dark
MENUBAR_STATUS_ITEM_WIDTH f32 components.shell.menubar.status-item.width
MENUBAR_STATUS_ITEM_OPEN_HEIGHT f32 components.shell.menubar.status-item.open-height
MENUBAR_STATUS_ITEM_OPEN_OUTSET_X f32 components.shell.menubar.status-item.open-outset-x
MENUBAR_STATUS_GLYPH f32 components.shell.menubar.status-item.glyph
MENUBAR_TRAY_ICON f32 components.shell.menubar.status-item.tray-icon
MENUBAR_BATTERY_ICON [f32;2] components.shell.menubar.battery.icon
MENUBAR_BATTERY_LOW f64 components.shell.menubar.battery.low
MENUBAR_BATTERY_TRACK f32 components.shell.menubar.battery.track
MENUBAR_BATTERY_BODY_WIDTH f32 components.shell.menubar.battery.body-width
MENUBAR_BATTERY_BODY_HEIGHT f32 components.shell.menubar.battery.body-height
MENUBAR_BATTERY_DIGIT_PITCH f32 components.shell.menubar.battery.digit-pitch
MENUBAR_BATTERY_DIGIT_HEIGHT f32 components.shell.menubar.battery.digit-height
MENUBAR_BATTERY_HUNDRED_HEIGHT f32 components.shell.menubar.battery.hundred-height
MENUBAR_BATTERY_HUNDRED_GAP f32 components.shell.menubar.battery.hundred-gap
MENUBAR_BATTERY_BOLT_GAP f32 components.shell.menubar.battery.bolt-gap
MENUBAR_BATTERY_LEVEL_MIN f32 components.shell.menubar.battery.level-min
MENUBAR_CLOCK_TRACKING f32 components.shell.menubar.clock.tracking
MENUBAR_CLOCK_LIFT f32 components.shell.menubar.clock.lift
MENUBAR_STATUS_MENU_WIDTH f32 components.shell.menubar.status-menu.width
MENUBAR_STATUS_MENU_ROW f32 components.shell.menubar.status-menu.row
MENUBAR_STATUS_MENU_ICON f32 components.shell.menubar.status-menu.icon
CONTROL_CENTER_COLUMNS f32 components.shell.menubar.control-center.columns
CONTROL_CENTER_MODULE f32 components.shell.menubar.control-center.module
CONTROL_CENTER_GAP f32 components.shell.menubar.control-center.gap
CONTROL_CENTER_PADDING f32 components.shell.menubar.control-center.padding
CONTROL_CENTER_CIRCLE f32 components.shell.menubar.control-center.circle
CONTROL_CENTER_LABEL_GAP f32 components.shell.menubar.control-center.label-gap
CONTROL_CENTER_TOP_GAP f32 components.shell.menubar.control-center.top-gap
CONTROL_CENTER_SCREEN_MARGIN f32 components.shell.menubar.control-center.screen-margin
CONTROL_CENTER_SLIDER_RADIUS f32 components.shell.menubar.control-center.slider-radius
CONTROL_CENTER_PILL_HEIGHT f32 components.shell.menubar.control-center.pill-height
CONTROL_CENTER_PRIVACY_BAND f32 components.shell.menubar.control-center.privacy-band
CONTROL_CENTER_EDIT_GAP f32 components.shell.menubar.control-center.edit-gap
CONTROL_CENTER_EDIT_BOTTOM f32 components.shell.menubar.control-center.edit-bottom
CONTROL_CENTER_BADGE f32 components.shell.menubar.control-center.badge
CONTROL_CENTER_BADGE_OFFSET [f32;2] components.shell.menubar.control-center.badge-offset
CONTROLS_GALLERY_WIDTH f32 components.shell.menubar.control-center.gallery-width
CONTROLS_GALLERY_HEIGHT f32 components.shell.menubar.control-center.gallery-height
CONTROLS_GALLERY_SIDEBAR f32 components.shell.menubar.control-center.gallery-sidebar
CONTROLS_GALLERY_SEARCH f32 components.shell.menubar.control-center.gallery-search
CONTROLS_GALLERY_ROW f32 components.shell.menubar.control-center.gallery-row
CONTROLS_GALLERY_ICON f32 components.shell.menubar.control-center.gallery-icon
CONTROLS_GALLERY_GAP f32 components.shell.menubar.control-center.gallery-gap
CONTROLS_GALLERY_INSET f32 components.shell.menubar.control-center.gallery-inset
CONTROLS_GALLERY_CORNER f32 components.shell.menubar.control-center.gallery-corner
CONTROL_CENTER_REFLOW_MS u64 components.shell.menubar.control-center.reflow-ms
CONTROL_CENTER_GLYPH Font components.shell.menubar.control-center.glyph
CONTROL_CENTER_SMALL_GLYPH Font components.shell.menubar.control-center.small-glyph
CONTROL_CENTER_SLIDER_TOP f32 components.shell.menubar.control-center.slider-top
CONTROL_CENTER_OUTPUT_BUTTON f32 components.shell.menubar.control-center.output-button
CONTROL_CENTER_ARTWORK f32 components.shell.menubar.control-center.artwork
CONTROL_CENTER_ARTWORK_RADIUS f32 components.shell.menubar.control-center.artwork-radius
CONTROL_CENTER_DISABLED_OPACITY f32 components.shell.menubar.control-center.disabled-opacity
CONTROL_CENTER_LIFT_SCALE f32 components.shell.menubar.control-center.lift-scale
CONTROL_CENTER_BADGE_FILL Rgba components.shell.menubar.control-center.badge-fill
CONTROL_CENTER_BADGE_INK Rgba components.shell.menubar.control-center.badge-ink
CONTROLS_GALLERY_SELECTION_LIGHT Rgba components.shell.menubar.control-center.gallery-selection-light
CONTROLS_GALLERY_SELECTION_DARK Rgba components.shell.menubar.control-center.gallery-selection-dark
CONTROLS_GALLERY_TINT_DARK Rgba components.shell.menubar.control-center.gallery-tint-dark
CONTROLS_GALLERY_HEADING_DARK Rgba components.shell.menubar.control-center.gallery-heading-dark
CONTROLS_GALLERY_SEARCH_FILL_DARK Rgba components.shell.menubar.control-center.gallery-search-fill-dark
CONTROLS_GALLERY_SEARCH_RIM_DARK Rgba components.shell.menubar.control-center.gallery-search-rim-dark
CONTROL_CENTER_TINT_LIGHT Rgba components.shell.menubar.control-center.tint-light
CONTROL_CENTER_TINT_DARK Rgba components.shell.menubar.control-center.tint-dark
CONTROL_CENTER_MODULE_LIGHT Rgba components.shell.menubar.control-center.module-light
CONTROL_CENTER_MODULE_DARK Rgba components.shell.menubar.control-center.module-dark
CONTROL_CENTER_LIT_DARK Rgba components.shell.menubar.control-center.lit-dark
CONTROL_CENTER_SUBTITLE_DARK Rgba components.shell.menubar.control-center.subtitle-dark
CONTROL_CENTER_OFF_LIGHT Rgba components.shell.menubar.control-center.off-light
CONTROL_CENTER_OFF_DARK Rgba components.shell.menubar.control-center.off-dark
CONTROL_CENTER_OFF_GLASS_DARK Rgba components.shell.menubar.control-center.off-glass-dark
CONTROL_CENTER_WELL_LIGHT Rgba components.shell.menubar.control-center.well-light
CONTROL_CENTER_WELL_DARK Rgba components.shell.menubar.control-center.well-dark
CONTROL_CENTER_PANEL_BLUR f32 components.shell.menubar.control-center.panel-blur
CONTROL_CENTER_PANEL_FEATHER f32 components.shell.menubar.control-center.panel-feather
NOW_PLAYING_WIDTH f32 components.shell.menubar.now-playing.width
NOW_PLAYING_ARTWORK f32 components.shell.menubar.now-playing.artwork
NOW_PLAYING_PADDING f32 components.shell.menubar.now-playing.padding
NOTIFICATION_WIDTH f32 components.shell.notifications.width
NOTIFICATION_RADIUS f32 components.shell.notifications.radius
NOTIFICATION_PADDING f32 components.shell.notifications.padding
NOTIFICATION_GAP f32 components.shell.notifications.gap
NOTIFICATION_MARGIN f32 components.shell.notifications.margin
NOTIFICATION_ICON f32 components.shell.notifications.icon
NOTIFICATION_TEXT_GAP f32 components.shell.notifications.text-gap
NOTIFICATION_CLOSE f32 components.shell.notifications.close
NOTIFICATION_BODY_LINES usize components.shell.notifications.body-lines
NOTIFICATION_STACK_PEEK f32 components.shell.notifications.stack-peek
NOTIFICATION_STACK_INSET f32 components.shell.notifications.stack-inset
NOTIFICATION_STACK_LAYERS usize components.shell.notifications.stack-layers
NOTIFICATION_MAX_BANNERS usize components.shell.notifications.max-banners
NOTIFICATION_KEPT usize components.shell.notifications.kept
NOTIFICATION_KEPT_PER_APP usize components.shell.notifications.kept-per-app
NOTIFICATION_BANNER_MS u64 components.shell.notifications.banner-ms
NOTIFICATION_SLIDE_IN_MS u64 components.shell.notifications.slide-in-ms
NOTIFICATION_SLIDE_OUT_MS u64 components.shell.notifications.slide-out-ms
NOTIFICATION_VEIL_LIGHT Rgba components.shell.notifications.veil-light
NOTIFICATION_VEIL_DARK Rgba components.shell.notifications.veil-dark
WIDGET_SMALL f32 components.shell.widget.small
WIDGET_RADIUS f32 components.shell.widget.radius
WIDGET_PADDING f32 components.shell.widget.padding
DOCK_MINIMIZE_MS u64 components.shell.dock.minimize-ms
DOCK_MINIMIZE_PINCH f32 components.shell.dock.minimize-pinch
DOCK_BOUNCE_MS u64 components.shell.dock.bounce-ms
DOCK_BOUNCE_HEIGHT f32 components.shell.dock.bounce-height
DOCK_LAUNCH_TIMEOUT_MS u64 components.shell.dock.launch-timeout-ms
DOCK_ICON f32 components.shell.dock.icon
DOCK_TILE_SIZE f32 components.shell.dock.tile-size
DOCK_HEIGHT f32 components.shell.dock.height
DOCK_EDGE_GAP f32 components.shell.dock.edge-gap
DOCK_END_PADDING f32 components.shell.dock.end-padding
DOCK_RADIUS f32 components.shell.dock.radius
DOCK_SEPARATOR_SLOT f32 components.shell.dock.separator-slot
DOCK_SEPARATOR_LENGTH f32 components.shell.dock.separator-length
DOCK_DOT f32 components.shell.dock.dot
DOCK_DOT_CENTER_INSET f32 components.shell.dock.dot-center-inset
DOCK_LABEL_RADIUS f32 components.shell.dock.label-radius
DOCK_LABEL_ARROW_WIDTH f32 components.shell.dock.label-arrow-width
DOCK_LABEL_ARROW_HEIGHT f32 components.shell.dock.label-arrow-height
DOCK_LABEL_ARROW_TIP_RADIUS f32 components.shell.dock.label-arrow-tip-radius
DOCK_LABEL_ARROW_FILLET f32 components.shell.dock.label-arrow-fillet
DOCK_LABEL_PADDING_X f32 components.shell.dock.label-padding-x
DOCK_LABEL_PADDING_Y f32 components.shell.dock.label-padding-y
DOCK_LABEL_SUBTITLE_PADDING_Y f32 components.shell.dock.label-subtitle-padding-y
DOCK_MENU_ARROW_TIP_RADIUS f32 components.shell.dock.menu-arrow-tip-radius
DOCK_MENU_ARROW_FILLET f32 components.shell.dock.menu-arrow-fillet
DOCK_MENU_GAP f32 components.shell.dock.menu-gap
DOCK_MENU_RADIUS f32 components.shell.dock.menu-radius
DOCK_MENU_MIN_WIDTH f32 components.shell.dock.menu-min-width
DOCK_MENU_LEADING_COLUMN f32 components.shell.dock.menu-leading-column
DOCK_REDUCED_MIX_DARK [f32;4] components.shell.dock.reduced-mix-dark
DOCK_REDUCED_MIX_LIGHT [f32;4] components.shell.dock.reduced-mix-light
DOCK_REDUCED_OUTLINE_DARK Rgba components.shell.dock.reduced-outline-dark
DOCK_REDUCED_OUTLINE_LIGHT Rgba components.shell.dock.reduced-outline-light
DOCK_REDUCED_RIM_DARK [f32;3] components.shell.dock.reduced-rim-dark
DOCK_REDUCED_RIM_LIGHT [f32;3] components.shell.dock.reduced-rim-light
DOCK_REDUCED_RIM_GLOW_DEPTH f32 components.shell.dock.reduced-rim-glow-depth
DOCK_REDUCED_SEPARATOR_DARK f32 components.shell.dock.reduced-separator-dark
DOCK_REDUCED_SEPARATOR_LIGHT f32 components.shell.dock.reduced-separator-light
DOCK_GLASS_FACE_LIGHT [f32;4] components.shell.dock.glass-face-light
DOCK_GLASS_FACE_DARK [f32;4] components.shell.dock.glass-face-dark
SPOTLIGHT_WIDTH f32 components.shell.spotlight.width
SPOTLIGHT_BAR_HEIGHT f32 components.shell.spotlight.bar-height
SPOTLIGHT_TOP_FRACTION f32 components.shell.spotlight.top-fraction
SPOTLIGHT_GLYPH f32 components.shell.spotlight.glyph
SPOTLIGHT_GLYPH_INSET f32 components.shell.spotlight.glyph-inset
SPOTLIGHT_TEXT_INSET f32 components.shell.spotlight.text-inset
SPOTLIGHT_RADIUS f32 components.shell.spotlight.radius
SPOTLIGHT_RESULTS_HEIGHT f32 components.shell.spotlight.results-height
SPOTLIGHT_LIST_PADDING f32 components.shell.spotlight.list-padding
SPOTLIGHT_DIVIDER_INSET f32 components.shell.spotlight.divider-inset
SPOTLIGHT_ROW_HEIGHT f32 components.shell.spotlight.row-height
SPOTLIGHT_ROW_INSET f32 components.shell.spotlight.row-inset
SPOTLIGHT_ROW_RADIUS f32 components.shell.spotlight.row-radius
SPOTLIGHT_APP_ICON f32 components.shell.spotlight.app-icon
SPOTLIGHT_FILE_ICON f32 components.shell.spotlight.file-icon
SPOTLIGHT_FIELD_ICON f32 components.shell.spotlight.field-icon
SPOTLIGHT_TITLE_INSET f32 components.shell.spotlight.title-inset
SPOTLIGHT_CHIP_HEIGHT f32 components.shell.spotlight.chip-height
SPOTLIGHT_BUTTON f32 components.shell.spotlight.button
SPOTLIGHT_BUTTON_PITCH f32 components.shell.spotlight.button-pitch
SPOTLIGHT_HOVER_FIELD f32 components.shell.spotlight.hover-field
SPOTLIGHT_APPS_WIDTH f32 components.shell.spotlight.apps-width
SPOTLIGHT_APPS_HEIGHT f32 components.shell.spotlight.apps-height
SPOTLIGHT_APPS_COLUMNS usize components.shell.spotlight.apps-columns
SPOTLIGHT_APPS_CELL_WIDTH f32 components.shell.spotlight.apps-cell-width
SPOTLIGHT_APPS_CELL_HEIGHT f32 components.shell.spotlight.apps-cell-height
SPOTLIGHT_APPS_ICON f32 components.shell.spotlight.apps-icon
SPOTLIGHT_FILES_HEIGHT f32 components.shell.spotlight.files-height
SPOTLIGHT_FILES_COLUMNS usize components.shell.spotlight.files-columns
SPOTLIGHT_CLIPBOARD_HEIGHT f32 components.shell.spotlight.clipboard-height
SPOTLIGHT_QUICK_LOOK_WIDTH f32 components.shell.spotlight.quick-look-width
SPOTLIGHT_QUICK_LOOK_HEIGHT f32 components.shell.spotlight.quick-look-height
SPOTLIGHT_OPEN_MS u64 components.shell.spotlight.open-ms
SPOTLIGHT_OPEN_CURVE [f32;4] components.shell.spotlight.open-curve
SPOTLIGHT_OPEN_STRETCH f32 components.shell.spotlight.open-stretch
SPOTLIGHT_OPEN_STRETCH_MS u64 components.shell.spotlight.open-stretch-ms
SPOTLIGHT_OPEN_STRETCH_CURVE [f32;4] components.shell.spotlight.open-stretch-curve
SPOTLIGHT_GROW_MS u64 components.shell.spotlight.grow-ms
SPOTLIGHT_GROW_CURVE [f32;4] components.shell.spotlight.grow-curve
SPOTLIGHT_COLLAPSE_MS u64 components.shell.spotlight.collapse-ms
SPOTLIGHT_COLLAPSE_CURVE [f32;4] components.shell.spotlight.collapse-curve
SPOTLIGHT_CLOSE_MS u64 components.shell.spotlight.close-ms
SPOTLIGHT_CLICK_CLOSE_MS u64 components.shell.spotlight.click-close-ms
SPOTLIGHT_CLOSE_CURVE [f32;4] components.shell.spotlight.close-curve
SPOTLIGHT_CLOSE_BLUR f32 components.shell.spotlight.close-blur
SPOTLIGHT_OPEN_BLUR f32 components.shell.spotlight.open-blur
SPOTLIGHT_IDLE_MS u64 components.shell.spotlight.idle-ms
SPOTLIGHT_APPS_OPEN_MS u64 components.shell.spotlight.apps-open-ms
SPOTLIGHT_APPS_CLOSE_MS u64 components.shell.spotlight.apps-close-ms
SPOTLIGHT_APPS_ZOOM f32 components.shell.spotlight.apps-zoom
SPOTLIGHT_GLASS_BLUR_LIGHT f32 components.shell.spotlight.glass-blur-light
SPOTLIGHT_GLASS_BLUR_DARK f32 components.shell.spotlight.glass-blur-dark
SPOTLIGHT_GLASS_SATURATION_LIGHT f32 components.shell.spotlight.glass-saturation-light
SPOTLIGHT_GLASS_SATURATION_DARK f32 components.shell.spotlight.glass-saturation-dark
SPOTLIGHT_GLASS_TINT_LIGHT Rgba components.shell.spotlight.glass-tint-light
SPOTLIGHT_GLASS_TINT_DARK Rgba components.shell.spotlight.glass-tint-dark
SPOTLIGHT_GLASS_LIFT_LIGHT f32 components.shell.spotlight.glass-lift-light
SPOTLIGHT_GLASS_LIFT_DARK f32 components.shell.spotlight.glass-lift-dark
SPOTLIGHT_GLASS_LUMA_CAP_LIGHT f32 components.shell.spotlight.glass-luma-cap-light
SPOTLIGHT_GLASS_LUMA_CAP_DARK f32 components.shell.spotlight.glass-luma-cap-dark
SPOTLIGHT_SELECTION Rgba components.shell.spotlight.selection
SPOTLIGHT_TOP_HIT_LIGHT Rgba components.shell.spotlight.top-hit-light
SPOTLIGHT_TOP_HIT_DARK Rgba components.shell.spotlight.top-hit-dark
SPOTLIGHT_RIM_LIGHT Rgba components.shell.spotlight.rim-light
SPOTLIGHT_RIM_DARK Rgba components.shell.spotlight.rim-dark
SPOTLIGHT_OUTLINE_LIGHT Rgba components.shell.spotlight.outline-light
SPOTLIGHT_OUTLINE_DARK Rgba components.shell.spotlight.outline-dark
SPOTLIGHT_SHADOW_LIGHT Rgba components.shell.spotlight.shadow-light
SPOTLIGHT_SHADOW_DARK Rgba components.shell.spotlight.shadow-dark
SPOTLIGHT_SHADOW_Y f32 components.shell.spotlight.shadow-y
SPOTLIGHT_SHADOW_BLUR_LIGHT f32 components.shell.spotlight.shadow-blur-light
SPOTLIGHT_SHADOW_BLUR_DARK f32 components.shell.spotlight.shadow-blur-dark
ABOUT_WIDTH u32 components.shell.about.width
ABOUT_HEIGHT u32 components.shell.about.height
ABOUT_DRAWING_TOP f32 components.shell.about.drawing-top
ABOUT_DRAWING_WIDTH f32 components.shell.about.drawing-width
ABOUT_DRAWING_HEIGHT f32 components.shell.about.drawing-height
ABOUT_TITLE_GAP f32 components.shell.about.title-gap
ABOUT_SPECS_GAP f32 components.shell.about.specs-gap
ABOUT_COLUMN_GAP f32 components.shell.about.column-gap
ABOUT_LABEL_WIDTH f32 components.shell.about.label-width
ABOUT_VALUE_WIDTH f32 components.shell.about.value-width
ABOUT_ROW_GAP f32 components.shell.about.row-gap
ABOUT_FOOTER_BOTTOM f32 components.shell.about.footer-bottom
ABOUT_PANEL_WIDTH u32 components.shell.about-panel.width
ABOUT_PANEL_HEIGHT u32 components.shell.about-panel.height
ABOUT_PANEL_ICON f32 components.shell.about-panel.icon
ABOUT_PANEL_ICON_TOP f32 components.shell.about-panel.icon-top
ABOUT_PANEL_NAME_GAP f32 components.shell.about-panel.name-gap
ABOUT_PANEL_DESCRIPTION_GAP f32 components.shell.about-panel.description-gap
ABOUT_PANEL_VERSION_GAP f32 components.shell.about-panel.version-gap
ABOUT_PANEL_COPYRIGHT_GAP f32 components.shell.about-panel.copyright-gap
ABOUT_PANEL_COPYRIGHT_LINE_GAP f32 components.shell.about-panel.copyright-line-gap
FORCE_QUIT_WIDTH u32 components.shell.force-quit.width
FORCE_QUIT_HEIGHT u32 components.shell.force-quit.height
FORCE_QUIT_PADDING f32 components.shell.force-quit.padding
FORCE_QUIT_GAP f32 components.shell.force-quit.gap
FORCE_QUIT_ROW_HEIGHT f32 components.shell.force-quit.row-height
FORCE_QUIT_ICON f32 components.shell.force-quit.icon
SETTINGS SettingsMetrics components.settings account_name_font=account.name
    account_detail_font=account.detail card_caption_font=card.caption
HAIRLINE f32 components.hairline
STACK_COLUMN_GAPS [f32;25] components.stack.column-gaps
SYSTEM_SIZE_ASCENT f32 components.system-size.ascent
SYSTEM_SIZE_DESCENT f32 components.system-size.descent
SYSTEM_SIZE_LEADING [f32;7] components.system-size.leading-sizes
STACK_TEXT_SIZES [f32;8] components.stack.text-sizes
STACK_TEXT_ABOVE [f32;8] components.stack.text-above
STACK_TEXT_BELOW [f32;8] components.stack.text-below
LABEL_ICON_WIDTH f32 components.label.icon-width
LABEL_ICON_HEIGHT f32 components.label.icon-height
LABEL_ICON_FRAME f32 components.label.icon-frame
LABEL_GAP f32 components.label.gap
CONTENT_UNAVAILABLE_ICON f32 components.content-unavailable.icon
CONTENT_UNAVAILABLE_ICON_LINE f32 components.content-unavailable.icon-line
CONTENT_UNAVAILABLE_ICON_GAP f32 components.content-unavailable.icon-gap
CONTENT_UNAVAILABLE_TITLE Font components.content-unavailable.title
CONTENT_UNAVAILABLE_DESCRIPTION Font components.content-unavailable.description
CONTENT_UNAVAILABLE_DESCRIPTION_GAP f32 components.content-unavailable.description-gap
CONTENT_UNAVAILABLE_ACTIONS_GAP f32 components.content-unavailable.actions-gap
DOMINANT_MIN_CHROMA f32 appearance.dominant.min-chroma
TITLEBAR_PADDING_X f32 components.window.titlebar.padding-x
TITLEBAR_SYSTEM_VEIL Rgba components.window.titlebar.system-veil
TITLEBAR_EXPANDED_TITLE_HEIGHT f32 components.window.titlebar.expanded-title.height
TITLEBAR_EXPANDED_TITLE_GAP f32 components.window.titlebar.expanded-title.gap
TITLEBAR_EXPANDED_TOOLBAR_BOTTOM f32 components.window.titlebar.expanded-title.toolbar-bottom
TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT f32 components.window.titlebar.preference-toolbar-height
TITLEBAR_TOOLBAR_START TitlebarToolbarStart components.window.titlebar.toolbar-start
TITLEBAR_TITLE_MIN_WIDTH f32 components.window.titlebar.title-min-width
TITLEBAR_TITLE_RESERVE f32 components.window.titlebar.title-reserve
TITLEBAR_ITEM_OUTSET f32 components.window.titlebar.item-outset
TITLEBAR_FULLSCREEN_START TitlebarToolbarStart components.window.titlebar.fullscreen-start
MENU_MARK_TEXT_GAP f32 components.shell.menu.mark.text-gap
MENU_ICON_TEXT_GAP f32 components.shell.menu.icon.text-gap
MENU_SUBMENU_INTENT_MS u64 components.shell.menu.submenu.intent-ms
MENU_SUBMENU_OVERLAP f32 components.shell.menu.submenu.overlap
MENU_SCROLL_TICK_MS u64 components.shell.menu.scroll-tick-ms
HUD_BACKGROUND Rgba components.hud.background
DOMINANT_LIGHTNESS [f32;2] appearance.dominant.lightness
";

const THEMED: &str = r"
BG_WINDOW Rgba themes.{theme}.bg-window
BG_SURFACE Rgba themes.{theme}.bg-surface
BG_SUNKEN Rgba themes.{theme}.bg-sunken
BG_RAISED Rgba themes.{theme}.bg-raised
BG_HOVER Rgba themes.{theme}.bg-hover
RING_TRACK Rgba themes.{theme}.ring-track
BAR_TRACK Rgba themes.{theme}.bar-track
LEVEL_TRACK Rgba themes.{theme}.level-track
LEVEL_BORDER Rgba themes.{theme}.level-border
SEARCH_CLEAR Rgba themes.{theme}.search-clear
DISABLED DisabledPalette themes.{theme}.disabled
GAUGE_CONTRAST GaugeContrast themes.{theme}.gauge-contrast
RELEVANCY_TRACK Rgba themes.{theme}.relevancy-track
RELEVANCY RelevancyPalette themes.{theme}.relevancy
RELEVANCY_CONTRAST RelevancyPalette themes.{theme}.relevancy-contrast
TOKEN_FILL Rgba themes.{theme}.token-fill
TOKEN_FILL_CONTRAST Rgba themes.{theme}.token-fill-contrast
CALENDAR CalendarPalette themes.{theme}.calendar
CALENDAR_CONTRAST CalendarPalette themes.{theme}.calendar-contrast
DISCLOSURE_TRIANGLE Rgba themes.{theme}.disclosure-triangle
DISCLOSURE_TRIANGLE_CONTRAST Rgba themes.{theme}.disclosure-triangle-contrast
FRAME_LINES FrameLines themes.{theme}.frame-lines
FRAME_LINES_CONTRAST FrameLines themes.{theme}.frame-lines-contrast
PRESSED PressedPalette themes.{theme}.pressed
PRESSED_CONTRAST PressedPalette themes.{theme}.pressed-contrast
DISABLED_CONTRAST DisabledPalette themes.{theme}.disabled-contrast
DATE_FIELD Rgba themes.{theme}.date-field
DATE_FIELD_BORDER Rgba themes.{theme}.date-field-border
DATE_FIELD_CONTRAST Rgba themes.{theme}.date-field-contrast
DATE_FIELD_BORDER_CONTRAST Rgba themes.{theme}.date-field-border-contrast
COLUMN_DIVIDER Rgba themes.{theme}.column-divider
COLUMN_GRIP Rgba themes.{theme}.column-grip
COLUMN_GRIP_SHADE Rgba themes.{theme}.column-grip-shade
TABLE_HEADER_SORTED Rgba themes.{theme}.table-header-sorted
TABLE_HEADER_LINE Rgba themes.{theme}.table-header-line
STEPPER_DIVIDER Rgba themes.{theme}.stepper-divider
STEPPER_DIVIDER_CONTRAST Rgba themes.{theme}.stepper-divider-contrast
BEZEL BezelPalette themes.{theme}.bezel
BEZEL_CONTRAST BezelPalette themes.{theme}.bezel-contrast
TRAFFIC_LIGHTS TrafficLooks themes.{theme}.traffic-lights
TRAFFIC_LIGHTS_CONTRAST TrafficLooks themes.{theme}.traffic-lights-contrast
CONTRAST ContrastPalette themes.{theme}.contrast
SHELL ShellPalette components.shell bar=menubar.bg full_screen_bar=menubar.full-screen-bg dock=dock.bg text=menubar.text full_screen_text=menubar.full-screen-text tile=dock.tile tile_active=dock.tile-active tile_text_active=dock.tile-text-active separator=dock.separator indicator=dock.indicator
GLASS_INK Rgba themes.{theme}.glass-ink
GLASS_INK_MUTED Rgba themes.{theme}.glass-ink-muted
GLASS_INK_FAINT Rgba themes.{theme}.glass-ink-faint
SIDEBAR Rgba themes.{theme}.sidebar-bg
TOOLBAR_BG Rgba themes.{theme}.toolbar-bg
TOOLBAR_LINE Rgba themes.{theme}.toolbar-line
SIDEBAR_GLASS_BASE Rgba themes.{theme}.sidebar-glass-base
SIDEBAR_GLASS_SOLID Rgba themes.{theme}.sidebar-glass-solid
TOOLGROUP_BG Rgba themes.{theme}.toolbar-glass-bg
SIDEBAR_PALETTE SidebarPalette components.window.sidebar.item item_ink=ink item_icon=icon-ink
    section_ink=components.window.sidebar.section.ink section_ink_inactive=components.window.sidebar.section.inactive-ink section_chevron=components.window.sidebar.section.chevron-ink
    line=components.window.sidebar.line
TOOLGROUP_PALETTE ToolgroupPalette components.window.toolgroup
MENU MenuPalette components.shell.menu bg=panel.bg padding=panel.padding shadow=panel.shadow
    min_width=panel.min-width max_width=panel.max-width font_size=item.font-size
    shortcut_gap=item.shortcut-gap fg=item.fg shortcut_color=item.shortcut-color
    hover_bg=item.hover-bg hover_fg=item.hover-fg disabled_fg=item.disabled-fg
    bar_hover_bg=components.shell.menubar.hover-bg
    bar_title_open_bg=components.shell.menubar.title-open.bg
    bar_title_open_radius=components.shell.menubar.title-open.radius
    bar_title_open_height=components.shell.menubar.title-open.height leading_width=mark.width
";

const OPAQUE: [&str; 3] = ["SHELL", "SIDEBAR", "TOOLGROUP_BG"];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let tengen = Tengen::load(&manifest, &[manifest.join("src/lib.rs")]);

    let mut out = String::from(
        "// @generated by build.rs from tengen/tokens.json and tengen/components.json.\n\
         // Do not edit: change the JSON in crates/ctdesign/tengen and rebuild.\n\n",
    );
    out.push_str(&tengen.constants(CONSTANTS));
    for entry in entries(THEMED) {
        for (suffix, theme) in THEMES {
            let name = format!("{}_{suffix}", entry[0]);
            let path = entry[2].replace("{theme}", theme);
            for opaque in [false, true] {
                if opaque && !OPAQUE.contains(&entry[0]) {
                    continue;
                }
                let name = if opaque {
                    format!("{name}_OPAQUE")
                } else {
                    name.clone()
                };
                let path = if opaque {
                    format!("{path}-reduced")
                } else {
                    path.clone()
                };
                // macOS gives the menu bar and the Dock colours of their own under Reduce Transparency, and the light
                // Dock stays translucent, so their reduced values are not painted over the window colour.
                let look = Look {
                    theme,
                    opaque: opaque && entry[0] != "SHELL",
                };
                out.push_str(&tengen.constant(&name, entry[1], &path, &entry[3..], look));
            }
        }
    }
    emit_titlebar(&mut out, &tengen);
    emit_tints(&mut out, &tengen);
    emit_palettes(&mut out, &tengen);
    emit_specials(&mut out, &tengen);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out_dir.join("tengen.rs"), out).expect("write tengen.rs");
}

fn emit_titlebar(out: &mut String, tengen: &Tengen) {
    let lights = "components.window.traffic-lights";
    let button = |kind: &str| format!("Button {{ kind: ButtonKind::{kind} }}");
    let int = |path: &str| tengen.number(path) as i64;
    out.push_str(&format!(
        "pub const TITLEBAR: Titlebar = Titlebar {{ thickness: {}, buttons: TitlebarButtons {{ order: [{}, {}, {}], diameter: {}, spacing: {}, inset: {}, inset_compact: {} }}, font: {} }};\n\n",
        int("size.titlebar-ssd-h"),
        button("Close"),
        button("Minimize"),
        button("Maximize"),
        int(&format!("{lights}.size")),
        int(&format!("{lights}.gap")),
        int(&format!("{lights}.inset")),
        int(&format!("{lights}.inset-compact")),
        tengen.font("font.styles.headline"),
    ));
    for (name, key) in [
        ("WINDOW_MIN_SIZE", "min"),
        ("WINDOW_DEFAULT_SIZE", "default"),
    ] {
        out.push_str(&format!(
            "pub const {name}: (u32, u32) = ({}, {});\n\n",
            int(&format!("components.window.{key}-width")),
            int(&format!("components.window.{key}-height")),
        ));
    }
}

fn emit_tints(out: &mut String, tengen: &Tengen) {
    let modes = "appearance.modes";
    for (name, path) in [
        ("WINDOW_TINT_ACCENT", format!("{modes}.accent.windows")),
        (
            "WALLPAPER_TINTING",
            "appearance.wallpaper-tinting".to_owned(),
        ),
        (
            "WALLPAPER_TINTING_LIFT",
            "appearance.wallpaper-tinting.lift".to_owned(),
        ),
    ] {
        let mode = |theme: &str| float(tengen.number(&format!("{path}.{theme}")));
        out.push_str(&format!(
            "pub const {name}: [f32; 2] = [{}, {}];\n\n",
            mode("light"),
            mode("dark")
        ));
    }
    let strength = ["subtle", "normal", "strong", "intense"]
        .map(|key| float(tengen.number(&format!("appearance.tint-strength.{key}"))));
    out.push_str(&format!(
        "pub const TINT_STRENGTH: [f32; 4] = [{}];\n\n",
        strength.join(", ")
    ));
}

fn emit_palettes(out: &mut String, tengen: &Tengen) {
    for (name, theme) in THEMES {
        let look = Look {
            theme,
            opaque: false,
        };
        let color = |key: &str| tengen.color(&format!("themes.{theme}.{key}"), look);
        let rgba_of = |key: &str| rgba(color(key));
        let pair = |focused: &str, unfocused: &str| {
            format!(
                "FocusPair {{ focused: {}, unfocused: {} }}",
                rgba_of(focused),
                rgba_of(unfocused)
            )
        };
        let inner_line = match color("window-inner") {
            inner if inner.a == 0 => "None".to_string(),
            inner => format!("Some({})", rgba(inner)),
        };
        let panel_inner_line = match (color("panel-inner"), color("panel-inner-edge")) {
            (sides, edges) if sides.a == 0 && edges.a == 0 => "None".to_string(),
            (sides, edges) => format!(
                "Some(PanelLine {{ sides: {}, edges: {}, glow: {} }})",
                rgba(sides),
                rgba(edges),
                rgba_of("panel-glow")
            ),
        };
        out.push_str(&format!(
            "pub const {name}: Palette = Palette {{ titlebar_bg: {}, hairline: {}, inner_line: {inner_line}, panel_inner_line: {panel_inner_line}, outer_border: {}, title: {}, row_title: {}, text: {}, ink_strong: {}, ink_muted: {}, ink_faint: {}, line: {}, line_strong: {}, separator: {}, accent: {}, accent_inactive: {}, on_accent: {}, danger: {}, scrim: {}, selected_control: {}, card_border: {}, system_fill: {}, text_background: {}, selected_content: {}, control_disabled: {}, control: {}, accent_toggle: {}, separator_strong: {}, selected_content_inactive: {}, combo_button: {}, segment_divider: {}, accent_ring: {}, accent_toggle_disabled: {} }};\n\n",
            pair("titlebar-bg", "titlebar-bg-inactive"),
            rgba_of("titlebar-line"),
            rgba_of("window-outer"),
            pair("titlebar-title", "titlebar-title-inactive"),
            pair("titlebar-row-title", "titlebar-row-title-inactive"),
            pair("ink", "ink-muted"),
            rgba_of("ink-strong"),
            rgba_of("ink-muted"),
            rgba_of("ink-faint"),
            rgba_of("line"),
            rgba_of("line-strong"),
            rgba_of("separator"),
            rgba_of("accent"),
            rgba_of("accent-inactive"),
            rgba_of("on-accent"),
            rgba_of("danger"),
            rgba_of("scrim"),
            rgba_of("bg-selected-control"),
            rgba_of("card-border"),
            rgba_of("system-fill"),
            rgba_of("text-background"),
            rgba_of("selected-content"),
            rgba_of("bg-control-disabled"),
            rgba_of("bg-control"),
            rgba_of("accent-toggle"),
            rgba_of("separator-strong"),
            rgba_of("selected-content-inactive"),
            rgba_of("combo-button"),
            rgba_of("segment-divider"),
            rgba_of("accent-ring"),
            rgba_of("accent-toggle-disabled"),
        ));
        let bg = rgba(tengen.color(
            "components.shell.menu.panel.bg",
            Look {
                theme,
                opaque: true,
            },
        ));
        out.push_str(&format!(
            "pub const MENU_{name}_OPAQUE: MenuPalette = MenuPalette {{ bg: {bg}, ..MENU_{name} }};\n\n"
        ));
    }
}

fn emit_specials(out: &mut String, tengen: &Tengen) {
    let families: Vec<String> = families(tengen.string("font.families.sans"))
        .map(|family| format!("{family:?}"))
        .collect();
    out.push_str(&format!(
        "pub const SANS_FAMILIES: [&str; {}] = [{}];\n\n",
        families.len(),
        families.join(", ")
    ));
    let accents = tengen
        .get("components.settings.accents")
        .as_array()
        .expect("ctdesign: accents must be a list");
    let colors_in = |accent: &Value, key: &str, theme: &str| {
        let fields: Vec<String> = accent[key]
            .as_object()
            .unwrap_or_else(|| panic!("ctdesign: accent {key} must be an object"))
            .iter()
            .map(|(field, text)| {
                let text = text.as_str().expect("ctdesign: accent colors are strings");
                let look = Look {
                    theme,
                    opaque: false,
                };
                format!(
                    "{}: {}",
                    field.replace('-', "_"),
                    rgba(tengen.color_of(text, look))
                )
            })
            .collect();
        format!("AccentColors {{ {} }}", fields.join(", "))
    };
    let entries: Vec<String> = accents
        .iter()
        .map(|accent| {
            format!(
                "Accent {{ name: {:?}, light: {}, dark: {}, light_contrast: {}, dark_contrast: {} }}",
                accent["name"].as_str().expect("ctdesign: accent name"),
                colors_in(accent, "light", "light"),
                colors_in(accent, "dark", "dark"),
                colors_in(accent, "light-contrast", "light"),
                colors_in(accent, "dark-contrast", "dark"),
            )
        })
        .collect();
    out.push_str(&format!(
        "pub const ACCENTS: [Accent; {}] = [{}];\n\n",
        entries.len(),
        entries.join(", ")
    ));
    let swatches: Vec<String> = (0..entries.len())
        .map(|index| format!("(ACCENTS[{index}].name, ACCENTS[{index}].light.control)"))
        .collect();
    out.push_str(&format!(
        "pub const ACCENT_SWATCHES: [(&str, Rgba); {}] = [{}];\n\n",
        swatches.len(),
        swatches.join(", ")
    ));
    for (constant, path) in [
        ("MULTICOLOR", "components.settings.multicolor"),
        ("SYSTEM_COLORS", "components.system-colors.light"),
        ("SYSTEM_COLORS_DARK", "components.system-colors.dark"),
        ("APPLE_COLORS", "components.color-lists.apple"),
        ("CRAYON_COLORS", "components.color-lists.crayons"),
        ("WEB_SAFE_COLORS", "components.color-lists.web-safe"),
        ("TAG_COLORS", "components.tag-colors.light"),
        ("TAG_COLORS_DARK", "components.tag-colors.dark"),
        (
            "LEVEL_INDICATOR_COLORS",
            "components.level-indicator.colors",
        ),
        (
            "LEVEL_INDICATOR_COLORS_DARK",
            "components.level-indicator.colors-dark",
        ),
        (
            "LEVEL_INDICATOR_COLORS_CONTRAST",
            "components.level-indicator.colors-contrast",
        ),
        (
            "LEVEL_INDICATOR_COLORS_CONTRAST_DARK",
            "components.level-indicator.colors-contrast-dark",
        ),
    ] {
        let colors: Vec<String> = tengen
            .get(path)
            .as_array()
            .unwrap_or_else(|| panic!("ctdesign: {path} must be a list of colors"))
            .iter()
            .map(|color| {
                rgba(parse_color(
                    color.as_str().expect("ctdesign: colors are strings"),
                ))
            })
            .collect();
        out.push_str(&format!(
            "pub const {constant}: [Rgba; {}] = [{}];\n\n",
            colors.len(),
            colors.join(", ")
        ));
    }
}
