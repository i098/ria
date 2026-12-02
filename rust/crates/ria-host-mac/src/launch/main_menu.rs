// Ported from ardia packages/shell/ios/MainMenu.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports CommandItem.swift, StandardItem.swift and the `commandDispatch:` and `forwardEdit` paths of
// MenuTarget.swift.

//! The native main menu (issue #531): `ria_ui::commands::main_menu` as `NSMenu` items.
//!
//! Changes from Ardia:
//! - The tree comes from `ria-ui`; this module only turns it into AppKit items.
//! - A command row, Quit and Close Window call [`MenuTarget`], which sends the item id to the runner that the strip
//!   layer gives (`StripLayer::menu_command`). Ardia's `MenuTarget` runs `commands.ts` through the bridge.
//! - Every other standard row sends its own selector to the first responder, as Ardia's `StandardItem` and
//!   `forwardEdit` do. A Rune surface view handles its edit keys in `keyDown:`, so while it is the first responder
//!   such a row sends it the key press (Ardia's fields are `NSTextView`s that take the selectors).

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOn, NSEventModifierFlags as Mods, NSEventType, NSMenu,
    NSMenuItem, NSResponder, NSUserInterfaceItemIdentification,
};
use objc2_foundation::{NSObject, NSString};
use ria_ui::commands::key_notation::{Modifier, Shortcut};
use ria_ui::commands::main_menu::{Kind, MenuItem, main_menu};
use ria_ui::commands::menu_state::menu_state;
use ria_ui::commands::source::{CommandSource, Fixture};

/// The identifier prefixes of `CommandItem` and `StandardItem`, which `ardia_reserved_keys` also reads.
const COMMAND: &str = "ardia.command.";
const SHORTCUT: &str = "ardia.shortcut.";

/// The standard rows that the browser runs itself (`MenuTarget.quit`, `MenuTarget.closeWindow`).
const OWN_STANDARD: [&str; 2] = ["std:quit:", "std:closeWindow:"];

type Run = Box<dyn Fn(&str)>;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RiaMenuTarget"]
    #[ivars = Run]
    pub struct MenuTarget;

    impl MenuTarget {
        /// `MenuTarget.performCommand` (`MenuTarget.swift:19-22`): run the item id of the row.
        #[unsafe(method(commandDispatch:))]
        fn command_dispatch(&self, sender: &NSMenuItem) {
            if let Some(id) = item_id(sender) {
                (self.ivars())(&id);
            }
        }

        /// `MenuTarget.forwardEdit`: send the row's AppKit selector to the first responder. A Rune surface takes
        /// the key press itself, as it did with no menu.
        #[unsafe(method(forwardStandard:))]
        fn forward_standard(&self, sender: &NSMenuItem) {
            let app = NSApplication::sharedApplication(self.mtm());
            let key = app
                .currentEvent()
                .filter(|event| event.r#type() == NSEventType::KeyDown);
            if let (Some(event), Some(surface)) = (&key, surface_responder(&app)) {
                return surface.keyDown(event);
            }
            if let Some(selector) = standard_selector(sender) {
                // SAFETY: a registered selector sent with a menu item sender, as AppKit sends menu actions.
                unsafe { app.sendAction_to_from(selector, None, Some(sender)) };
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> Bool {
            if item.action() != Some(sel!(forwardStandard:)) {
                return Bool::new(item.tag() == 0);
            }
            let app = NSApplication::sharedApplication(self.mtm());
            let taken = standard_selector(item).is_some_and(|selector| {
                // SAFETY: a registered selector and a menu item sender.
                unsafe { app.targetForAction_to_from(selector, None, Some(item)) }.is_some()
            });
            Bool::new(taken || surface_responder(&app).is_some())
        }
    }
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker, run: Run) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(run);
        // SAFETY: NSObject's init takes no arguments.
        unsafe { msg_send![super(this), init] }
    }
}

/// The first responder when it is a Rune surface view, in the window of the key press, else the key window: a
/// background window gets keys without being key.
fn surface_responder(app: &NSApplication) -> Option<Retained<NSResponder>> {
    let window = app
        .currentEvent()
        .and_then(|event| event.window(app.mtm()))
        .or_else(|| app.keyWindow())
        .or_else(|| app.mainWindow())?;
    let responder = window.firstResponder()?;
    let surface = AnyClass::get(c"RiaSurfaceView")?;
    responder.isKindOfClass(surface).then_some(responder)
}

/// The item id of a row, from its `ardia.command.` or `ardia.shortcut.` identifier.
fn item_id(item: &NSMenuItem) -> Option<String> {
    let identifier = item.identifier()?.to_string();
    identifier
        .strip_prefix(COMMAND)
        .or_else(|| identifier.strip_prefix(SHORTCUT))
        .map(str::to_owned)
}

/// The AppKit selector of a standard row: `std:selectAll:` sends `selectAll:`.
fn standard_selector(item: &NSMenuItem) -> Option<Sel> {
    let id = item_id(item)?;
    let name = std::ffi::CString::new(id.strip_prefix("std:")?).ok()?;
    Some(Sel::register(&name))
}

/// `MainMenu.keyEquivalent` (`MainMenu.swift:328-333`): a shifted letter is its capital, without Shift.
fn key_equivalent(key: &Shortcut) -> (String, Mods) {
    let mut mods = Mods::empty();
    for modifier in &key.modifiers {
        mods |= match modifier {
            Modifier::Control => Mods::Control,
            Modifier::Option => Mods::Option,
            Modifier::Shift => Mods::Shift,
            Modifier::Command => Mods::Command,
            Modifier::Function => Mods::Function,
        };
    }
    let letter = key.key.len() == 1 && key.key.as_bytes()[0].is_ascii_lowercase();
    if letter && mods.contains(Mods::Shift) {
        return (key.key.to_uppercase(), mods & !Mods::Shift);
    }
    (key.key.clone(), mods)
}

/// The action of a row that runs something, whether [`MenuTarget`] is its target, and its identifier.
fn action(kind: &Kind, id: &str) -> (Sel, bool, String) {
    match kind {
        Kind::Standard("app:about") => (
            sel!(orderFrontStandardAboutPanel:),
            false,
            format!("{SHORTCUT}{id}"),
        ),
        Kind::Standard(std) if std.starts_with("std:") && !OWN_STANDARD.contains(std) => {
            (sel!(forwardStandard:), true, format!("{SHORTCUT}{id}"))
        }
        Kind::Standard(_) => (sel!(commandDispatch:), true, format!("{SHORTCUT}{id}")),
        _ => (sel!(commandDispatch:), true, format!("{COMMAND}{id}")),
    }
}

fn item(mtm: MainThreadMarker, row: &MenuItem, target: &MenuTarget) -> Retained<NSMenuItem> {
    if row.kind == Kind::Separator {
        return NSMenuItem::separatorItem(mtm);
    }
    let title = NSString::from_str(&row.title);
    let (key, mods) = match &row.key {
        Some(key) => key_equivalent(key),
        None => (String::new(), Mods::empty()),
    };
    let runs = row.id().map(|id| action(&row.kind, &id));
    // SAFETY: a new item on the main thread with a registered selector or none.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &title,
            runs.as_ref().map(|(selector, _, _)| *selector),
            &NSString::from_str(&key),
        )
    };
    item.setKeyEquivalentModifierMask(mods);
    if let Some((_, own, identifier)) = &runs {
        if *own {
            let target: &AnyObject = target;
            // SAFETY: the target outlives the menu: `install` returns it to its owner.
            unsafe { item.setTarget(Some(target)) };
        }
        item.setIdentifier(Some(&NSString::from_str(identifier)));
    }
    // `validateMenuItem:` reads the tag: autoenabling ignores `setEnabled`.
    item.setTag(isize::from(!row.enabled));
    item.setHidden(row.hidden);
    item.setAlternate(row.alternate);
    if row.checked {
        item.setState(NSControlStateValueOn);
    }
    if let Kind::Submenu(children) = &row.kind {
        item.setSubmenu(Some(&submenu(mtm, &row.title, children, target)));
    }
    item
}

fn submenu(
    mtm: MainThreadMarker,
    title: &str,
    rows: &[MenuItem],
    target: &MenuTarget,
) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
    // A row that sends to the first responder is enabled only while a responder takes its selector.
    menu.setAutoenablesItems(true);
    for row in rows {
        menu.addItem(&item(mtm, row, target));
    }
    menu
}

/// `MainMenu.build` (`MainMenu.swift:36`): install the main menu as the app's menu. Each command row sends its item
/// id to `run`. The caller keeps the returned target while the menu is installed.
pub fn install(mtm: MainThreadMarker, run: Run) -> Retained<MenuTarget> {
    // shortcut: the menu reads the placeholder command fixture, upgrade when a store fills `CommandSource` (#490).
    let menus = main_menu(&menu_state(&Fixture::default().snapshot(), None), "Ria");
    let target = MenuTarget::new(mtm, run);
    let main = NSMenu::new(mtm);
    for menu in &menus {
        let root = NSMenuItem::new(mtm);
        root.setTitle(&NSString::from_str(&menu.title));
        root.setHidden(menu.hidden);
        root.setSubmenu(Some(&submenu(mtm, &menu.title, &menu.items, &target)));
        main.addItem(&root);
    }
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&main));
    target
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_ui::commands::key_notation::parse_shortcut;

    #[test]
    fn a_shifted_letter_becomes_its_capital() {
        assert_eq!(
            key_equivalent(&parse_shortcut("⇧⌘T")),
            ("T".to_owned(), Mods::Command)
        );
        assert_eq!(
            key_equivalent(&parse_shortcut("⌘L")),
            ("l".to_owned(), Mods::Command)
        );
    }
}
