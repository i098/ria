// Ported from ardia apps/browser/src/components/extensions/ToolbarExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! One pinned extension button with its reorder drag (`ExtensionButton`, `useReorderResponder`, `useSlotLeft`,
//! `ToolbarExtensions.tsx:162-262`), the Cast button (`:264-281`), and the extension menu (`actions.ts:215-246`).
//!
//! Changes from Ardia:
//! - The press scale is the kit icon button's (A-005): Ardia scales the glyph inside the plate, Rune scales the plate.
//! - A slot moves by its absolute place on the [`slide`] spring; the dragged slot lands at once each frame, as
//!   `setValue` does. Its anchor is the rect that layout gives it.
//! - Rune gives a drag and a press to the same element, so a release that ends a reorder would also press the
//!   button. The drag notes that it ended a reorder ([`DRAGGED`]), and the press that follows does nothing, as a
//!   PanResponder that takes the gesture cancels the press.
//! - The Cast button draws `tv.and.mediabox`: the kit glyph table has no `tv.and.mediabox.fill`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use rune::{Drag, El, Phase, PopupAnchor, PopupItem, PopupMenu, Tx, el};

use super::anchors::{self, measured};
use super::fixture::{
    ActionState, CastRoute, Extension, ToolbarDrag, drop_index, icon_pixels, update,
};
use super::tokens::{
    BADGE_BOTTOM, BADGE_CHARS, BADGE_FALLBACK_FILL, BADGE_RIGHT, GLYPH, GLYPH_BOX, IMAGE,
    TOOLBAR_DRAG_START, slide,
};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ContextMenu, IconLook, IconPalette, Lit};
use crate::ui::primitives::{Badge, BadgeSize, symbol};
use crate::ui::theme::{Theme, WeightName, ink, is_light, opacity, use_theme, use_toolbar_row};

thread_local! {
    static LITS: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
    /// The last action state a ready tab gave each extension, by tab and extension (`held`, `ToolbarExtensions.tsx:205`).
    static HELD: RefCell<HashMap<(String, String), Option<ActionState>>> = RefCell::new(HashMap::new());
    /// The last release ended a reorder, so the press it also makes does nothing.
    static DRAGGED: Cell<bool> = const { Cell::new(false) };
}

/// The hover flag of the button `key`, kept across view runs (A-005).
pub fn lit(key: &str) -> Lit {
    LITS.with(|l| l.borrow_mut().entry(key.to_string()).or_default().clone())
}

/// The toolbar palette as the icon button takes it. `hover_off` clears the hover fill, as the neighbours of a drag
/// show none (`ToolbarExtensions.tsx:223`).
pub fn palette(theme: &Theme, hover_off: bool) -> IconPalette {
    let roles = &theme.roles;
    IconPalette {
        icon: roles.icon,
        icon_disabled: roles.icon_disabled,
        hover: if hover_off {
            ink::CLEAR
        } else {
            roles.toolbar_hover
        },
        pressed: roles.toolbar_pressed,
    }
}

/// The reorder a window allows (`Reorder`, `ToolbarExtensions.tsx:178-185`).
#[derive(Clone, Debug)]
pub struct Reorder {
    pub count: usize,
    pub pitch: f32,
    pub drag: Option<ToolbarDrag>,
}

/// `extensionMenuItems` (`actions.ts:215-229`), in sections split by separators.
pub fn extension_menu(ext: &Extension, side_panel_open: bool) -> PopupMenu {
    let mut options = vec![
        PopupItem::new("options", "Options")
            .symbol("gearshape")
            .enabled(ext.options_url && ext.enabled),
    ];
    if ext.side_panel && ext.enabled {
        let title = if side_panel_open {
            "Close Side Panel"
        } else {
            "Open Side Panel"
        };
        options.push(PopupItem::new("sidePanel", title).symbol("sidebar.right"));
    }
    options.push(if ext.pinned {
        PopupItem::new("pin", "Unpin from Toolbar").symbol("pin.slash")
    } else {
        PopupItem::new("pin", "Pin to Toolbar").symbol("pin")
    });
    PopupMenu::new()
        .item(PopupItem::new("name", ext.name.clone()).enabled(false))
        .separator()
        .items(options)
        .separator()
        .item(
            PopupItem::new("enable", if ext.enabled { "Turn Off" } else { "Turn On" })
                .symbol("power"),
        )
        .item(PopupItem::new("manage", "Manage Extension").symbol("puzzlepiece.extension"))
        .separator()
        .item(
            PopupItem::new("remove", "Remove Extension\u{2026}")
                .symbol("trash")
                .enabled(ext.may_modify),
        )
}

/// `showExtensionMenu` (`actions.ts:231-246`) at `at`.
pub fn show_extension_menu<S: 'static>(
    tx: &mut Tx,
    at: impl Into<PopupAnchor>,
    window: &str,
    ext: &Extension,
) {
    let (window, ext) = (window.to_string(), ext.clone());
    tx.popup_menu(
        extension_menu(&ext, false),
        at,
        move |_: &mut S, picked, _| {
            if let Some(choice) = picked {
                update(|f| f.run_extension_choice(&window, &ext, choice));
            }
        },
    );
}

/// The action state the button shows: the tab's while its page is ready, else the last one it gave.
fn held_state(fetched: Option<Option<ActionState>>, tab: &str, id: &str) -> Option<ActionState> {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        let slot = held.entry((tab.to_string(), id.to_string())).or_default();
        if let Some(state) = fetched {
            *slot = state;
        }
        slot.clone()
    })
}

/// One pinned extension (`ExtensionButton`, `ToolbarExtensions.tsx:203-258`) at slot `index`.
#[allow(clippy::too_many_arguments)]
pub fn extension_button<S: 'static>(
    ext: &Extension,
    index: usize,
    pitch: f32,
    reorder: Option<&Reorder>,
    window: &str,
    tab: &str,
    fetched: Option<Option<ActionState>>,
    open: bool,
) -> El {
    let theme = use_theme();
    let state = held_state(fetched.clone(), tab, &ext.id);
    let badge = state.as_ref().map_or("", |s| s.badge_text.as_str());
    let dimmed = state.as_ref().is_some_and(|s| !s.enabled);
    let title = [
        state.as_ref().map(|s| s.title.as_str()),
        Some(ext.action_title.as_str()),
    ]
    .into_iter()
    .flatten()
    .find(|t| !t.is_empty())
    .unwrap_or(&ext.name)
    .to_string();
    let icon = state
        .as_ref()
        .and_then(|s| s.icon.clone())
        .or_else(|| ext.action_icon.clone())
        .or_else(|| ext.icon.clone());
    let fill = state
        .as_ref()
        .and_then(|s| s.badge_color)
        .filter(|c| *c != ink::BLACK)
        .unwrap_or(BADGE_FALLBACK_FILL);
    let drag = reorder.and_then(|r| r.drag.clone());
    let dragging = drag.as_ref().is_some_and(|d| d.id == ext.id);
    let target = match (reorder, &drag) {
        (Some(r), Some(d)) if dragging => {
            (index as f32 * pitch + d.dx).clamp(0.0, (r.count - 1) as f32 * pitch)
        }
        _ => {
            index as f32 * pitch
                + super::fixture::make_room_shift(
                    index,
                    drag.as_ref(),
                    pitch,
                    reorder.map_or(0, |r| r.count),
                )
        }
    };
    let pal = palette(&theme, drag.is_some() && !dragging);
    let face = el()
        .size(GLYPH_BOX, GLYPH_BOX)
        .center()
        .inert()
        .child(match &icon {
            Some(key) => el()
                .pixels(&icon_pixels(key))
                .size(IMAGE, IMAGE)
                .opacity(if dimmed { opacity::DISABLED } else { 1.0 }),
            None => symbol(
                "puzzlepiece.extension",
                GLYPH,
                WeightName::Regular,
                pal.icon,
            ),
        });
    let mut button = IconButton::new("puzzlepiece.extension")
        .look(IconLook::Extension)
        .palette(pal)
        .active(open)
        .tooltip(title)
        .toolbar()
        .child(face);
    if !badge.is_empty() {
        let text: String = badge.chars().take(BADGE_CHARS).collect();
        let color = state
            .as_ref()
            .and_then(|s| s.badge_text_color)
            .unwrap_or(if is_light(fill) {
                ink::BLACK
            } else {
                ink::WHITE
            });
        button = button.badge(
            Badge::new(text)
                .size(BadgeSize::S)
                .fit(use_toolbar_row().extension_button - BADGE_RIGHT)
                .fill(fill)
                .color(color)
                .build()
                .pin(None, None, Some(BADGE_RIGHT), Some(BADGE_BOTTOM)),
        );
    }
    // The tab is in the key: a new tab makes a new element, so Rune reports its rect and sets its anchor.
    let key = format!("toolbar-extension-{window}-{tab}-{}", ext.id);
    let menu: ContextMenu<S> = {
        let (window, ext) = (window.to_string(), ext.clone());
        std::rc::Rc::new(move |_: &mut S, at, tx: &mut Tx| {
            show_extension_menu::<S>(tx, at, &window, &ext)
        })
    };
    let pressed = {
        let (window, tab, ext, key) = (
            window.to_string(),
            tab.to_string(),
            ext.clone(),
            key.clone(),
        );
        let ready_state = fetched.flatten();
        move |_: &mut S, tx: &mut Tx| {
            if DRAGGED.take() {
                return;
            }
            let anchor = anchors::anchor(&window, &tab, &ext.id);
            if !update(|f| f.activate(&window, &ext, anchor, ready_state.as_ref())) {
                show_extension_menu::<S>(tx, key.as_str(), &window, &ext);
            }
        }
    };
    let mut button = button
        .build(&theme, &lit(&key), |_: &mut S, _| {}, Some(menu))
        .on_press_tx(pressed);
    if let Some(r) = reorder {
        button = button.on_drag(reorder_drag::<S>(window, &ext.id, index, r.pitch, r.count));
    }
    let slot = el().key(key).absolute(target, 0.0).child(button);
    let slot = if dragging {
        slot.instant_changes().paint_order(1)
    } else {
        slot.motion(slide())
    };
    measured::<S>(slot, window, tab, &ext.id)
}

/// `useReorderResponder` (`ToolbarExtensions.tsx:187-201`): a horizontal drag past [`TOOLBAR_DRAG_START`] moves the
/// slot, a release drops it, and a lost gesture cancels it.
fn reorder_drag<S: 'static>(
    window: &str,
    id: &str,
    index: usize,
    pitch: f32,
    count: usize,
) -> impl Fn(&mut S, &mut Drag, &mut Tx) + 'static {
    let (window, id) = (window.to_string(), id.to_string());
    move |_: &mut S, d: &mut Drag, _: &mut Tx| {
        let (dx, cancelled) = (d.dx, d.cancelled());
        // Rune presses the button only for a release inside it.
        let inside = (0.0..=d.w).contains(&d.x) && (0.0..=d.h).contains(&d.y);
        update(|f| {
            let active = f.drag(&window).is_some_and(|g| g.id == id);
            match d.phase {
                Phase::Down => DRAGGED.set(false),
                Phase::Move if active || dx.abs() > TOOLBAR_DRAG_START => {
                    f.set_drag(
                        &window,
                        ToolbarDrag {
                            id: id.clone(),
                            from: index,
                            dx,
                        },
                    );
                }
                Phase::Move => {}
                Phase::Up if active => {
                    if !cancelled {
                        DRAGGED.set(inside);
                        let to = drop_index(index, dx, pitch, count);
                        if to != index {
                            f.move_extension(&window, &id, to, "drag");
                        }
                    }
                    f.end_drag(&window);
                }
                Phase::Up => {}
            }
        })
    }
}

/// `CastButton` (`ToolbarExtensions.tsx:264-281`): the accent Cast icon with the routes as its tooltip; a press
/// toggles the picker, and the context menu stops a route or opens the picker.
pub fn cast_button<S: 'static>(window: &str, routes: &[CastRoute]) -> El {
    let theme = use_theme();
    let tooltip = routes
        .iter()
        .map(|r| match &r.description {
            Some(d) => format!("{d} on {}", r.sink),
            None => format!("Casting to {}", r.sink),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let menu: ContextMenu<S> = {
        let (window, routes) = (window.to_string(), routes.to_vec());
        std::rc::Rc::new(move |_: &mut S, at, tx: &mut Tx| {
            let stops = routes.iter().map(|r| {
                PopupItem::new(
                    format!("stop:{}", r.id),
                    format!("Stop Casting to {}", r.sink),
                )
                .symbol("stop.circle")
            });
            let menu = PopupMenu::new()
                .items(stops)
                .separator()
                .item(PopupItem::new("open", "Cast\u{2026}").symbol("tv.and.mediabox"));
            let window = window.clone();
            tx.popup_menu(menu, at, move |_: &mut S, picked, _| match picked {
                Some("open") => update(|f| f.toggle_cast_picker(&window)),
                Some(stop) => {
                    if let Some(id) = stop.strip_prefix("stop:") {
                        update(|f| f.terminate_cast_route(id));
                    }
                }
                None => {}
            });
        })
    };
    let key = format!("toolbar-cast-{window}");
    let window = window.to_string();
    IconButton::new("tv.and.mediabox")
        .look(IconLook::Extension)
        .color(theme.roles.accent)
        .palette(palette(&theme, false))
        .tooltip(tooltip)
        .toolbar()
        .build(
            &theme,
            &lit(&key),
            move |_: &mut S, _| update(|f| f.toggle_cast_picker(&window)),
            Some(menu),
        )
        .key(key)
}
