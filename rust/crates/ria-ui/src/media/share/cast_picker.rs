// Ported from ardia apps/browser/src/components/media/CastPicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CastPicker` (`CastPicker.tsx`): the Cast sinks of the visible tab, at the trailing edge of the pane.
//!
//! Changes from Ardia:
//! - `screen` (CastPicker.tsx:20-21) lives in [`super::Share`] with the id of its dialog, so a new dialog resets it.
//! - The source menu is Rune's native pop-up menu (`Tx::popup_menu`), in place of `showMenu`.
//! - SF Symbols missing from the kit draw as their nearest kit glyph: `hifispeaker` and `hifispeaker.2` as
//!   `speaker.wave.2`, and `display` as `desktopcomputer`.
//! - The spinner is the kit's `spinner` at 12 points, the size of a small `ActivityIndicator` scaled by 0.6.
//! - Rune scales an element only for a press on itself, so the icon of an idle sink takes the same press as its row:
//!   a press on the icon scales it (A-164), and a press on the rest of the row casts without scaling.

use rune::{El, PopupItem, PopupMenu, ScrollSpec, Tx, col, el, row};

use super::fixture::{CastDialog, CastSink, SinkState, cast_mode, preferred_cast_mode};
use super::{Share, act, share_tokens, text_link, with_share};
use crate::ui::controls::Pill;
use crate::ui::controls::button::press_scale;
use crate::ui::floating::popover::panel;
use crate::ui::floating::{
    POPOVER_MARGIN, PanelHeader, Popover, PopoverWidth, popover_value, row_radius,
};
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{IconTile, Text, TileSize, spinner, symbol};
use crate::ui::theme::tokens::popover_width;
use crate::ui::theme::{TypeSize, WeightName, ink, space, use_theme};

/// The key of the source button, the anchor of its menu.
const SOURCE: &str = "cast-source";
/// The max height of the sink list (CastPicker.tsx:46).
const LIST_MAX_HEIGHT: f32 = 280.0;
/// The min height of a sink row (CastPicker.tsx:82).
const ROW_MIN_HEIGHT: f32 = 42.0;
/// A small `ActivityIndicator` scaled by 0.6 (CastPicker.tsx:55, 95).
const SPINNER: f32 = 12.0;

/// `SINK_ICON` (CastPicker.tsx:15): the symbol of a sink's icon kind.
fn sink_icon(icon: u8) -> &'static str {
    match icon {
        1 | 2 => "speaker.wave.2",
        6 => "desktopcomputer",
        _ => "tv",
    }
}

/// The mode a press on `sink` casts in (CastPicker.tsx:27-30): the screen when chosen and supported, else the
/// preferred mode without the screen, else any preferred mode. `0` casts nothing.
fn cast_mode_for(sink: &CastSink, screen: bool) -> u8 {
    if screen && sink.modes & cast_mode::SCREEN != 0 {
        cast_mode::SCREEN
    } else {
        match preferred_cast_mode(sink.modes & !cast_mode::SCREEN) {
            0 => preferred_cast_mode(sink.modes),
            mode => mode,
        }
    }
}

/// `cast` (CastPicker.tsx:27-30).
fn cast(s: &mut Share, sink_id: &str) {
    let Some(dialog) = &s.fixture.cast_dialog else {
        return;
    };
    let screen = s.cast_screen(dialog.id);
    let Some(sink) = dialog.sinks.iter().find(|k| k.id == sink_id) else {
        return;
    };
    let mode = cast_mode_for(sink, screen);
    if mode != 0 {
        s.fixture.start_casting(sink_id, mode);
    }
}

/// `close` (CastPicker.tsx:23).
fn close(s: &mut Share) {
    s.fixture.close_cast_picker();
}

/// The Cast picker of the visible tab in a pane `pane` points wide, or `None` without a dialog.
pub fn view<S: 'static>(pane: f32) -> Option<El> {
    let (dialog, screen) = with_share(|s| {
        let dialog = s.fixture.cast_dialog.clone()?;
        let screen = s.cast_screen(dialog.id);
        Some((dialog, screen))
    })?;
    let width = popover_width::M.min(pane - 24.0);
    let key = format!("cast-picker-{}", dialog.id);
    Some(
        Popover::<S>::new(PopoverWidth::Points(width), POPOVER_MARGIN)
            .right(POPOVER_MARGIN)
            .on_dismiss(|_: &mut S, _: &mut Tx| act(close))
            .build(&key, || body::<S>(&dialog, screen)),
    )
}

/// The content of the popover (CastPicker.tsx:33-65).
fn body<S: 'static>(dialog: &CastDialog, screen: bool) -> El {
    let theme = use_theme();
    let can_screen = dialog
        .sinks
        .iter()
        .any(|s| s.modes & cast_mode::SCREEN != 0);
    let title = if screen {
        "Cast screen".to_owned()
    } else if dialog.header.is_empty() {
        "Cast tab".to_owned()
    } else {
        dialog.header.clone()
    };
    let icon = el()
        .size(panel::ICON_SLOT, panel::ICON_SLOT)
        .center()
        .child(symbol(
            "tv.and.mediabox",
            14.0,
            WeightName::Regular,
            theme.icon,
        ));
    let mut header = PanelHeader::new(icon, title);
    if can_screen {
        header = header.accessory(source_button::<S>(dialog.id, screen));
    }

    let available: Vec<&CastSink> = dialog
        .sinks
        .iter()
        .filter(|s| s.state != SinkState::Unavailable)
        .collect();
    let content = if dialog.permission_rejected {
        col()
            .px(panel::INSET)
            .pt(space::XS)
            .gap(space::XS)
            .items_start()
            .child(
                Text::new("Ria needs Local Network access to find Cast devices.")
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build(),
            )
            .child(text_link::<S>("Open Local Network Settings", |s| {
                s.fixture.open_local_network_settings()
            }))
    } else if available.is_empty() {
        row()
            .items_center()
            .gap(space::M)
            .px(panel::INSET)
            .py(space::XS)
            .child(el().size(14.0, 14.0).center().child(spinner(SPINNER)))
            .child(
                el().grow(1.0).shrink().min_w(0.0).child(
                    Text::new(
                        "Looking for devices… Cast devices need to be on the same Wi‑Fi network as this Mac.",
                    )
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build(),
                ),
            )
    } else {
        col()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .max_h(LIST_MAX_HEIGHT)
            .px(panel::ROW_INSET)
            .gap(space::XXS)
            .children(available.into_iter().map(sink_row::<S>))
    };

    col()
        .w_full()
        .pb(panel::INSET)
        .child(header.build())
        .child(content)
        .child(
            row()
                .justify_end()
                .px(panel::INSET)
                .mt(space::ML)
                .child(Pill::chip("Done").build(&theme, |_: &mut S| act(close))),
        )
}

/// `SourceButton` (CastPicker.tsx:102-112): the Sources value, whose menu picks Cast Tab or Cast Screen.
fn source_button<S: 'static>(dialog: u32, screen: bool) -> El {
    popover_value::<S>(
        "Sources",
        Some("chevron.down"),
        Some("Source"),
        |_: &mut S| {},
    )
    .key(SOURCE)
    .on_press_tx(move |_: &mut S, tx: &mut Tx| {
        let menu = PopupMenu::new()
            .item(PopupItem::new("tab", "Cast Tab").checked(!screen))
            .item(PopupItem::new("screen", "Cast Screen").checked(screen));
        tx.popup_menu(menu, SOURCE, move |_: &mut S, picked: Option<&str>, _| {
            if let Some(choice) = picked {
                act(|s| s.set_cast_screen(dialog, choice == "screen"));
            }
        });
    })
}

/// The name of a sink over its issue in the destructive colour, or its status (CastPicker.tsx:85-93).
fn sink_text(sink: &CastSink) -> El {
    let name = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(Text::new(sink.name.clone()).lines(1).build());
    let detail = if sink.issue.is_empty() {
        &sink.status
    } else {
        &sink.issue
    };
    let line = Text::new(detail.clone()).lines(1).size(TypeSize::Caption);
    match (sink.issue.is_empty(), sink.status.is_empty()) {
        (false, _) => name.child(line.tone(|r| r.destructive).build()),
        (true, false) => name.child(line.tone(|r| r.text_secondary).build()),
        (true, true) => name,
    }
}

/// `SinkRow` (CastPicker.tsx:70-100): the icon tile, the name, the issue or status, the spinner of a busy sink and
/// the Stop of the active one. Only an available idle sink takes a press, and only its icon scales.
fn sink_row<S: 'static>(sink: &CastSink) -> El {
    let theme = use_theme();
    let tokens = share_tokens();
    let active = sink.state == SinkState::Connected && !sink.route_id.is_empty();
    let busy = matches!(sink.state, SinkState::Connecting | SinkState::Disconnecting);
    let idle = !active && !busy;
    let on_cast = {
        let id = sink.id.clone();
        move |_: &mut S| {
            let id = id.clone();
            act(move |s| cast(s, &id));
        }
    };
    let mut tile = IconTile::new(TileSize::M)
        .symbol(sink_icon(sink.icon))
        .fill(if active {
            theme.accent
        } else {
            tokens.icon_tile
        })
        .glyph(if active { ink::WHITE } else { theme.icon })
        .build();
    if idle {
        tile = press_scale(
            tile.on_press(on_cast.clone()),
            true,
            button_motion::CONTROL_PRESS_SCALE,
        );
    }
    let mut face = row()
        .key(format!("cast-sink-{}", sink.id))
        .min_h(ROW_MIN_HEIGHT)
        .radius(row_radius())
        .items_center()
        .gap(panel::ICON_GAP)
        .px(panel::ROW_PADDING)
        .py(space::XS)
        .label(sink.name.clone())
        .child(tile)
        .child(sink_text(sink));
    if busy {
        face = face.child(el().size(16.0, 16.0).center().child(spinner(SPINNER)));
    }
    if active {
        let route = sink.route_id.clone();
        face = face.child(Pill::chip("Stop").build(&theme, move |_: &mut S| {
            let route = route.clone();
            act(move |s| s.fixture.stop_casting(&route));
        }));
    } else {
        face = face.hover(theme.row_hover);
    }
    if idle {
        face = face.role("button").on_press(on_cast);
    }
    face
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{Scene, media_share_fixture};
    use super::*;

    #[test]
    fn the_mode_prefers_the_chosen_screen_then_the_source_order() {
        let f = media_share_fixture(Scene::Cast);
        let sinks = &f.cast_dialog.as_ref().unwrap().sinks;
        let living = &sinks[0];
        assert_eq!(cast_mode_for(living, true), cast_mode::SCREEN);
        assert_eq!(cast_mode_for(living, false), cast_mode::PRESENTATION);
        let kitchen = &sinks[1];
        assert_eq!(cast_mode_for(kitchen, true), cast_mode::REMOTE_PLAYBACK);
        let screen_only = CastSink {
            modes: cast_mode::SCREEN,
            ..living.clone()
        };
        assert_eq!(cast_mode_for(&screen_only, false), cast_mode::SCREEN);
    }

    #[test]
    fn a_new_dialog_resets_the_screen_choice() {
        let mut share = Share::new(media_share_fixture(Scene::Cast));
        let first = share.fixture.cast_dialog.as_ref().unwrap().id;
        share.set_cast_screen(first, true);
        assert!(share.cast_screen(first));
        share.fixture.show_cast_dialog();
        let second = share.fixture.cast_dialog.as_ref().unwrap().id;
        assert!(!share.cast_screen(second));
    }

    #[test]
    fn a_press_casts_and_stop_ends_the_route() {
        let mut share = Share::new(media_share_fixture(Scene::Cast));
        cast(&mut share, "living-room");
        let living = share.fixture.cast_dialog.as_ref().unwrap().sinks[0].clone();
        assert_eq!(living.state, SinkState::Connected);
        share.fixture.stop_casting(&living.route_id);
        assert_eq!(
            share.fixture.cast_dialog.as_ref().unwrap().sinks[0].state,
            SinkState::Available
        );
    }
}
