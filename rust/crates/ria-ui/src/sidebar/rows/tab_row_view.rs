// Ported from ardia apps/browser/src/components/sidebar/TabRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab row of the sidebar (`TabRow`, `StatusIconButton` and `RenameField`, `TabRow.tsx:65-276`): the icon
//! slot with the back-to-pin swap, the status buttons, the title or the away title or the rename field, the
//! close slot with the spinner and the unread count, and the split preview of one pane.
//!
//! Changes from Ardia:
//! - The row reads its facts from a [`RowCx`] and its presses change the placeholder store ([`store`]). Ardia
//!   reads hooks and calls the browser store.
//! - `TabRowItem` and its drag handle are not here: the drag kit wraps the row that [`tab_row`] returns.
//! - The split preview of a single tab row (`TabRow.tsx:96`, `:167`, `:198`) reads the drop side from the
//!   placeholder store ([`super::placeholder::RowUi::split_side`]). Ardia reads it from the drag kit.
//! - `TabBadges` (`TabRow.tsx:135`, `:143`) is the port on main (`crate::media::players::tab_badges`), fed by the
//!   `access` and `shared` facts of the row. The Peek mark is not drawn: the Peek screen is not ported.
//! - Rune runs a press when it ends, so the row cannot keep a pressed state. The pressed fill is the press paint
//!   of the press area ([`El::press`]), under the hover fill of a plain row, and under the surface of a selected
//!   row.
//! - The pointer on the back-to-pin icon and the drawn unread count are per-row cells in this module. Ardia keeps
//!   them in `useHover` and `useState`.
//! - The rename field is a modal while it shows. A press outside it commits the name; Rune then drops that press.
//!   The modal holds the focus, so the field loses focus only through that press. Ardia's `OutsidePressArea` lets
//!   the press through, and `onBlur` commits.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ria_state::shared::custom_icon::symbol_icon;
use ria_state::shared::unread::{Unread, title_without_unread, unread_count};
use rune::{Color, El, Key, KeyEvent, Tx, edit_access, el, row, text_input};

use super::placeholder::{RowData, tab_target};
use super::row_parts::{row_close_slot, row_hover_fill};
use super::split_preview::{preview_fade, split_preview, use_split_preview};
use super::{
    ACTIVE, AWAY_FROM_PIN, HOST_WINDOW, ICON_MARKS, LOADING, Muted, PLAYING, RowCx, SELECTED,
    SLEEPING, STRUCK, activate, close, muted_by, store,
};
use crate::host::Host;
use crate::media::players::fixture::MediaTab;
use crate::media::players::tab_badges::{capture_of, tab_badges};
use crate::sidebar::kit::hover::RowHoverCell;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::labels::away_title_label;
use crate::sidebar::kit::press::{HeldPress, TabPressActions, TabPressArea, tab_press_area};
use crate::sidebar::kit::row::{
    RowSurface, in_title_frame, row_surface_frame, row_surface_layer, sidebar_row_label,
};
use crate::sidebar::kit::tokens::{row_glyph, sidebar_type, tab_row as metrics};
use crate::ui::controls::button::{press_over, press_scale};
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{spinner, symbol};
use crate::ui::theme::{
    RadiusName, Theme, TypeSize, WeightName, hex, radius, sidebar_font, space, with_alpha,
};
use crate::unread::unread_badge;

/// The title of the back-to-pin swap and the label of its button (`TabRow.tsx:123-125`, `:150`).
const BACK_TO_PIN: &str = "Back to Pinned URL";
/// The side of the loading spinner (`TabRow.tsx:190`).
const SPINNER: f32 = 12.0;
/// The size of the tab icon that the capture badges pin to (`TabBadges.tsx:11`).
const BADGE: f32 = 16.0;

// shortcut: the three maps below only grow, one entry per row that was shown; a store that removes tabs
// prunes them when it replaces the placeholder.
thread_local! {
    /// The rows whose back-to-pin icon is under the pointer (`backToPin = useHover()`, `TabRow.tsx:87`).
    static BACK_TO_PIN_HOVER: RefCell<HashSet<(String, String)>> = RefCell::default();
    /// The rows that drew an unread count once (`unreadDrawn`, `TabRow.tsx:92`), so the count stays mounted and
    /// plays its exit.
    static UNREAD_DRAWN: RefCell<HashSet<(String, String)>> = RefCell::default();
}

fn row_key(cx: &RowCx, tab_id: &str) -> (String, String) {
    (cx.window_id.to_owned(), tab_id.to_owned())
}

/// The press of a tab (`TabPressArea.tsx:48-66`) against the placeholder store: the press holds in the store
/// (`holdTabPress`), a click activates the held tab (`clickHeldTabPress`), the middle button closes the tab, and
/// the right button notes the tab menu. The end of the hold is a kit default until the port of `heldTabPress.ts`.
/// In the browser window ([`HOST_WINDOW`]) a click activates the host's tab, the middle button closes it, and the
/// right button opens the tab menu of the host's tab (`openTabMenu`).
pub fn press_actions<S: Host>(window_id: &str) -> Rc<TabPressActions<S>> {
    if window_id == HOST_WINDOW {
        return Rc::new(TabPressActions {
            middle_click: Rc::new(|s: &mut S, tab_id: &str| close(s, HOST_WINDOW, tab_id)),
            context_menu: Rc::new(|s: &mut S, _: &str, tab_id: &str, at| {
                crate::menus::popup::open_tab_menu(s, tab_id, at)
            }),
            hold: Rc::new(|_: &mut S, _: &str, _: &str, _, _| None),
            click: Rc::new(|s: &mut S, _: &str, tab_id: &str, _, _| {
                activate(s, HOST_WINDOW, tab_id)
            }),
            press_out: Rc::new(|_: &mut S, _, _| {}),
        });
    }
    Rc::new(TabPressActions {
        middle_click: Rc::new(|s: &mut S, tab_id: &str| store(s).close(tab_id)),
        context_menu: Rc::new(|s: &mut S, _: &str, _: &str, _| store(s).note("Tab menu")),
        hold: Rc::new(|s: &mut S, window_id: &str, tab_id: &str, at, _| {
            store(s).hold(window_id, tab_id, at)
        }),
        click: Rc::new(|s: &mut S, _: &str, tab_id: &str, _, _| store(s).click_held(tab_id)),
        press_out: Rc::new(|_: &mut S, _, _| {}),
    })
}

/// `hidesRowIcon` (`state/pins/rowIcons.ts:13`): a pinned row with the "no icon" icon that is not away from its
/// pin shows text only, unless it carries a badge.
fn hides_row_icon(data: &RowData, flags: u32, badged: bool) -> bool {
    !badged
        && data.pinned
        && data.custom_icon.as_deref() == Some(symbol_icon("ardia:no-icon").as_str())
        && flags & AWAY_FROM_PIN == 0
}

/// `useTabBadged` (`state/sidebar/hooks.ts:44-49`) without the Peek mark: the tab captures, or another tab
/// shares it.
fn badged(data: &RowData) -> bool {
    capture_of(&media_tab(data)).is_some()
}

/// The tab as the players read it, for its badges. They read `access` and `shared` only (`TabBadges.tsx:22-23`),
/// so the other facts are empty.
fn media_tab(data: &RowData) -> MediaTab {
    MediaTab {
        id: String::new(),
        title: String::new(),
        url: String::new(),
        profile_id: String::new(),
        pinned: false,
        muted: false,
        shown: false,
        session: None,
        access: data.access,
        shared: data.shared,
        peek: false,
        pip: data.pip,
    }
}

/// `muteTitle` (`state/tabs/mute.ts:42-45`).
fn mute_title(mute: Option<Muted>) -> &'static str {
    match mute {
        Some(Muted::Site) => "Unmute Site",
        Some(Muted::Tab) => "Unmute Tab",
        None => "Mute Tab",
    }
}

/// The colours of the row (`TabRow.tsx:98-110`, `:152-153`).
struct RowInk {
    surface: RowSurface,
    hover: Color,
    pressed: Color,
    title: Color,
}

/// `fill` (`TabRow.tsx:98`): the wash of the active row, the tint of a selected row, else nothing.
fn row_fill(cx: &RowCx, active: bool, selected: bool) -> Color {
    if active {
        if cx.look.quiet {
            cx.tokens.quiet_wash
        } else {
            cx.theme.tab_selected
        }
    } else if selected {
        cx.tokens.multi_selected
    } else {
        Color::TRANSPARENT
    }
}

/// `hoverFill` and `pressedFill` (`TabRow.tsx:100`, `:152`): the quiet look has its own.
fn hover_fills(cx: &RowCx) -> (Color, Color) {
    if cx.look.quiet {
        (cx.tokens.quiet_hover, cx.tokens.quiet_pressed)
    } else {
        (cx.theme.tab_hover, cx.theme.tab_pressed)
    }
}

/// `titleColor` (`TabRow.tsx:153`).
fn title_color(cx: &RowCx, active: bool) -> Color {
    if cx.look.quiet {
        with_alpha(
            cx.theme.text_tab,
            if active {
                cx.tokens.quiet_active_text
            } else {
                cx.tokens.quiet_text
            },
        )
    } else if active {
        cx.theme.row_selected_text
    } else {
        cx.theme.text_tab
    }
}

/// The colours of the row: `fill`, `surface`, `hoverFill`, `pressedFill` and `titleColor` (`TabRow.tsx:98-110`,
/// `:152-153`).
fn row_ink(cx: &RowCx, flags: u32) -> RowInk {
    let active = flags & ACTIVE != 0;
    let selected = flags & SELECTED != 0;
    let quiet = cx.look.quiet;
    let (hover, pressed) = hover_fills(cx);
    RowInk {
        surface: RowSurface {
            fill: row_fill(cx, active, selected),
            selected: active && !quiet,
            border: if (active && !quiet) || selected {
                0.5
            } else {
                0.0
            },
            stroke: (selected && !active).then_some(cx.tokens.multi_selected_stroke),
            ..RowSurface::default()
        },
        hover,
        pressed,
        title: title_color(cx, active),
    }
}

/// The tab row of `tab_id` (`TabRow`, `TabRow.tsx:65-201`), keyed `tab-row-{id}`. It draws nothing when the tab
/// record is missing, so a closed tab leaves no row (`TabRow.tsx:149`).
pub fn tab_row<S: Host>(cx: &RowCx, tab_id: &str) -> El {
    let Some(data) = cx.source.row(tab_id) else {
        return el();
    };
    let flags = cx.flags.flags(tab_id);
    let active = flags & ACTIVE != 0;
    let selected = flags & SELECTED != 0;
    let renaming = cx
        .ui
        .renaming()
        .is_some_and(|r| r.window_id == cx.window_id && r.target == tab_target(tab_id));
    let cell = cx.ui.hover_cell(cx.window_id, &tab_target(tab_id));
    let plain = !active && !selected;
    cell.set_plain(plain);
    if renaming {
        // `useRowHoverCell(windowId, null)` (`TabRow.tsx:85`): a renaming row is not hovered.
        cell.set(false);
    }
    let resettable = flags & AWAY_FROM_PIN != 0;
    let resetting = resettable
        && !renaming
        && BACK_TO_PIN_HOVER.with(|h| h.borrow().contains(&row_key(cx, tab_id)));
    let text_only = hides_row_icon(&data, flags, badged(&data));
    let ink = row_ink(cx, flags);
    let unread = unread_count(f64::from(data.unread), false);
    let title = row_title(&data, resetting, unread.as_ref());
    let key = format!("tab-row-{tab_id}");
    // `useSplitPreview(splitSide, 1)` (`TabRow.tsx:96`): every tab row arms the preview of one pane.
    let preview = use_split_preview(&key, cx.ui.split_side(tab_id), 1);

    let pad_left = if text_only {
        metrics::CONTENT_LEFT - metrics::TITLE_GAP
    } else {
        metrics::CONTENT_LEFT
    };
    let glow = cx.look.selected_glow(&cx.theme);
    let label = if renaming {
        rename_field::<S>(cx, tab_id, &data, active)
    } else {
        resting_label(cx, &data, flags, resetting, &title, ink.title)
    };
    // `previewFade` (`TabRow.tsx:167-195`): the content over the fill and the surface fades with the preview.
    let faded = row()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .items_center()
        .children(
            (!text_only).then(|| icon_slot::<S>(cx, tab_id, &data, flags, resettable, resetting)),
        )
        .children(status_buttons::<S>(cx, tab_id, &data, flags))
        .child(label)
        .children(row_close_slot::<S>(
            cx,
            &cell,
            tab_id,
            renaming,
            trailing(cx, tab_id, flags, unread.as_ref()),
        ));
    let content = row_surface_frame(pad_left, metrics::TRAILING)
        .w_full()
        .children(row_hover_fill(
            &cell,
            false,
            ink.hover,
            radius(RadiusName::Chrome),
        ))
        .child(
            row_surface_layer("row-surface", &cx.theme, &glow, &ink.surface).pin(
                Some(0.0),
                Some(0.0),
                Some(0.0),
                Some(0.0),
            ),
        )
        .child(preview_fade(&preview, faded));

    let area = TabPressArea {
        window_id: cx.window_id.to_owned(),
        tab_id: tab_id.to_owned(),
        tooltip: None,
        plain_tooltip: cx.look.plain_tooltip,
        title: data
            .custom_title
            .clone()
            .unwrap_or_else(|| data.title.clone()),
        host: ria_core::omnibox::omnibox::host_of(&data.url),
    };
    let row_el = tab_press_area(
        &area,
        &HeldPress::default(),
        press_actions::<S>(cx.window_id),
        None,
        content,
    )
    .w_full()
    .radius(radius(RadiusName::Chrome))
    .role("button")
    .label(title)
    .focusable(true);
    let row_el = row_press(row_el, plain, selected, active, &ink);
    let row_el = if renaming {
        row_el
    } else {
        row_handlers::<S>(row_el, &cell, cx.window_id, tab_id)
    };
    // `<SplitPreview panes={[tabId]} rowActive={active && !quiet} />` (`TabRow.tsx:198`).
    let overlay = split_preview::<S>(
        cx,
        &key,
        &preview,
        &[tab_id.to_owned()],
        active && !cx.look.quiet,
    );
    el().key(key).w_full().child(row_el).children(overlay)
}

/// `title` (`TabRow.tsx:150`): "Back to Pinned URL" while the pointer is on the back-to-pin button, else the custom
/// title, else the page title without its unread count.
fn row_title(data: &RowData, resetting: bool, unread: Option<&Unread>) -> String {
    if resetting {
        BACK_TO_PIN.to_owned()
    } else if let Some(custom) = &data.custom_title {
        custom.clone()
    } else {
        title_without_unread(&data.title, unread)
    }
}

/// The label of a row that does not rename (`TabRow.tsx:151`, `:182-186`): the title away from its pin while the tab
/// is away from it, else the row label.
fn resting_label(
    cx: &RowCx,
    data: &RowData,
    flags: u32,
    resetting: bool,
    title: &str,
    title_ink: Color,
) -> El {
    let resettable = flags & AWAY_FROM_PIN != 0;
    match data
        .away_title
        .as_ref()
        .filter(|_| resettable && !resetting)
    {
        Some(away) => away_title_label(
            away,
            title_ink,
            if cx.look.quiet {
                sidebar_type::compact()
            } else {
                sidebar_type::title()
            },
            false,
            metrics::title_height(),
            cx.width,
            flags & STRUCK != 0,
        )
        .grow(1.0)
        .ml(metrics::TITLE_GAP),
        None => sidebar_row_label(
            title,
            title_ink,
            WeightName::Regular,
            cx.look.quiet,
            flags & STRUCK != 0 && !resetting,
        ),
    }
}

/// The pressed fill as the press paint of the area (`TabRow.tsx:106`, `:165`): a plain row paints it over its hover
/// fill, a selected row under its surface.
fn row_press(row_el: El, plain: bool, selected: bool, active: bool, ink: &RowInk) -> El {
    if plain {
        row_el.press(press_over(ink.hover, ink.pressed))
    } else if selected && !active {
        row_el.press(ink.pressed)
    } else {
        row_el
    }
}

/// The hover, the double press that starts a rename and the key that activates the row (`TabRow.tsx:85`,
/// `:156-162`).
fn row_handlers<S: Host>(row_el: El, cell: &RowHoverCell, window_id: &str, tab_id: &str) -> El {
    row_el
        .on_hover_change({
            let hover_cell = cell.clone();
            move |_: &mut S, inside, _: &mut Tx| hover_cell.set(inside)
        })
        .on_double_press({
            let (window, tab) = (window_id.to_owned(), tab_id.to_owned());
            // shortcut: the host has no rename of its tabs; the browser window's rows rename when it does.
            move |s: &mut S| {
                if window != HOST_WINDOW {
                    start_rename(s, &window, &tab)
                }
            }
        })
        .on_key({
            let (window, tab) = (window_id.to_owned(), tab_id.to_owned());
            move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
                activates(ev) && {
                    activate(s, &window, &tab);
                    true
                }
            }
        })
}

/// Return or Space with no modifier activates a focused row.
fn activates(ev: &KeyEvent) -> bool {
    let plain = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt);
    plain && (ev.key == Key::Enter || ev.key == Key::Text(" ".into()))
}

/// `startRename` on a double press (`TabRow.tsx:161`), then the focus and the whole text selected for the field
/// that mounts on the next frame (`TabRow.tsx:253-256`, `selectTextOnFocus`).
fn start_rename<S: Host>(s: &mut S, window_id: &str, tab_id: &str) {
    let rows = store(s);
    rows.start_rename(window_id, tab_target(tab_id));
    let len = rows.rename.text.len();
    rows.rename.set_selection(0, len);
    rows.rename.focused = true;
}

/// The icon slot (`iconSlot`, `TabRow.tsx:115-148`): the tab icon dimmed when the tab sleeps or fades. A tab away
/// from its pin wraps it in the back-to-pin button, which swaps the icon for `arrow.uturn.backward` while the
/// pointer is on it.
fn icon_slot<S: Host>(
    cx: &RowCx,
    tab_id: &str,
    data: &RowData,
    flags: u32,
    resettable: bool,
    resetting: bool,
) -> El {
    let icon = TabIcon {
        tab_id: Some(tab_id.to_owned()),
        url: data.url.clone(),
        favicon: data.favicon.clone(),
        icon: data.custom_icon.clone(),
        compact: cx.look.quiet,
        profile_id: Some(data.profile_id.clone()),
        marks: flags & ICON_MARKS,
        sleeping: flags & SLEEPING != 0,
        in_sidebar: true,
        ..TabIcon::default()
    };
    let face = if resetting {
        let ink = if flags & ACTIVE != 0 {
            cx.theme.row_selected_text
        } else {
            cx.theme.text_tab
        };
        let side = row_glyph::box_size();
        el().size(side, side).center().child(symbol(
            "arrow.uturn.backward",
            row_glyph::small(),
            WeightName::Semibold,
            ink,
        ))
    } else {
        // `<RowTabIcon/>` and `<TabBadges/>` in one view (`TabRow.tsx:135`, `:143`); a badge pins past the icon.
        el().child(tab_icon(&cx.theme, cx.images, &icon))
            .children(tab_badges(&media_tab(data), BADGE, None))
    };
    if !resettable {
        return face;
    }
    let tooltip = match &cx.look.back_to_pin_hint {
        Some(hint) => format!("{BACK_TO_PIN} ({hint})"),
        None => BACK_TO_PIN.to_owned(),
    };
    let (hover_id, press_id) = (row_key(cx, tab_id), tab_id.to_owned());
    let press_key = hover_id.clone();
    el().child(face.inert())
        .role("button")
        .label(BACK_TO_PIN)
        .focusable(true)
        .help(tooltip)
        .on_hover_change(move |_: &mut S, inside, _: &mut Tx| {
            BACK_TO_PIN_HOVER.with(|h| {
                let mut h = h.borrow_mut();
                if inside {
                    h.insert(hover_id.clone());
                } else {
                    h.remove(&hover_id);
                }
            })
        })
        .on_press(move |s: &mut S| {
            // The row leaves its pin, so the hover handler goes with it: the leave would never arrive.
            BACK_TO_PIN_HOVER.with(|h| h.borrow_mut().remove(&press_key));
            store(s).return_to_pin(&press_id)
        })
}

/// The pip and speaker buttons (`TabRow.tsx:169-174`).
fn status_buttons<S: Host>(cx: &RowCx, tab_id: &str, data: &RowData, flags: u32) -> Vec<El> {
    let mut buttons = Vec::new();
    if data.pip {
        let id = tab_id.to_owned();
        buttons.push(status_button::<S>(
            &cx.theme,
            "pip",
            "Exit Picture in Picture",
            move |s| store(s).toggle_pip(&id),
        ));
    }
    let mute = muted_by(flags);
    if flags & PLAYING != 0 || mute.is_some() {
        let id = tab_id.to_owned();
        let icon = if mute.is_some() {
            "speaker.slash"
        } else {
            "speaker.wave.2"
        };
        buttons.push(status_button::<S>(
            &cx.theme,
            icon,
            mute_title(mute),
            move |s| store(s).toggle_mute(&id),
        ));
    }
    buttons
}

/// `StatusIconButton` (`TabRow.tsx:208-227`): a glyph in a wide box that scales on press only (A-146).
fn status_button<S: Host>(
    theme: &Theme,
    icon: &str,
    tooltip: &str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let glyph = el()
        .size(row_glyph::wide(), row_glyph::box_size())
        .center()
        .child(symbol(
            icon,
            row_glyph::symbol(),
            WeightName::Regular,
            theme.text_tab,
        ));
    press_scale(glyph, true, button_motion::ICON_PRESS_SCALE)
        .ml(space::S)
        .role("button")
        .focusable(true)
        .label(tooltip)
        .help(tooltip)
        .on_press(on_press)
}

/// What the close slot shows at rest (`TabRow.tsx:188-193`): the 12 point spinner while the tab loads, and the
/// unread count, which stays mounted once drawn.
fn trailing(cx: &RowCx, tab_id: &str, flags: u32, unread: Option<&Unread>) -> Option<El> {
    let loading = flags & LOADING != 0;
    let key = row_key(cx, tab_id);
    let shows_unread = UNREAD_DRAWN.with(|d| {
        let mut d = d.borrow_mut();
        if unread.is_some() {
            d.insert(key.clone());
        }
        d.contains(&key)
    });
    if !loading && !shows_unread {
        return None;
    }
    let ink = if flags & ACTIVE != 0 {
        cx.theme.row_selected_text
    } else {
        cx.theme.text_tab
    };
    let count = shows_unread
        .then(|| unread_badge::unread_count(cx.theme.dark, unread, Some(&hex(ink))))
        .flatten();
    Some(
        row()
            .items_center()
            .children(loading.then(|| spinner(SPINNER).mr(space::XXS)))
            .children(count.map(|c| c.key("unread"))),
    )
}

/// `RenameField` (`TabRow.tsx:229-276`): the field over the title, bound to the rename text of the store. Enter
/// and a press outside commit the name; Escape ends the rename with no change.
fn rename_field<S: Host>(cx: &RowCx, tab_id: &str, data: &RowData, active: bool) -> El {
    let theme = &cx.theme;
    let color = if active {
        theme.row_selected_text
    } else {
        theme.text_primary
    };
    let placeholder = if data.title.is_empty() {
        "Tab name"
    } else {
        data.title.as_str()
    };
    let target = tab_target(tab_id);
    let field = text_input(cx.ui.rename_text(), sidebar_font(TypeSize::Body))
        .single_line()
        .key("rename")
        .label("Tab name")
        .grow(1.0)
        .min_w(0.0)
        .offset(0.0, metrics::RENAME_TEXT_OFFSET)
        .color(color)
        .placeholder(placeholder, theme.placeholder)
        .caret(color, theme.selection)
        .no_focus_ring()
        .autofocus()
        .on_edit(edit_access(|s: &mut S| &mut store(s).rename))
        .on_submit(|s: &mut S, _: &mut Tx| store(s).commit_rename())
        // The field has the focus, so its parents get no key: Escape cancels here, not through the modal.
        .on_input_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
            ev.key == Key::Escape && {
                store(s).end_rename(&target);
                true
            }
        });
    let frame = row()
        .items_center()
        .child(field)
        .modal(true, |s: &mut S| store(s).commit_rename());
    in_title_frame(frame, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::players::fixture::MediaAccess;
    use crate::sidebar::rows::split_preview::SplitPreviewMotion;
    use ria_state::drag::SplitDropSide;

    #[test]
    fn a_no_icon_row_is_text_only_until_it_leaves_its_pin() {
        let data = RowData {
            custom_icon: Some(symbol_icon("ardia:no-icon")),
            pinned: true,
            ..RowData::default()
        };
        assert!(hides_row_icon(&data, 0, badged(&data)));
        assert!(!hides_row_icon(&data, AWAY_FROM_PIN, false));
        assert!(!hides_row_icon(&RowData::default(), 0, false));
        let unpinned = RowData {
            pinned: false,
            ..data
        };
        assert!(
            !hides_row_icon(&unpinned, 0, false),
            "an unpinned tab keeps its icon"
        );
    }

    #[test]
    fn a_tab_that_captures_or_is_shared_keeps_its_icon() {
        let mut data = RowData {
            custom_icon: Some(symbol_icon("ardia:no-icon")),
            pinned: true,
            ..RowData::default()
        };
        data.access = Some(MediaAccess {
            microphone: true,
            ..MediaAccess::default()
        });
        assert!(badged(&data), "a tab that uses the microphone is badged");
        assert!(!hides_row_icon(&data, 0, badged(&data)));
        data.access = None;
        data.shared = true;
        assert!(badged(&data), "a shared tab is badged");
        assert!(!hides_row_icon(&data, 0, badged(&data)));
        data.shared = false;
        assert!(!badged(&data));
    }

    #[test]
    fn the_speaker_title_follows_the_mute() {
        assert_eq!(mute_title(Some(Muted::Site)), "Unmute Site");
        assert_eq!(mute_title(Some(Muted::Tab)), "Unmute Tab");
        assert_eq!(mute_title(None), "Mute Tab");
    }

    #[test]
    fn a_tab_row_arms_the_preview_of_one_pane_and_keeps_its_fade_frame() {
        let key = "tab-row-preview-test";
        assert_eq!(
            use_split_preview(key, None, 1),
            SplitPreviewMotion::default()
        );
        let armed = use_split_preview(key, Some(SplitDropSide::Right), 1);
        assert_eq!(armed.side, Some(SplitDropSide::Right));
        assert!(armed.fades);
        let disarmed = use_split_preview(key, None, 1);
        assert_eq!(disarmed.side, None);
        assert!(
            disarmed.fades,
            "the content frame stays after the preview disarms"
        );
    }
}
