// Ported from ardia apps/browser/src/components/ui/Dialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The dialog (A-022): a sheet over a scrim, its keys, the settings `Sheet`, and its title and action rows.
//!
//! Changes from Ardia:
//! - A dialog with a dismissal is Rune's modal: Escape and, when the backdrop closes it, a press outside the
//!   sheet dismiss it, focus stays inside it, and focus goes back where it was when it closes. So `restoreFocus`
//!   has no port, and Escape needs no `DialogKeys`.
//! - Enter submits through an `on_key` on the frame, which takes focus when the dialog opens (`autofocus`).
//! - The animated dialog fades its scrim and scales its sheet with Rune transitions of a 150 ms spring; the
//!   timing curve is dropped (see [`super::popover::timing_spring`]).
//! - `maxHeight: "90%"` has no port: Rune sizes in points. A [`Dialog::fit`] sheet keeps a margin from the top
//!   and bottom of the layer instead and shrinks to fit between them.

use rune::{El, Key, SpringPair, Transition, Tx, col, el, row};

use super::panel::Panel;
use super::popover::timing_spring;
use crate::ui::motion::duration;
use crate::ui::primitives::Text;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, look, radius, shadow, sheet_width, space, use_theme,
};

/// The width of a dialog (`sheetWidth`, tokens.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSize {
    Xs,
    S,
    M,
    L,
    Xl,
}

impl SheetSize {
    pub fn points(self) -> f32 {
        match self {
            SheetSize::Xs => sheet_width::XS,
            SheetSize::S => sheet_width::S,
            SheetSize::M => sheet_width::M,
            SheetSize::L => sheet_width::L,
            SheetSize::Xl => sheet_width::XL,
        }
    }
}

/// Where a placed dialog sits in the layer: the edges it is pinned to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub top: Option<f32>,
    pub left: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
}

/// The margin a [`Dialog::fit`] sheet keeps from the top and bottom of its layer.
/// shortcut: a fixed 5% of an 800 point window, when Rune sizes in fractions of a height use 90% of the layer.
pub const SHEET_MARGIN: f32 = 40.0;

const SCALE_FROM: f32 = 0.96;
const FRAME_KEY: &str = "dialog-frame";

type Handler<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// `Dialog` (`Dialog.tsx:11-82`).
pub struct Dialog<S> {
    width: SheetSize,
    pad: f32,
    on_dismiss: Option<Handler<S>>,
    on_submit: Option<Handler<S>>,
    animated: bool,
    fit: bool,
    place: Option<Place>,
    backdrop_closes: bool,
}

impl<S: 'static> Dialog<S> {
    pub fn new(width: SheetSize) -> Dialog<S> {
        Dialog {
            width,
            pad: space::XXL,
            on_dismiss: None,
            on_submit: None,
            animated: false,
            fit: false,
            place: None,
            backdrop_closes: true,
        }
    }
    /// The padding inside the sheet, 20 points by default.
    pub fn pad(mut self, points: f32) -> Self {
        self.pad = points;
        self
    }
    /// Runs on Escape, and on a press outside the sheet while the backdrop closes the dialog.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(f));
        self
    }
    /// Runs on Enter while the dialog's frame itself has focus.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }
    /// Fades the scrim in and scales the sheet up from 0.96 as it opens.
    pub fn animated(mut self, on: bool) -> Self {
        self.animated = on;
        self
    }
    /// Shrinks the sheet to fit [`SHEET_MARGIN`] inside the top and bottom of the layer.
    pub fn fit(mut self, on: bool) -> Self {
        self.fit = on;
        self
    }
    /// Pins the sheet at `place` without a scrim; a press anywhere outside it dismisses it.
    pub fn place(mut self, place: Place) -> Self {
        self.place = Some(place);
        self
    }
    pub fn backdrop_closes(mut self, on: bool) -> Self {
        self.backdrop_closes = on;
        self
    }

    /// The dialog over the whole layer, keyed `key`, with `content` in its sheet.
    pub fn build(self, key: &str, content: impl FnOnce() -> El) -> El {
        let theme = use_theme();
        let mut sheet = Panel::new(radius(RadiusName::Sheet))
            .shadow(shadow::DIALOG)
            .build()
            .w(self.width.points())
            .padding(self.pad)
            .child(content());
        if let Some(submit) = self.on_submit {
            sheet = sheet
                .key(FRAME_KEY)
                .focusable(true)
                .autofocus()
                .no_focus_ring()
                .on_key(move |s: &mut S, ev, tx| {
                    let on_frame = tx.focused().is_some_and(|k| k.ends_with(FRAME_KEY));
                    if ev.key == Key::Enter && on_frame {
                        submit(s, tx);
                        return true;
                    }
                    false
                });
        }
        let outside = self.place.is_some() || self.backdrop_closes;
        if let Some(dismiss) = self.on_dismiss {
            sheet = sheet.modal_tx(outside, move |s: &mut S, tx| dismiss(s, tx));
        }
        let layer = el()
            .key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        if let Some(p) = self.place {
            return layer.child(sheet.pin(p.left, p.top, p.right, p.bottom));
        }
        let mut scrim = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(theme.scrim);
        let spring = SpringPair::new(timing_spring(duration::BASE), timing_spring(duration::BASE));
        if self.animated {
            scrim = scrim.transition(Transition::opacity().springs(spring));
            sheet = sheet.transition(Transition::scale(SCALE_FROM).springs(spring));
        }
        let centered = if self.fit {
            col()
                .pin(Some(0.0), Some(SHEET_MARGIN), Some(0.0), Some(SHEET_MARGIN))
                .center()
                .child(sheet.min_h(0.0).shrink())
        } else {
            col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(sheet)
        };
        layer.child(scrim).child(centered)
    }
}

/// `Sheet` (`Dialog.tsx:107-113`): a dialog that fits the layer, closed by `on_close`.
pub fn sheet<S: 'static>(
    size: SheetSize,
    backdrop_closes: bool,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
) -> Dialog<S> {
    Dialog::new(size)
        .fit(true)
        .backdrop_closes(backdrop_closes)
        .on_dismiss(on_close)
}

/// The subtitle of a [`dialog_title`]: a string in the small secondary style, or any view.
pub enum Subtitle {
    Text(String),
    View(El),
}

/// `DialogTitle` (`Dialog.tsx:115-149`): a semibold title-size title over an optional subtitle, beside an
/// optional icon.
pub fn dialog_title(title: &str, icon: Option<El>, subtitle: Option<Subtitle>) -> El {
    let mut text = col().child(
        Text::new(title)
            .size(TypeSize::Title)
            .weight(WeightName::Semibold)
            .build(),
    );
    match subtitle {
        Some(Subtitle::Text(sub)) => {
            text = text.child(
                Text::new(sub)
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .line_height(look::prose_line_height::small())
                    .build()
                    .mt(space::S),
            );
        }
        Some(Subtitle::View(view)) => text = text.child(view),
        None => {}
    }
    match icon {
        None => text,
        Some(icon) => row()
            .items_center()
            .gap(space::L)
            .child(icon)
            .child(text.grow(1.0).min_w(0.0)),
    }
}

/// The note of a [`dialog_actions`] row: a string in the caption secondary style, or any view.
pub enum Note {
    Text(String),
    View(El),
}

/// `DialogActions` (`Dialog.tsx:151-174`): the leading view, the note filling the gap, then the action buttons,
/// 8 points apart and 16 points under the content.
pub fn dialog_actions(leading: Option<El>, note: Option<Note>, actions: Vec<El>) -> El {
    let gap = el().grow(1.0).min_w(0.0);
    let gap = match note {
        Some(Note::Text(note)) => gap.child(
            Text::new(note)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        ),
        Some(Note::View(view)) => gap.child(view),
        None => gap,
    };
    let mut actions_row = row().items_center().gap(space::M).mt(space::XL);
    if let Some(leading) = leading {
        actions_row = actions_row.child(leading);
    }
    actions_row.child(gap).children(actions)
}

/// The real Rune runtime, headless: the frame takes focus, Enter submits and Escape dismisses.
#[cfg(test)]
mod headless {
    use rune::{Cx, Env, KeyEvent, Runtime};

    use super::*;

    #[derive(Default)]
    struct Log {
        submitted: bool,
        dismissed: bool,
    }

    fn view(_: &Log, _: &mut Cx<Log>) -> El {
        el().w_full().h_full().child(
            Dialog::new(SheetSize::Xs)
                .on_dismiss(|log: &mut Log, _| log.dismissed = true)
                .on_submit(|log: &mut Log, _| log.submitted = true)
                .build("dialog", || el().h(80.0)),
        )
    }

    fn press(rt: &mut Runtime<Log>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn enter_on_the_frame_submits_and_escape_dismisses() {
        let mut rt = Runtime::new(Log::default(), view, (800.0, 600.0), Env::new(true, 1.0));
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        press(&mut rt, Key::Enter);
        assert!(rt.state.submitted && !rt.state.dismissed);
        press(&mut rt, Key::Escape);
        assert!(rt.state.dismissed);
    }
}
