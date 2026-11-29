// Ported from ardia apps/browser/src/components/onboarding/SetupCodeOutro.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SetupCodeOutro`: the setup code in a dashed card, Done, and Download & Copy, which shows "Copied, downloading"
//! for 2400 ms. The preview pane lists the picked lines.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`outro_code`] stands for
//!   `onboardingSetupCode` of `state/presets/actions`: a fixed sample code and its lines. A store reads
//!   `state/presets` here later.
//! - [`download_request`] stands for `requestAppDownload` of `platform/webDemo`: it counts the request
//!   ([`download_requests`]) and makes no network call.
//! - `copySetupCode` is Rune's clipboard write (`Tx::copy`).
//! - `SetupLines` (`SetupLines.tsx`) is drawn here, as the source step that owns it is not ported yet.
//! - The 2400 ms timer is a Rune wake: the button asks Rune to wake when its label goes back.

use std::cell::Cell;
use std::time::{Duration, Instant};

use rune::{Cx, El, Tx, col, el, row, text};

use super::finish;
use super::outro_step::app_icon;
use crate::host::Host;
use crate::onboarding::frame::buttons::secondary_button;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::parts::colors;
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::tokens::{OnboardingColors, onboarding_type};
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{
    RadiusName, TypeSize, font, line_height, radius, space, use_theme, with_mono,
};

/// `COPIED_FOR_MS` (SetupCodeOutro.tsx:13).
const COPIED_FOR: Duration = Duration::from_millis(2400);
/// `CARD_WIDTH` (SetupLines.tsx:10).
const LINES_CARD_WIDTH: f32 = 260.0;
/// The size of the app icon over the lines (SetupLines.tsx:16).
const LINES_ICON: f32 = 72.0;

thread_local! {
    /// When Download & Copy was pressed (`copied`).
    static COPIED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// The download requests of this run.
    static REQUESTS: Cell<u32> = const { Cell::new(0) };
}

/// A setup code and the lines that describe it (`onboardingSetupCode`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupCode {
    pub code: String,
    pub lines: Vec<String>,
}

/// Placeholder for `onboardingSetupCode` (actions.ts:25-28): the code of the six lines below, as
/// `encodeSetupCode` writes it (`setupCode.ts:114-126`): preset `dia`, tabs and address in the sidebar, ⌘T opens the
/// command bar, always dark, plum, and the first three pin sites.
pub fn outro_code() -> SetupCode {
    SetupCode {
        code: "ardia1-p1t0a1n1e2x0f7-np".into(),
        lines: [
            "Tabs in the sidebar",
            "Address in the sidebar",
            "⌘T opens the command bar",
            "Always dark",
            "Plum theme",
            "3 apps pinned",
        ]
        .map(String::from)
        .to_vec(),
    }
}

/// Placeholder for `requestAppDownload` (webDemo.ts:3): records the request, with no network call.
pub fn download_request() {
    REQUESTS.set(REQUESTS.get() + 1);
    eprintln!("ria-ui: app download requested (placeholder: no network call)");
}

/// The download requests of this run.
pub fn download_requests() -> u32 {
    REQUESTS.get()
}

/// The time left of the "Copied, downloading" label at `now`; `None` once it is over.
fn copied_left(now: Instant) -> Option<Duration> {
    COPIED_AT
        .get()
        .and_then(|at| COPIED_FOR.checked_sub(now.duration_since(at)))
        .filter(|left| !left.is_zero())
}

/// `SetupCodeOutro` (SetupCodeOutro.tsx:15-54).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let c = colors();
    let SetupCode { code, lines } = outro_code();
    let left = copied_left(Instant::now());

    let mut actions = StepActions::<S>::new(|s: &mut S| finish(s, false));
    actions.icon = Some("arrow.right".into());
    actions.continue_title = "Done".into();
    let mut buttons = actions.build();
    buttons.push(copy_button::<S>(code.clone(), left));

    let card = ChoiceCard::new(radius(RadiusName::Panel))
        .dashed(true)
        .build(
            col().py(space::XL).px(space::XL).child(
                text(code.clone())
                    .font(with_mono(font(TypeSize::Body)).lh(prose_line_height::body()))
                    .color(c.title)
                    .selectable(true)
                    .label(format!("Setup code {code}"))
                    .wrap(),
            ),
        );
    let body = col().gap(space::XL).child(card).child(
        text("It holds your layout, look and pinned apps. Search and privacy you pick in Ardia itself.")
            .font(font(TypeSize::Small).lh(prose_line_height::small()))
            .color(c.row_subtitle)
            .wrap()
            .shrink(),
    );
    let mut layout = StepLayout::new(
        "Your setup code",
        body,
        buttons,
        setup_lines::<S>(&c, "You picked:", &lines),
    );
    layout.subtitle = Some(
        "Paste it into Ardia after you download it, on its first screen or in Settings › General. Ardia sets itself up just like this."
            .into(),
    );
    layout.build(cx)
}

/// Download & Copy (SetupCodeOutro.tsx:26-30, :39): copies the code, requests the download, and shows "Copied,
/// downloading" until `left` has passed. The key holds the time left, so a wake that comes early asks again.
fn copy_button<S: Host>(code: String, left: Option<Duration>) -> El {
    let title = if left.is_some() {
        "Copied, downloading"
    } else {
        "Download & Copy"
    };
    let button = secondary_button::<S>("onboarding-download-copy", title, true, |_: &mut S| {})
        .on_press_tx(move |_: &mut S, tx: &mut Tx| {
            tx.copy(code.clone());
            download_request();
            COPIED_AT.set(Some(Instant::now()));
            tx.wake_after(COPIED_FOR);
        });
    match left {
        Some(left) => el()
            .key(format!("onboarding-copied-{}", left.as_micros()))
            .on_visible(move |_: &mut S, shown, tx: &mut Tx| {
                if shown {
                    tx.wake_after(left);
                }
            })
            .child(button),
        None => button,
    }
}

/// `SetupLines` (SetupLines.tsx:12-32): the app icon over a card of checked lines.
fn setup_lines<S: Host>(c: &OnboardingColors, heading: &str, lines: &[String]) -> El {
    let theme = use_theme();
    let rows = lines.iter().map(|line| {
        row()
            .items_start()
            .gap(space::M)
            .child(
                Checkbox::new(true)
                    .look(CheckLook::Ring)
                    .size(CheckSize::S)
                    .build(&theme, None::<fn(&mut S, bool, ClickModifiers)>),
            )
            .child(
                text(line.clone())
                    .font(onboarding_type::body_compact().lh(prose_line_height::small()))
                    .color(c.title)
                    .wrap()
                    .shrink()
                    .grow(1.0),
            )
    });
    let card = ChoiceCard::new(radius(RadiusName::Sheet))
        .plain(true)
        .fill(c.card)
        .build(
            col()
                .w(LINES_CARD_WIDTH)
                .padding(space::XL)
                .gap(space::M)
                .child(
                    text(heading.to_owned())
                        .font(font(TypeSize::Caption).lh(line_height(TypeSize::Caption)))
                        .color(c.subtitle),
                )
                .children(rows),
        );
    col()
        .items_center()
        .gap(space::XXXL)
        .child(app_icon(LINES_ICON))
        .child(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copied_label_lasts_2400_ms() {
        let at = Instant::now();
        COPIED_AT.set(Some(at));
        assert_eq!(copied_left(at), Some(COPIED_FOR));
        assert_eq!(
            copied_left(at + Duration::from_millis(2000)),
            Some(Duration::from_millis(400))
        );
        assert_eq!(copied_left(at + COPIED_FOR), None);
        COPIED_AT.set(None);
        assert_eq!(copied_left(at), None);
    }
}
