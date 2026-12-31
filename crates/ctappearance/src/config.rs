use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ctdesign::{Rgba, TEXT_SIZES, TINT_STRENGTH};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};

use crate::{
    accent,
    icon_style::{IconStyle, IconTone},
    preferences::{Setting, ValueKind},
    traffic::ButtonLayout,
    xdg,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    Dark,
    #[serde(rename = "dark_tint")]
    DarkTint,
    #[default]
    #[serde(alias = "auto")]
    Light,
}

impl ColorScheme {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::DarkTint)
    }

    pub fn pick<T>(self, [light, dark, dark_tint]: [T; 3]) -> T {
        match self {
            Self::Light => light,
            Self::Dark => dark,
            Self::DarkTint => dark_tint,
        }
    }
}

static SYSTEM_SCHEME: AtomicU8 = AtomicU8::new(0);

/// Records the light or dark choice of the desktop (macOS, the freedesktop portal); `None` when it states none.
pub fn set_system_scheme(scheme: Option<ColorScheme>) {
    let code = scheme.map_or(0, |scheme| if scheme.is_dark() { 2 } else { 1 });
    SYSTEM_SCHEME.store(code, Ordering::Relaxed);
}

pub(crate) fn system_scheme() -> Option<ColorScheme> {
    match SYSTEM_SCHEME.load(Ordering::Relaxed) {
        1 => Some(ColorScheme::Light),
        2 => Some(ColorScheme::Dark),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowColorMode {
    #[default]
    Neutral,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TintStrength {
    Subtle,
    #[default]
    Normal,
    Strong,
    Intense,
}

impl TintStrength {
    pub fn factor(self) -> f32 {
        TINT_STRENGTH[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TintParts {
    pub sidebars: bool,
    pub window: bool,
    pub groups: bool,
    pub controls: bool,
    pub menus: bool,
    pub bars: bool,
}

impl Default for TintParts {
    fn default() -> Self {
        Self {
            sidebars: true,
            window: true,
            groups: true,
            controls: true,
            menus: true,
            bars: false,
        }
    }
}

/// Deserializes a value, or its default with a warning when it is invalid.
pub(crate) fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = toml::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_else(|error| {
        tracing::warn!(%error, "invalid setting; using its default");
        T::default()
    }))
}

fn stepped<'de, D: Deserializer<'de>>(
    deserializer: D,
    steps: &[f32],
) -> Result<Option<f32>, D::Error> {
    Ok(lenient::<D, Option<f32>>(deserializer)?.and_then(|value| {
        steps
            .iter()
            .copied()
            .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
    }))
}

fn unit<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    Ok(lenient::<D, Option<f32>>(deserializer)?
        .filter(|amount| !amount.is_nan())
        .map_or(0.0, |amount| amount.clamp(0.0, 1.0)))
}

fn hour<'de, D: Deserializer<'de>, const FALLBACK: u8>(deserializer: D) -> Result<u8, D::Error> {
    Ok(lenient::<D, Option<u8>>(deserializer)?.map_or(FALLBACK, |hour| hour.min(23)))
}

const DARK_FROM: u8 = 19;
const DARK_UNTIL: u8 = 7;

fn text_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    Ok(toolkit_text_size(deserializer)?.unwrap_or(TEXT_SIZES[0]))
}

fn toolkit_text_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f32>, D::Error> {
    stepped(deserializer, &TEXT_SIZES)
}

fn deserialize_tint_parts<'de, D>(deserializer: D) -> Result<TintParts, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(list) = lenient::<D, Option<Vec<String>>>(deserializer)? else {
        return Ok(TintParts::default());
    };
    let mut parts = TintParts {
        sidebars: false,
        window: false,
        groups: false,
        controls: false,
        menus: false,
        bars: false,
    };
    for name in list {
        match name.as_str() {
            "sidebars" => parts.sidebars = true,
            "window" => parts.window = true,
            "groups" => parts.groups = true,
            "controls" => parts.controls = true,
            "menus" => parts.menus = true,
            "bars" => parts.bars = true,
            _ => tracing::warn!(name, "unknown tint part ignored"),
        }
    }
    Ok(parts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrafficLightStyle {
    #[default]
    #[serde(alias = "macos")]
    Standard,
    Accent,
    Wallpaper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBars {
    #[default]
    Automatic,
    WhenScrolling,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollBarClick {
    #[default]
    NextPage,
    ClickedSpot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarIconSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TextSizes {
    #[serde(
        deserialize_with = "toolkit_text_size",
        skip_serializing_if = "Option::is_none"
    )]
    pub barrierkit: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct AppearanceConfig {
    #[serde(deserialize_with = "lenient")]
    pub color_scheme: ColorScheme,
    #[serde(deserialize_with = "lenient")]
    pub dark_tint: bool,
    #[serde(deserialize_with = "lenient")]
    pub automatic_scheme: bool,
    #[serde(deserialize_with = "hour::<_, DARK_FROM>")]
    pub automatic_dark_from: u8,
    #[serde(deserialize_with = "hour::<_, DARK_UNTIL>")]
    pub automatic_dark_until: u8,
    #[serde(skip_serializing, deserialize_with = "lenient")]
    pub accent_color: Option<[f32; 3]>,
    #[serde(deserialize_with = "lenient")]
    pub wallpaper_accent: bool,
    #[serde(skip_serializing, deserialize_with = "lenient")]
    pub highlight_color: Option<[f32; 3]>,
    #[serde(rename = "NSGlassTintAmount", deserialize_with = "unit")]
    pub glass_tint: f32,
    #[serde(deserialize_with = "lenient")]
    pub contrast: bool,
    #[serde(deserialize_with = "lenient")]
    pub reduced_motion: bool,
    #[serde(deserialize_with = "lenient")]
    pub scroll_bars: ScrollBars,
    #[serde(deserialize_with = "lenient")]
    pub scroll_bar_click: ScrollBarClick,
    #[serde(deserialize_with = "lenient")]
    pub sidebar_icon_size: SidebarIconSize,
    #[serde(deserialize_with = "lenient")]
    pub reduce_transparency: bool,
    #[serde(deserialize_with = "lenient")]
    pub window_color: WindowColorMode,
    #[serde(deserialize_with = "lenient")]
    pub traffic_lights: TrafficLightStyle,
    #[serde(deserialize_with = "lenient")]
    pub button_layout: ButtonLayout,
    #[serde(deserialize_with = "lenient")]
    pub tint_strength: TintStrength,
    #[serde(
        deserialize_with = "deserialize_tint_parts",
        serialize_with = "serialize_tint_parts"
    )]
    pub tint_parts: TintParts,
    #[serde(deserialize_with = "lenient")]
    pub wallpaper_tinting: bool,
    #[serde(deserialize_with = "lenient")]
    pub wallpaper_tinting_in_light: bool,
    #[serde(deserialize_with = "lenient")]
    pub show_borders: bool,
    #[serde(deserialize_with = "lenient")]
    pub differentiate_without_color: bool,
    #[serde(deserialize_with = "lenient")]
    pub prefer_non_blinking_cursor: bool,
    #[serde(deserialize_with = "text_size")]
    pub text_size: f32,
    #[serde(deserialize_with = "lenient")]
    pub text_sizes: TextSizes,
    #[serde(deserialize_with = "lenient")]
    pub icon_style: IconStyle,
    #[serde(deserialize_with = "lenient")]
    pub icon_tone: IconTone,
    #[serde(skip_serializing, deserialize_with = "lenient")]
    pub icon_color: Option<[f32; 3]>,
    #[serde(deserialize_with = "lenient")]
    pub mac_key_labels: bool,
}

impl AppearanceConfig {
    pub const SETTINGS: &[Setting] = &[
        Setting::new(
            "color_scheme",
            ValueKind::Choice(&["light", "dark"]),
            "Light or dark appearance for the desktop and its apps; while automatic_scheme is on, the hour chooses instead.",
        ),
        Setting::new(
            "dark_tint",
            ValueKind::Switch,
            "Dark mode uses its tinted variant, whose window backgrounds take a hint of the wallpaper.",
        ),
        Setting::new(
            "automatic_scheme",
            ValueKind::Switch,
            "Switches between light and dark by the hour: dark from automatic_dark_from until automatic_dark_until.",
        ),
        Setting::new(
            "automatic_dark_from",
            ValueKind::Integer(0, 23),
            "Local hour (0-23) at which the automatic scheme turns dark.",
        ),
        Setting::new(
            "automatic_dark_until",
            ValueKind::Integer(0, 23),
            "Local hour (0-23) at which the automatic scheme turns light again.",
        ),
        Setting::new(
            "accent_color",
            ValueKind::Color,
            "Accent color of buttons, switches and selections as [red, green, blue] from 0 to 1; unset is multicolor, each app's own.",
        ),
        Setting::new(
            "wallpaper_accent",
            ValueKind::Switch,
            "The accent color is taken from the wallpaper instead of accent_color.",
        ),
        Setting::new(
            "highlight_color",
            ValueKind::Color,
            "Color of selected text as [red, green, blue] from 0 to 1; unset follows the accent color.",
        ),
        Setting::new(
            "NSGlassTintAmount",
            ValueKind::Number(0.0, 1.0),
            "How tinted Liquid Glass is, from 0 (clear) to 1 (tinted).",
        ),
        Setting::new(
            "contrast",
            ValueKind::Switch,
            "Increase contrast: stronger borders, separators and text.",
        ),
        Setting::new(
            "reduced_motion",
            ValueKind::Switch,
            "Reduce motion: sliding and zooming animations become fades and the wallpaper video pauses.",
        ),
        Setting::new(
            "scroll_bars",
            ValueKind::Choice(&["automatic", "when_scrolling", "always"]),
            "When scroll bars show: automatic (by the pointing device), only while scrolling, or always.",
        ),
        Setting::new(
            "scroll_bar_click",
            ValueKind::Choice(&["next_page", "clicked_spot"]),
            "A click in a scroll bar's track jumps to the next page or to the spot clicked.",
        ),
        Setting::new(
            "sidebar_icon_size",
            ValueKind::Choice(&["small", "medium", "large"]),
            "Size of the icons and text in app sidebars.",
        ),
        Setting::new(
            "reduce_transparency",
            ValueKind::Switch,
            "Reduce transparency: glass and blurred materials become opaque.",
        ),
        Setting::new(
            "window_color",
            ValueKind::Choice(&["neutral", "accent"]),
            "Window backgrounds stay neutral or take a hint of the accent color.",
        ),
        Setting::new(
            "traffic_lights",
            ValueKind::Choice(&["standard", "accent", "wallpaper"]),
            "Color of the close, minimize and zoom buttons: red, yellow and green, the accent color, or the wallpaper's.",
        ),
        Setting::new(
            "button_layout",
            ValueKind::Text,
            "Which window buttons show and on which side, in GNOME's button-layout form: close,minimize,maximize: puts them on the left, :close,minimize,maximize on the right.",
        ),
        Setting::new(
            "tint_strength",
            ValueKind::Choice(&["subtle", "normal", "strong", "intense"]),
            "How strongly the wallpaper tints windows.",
        ),
        Setting::new(
            "tint_parts",
            ValueKind::List,
            "The parts of windows the wallpaper tints, a list of: sidebars, window, groups, controls, menus, bars.",
        ),
        Setting::new(
            "wallpaper_tinting",
            ValueKind::Switch,
            "Windows take a tint from the wallpaper behind them.",
        ),
        Setting::new(
            "wallpaper_tinting_in_light",
            ValueKind::Switch,
            "Wallpaper tinting applies in light mode too, not only in dark.",
        ),
        Setting::new(
            "show_borders",
            ValueKind::Switch,
            "Buttons and controls show borders.",
        ),
        Setting::new(
            "differentiate_without_color",
            ValueKind::Switch,
            "Shapes and symbols stand in where color alone would carry meaning.",
        ),
        Setting::new(
            "prefer_non_blinking_cursor",
            ValueKind::Switch,
            "The text cursor stays lit instead of blinking.",
        ),
        Setting::new(
            "text_size",
            ValueKind::Number(
                TEXT_SIZES[0] as f64,
                TEXT_SIZES[TEXT_SIZES.len() - 1] as f64,
            ),
            "Text size of the desktop and its apps in points, moved to the nearest size offered.",
        ),
        Setting::new(
            "text_sizes",
            ValueKind::Table,
            "A text size in points for one toolkit only, by toolkit name (barrierkit); it overrides text_size there.",
        ),
        Setting::new(
            "icon_style",
            ValueKind::Choice(&["default", "dark", "clear", "tinted"]),
            "Style of app icons.",
        ),
        Setting::new(
            "icon_tone",
            ValueKind::Choice(&["light", "dark", "automatic"]),
            "Whether clear and tinted icons are light, dark, or follow the appearance.",
        ),
        Setting::new(
            "icon_color",
            ValueKind::Color,
            "Color of tinted icons as [red, green, blue] from 0 to 1; unset follows the accent color.",
        ),
        Setting::new(
            "mac_key_labels",
            ValueKind::Switch,
            "Shortcuts are shown with the symbols of an Apple keyboard (⌃ ⌥ ⇧ ⌘) instead of key names (Ctrl, Alt, Shift, Super); the desktop sets it from the keyboard in use.",
        )
        .read_only(),
    ];
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            color_scheme: ColorScheme::default(),
            dark_tint: false,
            automatic_scheme: false,
            automatic_dark_from: DARK_FROM,
            automatic_dark_until: DARK_UNTIL,
            accent_color: None,
            wallpaper_accent: false,
            highlight_color: None,
            glass_tint: 0.5,
            contrast: false,
            reduced_motion: false,
            scroll_bars: ScrollBars::default(),
            scroll_bar_click: ScrollBarClick::default(),
            sidebar_icon_size: SidebarIconSize::default(),
            reduce_transparency: false,
            window_color: WindowColorMode::default(),
            traffic_lights: TrafficLightStyle::default(),
            button_layout: ButtonLayout::default(),
            tint_strength: TintStrength::default(),
            tint_parts: TintParts::default(),
            wallpaper_tinting: true,
            wallpaper_tinting_in_light: false,
            show_borders: false,
            differentiate_without_color: false,
            prefer_non_blinking_cursor: false,
            text_size: TEXT_SIZES[0],
            text_sizes: TextSizes::default(),
            icon_style: IconStyle::default(),
            icon_tone: IconTone::default(),
            icon_color: None,
            mac_key_labels: false,
        }
    }
}

impl AppearanceConfig {
    pub fn scheme_at(&self, hour: u8) -> ColorScheme {
        if !self.automatic_scheme {
            return self.following(self.color_scheme.is_dark());
        }
        let (from, until) = (self.automatic_dark_from, self.automatic_dark_until);
        let night = if from <= until {
            (from..until).contains(&hour)
        } else {
            hour >= from || hour < until
        };
        self.following(night)
    }

    pub(crate) fn following(&self, dark: bool) -> ColorScheme {
        match (
            dark,
            self.dark_tint || self.color_scheme == ColorScheme::DarkTint,
        ) {
            (false, _) => ColorScheme::Light,
            (true, true) => ColorScheme::DarkTint,
            (true, false) => ColorScheme::Dark,
        }
    }

    // The system's light or dark wins over the domain's; Dark Tint stays the dark it asks for (ADR 0114).
    pub(crate) fn following_system(self, system: Option<ColorScheme>) -> Self {
        let color_scheme = match system {
            Some(system) => self.following(system.is_dark()),
            None => self.current_scheme(),
        };
        Self {
            color_scheme,
            ..self
        }
    }

    pub fn current_scheme(&self) -> ColorScheme {
        local_hour().map_or(self.color_scheme, |hour| self.scheme_at(hour))
    }

    pub fn transparency_reduced(&self) -> bool {
        self.reduce_transparency || self.contrast
    }
}

/// The local calendar fields of `when` (POSIX `localtime_r`).
pub fn local_time(when: SystemTime) -> Option<libc::tm> {
    let seconds = match when.duration_since(UNIX_EPOCH) {
        Ok(after) => libc::time_t::try_from(after.as_secs()).ok()?,
        Err(before) => -libc::time_t::try_from(before.duration().as_secs()).ok()?,
    };
    let mut time = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: localtime_r writes only into `time`; on a null return `time` is not read.
    let time = unsafe {
        if libc::localtime_r(&seconds, time.as_mut_ptr()).is_null() {
            return None;
        }
        time.assume_init()
    };
    Some(time)
}

fn local_hour() -> Option<u8> {
    u8::try_from(local_time(SystemTime::now())?.tm_hour).ok()
}

pub fn local_date() -> Option<(i32, u32, u32)> {
    let time = local_time(SystemTime::now())?;
    Some((
        time.tm_year + 1900,
        u32::try_from(time.tm_mon + 1).ok()?,
        u32::try_from(time.tm_mday).ok()?,
    ))
}

/// The local wall-clock time as hours (0–23) and minutes.
pub fn local_clock() -> Option<(u32, u32)> {
    let time = local_time(SystemTime::now())?;
    Some((
        u32::try_from(time.tm_hour).ok()?,
        u32::try_from(time.tm_min).ok()?,
    ))
}

pub fn config_dir() -> PathBuf {
    xdg::absolute("MALAYSIA_CONFIG_DIR").unwrap_or_else(|| {
        xdg::config_home()
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("malaysia")
    })
}

pub fn data_dir() -> PathBuf {
    xdg::absolute("MALAYSIA_DATA_DIR").unwrap_or_else(|| {
        xdg::data_home()
            .unwrap_or_else(|| PathBuf::from(".local/share"))
            .join("malaysia")
    })
}

/// The `<domain>.domain` settings file under `config_dir`, or the defaults when it is missing or invalid.
pub fn load_domain<T: Default + DeserializeOwned>(domain: &str) -> T {
    toml::Value::Table(crate::preferences::read(domain))
        .try_into()
        .unwrap_or_else(|error| {
            tracing::warn!(domain, %error, "invalid settings; using the defaults");
            T::default()
        })
}

pub fn appearance_path() -> PathBuf {
    config_dir().join("appearance.domain")
}

pub fn wallpaper_state_path() -> PathBuf {
    data_dir().join("wallpaper.state")
}

fn parse_appearance(text: &str) -> Result<AppearanceConfig, toml::de::Error> {
    warn_legacy_traffic_light_name(text);
    let mut config: AppearanceConfig = toml::from_str(text)?;
    if monochrome_icons(text) {
        config.icon_color.get_or_insert(graphite());
    }
    config.dark_tint |= config.color_scheme == ColorScheme::DarkTint;
    if value_of(text, "NSGlassTintAmount").is_none()
        && let Some(amount) = value_of(text, "liquid_glass_tint")
            .and_then(|text| text.parse::<f32>().ok())
            .filter(|amount| !amount.is_nan())
    {
        config.glass_tint = f32::clamp(amount, 0.0, 1.0);
    }
    Ok(config)
}

type Stamp = (u64, SystemTime, u64);

struct Parsed<T> {
    path: PathBuf,
    stamp: Stamp,
    value: T,
}

type Slot<T> = Mutex<Option<Parsed<T>>>;

// A file changed this recently can change again within the same timestamp tick, so it is parsed on every read.
const SETTLED: Duration = Duration::from_secs(1);

// The stamp is taken from the open file, before its text: a change in between leaves a stamp the next read rejects.
fn read_parsed<T: Clone, E>(
    slot: &Slot<T>,
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Result<Option<T>, E> {
    let Ok(mut file) = File::open(path) else {
        return Ok(None);
    };
    let Ok(metadata) = file.metadata() else {
        return Ok(None);
    };
    let modified = metadata.modified().ok();
    let stamp = modified.map(|modified| (metadata.ino(), modified, metadata.len()));
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let (Some(stamp), Some(cached)) = (stamp, slot.as_ref())
        && cached.path == path
        && cached.stamp == stamp
    {
        return Ok(Some(cached.value.clone()));
    }
    let mut text = String::new();
    if file.read_to_string(&mut text).is_err() {
        return Ok(None);
    }
    let value = parse(&text)?;
    *slot = stamp
        .filter(|(_, modified, _)| modified.elapsed().is_ok_and(|age| age >= SETTLED))
        .map(|stamp| Parsed {
            path: path.to_path_buf(),
            stamp,
            value: value.clone(),
        });
    Ok(Some(value))
}

// XDG Base Directory Specification: a missing directory is created with permission 0700.
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(dir)
}

/// Writes `contents` to a new file of permission `mode` beside `path`, syncs it and renames it over `path`, then
/// syncs the folder, so a reader or a crash never leaves half a file.
pub fn replace_file(path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
    rename_over(path, contents, mode, true)?;
    File::open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?.sync_all()
}

// Not `synced`, a crash of the system may leave the file empty, and nothing waits for the disk.
pub(crate) fn rename_over(path: &Path, contents: &[u8], mode: u32, synced: bool) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    create_private_dir(parent)?;
    static TEMPORARY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        TEMPORARY.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&tmp)
        .and_then(|mut file| {
            std::io::Write::write_all(&mut file, contents)?;
            if synced { file.sync_all() } else { Ok(()) }
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

fn serialize_tint_parts<S: Serializer>(
    parts: &TintParts,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let named = [
        ("sidebars", parts.sidebars),
        ("window", parts.window),
        ("groups", parts.groups),
        ("controls", parts.controls),
        ("menus", parts.menus),
        ("bars", parts.bars),
    ];
    serializer.collect_seq(
        named
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(name, _)| name),
    )
}

fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (name, value) = line.split('#').next()?.split_once('=')?;
        (name.trim() == key).then(|| value.trim().trim_matches('"'))
    })
}

// The retired monochrome style is the tinted one in graphite.
fn monochrome_icons(text: &str) -> bool {
    value_of(text, "icon_style") == Some("monochrome")
}

fn graphite() -> [f32; 3] {
    let color = accent::graphite().light.control;
    [color.r, color.g, color.b]
}

fn warn_legacy_traffic_light_name(text: &str) {
    static WARNED: std::sync::Once = std::sync::Once::new();
    if value_of(text, "traffic_lights") == Some("macos") {
        WARNED.call_once(|| {
            tracing::warn!(
                "traffic_lights = \"macos\" is deprecated; the style is named \"standard\""
            );
        });
    }
}

// A hand edit that breaks the file keeps the last values that parsed, so the desktop does not fall back to defaults.
pub(crate) fn parse_or_default(text: &str) -> AppearanceConfig {
    static LAST: Mutex<(Option<AppearanceConfig>, String)> = Mutex::new((None, String::new()));
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    match parse_appearance(text) {
        Ok(config) => {
            last.1.clear();
            last.0.insert(config).clone()
        }
        Err(error) => {
            let error = error.to_string();
            if last.1 != error {
                tracing::warn!(%error, "invalid appearance domain; keeping the last good one");
                last.1 = error;
            }
            last.0.clone().unwrap_or_default()
        }
    }
}

pub fn load_appearance() -> AppearanceConfig {
    crate::preferences::appearance()
        .config
        .following_system(system_scheme())
}

#[derive(Clone, Default, Deserialize)]
struct WallpaperState {
    bar_luma: Option<f32>,
    dominant: Option<[f32; 3]>,
}

fn load_wallpaper_state() -> WallpaperState {
    static PARSED: Slot<WallpaperState> = Mutex::new(None);
    read_parsed(&PARSED, &wallpaper_state_path(), |text| {
        toml::from_str(text)
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

pub(crate) fn wallpaper_on_disk() -> (Option<Rgba>, Option<f32>) {
    let state = load_wallpaper_state();
    (
        state.dominant.map(opaque),
        state.bar_luma.map(|luma| luma.clamp(0.0, 1.0)),
    )
}

/// The wallpaper's mean luma under the menu bar, 0 to 1, as the wallpaper process last stored it.
pub fn load_bar_luma() -> Option<f32> {
    crate::preferences::appearance().bar_luma
}

/// Writes `wallpaper.state`: the luma under the menu bar and, for a colourful picture, its dominant colour.
pub fn store_wallpaper_state(bar_luma: f32, dominant: Option<Rgba>) -> std::io::Result<()> {
    replace_file(
        &wallpaper_state_path(),
        wallpaper_state(bar_luma, dominant).as_bytes(),
        0o644,
    )
}

fn wallpaper_state(bar_luma: f32, dominant: Option<Rgba>) -> String {
    let mut text = String::new();
    if !bar_luma.is_nan() {
        text += &format!("bar_luma = {bar_luma}\n");
    }
    if let Some(Rgba { r, g, b, .. }) = dominant {
        let Rgba { r, g, b, .. } = opaque([r, g, b]);
        text += &format!("dominant = [{r}, {g}, {b}]\n");
    }
    text
}

pub fn load_dominant() -> Option<Rgba> {
    crate::preferences::appearance().dominant
}

/// The colour of `channels` with each one held to 0–1; a channel that is not a number reads as 0.
pub(crate) fn opaque(channels: [f32; 3]) -> Rgba {
    let [r, g, b] = channels.map(|channel| match channel.is_nan() {
        true => 0.0,
        false => channel.clamp(0.0, 1.0),
    });
    Rgba { r, g, b, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_appearance_key_has_one_setting_and_every_choice_reads_back_as_itself() {
        let mut keys: Vec<String> = toml::Table::try_from(AppearanceConfig::default())
            .unwrap()
            .keys()
            .cloned()
            .chain(["accent_color", "highlight_color", "icon_color"].map(String::from))
            .collect();
        let mut described: Vec<String> = AppearanceConfig::SETTINGS
            .iter()
            .map(|setting| setting.key.to_owned())
            .collect();
        keys.sort();
        described.sort();
        assert_eq!(keys, described);
        for setting in AppearanceConfig::SETTINGS {
            let ValueKind::Choice(choices) = setting.kind else {
                continue;
            };
            for choice in choices {
                let table = toml::Table::from_iter([(setting.key.to_owned(), (*choice).into())]);
                let read: AppearanceConfig = toml::Value::Table(table).try_into().unwrap();
                let written = toml::Table::try_from(read).unwrap();
                assert_eq!(
                    written[setting.key].as_str(),
                    Some(*choice),
                    "{}",
                    setting.key
                );
            }
        }
    }

    #[test]
    fn a_broken_appearance_file_keeps_the_last_good_values() {
        assert_eq!(
            parse_or_default("color_scheme = \"dark\"").color_scheme,
            ColorScheme::Dark
        );
        assert_eq!(
            parse_or_default("color_scheme = \"dark").color_scheme,
            ColorScheme::Dark
        );
    }

    #[test]
    fn the_wallpaper_state_keeps_both_the_bar_luma_and_the_dominant_colour() {
        let dominant = ctdesign::Rgba {
            r: 0.25,
            g: 0.5,
            b: 0.75,
            a: 1.0,
        };
        let text = super::wallpaper_state(0.4, Some(dominant));
        let read = |text: String| {
            let state = toml::from_str::<super::WallpaperState>(&text).unwrap();
            (state.bar_luma, state.dominant)
        };
        assert_eq!(read(text), (Some(0.4), Some([0.25, 0.5, 0.75])));
        assert_eq!(read(super::wallpaper_state(0.0, None)), (Some(0.0), None));
        let unknown = ctdesign::Rgba {
            r: f32::NAN,
            ..dominant
        };
        assert_eq!(
            read(super::wallpaper_state(f32::NAN, Some(unknown))),
            (None, Some([0.0, 0.5, 0.75]))
        );
    }

    #[test]
    fn the_old_liquid_glass_key_is_read_only_while_ns_glass_tint_amount_is_missing() {
        let tint = |text| super::parse_appearance(text).unwrap().glass_tint;
        assert_eq!(tint(""), 0.5);
        assert_eq!(tint("liquid_glass_tint = 0.75"), 0.75);
        assert_eq!(tint("liquid_glass_tint = 3.0"), 1.0);
        assert_eq!(
            tint("NSGlassTintAmount = 0.25\nliquid_glass_tint = 0.75"),
            0.25
        );
        assert_eq!(tint("liquid_glass_tint = nan"), 0.5);
        assert_eq!(tint("NSGlassTintAmount = nan"), 0.0);
    }

    #[test]
    fn dark_tint_survives_a_light_choice_and_comes_back_with_dark() {
        use super::ColorScheme::{Dark, DarkTint, Light};
        let scheme = |text, hour| super::parse_appearance(text).unwrap().scheme_at(hour);
        assert_eq!(
            scheme("color_scheme = \"dark\"\ndark_tint = true", 12),
            DarkTint
        );
        assert_eq!(
            scheme("color_scheme = \"light\"\ndark_tint = true", 12),
            Light
        );
        assert_eq!(
            scheme("color_scheme = \"dark_tint\"\nautomatic_scheme = true", 22),
            DarkTint
        );
        assert_eq!(scheme("color_scheme = \"dark\"", 12), Dark);
        let config = super::parse_appearance("color_scheme = \"dark_tint\"").unwrap();
        assert!(config.dark_tint);
    }
}
