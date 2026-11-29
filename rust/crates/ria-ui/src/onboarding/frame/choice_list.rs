// Ported from ardia apps/browser/src/components/onboarding/ChoiceList.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ChoiceList`: radio options stacked, or in one row when the card is compact. A hover focuses the option's
//! preview; a press picks it and replays its preview.
//!
//! Changes from Ardia:
//! - `useMockFocus` keeps its state in the mounted step ([`super::parts::Local::focus`]), so a new step or session
//!   resets it as `resetKey` does.
//! - The two replay `setTimeout`s are a start time: [`MockFocus::focus`] reads the clock, and the press asks Rune to
//!   wake at the two edges.

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{El, Tx, col, el, row};

use super::option_card::{Control, OptionCard};
use super::parts::{card, with_local};
use crate::onboarding::preview_window::exports::PreviewId;
use crate::ui::theme::space;

/// `REPLAY_GAP` and `REPLAY_LENGTH` (ChoiceList.tsx:8-9), in ms.
const REPLAY_GAP: u64 = 280;
const REPLAY_LENGTH: u64 = 1700;

/// `MockFocus` (ChoiceList.tsx:13-41): the hovered preview and the replay in progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MockFocus {
    hovered: Option<PreviewId>,
    replay: Option<(PreviewId, Instant)>,
}

impl MockFocus {
    /// `hover` (ChoiceList.tsx:30).
    pub fn hover(&mut self, id: PreviewId, on: bool) {
        if on {
            self.hovered = Some(id);
        } else if self.hovered == Some(id) {
            self.hovered = None;
        }
    }

    /// `replay` (ChoiceList.tsx:31-38): no focus for the gap, then `id` for the length, then the hover again.
    pub fn replay(&mut self, id: PreviewId, now: Instant) {
        self.replay = Some((id, now));
    }

    /// The preview in focus at `now` (ChoiceList.tsx:40).
    pub fn focus(&self, now: Instant) -> Option<PreviewId> {
        match self.replay {
            Some((id, start)) => {
                let t = now.saturating_duration_since(start);
                if t < Duration::from_millis(REPLAY_GAP) {
                    None
                } else if t < Duration::from_millis(REPLAY_GAP + REPLAY_LENGTH) {
                    Some(id)
                } else {
                    self.hovered
                }
            }
            None => self.hovered,
        }
    }
}

/// The preview in focus in the mounted step now.
pub fn mock_focus() -> Option<PreviewId> {
    with_local(|l| l.focus.focus(Instant::now()))
}

/// Replays `id` in the mounted step and wakes Rune at the two edges of the replay.
pub fn replay(id: PreviewId, tx: &mut Tx) {
    with_local(|l| l.focus.replay(id, Instant::now()));
    tx.wake_after(Duration::from_millis(REPLAY_GAP));
    tx.wake_after(Duration::from_millis(REPLAY_GAP + REPLAY_LENGTH));
}

/// `ChoiceOption` (ChoiceList.tsx:11).
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    pub preview: PreviewId,
    pub title: String,
    pub subtitle: String,
}

/// `ChoiceList` (ChoiceList.tsx:43-76): `value` is the index of the picked option; `on_change` hears a new pick.
pub fn choice_list<S: 'static>(
    key: &str,
    options: &[ChoiceOption],
    value: Option<usize>,
    on_change: impl Fn(&mut S, usize) + 'static,
) -> El {
    let dense = card().compact();
    let on_change = Rc::new(on_change);
    let base = if dense { row() } else { col() };
    base.gap(space::M)
        .role("radiogroup")
        .children(options.iter().enumerate().map(|(i, o)| {
            let preview = o.preview;
            let mut option = OptionCard::new(format!("{key}-{i}"), o.title.clone(), Control::Radio);
            option.subtitle = (!dense).then(|| o.subtitle.clone());
            option.dense = dense;
            option.selected = value == Some(i);
            option.on_hover = Some(Rc::new(move |_: &mut S, on: bool| {
                with_local(|l| l.focus.hover(preview, on))
            }));
            let on_change = on_change.clone();
            let card = option.build(move |s: &mut S, tx: &mut Tx| {
                if value != Some(i) {
                    on_change(s, i);
                }
                replay(preview, tx);
            });
            if dense {
                el().grow(1.0).child(card)
            } else {
                card
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replay_clears_the_focus_then_shows_its_preview_then_gives_back_the_hover() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut f = MockFocus::default();
        f.hover(PreviewId::TabsSidebar, true);
        f.replay(PreviewId::TabsTop, t0);
        assert_eq!(f.focus(at(100)), None);
        assert_eq!(f.focus(at(300)), Some(PreviewId::TabsTop));
        assert_eq!(f.focus(at(2000)), Some(PreviewId::TabsSidebar));
        f.hover(PreviewId::TabsTop, false);
        assert_eq!(
            f.focus(at(2000)),
            Some(PreviewId::TabsSidebar),
            "another id leaves the hover"
        );
        f.hover(PreviewId::TabsSidebar, false);
        assert_eq!(f.focus(at(2000)), None);
    }
}
