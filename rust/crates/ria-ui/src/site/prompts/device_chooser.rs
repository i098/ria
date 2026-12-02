// Ported from ardia apps/browser/src/components/site/DeviceChooser.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DeviceChooser`: the Bluetooth, USB, HID and serial device list of a page request.
//!
//! Changes from Ardia:
//! - The chooser and its selected row live in the fixture tab of [`super::fixture`]; the selection keeps the id of
//!   its chooser, so a new request starts with none, as the `useEffect` on `chooser.id` does.
//! - An unavailable Connect is the kit pill's disabled state, which takes no press, in place of the 0.4 opacity
//!   and `pointerEvents="none"` wrapper.
//! - The message says Ria in place of Ardia.

use rune::{El, Key, KeyEvent, ScrollSpec, col, el, row};

use super::fixture::{self, DeviceChooser as Chooser, SitePrompts};
use super::parts::{admit, present};
use super::prompts::prompt_body;
use crate::ui::controls::{Lit, Pill, TextButton, TextLook};
use crate::ui::floating::popover::panel;
use crate::ui::floating::{MenuRow, Popover, PopoverWidth};
use crate::ui::primitives::{Text, spinner, symbol};
use crate::ui::theme::{TypeSize, WeightName, capsule, space, use_theme};

pub const DEVICE_CHOOSER_WIDTH: PopoverWidth = PopoverWidth::M;
const SIGNAL_BAR: f32 = 2.5;
const CHECK_GLYPH: f32 = 16.0;
const SPINNER: f32 = 14.0;
const LIST_HEIGHT: f32 = 200.0;

/// `Signal` (`DeviceChooser.tsx:12-20`): four bars, lit up to `level`.
fn signal(level: i32) -> El {
    let color = use_theme().icon;
    row()
        .gap(space::XXS)
        .items_end()
        .h(11.0)
        .children((0..4).map(|i| {
            el().size(SIGNAL_BAR, 3.0 + i as f32 * SIGNAL_BAR)
                .radius(capsule(SIGNAL_BAR))
                .fill(color)
                .opacity(if i < level { 1.0 } else { 0.25 })
        }))
}

/// `OptionRow` (`DeviceChooser.tsx:22-44`): a press selects the row, a double press connects it.
fn option_row<S: 'static>(c: &Chooser, index: usize, selected: bool) -> El {
    let o = &c.options[index];
    let theme = use_theme();
    let detail = if o.connected {
        Some("Connected")
    } else if o.paired {
        Some("Paired")
    } else {
        None
    };
    let mut accessory = row().gap(space::S).items_center();
    if let Some(detail) = detail {
        accessory = accessory.child(
            Text::new(detail)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        );
    }
    if selected {
        accessory = accessory.child(el().size(CHECK_GLYPH, CHECK_GLYPH).center().child(symbol(
            "checkmark",
            11.0,
            WeightName::Semibold,
            theme.accent,
        )));
    }
    let mut row = MenuRow::new(o.name.clone())
        .selected(selected)
        .accessory(accessory);
    if c.show_signal {
        row = row.leading(signal(o.signal));
    }
    let id = c.id;
    row.action(move |row| {
        row.on_press(move |_: &mut S| fixture::with(|p| p.select_device(index)))
            .on_double_press(move |_: &mut S| choose(id, Some(index)))
    })
    .build()
}

/// `choose` (`DeviceChooser.tsx:59-62`), behind the input guard: a scan-only chooser answers -1, else the row.
fn choose(id: u32, index: Option<usize>) {
    if !admit("device") {
        return;
    }
    fixture::with(|p| {
        let Some(c) = p.device.as_ref().filter(|c| c.id == id) else {
            return;
        };
        if c.both_buttons_enabled {
            p.choose_device(id, -1);
        } else if let Some(i) = index.or_else(|| p.device_selected()) {
            p.choose_device(id, i32::try_from(i).unwrap_or(i32::MAX));
        }
    });
}

/// Whether Connect may act (`DeviceChooser.tsx:56-58`): a scan-only chooser always, else with a valid selected row;
/// never while Bluetooth is off or not allowed.
pub fn connect_available(c: &Chooser, selected: Option<usize>) -> bool {
    let blocked = c.adapter_off || c.unauthorized;
    let valid = c.both_buttons_enabled || selected.is_some_and(|i| i < c.options.len());
    valid && !blocked
}

/// `Notice` (`DeviceChooser.tsx:141-154`).
fn notice<S: 'static>(icon: &str, message: &str, link: Option<(&str, u32)>) -> El {
    let theme = use_theme();
    let mut text = col().gap(space::XS).grow(1.0).min_w(0.0).child(
        Text::new(message)
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .build(),
    );
    if let Some((title, id)) = link {
        text = text.child(TextButton::new(title).look(TextLook::Link).build(
            &theme,
            &Lit::new(false),
            move |_: &mut S| fixture::with(|p| p.open_bluetooth_settings(id)),
        ));
    }
    row()
        .gap(space::M)
        .py(space::S)
        .child(el().size(18.0, 18.0).center().child(symbol(
            icon,
            13.0,
            WeightName::Regular,
            theme.text_secondary,
        )))
        .child(text)
}

/// The list and its status line (`DeviceChooser.tsx:80-117`).
fn list<S: 'static>(c: &Chooser, selected: Option<usize>) -> El {
    let theme = use_theme();
    let rows = (0..c.options.len()).map(|i| option_row::<S>(c, i, selected == Some(i)));
    let mut status = row().gap(space::M).items_center().min_h(22.0);
    if c.refreshing {
        status = status.child(spinner(SPINNER)).child(
            Text::new(c.scanning_text.clone())
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        );
    } else {
        if c.options.is_empty() {
            status = status.child(
                Text::new(c.no_options_text.clone())
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build(),
            );
        }
        if c.can_refresh {
            let id = c.id;
            status = status.child(TextButton::new("Scan Again").look(TextLook::Link).build(
                &theme,
                &Lit::new(false),
                move |_: &mut S| fixture::with(|p| p.rescan(id)),
            ));
        }
    }
    col()
        .w_full()
        .child(
            col()
                .mx(-panel::INSET)
                .max_h(LIST_HEIGHT)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .gap(space::XXS)
                .children(rows),
        )
        .child(status)
}

/// `DeviceChooser` (`DeviceChooser.tsx:50-137`).
pub fn device_chooser<S: 'static>(p: &SitePrompts, left: f32, top: f32) -> Option<El> {
    let c = p.device.as_ref()?;
    let id = c.id;
    present("device", &id.to_string());
    let selected = p.device_selected();
    let scanning = c.both_buttons_enabled;
    let available = connect_available(c, selected);
    let body = chooser_body::<S>(c, selected);
    let icon = if c.show_signal || scanning {
        "dot.radiowaves.left.and.right"
    } else {
        "cable.connector"
    };
    let theme = use_theme();
    let cancel = move |_: &mut S| fixture::with(|p| p.cancel_chooser(id));
    let cancel_label = label_or(&c.cancel_label, "Cancel");
    let ok_label = label_or(&c.ok_label, "Connect");
    let content = prompt_body(
        &[icon],
        None,
        &c.title,
        None,
        body,
        vec![
            Pill::prompt(cancel_label).build(&theme, cancel),
            Pill::prompt(ok_label)
                .primary(true)
                .disabled(!available)
                .build(&theme, move |_: &mut S| choose(id, None)),
        ],
    );
    Some(
        Popover::<S>::new(DEVICE_CHOOSER_WIDTH, top)
            .left(left)
            .build(&format!("device-chooser-{id}"), || {
                el().w_full()
                    .focusable(true)
                    .on_key(move |_: &mut S, key: &KeyEvent, _| on_key(id, available, &key.key))
                    .child(content)
            }),
    )
}

/// The chooser's own label, else the default.
fn label_or<'a>(label: &'a str, default: &'a str) -> &'a str {
    if label.is_empty() { default } else { label }
}

/// Escape cancels and Return connects (`DeviceChooser.tsx:64-73`); both stop there.
fn on_key(id: u32, available: bool, key: &Key) -> bool {
    match key {
        Key::Escape => fixture::with(|p| p.cancel_chooser(id)),
        Key::Enter if available => choose(id, None),
        Key::Enter => {}
        _ => return false,
    }
    true
}

/// The body under the title (`DeviceChooser.tsx:80-117`): a notice when Bluetooth is denied or off, nothing for a
/// scan-only chooser, else the list.
fn chooser_body<S: 'static>(c: &Chooser, selected: Option<usize>) -> Option<El> {
    if c.unauthorized {
        Some(notice::<S>(
            "lock",
            "Ria needs access to Bluetooth to find devices.",
            Some(("Open Bluetooth Settings", c.id)),
        ))
    } else if c.adapter_off {
        Some(notice::<S>(
            "antenna.radiowaves.left.and.right.slash",
            "Bluetooth is turned off. Turn it on to find devices.",
            None,
        ))
    } else if c.both_buttons_enabled {
        None
    } else {
        Some(list::<S>(c, selected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::prompts::fixture::{Scene, raise, site_prompts_fixture};

    #[test]
    fn connect_needs_a_valid_row_and_bluetooth() {
        let mut p = site_prompts_fixture();
        raise(&mut p, Scene::DevicesReady, 1);
        let c = p.device.clone().unwrap();
        assert!(!connect_available(&c, None));
        assert!(connect_available(&c, Some(0)));
        assert!(!connect_available(&c, Some(c.options.len())));
        raise(&mut p, Scene::DevicesOff, 2);
        assert!(!connect_available(p.device.as_ref().unwrap(), Some(0)));
        raise(&mut p, Scene::DevicesScanOnly, 3);
        assert!(connect_available(p.device.as_ref().unwrap(), None));
    }
}
