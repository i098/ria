// Ported from ardia apps/browser/src/components/import/Parts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts every import step shares: the title, the note, the error, the destination picker, the numbered access
//! steps, the `.zip` drop target and the password handoff.
//!
//! Changes from Ardia:
//! - `SectionHeader` of `settings/Form.tsx:99-118` is [`section_header`] here, with its title only, because the
//!   settings form is not ported yet.
//! - `SelectableCard dashed` (`settings/SelectableCard.tsx`) is drawn in [`file_drop`] with the same border and fill.
//! - A source icon file is not drawn: no provider reads app icons yet, so a source with `icon_path` shows as one
//!   without.
//! - The kit pop-up takes `&'static str` values, so [`DestinationProfile`] holds static ids and names.

use rune::{Align, El, FileDialogOptions, col, el, row, text};

use super::model::{self, APP, DestinationProfile};
use super::tokens::{borrowed, hx, import_layout, import_type};
use crate::ui::controls::{PickOption, PopUp, Push, PushKind};
use crate::ui::primitives::{Text, dot, spinner, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius, weight};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{use_theme, with_alpha};

/// `Title` (Parts.tsx:9-25): the heading, and a secondary line with an optional spinner before it.
pub fn title(heading: &str, subtitle: Option<&str>, spinning: bool) -> El {
    let theme = use_theme();
    let mut style = import_type::heading();
    style.weight = weight(WeightName::Bold);
    let mut block = col()
        .w_full()
        .mb(space::XXL)
        .child(text(heading).font(style).color(theme.text_primary).wrap());
    if let Some(subtitle) = subtitle {
        let line = row()
            .w_full()
            .items_center()
            .gap(space::M)
            .mt(space::S)
            .children(spinning.then(|| spinner(16.0)))
            .child(
                Text::new(subtitle)
                    .tone(|r| r.text_secondary)
                    .line_height(import_type::body_line())
                    .build()
                    .grow(1.0)
                    .shrink(),
            );
        block = block.child(line);
    }
    block
}

/// `Note` (Parts.tsx:27-33): a centred secondary line.
pub fn note(content: &str) -> El {
    el().w_full().mt(space::XXL).child(
        Text::new(content)
            .tone(|r| r.text_secondary)
            .build()
            .align(Align::Center)
            .w_full(),
    )
}

/// `ErrorText` (Parts.tsx:35-41): a caption in the destructive colour.
pub fn error_text(content: &str) -> El {
    el().key("import-error").mt(space::L).child(
        Text::new(content)
            .size(TypeSize::Caption)
            .tone(|r| r.destructive)
            .build(),
    )
}

/// `Spacer` (Parts.tsx:43-45): it takes the free room of a footer row.
pub fn spacer() -> El {
    el().grow(1.0)
}

/// `TargetPicker` (Parts.tsx:47-59): "Import into" and a profile pop-up, only when there is more than one profile.
pub fn target_picker<S: 'static>(target: &'static str, profiles: &[DestinationProfile]) -> El {
    if profiles.len() <= 1 {
        return el();
    }
    let theme = use_theme();
    let options = profiles
        .iter()
        .map(|p| PickOption::new(p.id, p.name))
        .collect();
    row()
        .items_center()
        .gap(space::M)
        .child(
            Text::new("Import into")
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(
            PopUp::new("import-target", target, options)
                .min_width(130.0)
                .accessibility_label("Import into")
                .build(&theme, |_: &mut S, id| model::set_import_target(id)),
        )
}

/// `SettingsSteps` (Parts.tsx:61-80): numbered steps, then the open button and Check Again.
pub fn settings_steps<S: 'static>(
    steps: &[String],
    open_title: &str,
    on_open: fn(),
    on_recheck: fn(),
) -> El {
    let theme = use_theme();
    let list = col()
        .gap(space::ML)
        .mb(space::XL)
        .children(steps.iter().enumerate().map(|(i, step)| {
            row()
                .items_center()
                .gap(space::ML)
                .child(step_badge(i + 1))
                .child(Text::new(step.clone()).build().shrink())
        }));
    let buttons = row()
        .items_center()
        .gap(space::ML)
        .child(
            Push::new(open_title)
                .kind(PushKind::Primary)
                .build(&theme, move |_: &mut S| on_open()),
        )
        .child(Push::new("Check Again").build(&theme, move |_: &mut S| on_recheck()));
    col().child(list).child(buttons)
}

/// `StepBadge` (Parts.tsx:82-89): the step number on a `rowHover` dot.
fn step_badge(number: usize) -> El {
    let theme = use_theme();
    dot(
        import_layout::STEP_BADGE,
        theme.row_hover,
        None,
        Some(
            Text::new(number.to_string())
                .size(TypeSize::Caption)
                .weight(WeightName::Semibold)
                .tone(|r| r.text_secondary)
                .build(),
        ),
    )
}

/// `FullDiskAccessSteps` (Parts.tsx:91-100).
pub fn full_disk_access_steps<S: 'static>() -> El {
    let steps = [
        "Click “Open Full Disk Access Settings” below".to_owned(),
        format!("Turn on {APP} in the list"),
        "Come back here: we'll continue automatically".to_owned(),
    ];
    settings_steps::<S>(
        &steps,
        "Open Full Disk Access Settings",
        model::open_full_disk_access_settings,
        model::recheck_access,
    )
}

/// `FileDrop` (Parts.tsx:102-129): a dashed card that takes a dropped `.zip` file or a chosen one. It shows the
/// selected look only while a file is over it.
pub fn file_drop<S: 'static>(over: bool) -> El {
    let theme = use_theme();
    let dashed = borrowed::DASHED_BORDER[usize::from(theme.dark)];
    let (border, fill) = if over {
        (
            theme.form_accent,
            Some(with_alpha(theme.form_accent, borrowed::SELECTED_ALPHA)),
        )
    } else {
        (with_alpha(hx(dashed.0), dashed.1), None)
    };
    let choose = Push::new("Choose .zip file")
        .build(&theme, |_: &mut S| {})
        .on_press_tx(|_: &mut S, tx| {
            let options = FileDialogOptions {
                title: "Choose .zip file".into(),
                ..Default::default()
            }
            .filter("Safari export", &["zip"]);
            tx.open_file(options, |_: &mut S, answer, _| {
                if let Ok(Some(path)) = answer {
                    model::import_safari_export(&path.to_string_lossy());
                }
            });
        });
    let mut card = col()
        .key("import-drop")
        .w_full()
        .h(import_layout::DROP_HEIGHT)
        .radius(radius(RadiusName::Panel))
        .border(borrowed::SELECTED_BORDER, border)
        .items_center()
        .justify_center()
        .gap(space::ML)
        .child(
            el().size(32.0, 32.0).center().child(symbol(
                "doc.zipper",
                24.0,
                WeightName::Regular,
                theme.text_secondary,
            )),
        )
        .child(
            Text::new("Choose .zip file or drag it here")
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(choose)
        .on_drop_files(|_: &mut S, files, _| {
            if let Some(file) = files.first() {
                model::import_safari_export(&file.to_string_lossy());
            }
        })
        .on_drop_hover(|_: &mut S, on, _| model::set_drop_over(on));
    if !over {
        card = card.border_dash(borrowed::DASH.0, borrowed::DASH.1);
    }
    if let Some(fill) = fill {
        card = card.fill(fill);
    }
    card
}

/// `Handoff` (Parts.tsx:134-150): the source icon when there is one, an arrow and the destination glyph, then the
/// lead and the detail, centred.
pub fn handoff(icon_path: Option<&str>, glyph: &str, lead: &str, detail: &str) -> El {
    let theme = use_theme();
    let icon = import_layout::APP_ICON;
    // shortcut: `icon_path` is not drawn until a provider reads app icons; see the module note.
    let _ = icon_path;
    let marks = row()
        .items_center()
        .gap(space::XL)
        .child(el().size(20.0, 20.0).center().child(symbol(
            "arrow.right",
            16.0,
            WeightName::Regular,
            theme.text_tertiary,
        )))
        .child(
            el().size(icon, icon)
                .center()
                .child(symbol(glyph, 30.0, WeightName::Regular, theme.icon)),
        );
    let centred = |t: Text| {
        t.build()
            .align(Align::Center)
            .max_w(import_layout::TEXT_MAX)
    };
    col()
        .w_full()
        .items_center()
        .mt(space::ML)
        .gap(space::XL)
        .child(marks)
        .child(centred(Text::new(lead).line_height(import_type::body_line())))
        .child(centred(
            Text::new(detail)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .line_height(import_type::small_line()),
        ))
}

/// `SectionHeader` (`settings/Form.tsx:99-118`, style `:164`) with a title only.
pub fn section_header(title: &str) -> El {
    el().w_full()
        .mt(space::XXL)
        .mb(space::S)
        .px(space::S)
        .child(Text::new(title).weight(WeightName::Semibold).build())
}
