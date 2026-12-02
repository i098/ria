// Ported from ardia apps/browser/src/components/onboarding/Parts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The shared parts of the onboarding: the card size, the reveal, the step progress, the step title, the tag, the
//! section label, the option row and the select tile.
//!
//! Changes from Ardia:
//! - React state of a mounted step (hover, press, the crowded flag, the scroll edge) is [`Local`], one store per
//!   thread that the overlay clears when the step or the session changes, as `key={step}` remounts the step.
//! - `OnboardingCardContext` is a value that the overlay sets for the frame it builds ([`with_card`]).
//! - `Reveal` is a Rune insertion transition: an 8 pt rise and a fade on a 400 ms smooth spring after `delay`.
//! - A segment's `image` is an element that the caller draws ([`super::site_logo::site_logo`]).
//! - The ring of a selected tile is the static ring of [`super::glass_backing::icon_ring`].

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{El, Spring, SpringPair, TextStyle, Transition, col, el, row, text};

use super::choice_card::{CARD_BORDER, ChoiceCard, SELECTED_BORDER};
use super::glass_backing::icon_ring;
use super::tokens::{OnboardingColors, TILE_WIDTH, colors_of, onboarding_motion, onboarding_type};
use super::with_flow;
use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::{
    CheckLook, CheckSize, Checkbox, ClickModifiers, Lit, TextButton, TextLook,
};
use crate::ui::motion::press::{Press, PressScale, press_scale};
use crate::ui::primitives::{Text, dot};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, capsule, concentric, font, ink, radius, space, tracking,
    use_theme, weight,
};

/// The colours of the onboarding in the theme in scope (`useOnboardingColors`).
pub fn colors() -> OnboardingColors {
    colors_of(&use_theme())
}

/// The size of the card a step draws in (`OnboardingCardSize`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardSize {
    pub width: f32,
    pub height: f32,
    pub inset: f32,
    pub crowded: bool,
}

/// `ONBOARDING_CARD` (Parts.tsx:17).
pub mod onboarding_card {
    pub const WIDTH: f32 = 880.0;
    pub const HEIGHT: f32 = 560.0;
    pub const INSET: f32 = 40.0;
    pub const COMPACT_BELOW: f32 = 540.0;
    pub const TITLE_BAR_CLEARANCE: f32 = 46.0;
}

impl Default for CardSize {
    fn default() -> CardSize {
        CardSize {
            width: onboarding_card::WIDTH,
            height: onboarding_card::HEIGHT,
            inset: onboarding_card::INSET,
            crowded: false,
        }
    }
}

impl CardSize {
    /// `useOnboardingCard().compact` (Parts.tsx:22-24).
    pub fn compact(&self) -> bool {
        self.crowded || self.height < onboarding_card::COMPACT_BELOW
    }
    /// `useOnboardingCard().clearTop`: the room the title bar takes from the top of the card.
    pub fn clear_top(&self) -> f32 {
        (onboarding_card::TITLE_BAR_CLEARANCE - self.inset).max(0.0)
    }
}

thread_local! {
    static CARD: Cell<CardSize> = Cell::new(CardSize::default());
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

/// The card of the step being built (`useOnboardingCard`).
pub fn card() -> CardSize {
    CARD.get()
}

/// Builds `f` with `size` as the card (`OnboardingCardContext.Provider`).
pub fn with_card<R>(size: CardSize, f: impl FnOnce() -> R) -> R {
    let outer = CARD.replace(size);
    let out = f();
    CARD.set(outer);
    out
}

/// The state of the mounted step: what React keeps in its components.
#[derive(Default)]
pub struct Local {
    mounted: Option<(u32, String)>,
    hovered: HashSet<String>,
    presses: HashMap<String, Press>,
    lits: HashMap<String, Lit>,
    /// `StepLayout`'s `crowded`.
    pub crowded: bool,
    /// Whether content lies below the step's scroll view (`useMoreBelow`).
    pub more_below: bool,
    /// The preview a hover or a replay focuses (`useMockFocus`).
    pub focus: super::choice_list::MockFocus,
}

/// Runs `f` on the state of the mounted step.
pub fn with_local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    LOCAL.with_borrow_mut(f)
}

/// Clears the step state when the session or the step changes (`key={session}`, `key={step}`).
pub fn mount(session: u32, step: &str) {
    with_local(|l| {
        let key = (session, step.to_owned());
        if l.mounted.as_ref() != Some(&key) {
            *l = Local {
                mounted: Some(key),
                ..Local::default()
            };
        }
    });
}

/// Whether the pointer is over the element of `key` (`useHover`).
pub fn hovered(key: &str) -> bool {
    with_local(|l| l.hovered.contains(key))
}

/// A handler that hears a hover change of a choice.
pub type OnHover<S> = Rc<dyn Fn(&mut S, bool)>;

/// A handler of a press on a step's button.
pub type OnPress<S> = Rc<dyn Fn(&mut S)>;

/// Tracks the hover of `el` under `key`; `on_hover` hears each change.
pub fn track_hover<S: 'static>(el: El, key: &str, on_hover: Option<OnHover<S>>) -> El {
    let key = key.to_owned();
    el.on_hover_change(move |s: &mut S, on: bool, _| {
        let changed = with_local(|l| {
            if on {
                l.hovered.insert(key.clone())
            } else {
                l.hovered.remove(&key)
            }
        });
        if let (true, Some(f)) = (changed, &on_hover) {
            f(s, on);
        }
    })
}

/// The press scale of the element of `key` (`usePressScaleMotion`).
pub fn press(key: &str, enabled: bool, pressed_scale: f32) -> Press {
    with_local(|l| {
        let p = l
            .presses
            .entry(key.to_owned())
            .or_insert_with(|| PressScale::new(enabled, pressed_scale))
            .clone();
        p.borrow_mut().configure(enabled, pressed_scale);
        p
    })
}

/// Makes `el` dip by `pressed_scale` while it is pressed.
pub fn pressing(el: El, key: &str, enabled: bool, pressed_scale: f32) -> El {
    press_scale(el, &press(key, enabled, pressed_scale))
}

fn lit(key: &str) -> Lit {
    with_local(|l| {
        l.lits
            .entry(key.to_owned())
            .or_insert_with(|| Lit::new(false))
            .clone()
    })
}

/// `Reveal` (Parts.tsx:27-37): the group fades in and rises 8 pt over 400 ms on `curve.enter`, after `delay_ms`.
pub fn reveal(delay_ms: f32, child: El) -> El {
    // shortcut: a 400 ms smooth spring stands for the timed `curve.enter` tween; Rune transitions run on springs.
    let spring = Spring::smooth(onboarding_motion::REVEAL / 1000.0, 0.0);
    child
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(SpringPair::new(spring, Spring::NONE)),
        )
        .enter_delay(delay_ms / 1000.0)
}

/// `STEP_BAR` and `STEP_DOT` (Parts.tsx:39-40).
const STEP_BAR: (f32, f32) = (22.0, 3.0);
const STEP_DOT: f32 = 5.0;

/// The shape of [`step_dots`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotShape {
    Bar,
    Dot,
}

/// `StepDots` (Parts.tsx:42-60): filled bars up to `index`, or dots with the passed ones dimmed.
pub fn step_dots(count: usize, index: usize, shape: DotShape) -> El {
    let c = colors();
    row().gap(space::XS).children((0..count).map(|i| {
        match shape {
            DotShape::Bar => el()
                .size(STEP_BAR.0, STEP_BAR.1)
                .radius(capsule(STEP_BAR.1))
                .fill(if i <= index {
                    c.progress_fill
                } else {
                    c.progress_track
                }),
            DotShape::Dot => dot(
                STEP_DOT,
                if i <= index {
                    c.title
                } else {
                    c.progress_track
                },
                None,
                None,
            )
            .opacity(if i < index { 0.45 } else { 1.0 }),
        }
    }))
}

/// The text of the progress row (Parts.tsx:76).
pub fn step_label(index: usize, count: usize) -> String {
    format!("STEP {} OF {count}", index + 1)
}

/// Ends a redo run, keeps the saved settings and closes the overlay (`cancelOnboarding`).
pub fn cancel<S: Host>(state: &mut S) {
    with_flow(|f| f.cancel());
    close(state);
}

/// Closes the overlay; its exit transition plays (`dismissOnboarding`).
pub fn close<S: Host>(state: &mut S) {
    let ui = state.ui_mut();
    if ui.overlays.last() == Some(&Route::Onboarding) {
        ui.dismiss();
    }
}

/// `StepProgress` (Parts.tsx:62-90): the step bars, `STEP n OF m`, the question dots when the step has more than
/// one question, and Cancel during a redo.
pub fn step_progress<S: Host>() -> El {
    let theme = use_theme();
    let c = colors_of(&theme);
    let (step, sub, redo, count, steps) = with_flow(|f| {
        let step = f.step();
        (step, f.sub(), f.redo(), f.questions(step), f.active_steps())
    });
    let steps: Vec<_> = steps
        .into_iter()
        .filter(|s| *s != ria_state::onboarding::OnboardingStep::Intro)
        .collect();
    let index = steps.iter().position(|s| *s == step).unwrap_or(0);
    let compact = card().compact();
    let label = text(step_label(index, steps.len()))
        .font(TextStyle {
            weight: weight(WeightName::Medium),
            tracking: tracking::CAPS,
            ..font(TypeSize::Caption)
        })
        .color(c.steps);
    let mut line = row().center_y().gap(space::ML).h(14.0).child(label);
    if count > 1 {
        line = line.child(
            el().label(format!("Question {} of {count}", sub + 1))
                .child(step_dots(count, sub, DotShape::Dot)),
        );
    }
    if redo {
        let cancel_button = TextButton::new("Cancel")
            .look(TextLook::Link)
            .tone(theme.text_secondary)
            .label("Cancel setup and keep your settings")
            .build(&theme, &lit("cancel"), cancel::<S>);
        line = line
            .child(el().grow(1.0))
            .child(el().no_window_drag().child(cancel_button));
    }
    let bars = step_dots(steps.len(), index, DotShape::Bar);
    if compact {
        row()
            .center_y()
            .gap(space::ML)
            .child(bars)
            .child(line.grow(1.0))
    } else {
        col().gap(space::M).child(bars).child(line)
    }
}

/// `StepTitle` (Parts.tsx:92-105).
pub fn step_title(title: &str, subtitle: Option<&str>) -> El {
    let c = colors();
    let compact = card().compact();
    let style = if compact {
        onboarding_type::step_title_compact()
    } else {
        onboarding_type::step_title()
    };
    let mut column = col()
        .gap(if compact { space::S } else { space::ML })
        .child(text(title).font(style).color(c.title).wrap().shrink());
    if let Some(subtitle) = subtitle {
        column = column.child(
            text(subtitle)
                .font(onboarding_type::step_subtitle())
                .color(c.subtitle)
                .wrap()
                .shrink(),
        );
    }
    column
}

const TAG_HEIGHT: f32 = 20.0;

/// `Tag` (Parts.tsx:107-116): a pill of the button colour.
pub fn tag(title: &str) -> El {
    let c = colors();
    el().h(TAG_HEIGHT)
        .px(space::M)
        .radius(capsule(TAG_HEIGHT))
        .center_y()
        .fill(c.button)
        .child(
            Text::new(title)
                .size(TypeSize::Caption)
                .weight(WeightName::Semibold)
                .color(c.title)
                .build(),
        )
}

/// `SectionLabel` (Parts.tsx:118-130): a label and an optional accessory at the end of its row.
pub fn section_label(title: &str, accessory: Option<El>) -> El {
    let c = colors();
    row()
        .center_y()
        .justify_between()
        .h(18.0)
        .child(
            Text::new(title)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .color(c.subtitle)
                .build(),
        )
        .children(accessory)
}

/// One option of [`option_row`].
pub struct RowOption {
    pub title: String,
    /// The image drawn in place of the title (a site logo).
    pub image: Option<El>,
}

/// `OptionRow` (Parts.tsx:132-165): a titled card with a segmented group of chips. `on_change` gets the index of
/// the pressed chip.
pub fn option_row<S: 'static>(
    key: &str,
    title: &str,
    value: usize,
    options: Vec<RowOption>,
    on_change: impl Fn(&mut S, usize) + 'static,
) -> El {
    let c = colors();
    let on_change = Rc::new(on_change);
    let chips = options.into_iter().enumerate().map(|(i, o)| {
        let on_change = Rc::clone(&on_change);
        segment::<S>(
            &format!("{key}-{i}"),
            o,
            i == value,
            Rc::new(move |s: &mut S| on_change(s, i)),
        )
    });
    let group = ChoiceCard::new(radius(RadiusName::Tile))
        .fill(c.button)
        .border(None)
        .build(row())
        .gap(space::XXS)
        .padding(space::XXS)
        .role("radiogroup")
        .label(title.to_owned())
        .children(chips);
    ChoiceCard::new(radius(RadiusName::Panel))
        .build(row())
        .center_y()
        .gap(space::ML)
        .min_h(36.0)
        .py(space::S)
        .px(space::L)
        .no_window_drag()
        .child(
            Text::new(title)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .color(c.title)
                .build()
                .grow(1.0),
        )
        .child(group)
}

/// `SEGMENT` (Parts.tsx:167).
mod segment_size {
    pub const HEIGHT: f32 = 22.0;
    pub const MIN_WIDTH: f32 = 34.0;
    pub const IMAGE_BOX: f32 = 30.0;
}

/// The title of a text chip: semibold and the title colour when selected.
fn segment_text(title: &str, selected: bool) -> El {
    let c = colors();
    let (weight, color) = if selected {
        (WeightName::Semibold, c.title)
    } else {
        (WeightName::Medium, c.subtitle)
    };
    Text::new(title.to_owned())
        .size(TypeSize::Caption)
        .weight(weight)
        .color(color)
        .build()
}

/// `Segment` (Parts.tsx:169-200): the selected chip takes the card fill, a hovered one the outlined hover; a press
/// dips it to 0.96.
fn segment<S: 'static>(key: &str, option: RowOption, selected: bool, on_press: OnPress<S>) -> El {
    let c = colors();
    let fill = match (selected, hovered(key)) {
        (true, _) => c.card,
        (false, true) => c.outlined_hover,
        (false, false) => ink::CLEAR,
    };
    let image = option.image.is_some();
    let (height, min_w, px) = if image {
        (segment_size::IMAGE_BOX, segment_size::IMAGE_BOX, space::XXS)
    } else {
        (segment_size::HEIGHT, segment_size::MIN_WIDTH, space::M)
    };
    let content = option
        .image
        .unwrap_or_else(|| segment_text(&option.title, selected));
    let chip = ChoiceCard::new(concentric(radius(RadiusName::Tile), space::XXS))
        .raised(true)
        .plain(!selected)
        .fill(fill)
        .border(selected.then_some(c.row_border))
        .build(el())
        .h(height)
        .min_w(min_w)
        .px(px)
        .center()
        .no_window_drag()
        .child(content)
        .role("radio")
        .checked(selected)
        .label(option.title.clone())
        .focusable(true)
        .on_press(move |s: &mut S| on_press(s));
    let chip = if image { chip.help(option.title) } else { chip };
    track_hover::<S>(pressing(chip, key, true, 0.96), key, None)
}

const TILE_CHECK_INSET: f32 = 5.0;

/// The role of a [`select_tile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileRole {
    Radio,
    Checkbox,
}

/// `SelectTile` (Parts.tsx:202-265): a square choice with a body, a caption, the ring of its site when selected
/// and a ring check at its top right.
pub struct SelectTile {
    pub key: String,
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub selected: bool,
    pub role: TileRole,
    pub title_pad: f32,
    pub title_lines: usize,
    pub ring: bool,
}

impl SelectTile {
    pub fn new(key: impl Into<String>, title: impl Into<String>, height: f32) -> SelectTile {
        SelectTile {
            key: key.into(),
            title: title.into(),
            width: TILE_WIDTH,
            height,
            selected: false,
            role: TileRole::Radio,
            title_pad: 0.0,
            title_lines: 1,
            ring: false,
        }
    }

    /// The tile; `body` draws its content for the hover state.
    pub fn build<S: 'static>(
        self,
        body: impl FnOnce(bool) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        let c = colors();
        let theme = use_theme();
        let hover = hovered(&self.key);
        let ringed = self.selected && self.ring;
        let border = if self.selected {
            SELECTED_BORDER
        } else {
            CARD_BORDER
        };
        let mut card = ChoiceCard::new(radius(RadiusName::Panel))
            .selected(self.selected)
            .hovered(hover);
        if ringed {
            card = card.border(Some(ink::CLEAR));
        }
        let mut tile = card
            .build(col())
            .size(self.width, self.height)
            .center()
            .gap(space::S)
            .no_window_drag();
        if ringed {
            tile = tile.child(
                el().pin(Some(-border), Some(-border), Some(-border), Some(-border))
                    .inert()
                    .child(icon_ring(&theme)),
            );
        }
        tile = tile.child(body(hover)).child(
            Text::new(self.title.clone())
                .size(TypeSize::Caption)
                .weight(WeightName::Medium)
                .lines(self.title_lines)
                .color(if self.selected { c.title } else { c.subtitle })
                .build()
                .px(self.title_pad),
        );
        if self.selected {
            tile = tile.child(
                el().pin(None, Some(TILE_CHECK_INSET), Some(TILE_CHECK_INSET), None)
                    .inert()
                    .child(
                        Checkbox::new(true)
                            .look(CheckLook::Ring)
                            .size(CheckSize::S)
                            .build(&theme, None::<fn(&mut S, bool, ClickModifiers)>),
                    ),
            );
        }
        let tile = tile
            .role(match self.role {
                TileRole::Radio => "radio",
                TileRole::Checkbox => "checkbox",
            })
            .checked(self.selected)
            .label(self.title.clone())
            .focusable(true)
            .on_press(on_press);
        track_hover::<S>(pressing(tile, &self.key, true, 0.96), &self.key, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_turns_compact_when_crowded_or_short() {
        let full = CardSize::default();
        assert!(!full.compact());
        assert_eq!(full.clear_top(), 6.0);
        assert!(
            CardSize {
                height: 539.0,
                ..full
            }
            .compact()
        );
        assert!(
            CardSize {
                crowded: true,
                ..full
            }
            .compact()
        );
        assert_eq!(CardSize { inset: 0.0, ..full }.clear_top(), 46.0);
        assert_eq!(step_label(1, 6), "STEP 2 OF 6");
    }
}
