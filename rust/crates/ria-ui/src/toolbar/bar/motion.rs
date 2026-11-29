// Ported from ardia apps/browser/src/components/toolbar/toolbarMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The steps of the auto-hide toolbar: which values land at once (`set`) and which glide (`glide`) when the mode
//! changes, the tall page that a collapsed bar keeps, and the cover of the page under the bar.
//!
//! Changes from Ardia: a step is a struct of four optional values in place of a partial record. `ToolbarMode` of
//! `state/windows/toolbarAutoHide.ts` is here, because no other port names it yet.

/// `ToolbarMode` (`state/windows/toolbarAutoHide.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarMode {
    #[default]
    Shown,
    Peeking,
    Collapsed,
}

/// `Partial<Record<MotionValue, number>>`: the values of a step, `None` for a value the step leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values {
    pub page: Option<f32>,
    pub laid: Option<f32>,
    pub bar: Option<f32>,
    pub fade: Option<f32>,
}

/// When the toolbar fits its page again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Now,
    AfterGlide,
}

/// `MotionStep`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionStep {
    pub set: Values,
    pub glide: Values,
    pub show: bool,
    pub fit: Option<Fit>,
}

fn collapsed_in(mode: ToolbarMode) -> bool {
    mode != ToolbarMode::Shown
}

fn hidden_in(mode: ToolbarMode) -> bool {
    mode == ToolbarMode::Collapsed
}

fn gate(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// `motionStep` (toolbarMotion.ts:14-28): the step from `from` to `to`, or `None` when nothing moves.
pub fn motion_step(from: ToolbarMode, to: ToolbarMode, reduce: bool) -> Option<MotionStep> {
    let collapsed = collapsed_in(to);
    let hidden = hidden_in(to);
    if collapsed_in(from) != collapsed {
        let page = gate(collapsed);
        let bar = gate(hidden);
        let show = !collapsed;
        if reduce {
            return Some(MotionStep {
                set: Values {
                    laid: Some(page),
                    page: Some(page),
                    bar: Some(bar),
                    fade: None,
                },
                glide: Values {
                    fade: Some(bar),
                    ..Values::default()
                },
                show,
                fit: show.then_some(Fit::Now),
            });
        }
        return Some(MotionStep {
            set: Values {
                laid: Some(page),
                ..Values::default()
            },
            glide: Values {
                page: Some(page),
                bar: Some(bar),
                fade: Some(bar),
                laid: None,
            },
            show,
            fit: show.then_some(Fit::AfterGlide),
        });
    }
    if hidden_in(from) == hidden {
        return None;
    }
    let step = |set: Values, glide: Values| MotionStep {
        set,
        glide,
        show: false,
        fit: None,
    };
    if !hidden {
        return Some(step(
            Values {
                bar: Some(0.0),
                fade: Some(0.0),
                ..Values::default()
            },
            Values::default(),
        ));
    }
    if reduce {
        return Some(step(
            Values {
                bar: Some(1.0),
                ..Values::default()
            },
            Values {
                fade: Some(1.0),
                ..Values::default()
            },
        ));
    }
    Some(step(
        Values::default(),
        Values {
            bar: Some(1.0),
            fade: Some(1.0),
            ..Values::default()
        },
    ))
}

/// `restStep` (toolbarMotion.ts:30-34): every value of `mode` at once.
pub fn rest_step(mode: ToolbarMode) -> MotionStep {
    let page = gate(collapsed_in(mode));
    let bar = gate(hidden_in(mode));
    MotionStep {
        set: Values {
            laid: Some(page),
            page: Some(page),
            bar: Some(bar),
            fade: Some(bar),
        },
        glide: Values::default(),
        show: page == 0.0,
        fit: (page == 0.0).then_some(Fit::Now),
    }
}

/// `TallPage`: whether the page of `doc` keeps the tall frame of a collapsed bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TallPage {
    pub on: bool,
    pub doc: String,
}

/// `tallPage` (toolbarMotion.ts:38-41).
pub fn tall_page(was: &TallPage, enabled: bool, collapsed: bool, doc: &str) -> TallPage {
    let kept = if was.doc != doc || (!enabled && was.on) {
        TallPage {
            on: false,
            doc: doc.to_owned(),
        }
    } else {
        was.clone()
    };
    if enabled && collapsed && !kept.on {
        TallPage {
            on: true,
            doc: doc.to_owned(),
        }
    } else {
        kept
    }
}

/// `PageCover`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageCover {
    pub room: f32,
    pub per_page: f32,
    pub per_bar: f32,
}

/// `pageCover` (toolbarMotion.ts:45-48).
pub fn page_cover(row: f32, extra: f32, strip: f32) -> PageCover {
    let room = row + extra - strip;
    PageCover {
        room,
        per_page: room,
        per_bar: strip - row,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ToolbarMode::*;

    #[test]
    fn collapsing_glides_the_page_and_reduce_motion_sets_it() {
        let glide = motion_step(Shown, Collapsed, false).unwrap();
        assert_eq!(glide.set.laid, Some(1.0));
        assert_eq!((glide.glide.page, glide.glide.bar), (Some(1.0), Some(1.0)));
        assert!(!glide.show && glide.fit.is_none());
        let reduced = motion_step(Collapsed, Shown, true).unwrap();
        assert_eq!(reduced.set.page, Some(0.0));
        assert_eq!(reduced.glide.fade, Some(0.0));
        assert_eq!(reduced.fit, Some(Fit::Now));
        assert_eq!(
            motion_step(Collapsed, Shown, false).unwrap().fit,
            Some(Fit::AfterGlide)
        );
    }

    #[test]
    fn peeking_and_hiding_move_only_the_bar() {
        assert_eq!(motion_step(Peeking, Peeking, false), None);
        let hide = motion_step(Peeking, Collapsed, false).unwrap();
        assert_eq!(hide.set, Values::default());
        assert_eq!((hide.glide.bar, hide.glide.fade), (Some(1.0), Some(1.0)));
        let peek = motion_step(Collapsed, Peeking, false).unwrap();
        assert_eq!((peek.set.bar, peek.set.fade), (Some(0.0), Some(0.0)));
        assert_eq!(
            motion_step(Peeking, Collapsed, true).unwrap().set.bar,
            Some(1.0)
        );
    }

    #[test]
    fn a_rest_step_lands_every_value() {
        let shown = rest_step(Shown);
        assert!(shown.show);
        assert_eq!(shown.fit, Some(Fit::Now));
        let collapsed = rest_step(Collapsed);
        assert_eq!(collapsed.set.fade, Some(1.0));
        assert!(!collapsed.show && collapsed.fit.is_none());
    }

    #[test]
    fn a_tall_page_holds_until_the_document_changes() {
        let on = tall_page(&TallPage::default(), true, true, "a");
        assert!(on.on);
        assert_eq!(tall_page(&on, true, false, "a"), on);
        assert!(!tall_page(&on, true, false, "b").on);
        assert!(!tall_page(&on, false, true, "a").on);
    }

    #[test]
    fn the_cover_splits_the_room() {
        assert_eq!(
            page_cover(41.0, 10.0, 44.0),
            PageCover {
                room: 7.0,
                per_page: 7.0,
                per_bar: 3.0
            }
        );
    }
}
