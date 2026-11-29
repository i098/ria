// Ria original, no Ardia source.

//! The gallery of the kit controls: each control in each of its states, on the dark and the light theme. A page
//! keeps a [`Gallery`] in its state and builds [`Gallery::view`] each frame.

use rune::{El, TextEdit, col, el, row, text};

use super::button::{IconButton, IconLook, IconSize, Lit, TextButton, TextLook};
use super::button_kinds::{Close, CloseLook, Pill, PillSize, Push, PushKind, Stepper};
use super::field::{FieldKeys, SearchField, SearchLook, TextField};
use super::pick::{CheckLook, CheckSize, Checkbox, PickOption, PopUp};
use super::radio::{RadioLook, radio};
use super::segment::{SegmentOption, Segmented};
use super::switch::{Knob, Switch, SwitchKind};
use crate::ui::theme::Theme;
use crate::ui::theme::look;
use crate::ui::theme::tokens::space;

const CAPTION_WIDTH: f32 = 90.0;
const SAMPLE_HEIGHT: f32 = 32.0;
/// The ids of the gallery's pop-ups and segmented controls, per theme: Rune matches each by id, once per window.
const IDS: [[&str; 4]; 2] = [
    [
        "gallery-dark-popup",
        "gallery-dark-popup-off",
        "gallery-dark-text",
        "gallery-dark-images",
    ],
    [
        "gallery-light-popup",
        "gallery-light-popup-off",
        "gallery-light-text",
        "gallery-light-images",
    ],
];

/// The gallery's state: the value of each control that changes. Each switch has its own [`Knob`], and each group of
/// buttons that shows a hover fill its own [`Lit`].
pub struct Gallery {
    pub toggles: [bool; 2],
    pub panel_toggle: bool,
    /// The chosen segment of the form radio pair.
    pub radio: usize,
    pub segment: &'static str,
    pub image_segment: &'static str,
    pub query: TextEdit,
    pub empty_query: TextEdit,
    pub bare_query: TextEdit,
    pub name: TextEdit,
    pub invalid: TextEdit,
    pub secret: TextEdit,
    pub notes: TextEdit,
    /// How often the search field reported Enter.
    pub submits: usize,
    pub popup: &'static str,
    pub checks: [bool; 2],
    pub knobs: [Knob; 6],
    pub lit: [Lit; 2],
}

impl Default for Gallery {
    fn default() -> Self {
        Self::new()
    }
}

impl Gallery {
    pub fn new() -> Self {
        Gallery {
            toggles: [false, true],
            panel_toggle: true,
            radio: 0,
            segment: "list",
            image_segment: "list",
            query: TextEdit::new("switch"),
            empty_query: TextEdit::new(""),
            bare_query: TextEdit::new(""),
            name: TextEdit::new("Ada Lovelace"),
            invalid: TextEdit::new("ada@"),
            secret: TextEdit::new("hunter2"),
            notes: TextEdit::new(""),
            submits: 0,
            popup: "base",
            checks: [true, false],
            knobs: Default::default(),
            lit: Default::default(),
        }
    }

    /// The dark sheet over the light sheet.
    pub fn view(&self) -> El {
        col()
            .gap(space::L)
            .child(sheet(true, self))
            .child(sheet(false, self))
    }
}

/// One theme's controls, in a group per control kind.
fn sheet(dark: bool, gallery: &Gallery) -> El {
    let theme = crate::ui::theme::theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
    let roles = &theme.roles;
    let ids = IDS[usize::from(!dark)];
    col()
        .gap(space::L)
        .padding(space::L)
        .fill(roles.panel)
        .radius(look::radius(look::RadiusName::Tile))
        .child(
            text(if dark { "Dark" } else { "Light" })
                .font(super::font(
                    look::TypeSize::Title,
                    look::WeightName::Semibold,
                ))
                .color(roles.text_primary),
        )
        .child(group("Switches", &theme, switches(&theme, gallery)))
        .child(group("Radios", &theme, radios(&theme, gallery)))
        .child(group("Segments", &theme, segments(&theme, gallery, ids)))
        .child(group("Fields", &theme, fields(&theme, gallery)))
        .child(group("Pop-up", &theme, popups(&theme, gallery, ids)))
        .child(group("Checks", &theme, checks(&theme, gallery)))
        .child(group("Buttons", &theme, buttons(&theme, gallery)))
}

/// A caption beside a row of samples.
fn group(caption: &str, theme: &Theme, samples: El) -> El {
    let roles = &theme.roles;
    row()
        .items_start()
        .gap(space::M)
        .child(
            el().w(CAPTION_WIDTH).py(space::S).child(
                text(caption)
                    .font(super::font(
                        look::TypeSize::Caption,
                        look::WeightName::Regular,
                    ))
                    .color(roles.text_secondary),
            ),
        )
        .child(samples)
}

/// One control in a fixed-height box, under a short caption.
fn sample(caption: impl Into<String>, theme: &Theme, control: El) -> El {
    let roles = &theme.roles;
    col()
        .items_center()
        .gap(space::XS)
        .child(el().h(SAMPLE_HEIGHT).center_y().child(control))
        .child(
            text(caption)
                .font(super::font(
                    look::TypeSize::Caption,
                    look::WeightName::Regular,
                ))
                .color(roles.text_tertiary),
        )
}

/// A row of samples with room between them.
fn samples(items: Vec<El>) -> El {
    items
        .into_iter()
        .fold(row().items_start().gap(space::L), |row, item| {
            row.child(item)
        })
}

fn switches(theme: &Theme, gallery: &Gallery) -> El {
    samples(vec![
        sample(
            "Off",
            theme,
            Switch::new(gallery.toggles[0]).build(
                theme,
                &gallery.knobs[0],
                |g: &mut Gallery, on| g.toggles[0] = on,
            ),
        ),
        sample(
            "On",
            theme,
            Switch::new(gallery.toggles[1]).build(
                theme,
                &gallery.knobs[1],
                |g: &mut Gallery, on| g.toggles[1] = on,
            ),
        ),
        sample(
            "Asks first",
            theme,
            Switch::new(gallery.panel_toggle).asks_first().build(
                theme,
                &gallery.knobs[2],
                |g: &mut Gallery, on| g.panel_toggle = on,
            ),
        ),
        sample(
            "Panel, off",
            theme,
            Switch::new(false).kind(SwitchKind::Panel).build(
                theme,
                &gallery.knobs[3],
                |_: &mut Gallery, _| {},
            ),
        ),
        sample(
            "Panel, on",
            theme,
            Switch::new(true).kind(SwitchKind::Panel).build(
                theme,
                &gallery.knobs[4],
                |_: &mut Gallery, _| {},
            ),
        ),
        sample(
            "Disabled",
            theme,
            Switch::new(true)
                .disabled(true)
                .label("Notifications")
                .build(theme, &gallery.knobs[5], |_: &mut Gallery, _| {}),
        ),
    ])
}

fn radios(theme: &Theme, gallery: &Gallery) -> El {
    samples(vec![
        sample(
            "Form a",
            theme,
            radio(theme, gallery.radio == 0, RadioLook::Form),
        ),
        sample(
            "Form b",
            theme,
            radio(theme, gallery.radio == 1, RadioLook::Form),
        ),
        sample("Compact", theme, radio(theme, false, RadioLook::Compact)),
        sample("Compact, on", theme, radio(theme, true, RadioLook::Compact)),
        sample("Ring", theme, radio(theme, false, RadioLook::Ring)),
        sample("Ring, on", theme, radio(theme, true, RadioLook::Ring)),
    ])
}

fn segments(theme: &Theme, gallery: &Gallery, ids: [&'static str; 4]) -> El {
    let titles = ["List", "Grid", "Map"];
    let text_options: Vec<SegmentOption> = ["list", "grid", "map"]
        .iter()
        .zip(titles)
        .map(|(value, title)| SegmentOption::new(value, title))
        .collect();
    let image_options: Vec<SegmentOption> = ["list", "grid", "map"]
        .iter()
        .zip(titles)
        .map(|(value, title)| SegmentOption::new(value, title).image("square.grid.2x2"))
        .collect();
    samples(vec![
        sample(
            "Text, fill",
            theme,
            el().w(220.0).child(
                Segmented::new(ids[2], text_options, gallery.segment)
                    .fill()
                    .build(theme, |g: &mut Gallery, value| g.segment = value),
            ),
        ),
        sample(
            "Images",
            theme,
            Segmented::new(ids[3], image_options, gallery.image_segment)
                .build(theme, |g: &mut Gallery, value| g.image_segment = value),
        ),
    ])
}

fn fields(theme: &Theme, gallery: &Gallery) -> El {
    // The search field reports Enter and takes the arrows: Down and Up move the form radio pair (Field.tsx:94-96).
    let keys = FieldKeys {
        submit: Some(Box::new(|g: &mut Gallery, _, _| g.submits += 1)),
        arrow: Some(Box::new(|g: &mut Gallery, step, _| {
            g.radio = (g.radio + usize::try_from(step).unwrap_or(1)) % 2
        })),
        ..FieldKeys::default()
    };
    samples(vec![
        sample(
            format!("Search, Enter x{}", gallery.submits),
            theme,
            SearchField::new(&gallery.query, |g: &mut Gallery| &mut g.query, "Search")
                .width(220.0)
                .keys(keys)
                .build(theme),
        ),
        sample(
            "Search, empty",
            theme,
            SearchField::new(
                &gallery.empty_query,
                |g: &mut Gallery| &mut g.empty_query,
                "Search",
            )
            .width(160.0)
            .autofocus()
            .build(theme),
        ),
        sample(
            "Bare",
            theme,
            SearchField::new(
                &gallery.bare_query,
                |g: &mut Gallery| &mut g.bare_query,
                "Filter",
            )
            .look(SearchLook::Bare)
            .width(140.0)
            .build(theme),
        ),
        sample(
            "Text",
            theme,
            TextField::new(&gallery.name, |g: &mut Gallery| &mut g.name, "Name")
                .width(180.0)
                .build(theme),
        ),
        sample(
            "Invalid",
            theme,
            TextField::new(&gallery.invalid, |g: &mut Gallery| &mut g.invalid, "Email")
                .width(140.0)
                .invalid()
                .build(theme),
        ),
        sample(
            "Secure",
            theme,
            TextField::new(&gallery.secret, |g: &mut Gallery| &mut g.secret, "Password")
                .width(140.0)
                .secure()
                .build(theme),
        ),
        sample(
            "Disabled",
            theme,
            TextField::new(&gallery.name, |g: &mut Gallery| &mut g.name, "Name")
                .width(180.0)
                .disabled()
                .build(theme),
        ),
        sample(
            "Multiline",
            theme,
            TextField::new(&gallery.notes, |g: &mut Gallery| &mut g.notes, "Notes")
                .width(220.0)
                .multiline()
                .build(theme),
        ),
    ])
}

fn popups(theme: &Theme, gallery: &Gallery, ids: [&'static str; 4]) -> El {
    let options = || {
        vec![
            PickOption::new("base", "Base"),
            PickOption::new("dark", "Dark").separator(),
            PickOption::new("light", "Light"),
        ]
    };
    samples(vec![
        sample(
            "Pop-up",
            theme,
            PopUp::new(ids[0], gallery.popup, options())
                .build(theme, |g: &mut Gallery, value| g.popup = value),
        ),
        sample(
            "Disabled",
            theme,
            PopUp::new(ids[1], "base", options())
                .disabled()
                .build(theme, |_: &mut Gallery, _| {}),
        ),
    ])
}

fn checks(theme: &Theme, gallery: &Gallery) -> El {
    samples(vec![
        sample(
            "Off",
            theme,
            Checkbox::new(gallery.checks[1])
                .label("Open at login")
                .build(theme, Some(|g: &mut Gallery, on, _| g.checks[1] = on)),
        ),
        sample(
            "On",
            theme,
            Checkbox::new(gallery.checks[0])
                .label("Show icons")
                .build(theme, Some(|g: &mut Gallery, on, _| g.checks[0] = on)),
        ),
        sample(
            "Mixed",
            theme,
            Checkbox::new(false)
                .mixed()
                .label("Some")
                .build(theme, Some(|_: &mut Gallery, _, _| {})),
        ),
        sample(
            "Disabled",
            theme,
            Checkbox::new(true).disabled().label("Locked").build(
                theme,
                None::<fn(&mut Gallery, bool, super::button::ClickModifiers)>,
            ),
        ),
        sample(
            "Ring s",
            theme,
            Checkbox::new(false)
                .look(CheckLook::Ring)
                .size(CheckSize::S)
                .build(
                    theme,
                    None::<fn(&mut Gallery, bool, super::button::ClickModifiers)>,
                ),
        ),
        sample(
            "Ring m, on",
            theme,
            Checkbox::new(true).look(CheckLook::Ring).build(
                theme,
                None::<fn(&mut Gallery, bool, super::button::ClickModifiers)>,
            ),
        ),
    ])
}

fn buttons(theme: &Theme, gallery: &Gallery) -> El {
    samples(vec![
        sample(
            "Toolbar",
            theme,
            IconButton::new("arrow.left").toolbar().build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "Field",
            theme,
            IconButton::new("xmark").look(IconLook::Field).build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "S",
            theme,
            IconButton::new("plus").size(IconSize::S).build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "L",
            theme,
            IconButton::new("gear").size(IconSize::L).build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "Active",
            theme,
            IconButton::new("bookmark.fill").active(true).build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "Disabled",
            theme,
            IconButton::new("trash").disabled(true).build(
                theme,
                &gallery.lit[0],
                |_: &mut Gallery, _| {},
                None,
            ),
        ),
        sample(
            "Panel",
            theme,
            TextButton::new("Done").look(TextLook::Panel).build(
                theme,
                &gallery.lit[1],
                |_: &mut Gallery| {},
            ),
        ),
        sample(
            "Link",
            theme,
            TextButton::new("Learn more").look(TextLook::Link).build(
                theme,
                &gallery.lit[1],
                |_: &mut Gallery| {},
            ),
        ),
        sample(
            "Stepper",
            theme,
            Stepper::new("minus", "Zoom out").build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Chip",
            theme,
            Pill::chip("Chip").build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Primary chip",
            theme,
            Pill::chip("Primary")
                .primary(true)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Go",
            theme,
            Pill::prompt("Go")
                .primary(true)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "XL",
            theme,
            Pill::chip("Size XL")
                .size(PillSize::Xl)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Close",
            theme,
            Close::new(CloseLook::Panel).build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "On art",
            theme,
            Close::new(CloseLook::Art).build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "HUD",
            theme,
            Close::new(CloseLook::Hud).build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Push",
            theme,
            Push::new("Cancel").build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Primary",
            theme,
            Push::new("OK")
                .kind(PushKind::Primary)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Destructive",
            theme,
            Push::new("Delete")
                .kind(PushKind::Destructive)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Plain",
            theme,
            Push::new("Skip")
                .kind(PushKind::Plain)
                .build(theme, |_: &mut Gallery| {}),
        ),
        sample(
            "Disabled",
            theme,
            Push::new("Off")
                .disabled(true)
                .build(theme, |_: &mut Gallery| {}),
        ),
    ])
}
