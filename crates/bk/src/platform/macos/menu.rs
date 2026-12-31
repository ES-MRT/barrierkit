use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::PoisonError;

use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSButton, NSCellImagePosition, NSControlStateValueMixed, NSControlStateValueOff,
    NSControlStateValueOn, NSEventModifierFlags, NSImage, NSMenu, NSMenuItem,
    NSUserInterfaceItemIdentification, NSView,
};
use objc2_foundation::{
    NSBundle, NSData, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
};

use ctdesign::Rgba;

use super::symbol::symbol_image;
use super::with_runtime;
use crate::app::{
    ABOUT, BRING_ALL_TO_FRONT, CLOSE_WINDOW, COPY, CUT, HELP, MERGE_ALL_WINDOWS, MINIMIZE,
    MOVE_TAB_TO_NEW_WINDOW, NEW_WINDOW, PASTE, QUIT, REDO, SELECT_ALL, SHOW_ALL_TABS,
    SHOW_NEXT_TAB, SHOW_PREVIOUS_TAB, TOGGLE_FULL_SCREEN, TOGGLE_TAB_BAR, UNDO, ZOOM,
};
use crate::main_menu::{Menu, MenuHandle, field_edit_key};
use crate::menu::{CheckState, MenuIcon, MenuItem, normalize_separators, shortcut_keys};
use crate::status_item::STATUS_ITEM_ACTIVATE;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    On,
    Mixed,
}

#[derive(Debug, PartialEq)]
struct KeyEquivalent {
    key: String,
    command: bool,
    option: bool,
    control: bool,
    shift: bool,
}

#[derive(Debug, PartialEq)]
enum Entry {
    Action {
        id: String,
        title: String,
        key: Option<KeyEquivalent>,
        enabled: bool,
        state: State,
        alternate: bool,
        image: Option<MenuIcon>,
    },
    Submenu {
        title: String,
        enabled: bool,
        items: Vec<Entry>,
        image: Option<MenuIcon>,
    },
    Header {
        title: String,
    },
    Services {
        title: String,
    },
    Palette {
        swatches: Vec<Swatch>,
    },
    Separator,
}

#[derive(Debug, PartialEq)]
struct Swatch {
    id: String,
    title: String,
    fill: Rgba,
    enabled: bool,
}

const SERVICES: &str = "app-services";
const HIDE: &str = "app-hide";
const HIDE_OTHERS: &str = "app-hide-others";
const SHOW_ALL: &str = "app-show-all";

// AppKit's function-key characters are in the Unicode private use area (NSEvent.h).
fn key_character(keysym: &str) -> Option<String> {
    let function = |code: u32| char::from_u32(code).map(String::from);
    if let Some(number) = keysym
        .strip_prefix('F')
        .and_then(|digits| digits.parse::<u32>().ok())
    {
        return (1..=12)
            .contains(&number)
            .then(|| function(0xF703 + number))
            .flatten();
    }
    let named = match keysym {
        "Escape" => "\u{1b}",
        "Return" => "\r",
        "Tab" => "\t",
        "space" => " ",
        "BackSpace" => "\u{8}",
        "Delete" => return function(0xF728),
        "Left" => return function(0xF702),
        "Right" => return function(0xF703),
        "Up" => return function(0xF700),
        "Down" => return function(0xF701),
        "Home" => return function(0xF729),
        "End" => return function(0xF72B),
        "Page_Up" => return function(0xF72C),
        "Page_Down" => return function(0xF72D),
        "comma" => ",",
        "period" => ".",
        "minus" => "-",
        "plus" => "+",
        "equal" => "=",
        "slash" => "/",
        "question" => "?",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "bracketleft" => "[",
        "bracketright" => "]",
        single if single.chars().count() == 1 => return Some(single.to_lowercase()),
        _ => return None,
    };
    Some(named.to_string())
}

// The kit writes Ctrl for the primary key, which is Command here; Super has no Mac key, so it is Control.
fn key_equivalent(shortcut: &str) -> Option<KeyEquivalent> {
    let mut parts = shortcut_keys(shortcut);
    let key = key_character(&parts.pop()?)?;
    let held = |name: &str| parts.iter().any(|part| part == name);
    Some(KeyEquivalent {
        key,
        command: held("Control"),
        option: held("Alt"),
        control: held("Super"),
        shift: held("Shift"),
    })
}

fn state(check: &CheckState) -> State {
    match check {
        CheckState::Checkbox(true) | CheckState::Radio(true) => State::On,
        CheckState::Mixed => State::Mixed,
        _ => State::Off,
    }
}

// AppKit's small icon size, at which Finder's Open With lists its apps.
const MENU_APP_ICON: f64 = 16.0;

// The menu bar draws the system's symbols and bitmaps; an SVG or a swatch stays in the kit's own menus.
fn menu_image(icon: &MenuIcon) -> Option<Retained<NSImage>> {
    match icon {
        MenuIcon::System(symbol) => symbol_image(symbol.system_name()?),
        MenuIcon::Image(bytes) => {
            let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))?;
            image.setSize(NSSize::new(MENU_APP_ICON, MENU_APP_ICON));
            Some(image)
        }
        MenuIcon::Svg(_) | MenuIcon::Swatch(_) => None,
    }
}

fn entries(items: &[MenuItem]) -> Vec<Entry> {
    items
        .iter()
        .filter_map(|item| {
            Some(match item {
                MenuItem::Action {
                    id,
                    label,
                    shortcut,
                    enabled,
                    check,
                    alternate,
                    icon,
                    ..
                } => Entry::Action {
                    id: id.clone(),
                    title: label.to_string(),
                    key: shortcut.as_deref().and_then(key_equivalent),
                    enabled: *enabled,
                    state: state(check),
                    alternate: *alternate,
                    image: icon.clone(),
                },
                MenuItem::Submenu {
                    id: Some(id),
                    label,
                    ..
                } if id == SERVICES => Entry::Services {
                    title: label.to_string(),
                },
                MenuItem::Submenu {
                    label,
                    enabled,
                    items,
                    icon,
                    ..
                } => Entry::Submenu {
                    title: label.to_string(),
                    enabled: *enabled,
                    items: entries(items),
                    image: icon.clone(),
                },
                MenuItem::Header { label, .. } => Entry::Header {
                    title: label.to_string(),
                },
                MenuItem::Separator => Entry::Separator,
                MenuItem::Palette { items } => Entry::Palette {
                    swatches: items
                        .iter()
                        .filter_map(|item| match item {
                            MenuItem::Action {
                                id,
                                label,
                                enabled,
                                icon: Some(MenuIcon::Swatch(fill)),
                                ..
                            } => Some(Swatch {
                                id: id.clone(),
                                title: label.to_string(),
                                fill: *fill,
                                enabled: *enabled,
                            }),
                            _ => None,
                        })
                        .collect(),
                },
                MenuItem::Search { .. } => return None,
            })
        })
        .collect()
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKMenuTarget"]
    #[ivars = Option<u64>]
    pub(super) struct Target;

    // SAFETY: Target is an NSObject subclass.
    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(fire:))]
        fn fire(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(undo:))]
        fn undo(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(redo:))]
        fn redo(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(cut:))]
        fn cut(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(copy:))]
        fn copy(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(paste:))]
        fn paste(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        #[unsafe(method(selectAll:))]
        fn select_all(&self, item: &NSMenuItem) {
            fire_item(item, *self.ivars());
        }

        // A dot of a palette row: the button's identifier is the kit's id, and the click closes the menu, as an item's does.
        #[unsafe(method(firePalette:))]
        fn fire_palette(&self, button: &NSButton) {
            // SAFETY: the open menu holds the item that holds the button, all alive while its action runs.
            if let Some(menu) = button.enclosingMenuItem().and_then(|item| unsafe { item.menu() }) {
                menu.cancelTracking();
            }
            if let Some(id) = button.identifier() {
                fire(&id.to_string(), *self.ivars());
            }
        }

        #[unsafe(method(activate:))]
        fn activate(&self, _: &AnyObject) {
            fire(STATUS_ITEM_ACTIVATE, *self.ivars());
        }

        // The tag holds the kit's enabled state; a focused text field enables the Edit items it serves.
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            validates(item, *self.ivars())
        }
    }
);

pub(super) fn validates(item: &NSMenuItem, owner: Option<u64>) -> bool {
    item.tag() != 0 || represented(item).is_some_and(|id| field_serves(&id, owner))
}

pub(super) fn fire_item(item: &NSMenuItem, owner: Option<u64>) {
    if let Some(id) = represented(item) {
        fire(&id, owner);
    }
}

impl Target {
    pub(super) fn new(mtm: MainThreadMarker, owner: Option<u64>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(owner);
        // SAFETY: NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

struct Installed {
    mtm: MainThreadMarker,
    main: Retained<NSMenu>,
    target: Retained<Target>,
    handles: HashMap<u64, MenuHandle>,
    shown: Option<Shown>,
    name: String,
}

// What the menu bar shows: the menus after the app's own, and the app's own items.
struct Shown {
    owner: u64,
    revision: u32,
    menus: Vec<Entry>,
    app: Vec<Entry>,
}

thread_local! {
    static MENU: RefCell<Option<Installed>> = const { RefCell::new(None) };
}

fn text(value: &str) -> Retained<NSString> {
    NSString::from_str(value)
}

// AppKit's Services and Hide items go before Quit, or last when the app has no Quit, as SwiftUI places them.
fn app_menu_items(own: Option<&Menu>) -> Vec<MenuItem> {
    let mut items = own.map_or_else(
        || vec![ABOUT.item(true), MenuItem::Separator, QUIT.item(true)],
        |menu| menu.items.clone(),
    );
    let quit = items
        .iter()
        .position(|item| matches!(item, MenuItem::Action { id, .. } if id == QUIT.id))
        .unwrap_or(items.len());
    items.splice(
        quit..quit,
        [
            MenuItem::Separator,
            MenuItem::submenu(crate::i18n::text!("services"), Vec::new()).with_id(SERVICES),
            MenuItem::Separator,
            MenuItem::action(HIDE, ""),
            MenuItem::action(HIDE_OTHERS, crate::i18n::text!("hide-others")),
            MenuItem::action(SHOW_ALL, crate::i18n::text!("show-all")),
            MenuItem::Separator,
        ],
    );
    normalize_separators(&mut items);
    items
}

fn is_app_menu(menu: &Menu) -> bool {
    holds(menu, ABOUT.id) || holds(menu, QUIT.id)
}

// The menu bar names the app after its bundle, as AppKit does, and falls back to the app id.
fn bundle_name() -> Option<String> {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("CFBundleName"))
        .and_then(|name| name.downcast::<NSString>().ok())
        .map(|name| name.to_string())
}

pub(super) fn install(mtm: MainThreadMarker, app: &NSApplication, name: &str) {
    let main = NSMenu::new(mtm);
    main.setAutoenablesItems(false);
    let target = Target::new(mtm, None);
    let item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    item.setSubmenu(Some(&app_menu));
    main.addItem(&item);
    app.setMainMenu(Some(&main));
    let installed = Installed {
        mtm,
        main,
        target,
        handles: HashMap::new(),
        shown: None,
        name: bundle_name().unwrap_or_else(|| name.to_owned()),
    };
    apply(
        &installed,
        &app_menu,
        0,
        &entries(&app_menu_items(None)),
        &[],
    );
    MENU.with(|slot| *slot.borrow_mut() = Some(installed));
}

fn modifier_mask(key: &KeyEquivalent) -> NSEventModifierFlags {
    let mut mask = NSEventModifierFlags::empty();
    mask.set(NSEventModifierFlags::Command, key.command);
    mask.set(NSEventModifierFlags::Option, key.option);
    mask.set(NSEventModifierFlags::Control, key.control);
    mask.set(NSEventModifierFlags::Shift, key.shift);
    mask
}

fn configure(installed: &Installed, item: &NSMenuItem, entry: &Entry, shown: Option<&Entry>) {
    let (title, enabled, id, key, state, image) = match entry {
        Entry::Action {
            id,
            title,
            key,
            enabled,
            state,
            image,
            ..
        } => (
            title,
            *enabled,
            Some(id),
            key.as_ref(),
            *state,
            image.as_ref(),
        ),
        Entry::Submenu {
            title,
            enabled,
            image,
            ..
        } => (title, *enabled, None, None, State::Off, image.as_ref()),
        Entry::Header { title } => (title, false, None, None, State::Off, None),
        Entry::Services { title } => (title, true, None, None, State::Off, None),
        Entry::Palette { swatches } => {
            item.setView(Some(&palette_view(installed, swatches)));
            return;
        }
        Entry::Separator => return,
    };
    item.setTitle(&text(title));
    let image = image.and_then(menu_image);
    item.setImage(image.as_deref());
    // macOS 27 hides an image set in code unless it is Visible (1); Automatic (0) leaves AppKit's own by action.
    if item.respondsToSelector(sel!(setPreferredImageVisibility:)) {
        let visibility: isize = image.is_some().into();
        // SAFETY: the item answers the selector, which takes an NSInteger (NSMenuItem.h, macOS 27).
        let _: () = unsafe { msg_send![item, setPreferredImageVisibility: visibility] };
    }
    item.setEnabled(enabled);
    item.setTag(enabled.into());
    item.setState(match state {
        State::Off => NSControlStateValueOff,
        State::On => NSControlStateValueOn,
        State::Mixed => NSControlStateValueMixed,
    });
    item.setKeyEquivalent(&text(key.map_or("", |key| key.key.as_str())));
    item.setKeyEquivalentModifierMask(key.map_or(NSEventModifierFlags::empty(), modifier_mask));
    item.setAlternate(matches!(
        entry,
        Entry::Action {
            alternate: true,
            ..
        }
    ));
    let represented = id.map(|id| text(id));
    // A submenu row takes the target too: autoenabling greys out a row with no action, and the tag holds the kit's state.
    let (action, target) = match id.is_some() || matches!(entry, Entry::Submenu { .. }) {
        true => (
            Some(id.and_then(|id| edit_action(id)).unwrap_or(sel!(fire:))),
            Some(&*installed.target as &AnyObject),
        ),
        false => (None, None),
    };
    // AppKit fills the Edit menu only when its `copy:` goes to the first responder: https://bugzilla.mozilla.org/show_bug.cgi?id=1478347#c62
    let to_responders = installed.target.ivars().is_none() && id.is_some_and(|id| id == COPY.id);
    let target = target.filter(|_| !to_responders);
    // SAFETY: `fire:` and the Edit actions are `Target`'s, the app delegate answers `copy:`, `Target` lives in `Installed` as long as the menu, and the represented object is an NSString.
    unsafe {
        item.setRepresentedObject(represented.as_deref().map(|id| -> &AnyObject { id }));
        item.setAction(action);
        item.setTarget(target);
    }
    if let Some((action, key, mask)) = id.and_then(|id| native(id, enabled)) {
        // SAFETY: NSWindow and NSApplication answer these selectors through the responder chain.
        unsafe {
            item.setAction(Some(action));
            item.setTarget(None);
        }
        item.setKeyEquivalent(&text(key));
        item.setKeyEquivalentModifierMask(mask);
        if let Some(title) = id.and_then(|id| named(id, &installed.name)) {
            item.setTitle(&text(&title));
        }
    }
    if let Entry::Services { title } = entry {
        let services = item.submenu().unwrap_or_else(|| {
            let services = NSMenu::initWithTitle(NSMenu::alloc(installed.mtm), &text(title));
            item.setSubmenu(Some(&services));
            services
        });
        NSApplication::sharedApplication(installed.mtm).setServicesMenu(Some(&services));
    }
    if let Entry::Submenu { title, items, .. } = entry {
        let submenu = item.submenu().unwrap_or_else(|| {
            let submenu = NSMenu::initWithTitle(NSMenu::alloc(installed.mtm), &text(title));
            submenu.setAutoenablesItems(true);
            item.setSubmenu(Some(&submenu));
            submenu
        });
        submenu.setTitle(&text(title));
        let shown = match shown {
            Some(Entry::Submenu { items, .. }) => items.as_slice(),
            _ => &[],
        };
        apply(installed, &submenu, 0, items, shown);
    }
}

const PALETTE_FOOT: f64 = 1.0;

// Finder's row of tag dots: a button per color in the menu's square cells, as the kit's own menus lay the row out.
fn palette_view(installed: &Installed, swatches: &[Swatch]) -> Retained<NSView> {
    let menu = crate::theme::resolved().menu;
    let (cell, inset) = (f64::from(menu.item_height), f64::from(menu.item_padding_x));
    // Finder's row is a point taller than an item, below its dots (separator to separator: 60 against 59).
    let size = NSSize::new(
        (inset * 2.0 + cell * swatches.len() as f64)
            .max(f64::from(ctdesign::MENU_POPOVER.palette_width)),
        cell + PALETTE_FOOT,
    );
    let view = NSView::initWithFrame(
        NSView::alloc(installed.mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), size),
    );
    for (index, swatch) in swatches.iter().enumerate() {
        let frame = NSRect::new(
            NSPoint::new(inset + cell * index as f64, PALETTE_FOOT),
            NSSize::new(cell, cell),
        );
        let button = NSButton::initWithFrame(NSButton::alloc(installed.mtm), frame);
        button.setBordered(false);
        button.setRefusesFirstResponder(true);
        button.setImagePosition(NSCellImagePosition::ImageOnly);
        button.setImage(swatch_image(swatch.fill, menu.icon_size).as_deref());
        button.setEnabled(swatch.enabled);
        button.setToolTip(Some(&text(&swatch.title)));
        button.setIdentifier(Some(&text(&swatch.id)));
        // SAFETY: `firePalette:` is `Target`'s action, and `Target` lives in `Installed` as long as the menu.
        unsafe {
            button.setTarget(Some(&installed.target));
            button.setAction(Some(sel!(firePalette:)));
        }
        view.addSubview(&button);
    }
    view
}

// A dot `side` points across, drawn at twice its size for a Retina screen.
fn swatch_image(fill: Rgba, side: f32) -> Option<Retained<NSImage>> {
    let [red, green, blue, _] = fill.to_rgba8();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="8" fill="#{red:02x}{green:02x}{blue:02x}"/></svg>"##
    );
    let png = crate::symbol::fit_png(svg.as_bytes(), (side * 2.0).round() as u32)?;
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png))?;
    image.setSize(NSSize::new(f64::from(side), f64::from(side)));
    Some(image)
}

fn named(id: &str, app: &str) -> Option<String> {
    Some(match id {
        _ if id == HELP.id => crate::i18n::text!("help-app", app = app),
        _ if id == ABOUT.id => crate::i18n::text!("about-app", app = app),
        _ if id == QUIT.id => crate::i18n::text!("quit-app", app = app),
        HIDE => crate::i18n::text!("hide-app", app = app),
        _ => return None,
    })
}

fn edit_action(id: &str) -> Option<objc2::runtime::Sel> {
    Some(match id {
        _ if id == UNDO.id => sel!(undo:),
        _ if id == REDO.id => sel!(redo:),
        _ if id == CUT.id => sel!(cut:),
        _ if id == COPY.id => sel!(copy:),
        _ if id == PASTE.id => sel!(paste:),
        _ if id == SELECT_ALL.id => sel!(selectAll:),
        _ => return None,
    })
}

// AppKit serves these as a Swift app's: it validates them, adds its alternates and tiling items next to them, and retitles full screen.
fn native(
    id: &str,
    enabled: bool,
) -> Option<(objc2::runtime::Sel, &'static str, NSEventModifierFlags)> {
    let (command, none) = (NSEventModifierFlags::Command, NSEventModifierFlags::empty());
    let (control, shift) = (NSEventModifierFlags::Control, NSEventModifierFlags::Shift);
    match id {
        // macOS 27 shows full screen on Globe-F (🌐F), as Finder's menu does.
        _ if id == TOGGLE_FULL_SCREEN.id => {
            Some((sel!(toggleFullScreen:), "f", NSEventModifierFlags::Function))
        }
        // With tabs AppKit adds Close Tab (⌘W) and Close Other Tabs, and moves Close Window to ⇧⌘W, as in Finder.
        _ if id == CLOSE_WINDOW.id => Some((sel!(performClose:), "w", command)),
        _ if id == MINIMIZE.id => Some((sel!(performMiniaturize:), "m", command)),
        _ if id == ZOOM.id => Some((sel!(performZoom:), "", none)),
        _ if id == BRING_ALL_TO_FRONT.id => Some((sel!(arrangeInFront:), "", none)),
        _ if id == TOGGLE_TAB_BAR.id => Some((sel!(toggleTabBar:), "t", command | shift)),
        _ if id == SHOW_ALL_TABS.id => Some((sel!(toggleTabOverview:), "\\", command | shift)),
        _ if id == SHOW_PREVIOUS_TAB.id => Some((sel!(selectPreviousTab:), "\t", control | shift)),
        _ if id == SHOW_NEXT_TAB.id => Some((sel!(selectNextTab:), "\t", control)),
        _ if id == MOVE_TAB_TO_NEW_WINDOW.id => Some((sel!(moveTabToNewWindow:), "", none)),
        _ if id == MERGE_ALL_WINDOWS.id => Some((sel!(mergeAllWindows:), "", none)),
        _ if id == HELP.id && !enabled => Some((sel!(showHelp:), "?", command)),
        _ if id == ABOUT.id => Some((sel!(orderFrontStandardAboutPanel:), "", none)),
        _ if id == QUIT.id => Some((sel!(terminate:), "q", command)),
        HIDE => Some((sel!(hide:), "h", command)),
        HIDE_OTHERS => Some((
            sel!(hideOtherApplications:),
            "h",
            command | NSEventModifierFlags::Option,
        )),
        SHOW_ALL => Some((sel!(unhideAllApplications:), "", none)),
        _ => None,
    }
}

fn same_kind(item: &NSMenuItem, entry: &Entry) -> bool {
    match entry {
        Entry::Separator => item.isSeparatorItem(),
        Entry::Submenu { .. } | Entry::Services { .. } => item.hasSubmenu(),
        Entry::Palette { .. } => item.view().is_some(),
        Entry::Action { .. } | Entry::Header { .. } => {
            !item.isSeparatorItem() && !item.hasSubmenu() && item.view().is_none()
        }
    }
}

const KIT_ITEM: &str = "bk-item";

// AppKit appends Writing Tools, AutoFill, Dictation and Emoji & Symbols to the Edit menu, after the kit's items.
fn kit_items(menu: &NSMenu, skip: usize) -> usize {
    (skip..menu.numberOfItems() as usize)
        .take_while(|&index| {
            menu.itemAtIndex(index as isize)
                .and_then(|item| item.identifier())
                .is_some_and(|id| id.to_string() == KIT_ITEM)
        })
        .count()
}

// The entries the menu does not show yet, each with its place and what is there now.
fn stale<'a>(
    entries: &'a [Entry],
    shown: &'a [Entry],
) -> impl Iterator<Item = (usize, &'a Entry, Option<&'a Entry>)> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (index, entry, shown.get(index)))
        .filter(|(_, entry, before)| *before != Some(*entry))
}

// Items that keep their kind are updated in place, so a menu that is open does not lose its items. `shown` holds what the
// menu shows now, empty when it is not known.
fn apply(installed: &Installed, menu: &NSMenu, skip: usize, entries: &[Entry], shown: &[Entry]) {
    let count = skip + kit_items(menu, skip);
    let item = |index: usize| menu.itemAtIndex((skip + index) as isize);
    let in_place = count == skip + entries.len()
        && entries
            .iter()
            .enumerate()
            .all(|(index, entry)| item(index).is_some_and(|item| same_kind(&item, entry)));
    if !in_place {
        for _ in skip..count {
            menu.removeItemAtIndex(skip as isize);
        }
        for (index, entry) in entries.iter().enumerate() {
            let item = match entry {
                Entry::Separator => NSMenuItem::separatorItem(installed.mtm),
                _ => NSMenuItem::new(installed.mtm),
            };
            item.setIdentifier(Some(&text(KIT_ITEM)));
            menu.insertItem_atIndex(&item, (skip + index) as isize);
        }
    }
    for (index, entry, before) in stale(entries, if in_place { shown } else { &[] }) {
        if let Some(item) = item(index) {
            configure(installed, &item, entry, before);
        }
    }
}

fn show_in(installed: &mut Installed, owner: u64) {
    let Some(handle) = installed.handles.get(&owner) else {
        return;
    };
    let (menu, revision) = handle.snapshot();
    let shown = installed.shown.take();
    let (shown_menus, shown_app) = shown
        .as_ref()
        .map_or((&[][..], &[][..]), |shown| (&shown.menus, &shown.app));
    let app_entries = entries(&app_menu_items(
        menu.menus.iter().find(|menu| is_app_menu(menu)),
    ));
    let menus: Vec<&Menu> = menu
        .menus
        .iter()
        .filter(|menu| !is_app_menu(menu))
        .collect();
    let entries: Vec<Entry> = menus
        .iter()
        .map(|menu| Entry::Submenu {
            title: menu.title.to_string(),
            enabled: true,
            items: entries(&menu.items),
            image: None,
        })
        .collect();
    apply(installed, &installed.main, 1, &entries, shown_menus);
    let submenu = |index: usize| {
        installed
            .main
            .itemAtIndex(index as isize)
            .and_then(|item| item.submenu())
    };
    if let Some(app_menu) = submenu(0) {
        apply(installed, &app_menu, 0, &app_entries, shown_app);
    }
    // AppKit adds its tiling items to the menu it knows as Window, and the search field to Help.
    let app = NSApplication::sharedApplication(installed.mtm);
    let menu_with = |id: &str| {
        menus
            .iter()
            .position(|menu| holds(menu, id))
            .and_then(|index| submenu(index + 1))
    };
    app.setWindowsMenu(menu_with(MINIMIZE.id).as_deref());
    app.setHelpMenu(menu_with(HELP.id).as_deref());
    // AppKit fills the Edit menu at launch and when the menu bar is set; one made later needs the bar set again.
    if menu_with(COPY.id).is_some_and(|edit| kit_items(&edit, 0) == edit.numberOfItems() as usize) {
        app.setMainMenu(None);
        app.setMainMenu(Some(&installed.main));
    }
    installed.shown = Some(Shown {
        owner,
        revision,
        menus: entries,
        app: app_entries,
    });
}

pub(super) fn status_menu(
    mtm: MainThreadMarker,
    target: &Retained<Target>,
    items: &[MenuItem],
) -> Retained<NSMenu> {
    let main = NSMenu::new(mtm);
    main.setAutoenablesItems(false);
    let installed = Installed {
        mtm,
        main: main.clone(),
        target: target.clone(),
        handles: HashMap::new(),
        shown: None,
        name: String::new(),
    };
    apply(&installed, &main, 0, &entries(items), &[]);
    main
}

/// Keeps `window`'s menu; it takes the menu bar now if `shown`, or once the window becomes key.
pub(super) fn register(window: u64, handle: MenuHandle, shown: bool) {
    MENU.with(|slot| {
        if let Some(installed) = slot.borrow_mut().as_mut() {
            installed.handles.insert(window, handle);
            if shown {
                show_in(installed, window);
            }
        }
    });
}

pub(super) fn show(window: u64) {
    MENU.with(|slot| {
        if let Some(installed) = slot.borrow_mut().as_mut()
            && installed.shown.as_ref().map(|shown| shown.owner) != Some(window)
        {
            show_in(installed, window);
        }
    });
}

pub(super) fn forget(window: u64) {
    MENU.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(installed) = slot.as_mut() else {
            return;
        };
        installed.handles.remove(&window);
        if installed.shown.as_ref().map(|shown| shown.owner) == Some(window) {
            match installed.handles.keys().min().copied() {
                Some(next) => show_in(installed, next),
                None if crate::platform::macos::stays_open() => {
                    keep_only(&installed.main, NEW_WINDOW.id);
                    installed.shown = None;
                }
                None => {
                    apply(installed, &installed.main, 1, &[], &[]);
                    installed.shown = None;
                }
            }
        }
    });
}

// With no window, the kit's items have no one to act for but New Window, which opens one; AppKit's keep working.
fn keep_only(menu: &NSMenu, id: &str) {
    for item in (0..menu.numberOfItems()).filter_map(|index| menu.itemAtIndex(index)) {
        if let Some(submenu) = item.submenu() {
            keep_only(&submenu, id);
        } else if (item.target().is_some() || item.action() == Some(sel!(copy:)))
            && represented(&item).is_some_and(|own| own != id)
        {
            item.setTag(0);
            item.setEnabled(false);
        }
    }
}

fn represented(item: &NSMenuItem) -> Option<String> {
    item.representedObject()
        .and_then(|object| object.downcast::<NSString>().ok())
        .map(|id| id.to_string())
}

impl MenuHandle {
    fn revision(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .revision
    }
}

pub(super) fn sync() {
    MENU.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(installed) = slot.as_mut() else {
            return;
        };
        let Some(&Shown {
            owner, revision, ..
        }) = installed.shown.as_ref()
        else {
            return;
        };
        if installed
            .handles
            .get(&owner)
            .is_some_and(|handle| handle.revision() != revision)
        {
            show_in(installed, owner);
        }
    });
}

fn holds(menu: &Menu, id: &str) -> bool {
    menu.items
        .iter()
        .any(|item| matches!(item, MenuItem::Action { id: own, .. } if own == id))
}

fn shown_owner(owner: Option<u64>) -> Option<u64> {
    owner.or_else(|| {
        MENU.with(|slot| {
            slot.borrow()
                .as_ref()?
                .shown
                .as_ref()
                .map(|shown| shown.owner)
        })
    })
}

fn field_serves(id: &str, owner: Option<u64>) -> bool {
    field_edit_key(id).is_some()
        && shown_owner(owner).is_some_and(|owner| {
            with_runtime(|runtime| {
                runtime
                    .window(owner)
                    .is_some_and(|window| window.app.text_field_focused())
            })
            .unwrap_or(false)
        })
}

pub(super) fn fire(id: &str, owner: Option<u64>) {
    let Some(owner) = shown_owner(owner) else {
        if id == NEW_WINDOW.id {
            crate::platform::macos::reopen();
        }
        return;
    };
    let actions = with_runtime(|runtime| {
        let window = runtime.window(owner)?;
        (!window.app.edit_focused_field(id)).then(|| window.app.menu_actions.clone())
    })
    .flatten();
    if let Some(actions) = actions {
        actions.dispatch(id);
    }
    with_runtime(|runtime| {
        runtime.poll_all();
        runtime.install_timers();
        runtime.redraw_all();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_in_a_menu_is_written_to_appkit() {
        let bar = |undo: &'static str, paste: bool| {
            entries(&[
                MenuItem::submenu(
                    "Edit",
                    vec![
                        MenuItem::action("undo", undo),
                        MenuItem::action("paste", "Paste").with_enabled(paste),
                    ],
                ),
                MenuItem::submenu("View", vec![MenuItem::action("zoom", "Zoom")]),
            ])
        };
        let places = |new: &[Entry], old: &[Entry]| {
            stale(new, old).map(|(index, ..)| index).collect::<Vec<_>>()
        };
        let (before, after) = (bar("Undo", false), bar("Undo", true));
        assert!(places(&before, &bar("Undo", false)).is_empty());
        assert_eq!(places(&after, &before), [0]);
        assert_eq!(places(&after, &[]), [0, 1]);
        let (Entry::Submenu { items: new, .. }, Entry::Submenu { items: old, .. }) =
            (&after[0], &before[0])
        else {
            panic!("Edit is a submenu");
        };
        assert_eq!(places(new, old), [1]);
    }

    #[test]
    fn a_palette_becomes_a_row_of_swatches_and_drops_an_item_without_one() {
        let red = Rgba::rgb8(255, 0, 0);
        let items = [MenuItem::palette(vec![
            MenuItem::action("tag-dot:0", "Rojo").with_icon(MenuIcon::Swatch(red)),
            MenuItem::action("plain", "Plain"),
        ])];
        let swatch = Swatch {
            id: "tag-dot:0".into(),
            title: "Rojo".into(),
            fill: red,
            enabled: true,
        };
        assert_eq!(
            entries(&items),
            [Entry::Palette {
                swatches: vec![swatch]
            }]
        );
    }
}
