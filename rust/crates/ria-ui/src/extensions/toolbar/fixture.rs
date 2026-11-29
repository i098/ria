// Ported from ardia apps/browser/src/state/extensions/toolbarOrder.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the toolbar extension controls: the windows and their profiles, the installed
//! extensions with their pinned order, the action state of each tab and its readiness, the cast routes, the open
//! popup and the drag. It ports `toolbarOrder.ts` and the parts of `state/extensions/actions.ts`, `store.ts` and
//! `state/media/cast.ts` the controls call.
//!
//! Changes from Ardia:
//! - Every change and action result stays in this thread's fixture: nothing reaches a profile, a page or a cast
//!   sink. An action that opens another surface (the Web Store, settings, the pin dialog, options) writes a line to
//!   [`Fixture::log`] instead.
//! - An action icon is a key the fixture draws as a coloured disc ([`icon_pixels`]), not an image URL.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{Color, Pixels};

use super::anchors::Anchor;

/// An installed extension, as the toolbar reads it (`platform/extensions` `InstalledExtension`).
#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Shown in a private window.
    pub incognito: bool,
    pub pinned: bool,
    pub pinned_index: Option<u32>,
    pub action_title: String,
    pub action_icon: Option<String>,
    pub icon: Option<String>,
    /// The default popup of the action; empty when the action has none.
    pub popup: String,
    pub options_url: bool,
    pub side_panel: bool,
    pub may_modify: bool,
}

/// The state an extension's action gives one tab (`store.ts` `ActionState`).
#[derive(Clone, Debug, PartialEq)]
pub struct ActionState {
    pub title: String,
    pub icon: Option<String>,
    pub enabled: bool,
    pub badge_text: String,
    pub badge_color: Option<Color>,
    pub badge_text_color: Option<Color>,
    pub popup: String,
}

/// A window: its shown tab, its extension profile and whether it is private.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: String,
    pub tab: String,
    pub profile: String,
    pub private: bool,
}

/// A cast session of a window (`state/media/cast.ts` `CastRoute`).
#[derive(Clone, Debug, PartialEq)]
pub struct CastRoute {
    pub id: String,
    pub sink: String,
    pub description: Option<String>,
}

/// The open action popup (`useExtensions().popup`).
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub window: String,
    pub extension: String,
    pub url: String,
    pub anchor: Anchor,
}

/// `ToolbarDrag` (`toolbarOrder.ts:3`): the dragged extension, its slot and the pointer travel.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarDrag {
    pub id: String,
    pub from: usize,
    pub dx: f32,
}

/// The whole placeholder state.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub windows: Vec<Window>,
    /// The installed extensions of each profile.
    pub lists: HashMap<String, Vec<Extension>>,
    /// The tabs whose page is ready (`usePages().ready`).
    pub ready: HashMap<String, bool>,
    /// The action state of each tab, by extension id.
    pub actions: HashMap<String, HashMap<String, ActionState>>,
    pub routes: HashMap<String, Vec<CastRoute>>,
    pub popup: Option<Popup>,
    /// The one drag, with its window (`useExtensions().toolbarDrag`).
    pub drag: Option<(String, ToolbarDrag)>,
    /// The window whose cast picker is open.
    pub cast_picker: Option<String>,
    /// Whether the page bar lets its overflow menu activate an extension (`mayActivate`).
    pub page_bar_may_activate: bool,
    /// What the actions did, newest last.
    pub log: Vec<String>,
}

const UNORDERED: u32 = u32::MAX;

fn extension(id: &str, name: &str, pinned_index: Option<u32>) -> Extension {
    Extension {
        id: id.into(),
        name: name.into(),
        enabled: true,
        incognito: false,
        pinned: pinned_index.is_some(),
        pinned_index,
        action_title: String::new(),
        action_icon: Some(format!("icon:{id}")),
        icon: None,
        popup: format!("popup.html#{id}"),
        options_url: true,
        side_panel: false,
        may_modify: true,
    }
}

fn state(title: &str) -> ActionState {
    ActionState {
        title: title.into(),
        icon: None,
        enabled: true,
        badge_text: String::new(),
        badge_color: None,
        badge_text_color: None,
        popup: String::new(),
    }
}

fn window(id: &str, profile: &str, private: bool) -> Window {
    Window {
        id: id.into(),
        tab: format!("{id}-tab"),
        profile: profile.into(),
        private,
    }
}

/// `toolbar_extensions_fixture()`: a default profile with six pinned and two unpinned extensions, a private window
/// that shows two of them and cannot reorder, a window that is casting, and an empty profile.
pub fn toolbar_extensions_fixture() -> Fixture {
    let mut lists = HashMap::new();
    let mut default = vec![
        extension("ublock", "uBlock Origin", Some(0)),
        extension("pass", "Bitwarden", Some(1)),
        extension("notes", "Notes Clipper", Some(2)),
        extension("dark", "Dark Reader", Some(3)),
        extension("grammar", "Grammar Check", Some(4)),
        extension("translate", "Translate", Some(5)),
        extension("tabs", "Tab Saver", None),
        extension("color", "Color Picker", None),
    ];
    default[0].incognito = true;
    default[1].incognito = true;
    default[1].side_panel = true;
    default[2].action_icon = None; // falls back to the puzzle piece
    default[3].action_title = "Dark Reader: on".into();
    default[5].may_modify = false;
    default[6].incognito = true;
    lists.insert("default".to_string(), default);
    lists.insert("empty".to_string(), Vec::new());

    let mut tab = HashMap::new();
    let mut blocked = state("uBlock Origin: 12 blocked");
    blocked.badge_text = "12".into();
    blocked.badge_color = Some(Color {
        r: 0.75,
        g: 0.1,
        b: 0.1,
        a: 1.0,
    });
    blocked.popup = "popup.html#ublock".into();
    tab.insert("ublock".to_string(), blocked);
    let mut locked = state("Bitwarden");
    locked.badge_text = "99999".into(); // shows its first four characters
    locked.badge_color = Some(Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }); // black falls back to grey
    locked.popup = "popup.html#pass".into();
    tab.insert("pass".to_string(), locked);
    let mut off = state("Grammar Check: not on this page");
    off.enabled = false;
    tab.insert("grammar".to_string(), off);

    let mut actions = HashMap::new();
    let mut ready = HashMap::new();
    for id in ["wide", "narrow", "private", "page"] {
        actions.insert(format!("{id}-tab"), tab.clone());
        ready.insert(format!("{id}-tab"), true);
    }
    let mut routes = HashMap::new();
    routes.insert(
        "wide".to_string(),
        vec![CastRoute {
            id: "cast-1".into(),
            sink: "Living Room TV".into(),
            description: Some("YouTube".into()),
        }],
    );
    Fixture {
        windows: vec![
            window("wide", "default", false),
            window("narrow", "default", false),
            window("private", "default", true),
            window("empty", "empty", false),
            window("page", "default", false),
        ],
        lists,
        ready,
        actions,
        routes,
        popup: None,
        drag: None,
        cast_picker: None,
        page_bar_may_activate: false,
        log: Vec::new(),
    }
}

thread_local! {
    static FIXTURE: RefCell<Fixture> = RefCell::new(toolbar_extensions_fixture());
    static ICONS: RefCell<HashMap<String, Pixels>> = RefCell::new(HashMap::new());
}

/// The fixture of this thread.
pub fn fixture() -> Fixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture of this thread.
pub fn update<T>(f: impl FnOnce(&mut Fixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

/// `toolbarOrder` (`toolbarOrder.ts:7`): the pinned extensions by their pinned index, unordered ones last.
pub fn toolbar_order(list: &[Extension]) -> Vec<Extension> {
    let mut pinned: Vec<Extension> = list.iter().filter(|x| x.pinned).cloned().collect();
    pinned.sort_by_key(|x| x.pinned_index.unwrap_or(UNORDERED));
    pinned
}

/// `movedToolbarOrder` (`toolbarOrder.ts:10-19`): the pinned index each shown extension takes when `id` moves to
/// slot `to`, or `None` when the move changes nothing.
pub fn moved_toolbar_order(
    shown: &[Extension],
    id: &str,
    to: usize,
) -> Option<HashMap<String, u32>> {
    let mut order: Vec<&str> = shown.iter().map(|x| x.id.as_str()).collect();
    let from = order.iter().position(|x| *x == id)?;
    let target = shown.get(to)?;
    if from == to || target.pinned_index.is_none() {
        return None;
    }
    order.remove(from);
    order.insert(to, id);
    let mut slots: Vec<u32> = shown
        .iter()
        .map(|x| x.pinned_index.unwrap_or(UNORDERED))
        .collect();
    slots.sort_unstable();
    Some(order.into_iter().map(String::from).zip(slots).collect())
}

/// `dropIndex` (`toolbarOrder.ts:21`): the slot a drag of `dx` from `from` lands in.
pub fn drop_index(from: usize, dx: f32, pitch: f32, count: usize) -> usize {
    let to = from as f32 + (dx / pitch).round();
    to.clamp(0.0, count.saturating_sub(1) as f32) as usize
}

/// `makeRoomShift` (`toolbarOrder.ts:23-29`): how far slot `index` moves aside for the drag.
pub fn make_room_shift(index: usize, drag: Option<&ToolbarDrag>, pitch: f32, count: usize) -> f32 {
    let Some(drag) = drag.filter(|d| d.from != index) else {
        return 0.0;
    };
    let to = drop_index(drag.from, drag.dx, pitch, count);
    if drag.from < index && index <= to {
        -pitch
    } else if to <= index && index < drag.from {
        pitch
    } else {
        0.0
    }
}

/// A placeholder icon for an icon key: a disc in a colour the key picks, 32 pixels for a 16-point icon.
pub fn icon_pixels(key: &str) -> Pixels {
    ICONS.with(|icons| {
        icons
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| {
                const SIDE: u32 = 32;
                let hue = key
                    .bytes()
                    .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)))
                    % 360;
                let c = rune::oklch(0.62, 0.15, hue as f32);
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                let half = SIDE as f32 / 2.0;
                let rgba = (0..SIDE * SIDE)
                    .flat_map(|i| {
                        let (x, y) = (
                            (i % SIDE) as f32 + 0.5 - half,
                            (i / SIDE) as f32 + 0.5 - half,
                        );
                        let cover = (half - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
                        [byte(c.r), byte(c.g), byte(c.b), byte(cover)]
                    })
                    .collect();
                let pixels = Pixels::new();
                pixels.set(SIDE, SIDE, rgba);
                pixels
            })
            .clone()
    })
}

impl Fixture {
    pub fn window(&self, id: &str) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    /// `windowExtensions` (`store.ts:81-88`): the enabled extensions of the window's profile, only the ones allowed
    /// in private windows when it is private.
    pub fn window_extensions(&self, id: &str) -> Vec<Extension> {
        let Some(w) = self.window(id) else {
            return Vec::new();
        };
        self.lists
            .get(&w.profile)
            .map(|list| {
                list.iter()
                    .filter(|x| x.enabled && (!w.private || x.incognito))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `useToolbarReorderable` (`store.ts:90`): a private window keeps its order.
    pub fn reorderable(&self, id: &str) -> bool {
        self.window(id).is_some_and(|w| !w.private)
    }

    pub fn is_ready(&self, tab: &str) -> bool {
        self.ready.get(tab).copied().unwrap_or(false)
    }

    /// The action state of the tab while its page is ready (`ToolbarExtensions.tsx:204`).
    pub fn fetched(&self, tab: &str, extension: &str) -> Option<Option<ActionState>> {
        self.is_ready(tab).then(|| {
            self.actions
                .get(tab)
                .and_then(|a| a.get(extension))
                .cloned()
        })
    }

    pub fn routes(&self, window: &str) -> &[CastRoute] {
        self.routes.get(window).map_or(&[], Vec::as_slice)
    }

    /// `useToolbarDrag` (`store.ts:92`).
    pub fn drag(&self, window: &str) -> Option<&ToolbarDrag> {
        self.drag
            .as_ref()
            .filter(|(w, _)| w == window)
            .map(|(_, d)| d)
    }

    pub fn popup_open(&self, window: &str, extension: &str) -> bool {
        self.popup
            .as_ref()
            .is_some_and(|p| p.window == window && p.extension == extension)
    }

    fn note(&mut self, line: String) {
        self.log.push(line);
    }

    /// `setToolbarDrag` (`actions.ts:93`).
    pub fn set_drag(&mut self, window: &str, drag: ToolbarDrag) {
        self.drag = Some((window.to_string(), drag));
    }

    /// `endToolbarDrag` (`actions.ts:95-97`): ends the drag of this window only.
    pub fn end_drag(&mut self, window: &str) {
        if self.drag.as_ref().is_some_and(|(w, _)| w == window) {
            self.drag = None;
        }
    }

    /// `moveToolbarExtension` (`actions.ts:99-114`): gives the window's profile the new pinned order.
    pub fn move_extension(&mut self, window: &str, id: &str, to: usize, via: &str) {
        let Some(w) = self.window(window).filter(|w| !w.private).cloned() else {
            return;
        };
        let shown = toolbar_order(&self.window_extensions(window));
        let Some(slots) = moved_toolbar_order(&shown, id, to) else {
            return;
        };
        for x in self.lists.entry(w.profile).or_default() {
            if let Some(slot) = slots.get(&x.id) {
                x.pinned_index = Some(*slot);
            }
        }
        self.note(format!("Moved {id} to slot {to} by {via}"));
    }

    /// `activateExtension` (`actions.ts:177-198`): closes the extension's open popup, or opens its popup at
    /// `anchor`. False when the caller shows the extension menu instead: the extension is off or has no popup.
    pub fn activate(
        &mut self,
        window: &str,
        ext: &Extension,
        anchor: Anchor,
        state: Option<&ActionState>,
    ) -> bool {
        if self.popup_open(window, &ext.id) {
            self.popup = None;
            self.note(format!("Closed the popup of {}", ext.name));
            return true;
        }
        if !ext.enabled {
            return false;
        }
        let url = state.map_or(ext.popup.clone(), |s| s.popup.clone());
        if url.is_empty() {
            return false;
        }
        self.note(format!(
            "Opened the popup of {} at {:.0},{:.0}",
            ext.name, anchor.x, anchor.y
        ));
        self.popup = Some(Popup {
            window: window.into(),
            extension: ext.id.clone(),
            url,
            anchor,
        });
        true
    }

    fn patch(&mut self, window: &str, id: &str, f: impl FnOnce(&mut Extension)) {
        let Some(profile) = self.window(window).map(|w| w.profile.clone()) else {
            return;
        };
        if let Some(x) = self
            .lists
            .entry(profile)
            .or_default()
            .iter_mut()
            .find(|x| x.id == id)
        {
            f(x);
        }
    }

    /// `showExtensionMenu` (`actions.ts:231-246`): runs a choice of the extension menu.
    pub fn run_extension_choice(&mut self, window: &str, ext: &Extension, choice: &str) {
        match choice {
            "pin" => {
                let next = self
                    .lists
                    .values()
                    .flatten()
                    .filter_map(|x| x.pinned_index)
                    .max()
                    .map_or(0, |i| i + 1);
                self.patch(window, &ext.id, |x| {
                    x.pinned = !x.pinned;
                    x.pinned_index = x.pinned.then_some(next);
                });
                self.note(format!(
                    "{} {}",
                    if ext.pinned { "Unpinned" } else { "Pinned" },
                    ext.name
                ));
            }
            "enable" => {
                self.patch(window, &ext.id, |x| x.enabled = !x.enabled);
                self.note(format!(
                    "Turned {} {}",
                    if ext.enabled { "off" } else { "on" },
                    ext.name
                ));
            }
            "options" | "sidePanel" | "manage" | "remove" => {
                self.note(format!("Asked {choice} for {}", ext.name));
            }
            _ => {}
        }
    }

    /// `runExtensionListChoice` (`actions.ts:267-271`).
    pub fn run_list_choice(&mut self, window: &str, choice: &str) {
        let line = match choice {
            "add" => "Opened the Web Store",
            "manage" => "Opened Manage Extensions",
            "pin" => "Opened Pin Extensions",
            _ => return,
        };
        self.note(format!("{line} for {window}"));
    }

    /// `toggleCastPicker` (`state/media/cast.ts`).
    pub fn toggle_cast_picker(&mut self, window: &str) {
        let open = self.cast_picker.as_deref() == Some(window);
        self.cast_picker = (!open).then(|| window.to_string());
        self.note(format!(
            "{} the cast picker",
            if open { "Closed" } else { "Opened" }
        ));
    }

    /// `terminateCastRoute` (`state/media/cast.ts`).
    pub fn terminate_cast_route(&mut self, id: &str) {
        for routes in self.routes.values_mut() {
            routes.retain(|r| r.id != id);
        }
        self.note(format!("Stopped casting {id}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[Extension]) -> Vec<&str> {
        list.iter().map(|x| x.id.as_str()).collect()
    }

    #[test]
    fn order_puts_pinned_by_index_and_unordered_last() {
        let mut list = vec![
            extension("a", "A", Some(5)),
            extension("b", "B", Some(1)),
            extension("c", "C", None),
        ];
        list[2].pinned = true;
        list.push(extension("d", "D", None));
        assert_eq!(ids(&toolbar_order(&list)), ["b", "a", "c"]);
    }

    #[test]
    fn a_move_keeps_the_set_of_slots() {
        let shown = vec![
            extension("a", "A", Some(2)),
            extension("b", "B", Some(4)),
            extension("c", "C", Some(9)),
        ];
        let slots = moved_toolbar_order(&shown, "c", 0).unwrap();
        assert_eq!((slots["c"], slots["a"], slots["b"]), (2, 4, 9));
        assert_eq!(moved_toolbar_order(&shown, "a", 0), None);
        assert_eq!(moved_toolbar_order(&shown, "a", 7), None);
    }

    #[test]
    fn neighbours_make_room_between_the_source_and_the_drop() {
        let drag = ToolbarDrag {
            id: "a".into(),
            from: 0,
            dx: 61.0,
        };
        assert_eq!(drop_index(0, 61.0, 30.0, 4), 2);
        assert_eq!(drop_index(0, 500.0, 30.0, 4), 3);
        assert_eq!(drop_index(2, -500.0, 30.0, 4), 0);
        let shifts: Vec<f32> = (0..4)
            .map(|i| make_room_shift(i, Some(&drag), 30.0, 4))
            .collect();
        assert_eq!(shifts, [0.0, -30.0, -30.0, 0.0]);
        let back = ToolbarDrag {
            id: "d".into(),
            from: 3,
            dx: -40.0,
        };
        assert_eq!(make_room_shift(2, Some(&back), 30.0, 4), 30.0);
        assert_eq!(make_room_shift(1, Some(&back), 30.0, 4), 0.0);
    }

    #[test]
    fn a_private_window_shows_only_its_allowed_extensions_and_keeps_its_order() {
        let mut f = toolbar_extensions_fixture();
        assert_eq!(
            ids(&f.window_extensions("private")),
            ["ublock", "pass", "tabs"]
        );
        assert!(!f.reorderable("private"));
        f.move_extension("private", "pass", 0, "drag");
        assert_eq!(
            ids(&toolbar_order(&f.window_extensions("private"))),
            ["ublock", "pass"]
        );
        f.move_extension("wide", "pass", 0, "drag");
        assert_eq!(
            ids(&toolbar_order(&f.window_extensions("narrow")))[..2],
            ["pass", "ublock"]
        );
    }

    #[test]
    fn activation_toggles_the_popup_and_needs_a_popup_url() {
        let mut f = toolbar_extensions_fixture();
        let ext = f.window_extensions("wide")[0].clone();
        let anchor = Anchor {
            x: 1.0,
            y: 2.0,
            width: 28.0,
            height: 28.0,
        };
        assert!(f.activate("wide", &ext, anchor, None));
        assert!(f.popup_open("wide", "ublock"));
        assert!(f.activate("wide", &ext, anchor, None));
        assert!(f.popup.is_none());
        let empty = state("x");
        assert!(!f.activate("wide", &ext, anchor, Some(&empty)));
    }

    #[test]
    fn a_drag_ends_only_for_its_window() {
        let mut f = toolbar_extensions_fixture();
        f.set_drag(
            "wide",
            ToolbarDrag {
                id: "a".into(),
                from: 0,
                dx: 5.0,
            },
        );
        f.end_drag("narrow");
        assert!(f.drag("wide").is_some());
        f.end_drag("wide");
        assert!(f.drag.is_none());
    }
}
