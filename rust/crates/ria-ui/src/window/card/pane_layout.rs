// Ported from ardia apps/browser/src/components/window/usePaneLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The panes of the card: the rect of each tab that shows, the dividers of a split, the warm panes, the tabs the
//! card mounts, and the new tab page that lingers for 400 ms over the tab it opened (`usePaneLayout.ts:14-69`).
//!
//! Changes from Ardia:
//! - The hook is the pure [`pane_layout`] over [`PaneInput`]; the linger timer is [`Linger`], which the card keeps
//!   and asks again on each draw. A pane list is a `Vec` of `(tab, rect)` in the order of the split.
//! - `useShownPaneKeys` gives the mounted tabs that have a shown or a warm rect; Ardia's key suffix after `|` is the
//!   page host of `ria-host-mac`.
//! - A warm tab of another split takes the full card (`useSplitsOf(warm)` needs the split store), and the late-timer
//!   telemetry note (`NEW_TAB_LINGER_LATE_MS`) has no telemetry client yet.

use std::time::{Duration, Instant};

use super::geometry::{Divider, Rect, split_geometry};
use crate::split_view::placeholder::SplitView;

/// `NEW_TAB_LINGER_MS` (`usePaneLayout.ts:11`).
pub const NEW_TAB_LINGER_MS: u64 = 400;

/// The inputs of `usePaneLayout` (`usePaneLayout.ts:14`), and the stores it reads.
#[derive(Clone, Copy, Debug)]
pub struct PaneInput<'a> {
    pub active: Option<&'a str>,
    pub split: Option<&'a SplitView>,
    pub fullscreen: Option<&'a str>,
    pub size: [f32; 2],
    pub gap: f32,
    pub mounted: &'a [String],
    pub warm: &'a [String],
    /// The tab that lingers over the active tab, while its 400 ms run.
    pub linger: Option<&'a str>,
}

/// What `usePaneLayout` returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaneLayout {
    pub mounted: Vec<String>,
    pub panes: Vec<(String, Rect)>,
    pub dividers: Vec<Divider>,
    pub warm_panes: Vec<(String, Rect)>,
    /// The mounted tabs the card draws.
    pub shown: Vec<String>,
    pub linger_id: Option<String>,
    pub linger_rect: Option<Rect>,
}

impl PaneLayout {
    /// The rect of `tab`'s pane.
    pub fn pane(&self, tab: &str) -> Option<Rect> {
        find(&self.panes, tab)
    }
}

fn find(panes: &[(String, Rect)], tab: &str) -> Option<Rect> {
    panes
        .iter()
        .find(|(id, _)| id == tab)
        .map(|(_, rect)| *rect)
}

/// `{ ...panes, [tab]: rect }`: a tab that has a rect keeps its place.
fn put(panes: &mut Vec<(String, Rect)>, tab: &str, rect: Rect) {
    match panes.iter_mut().find(|(id, _)| id == tab) {
        Some((_, at)) => *at = rect,
        None => panes.push((tab.to_owned(), rect)),
    }
}

/// `usePaneLayout` (`usePaneLayout.ts:14-69`).
pub fn pane_layout(i: PaneInput) -> PaneLayout {
    let [width, height] = i.size;
    let full = Rect::new(0.0, 0.0, width, height);
    let (panes, dividers) = match (i.fullscreen, i.split) {
        // A full-screen tab of a split keeps the other panes under it, without dividers.
        (Some(tab), split) => {
            let mut under = match split {
                Some(s) if s.tabs().iter().any(|t| t == tab) => {
                    split_geometry(s, width, height, i.gap).panes
                }
                _ => Vec::new(),
            };
            put(&mut under, tab, full);
            (under, Vec::new())
        }
        (None, Some(split)) => {
            let g = split_geometry(split, width, height, i.gap);
            (g.panes, g.dividers)
        }
        (None, None) => (
            i.active
                .map(|tab| vec![(tab.to_owned(), full)])
                .unwrap_or_default(),
            Vec::new(),
        ),
    };
    let linger_rect = i.linger.filter(|_| width > 0.0).map(|_| full);
    let linger_id = linger_rect.and(i.linger).map(str::to_owned);
    let mut shown_panes = panes.clone();
    if let (Some(tab), Some(rect)) = (&linger_id, linger_rect) {
        put(&mut shown_panes, tab, rect);
    }
    let warm_panes: Vec<(String, Rect)> = i.warm.iter().map(|t| (t.clone(), full)).collect();
    let shown = i
        .mounted
        .iter()
        .filter(|t| {
            find(&shown_panes, t)
                .or_else(|| find(&warm_panes, t))
                .is_some()
        })
        .cloned()
        .collect();
    PaneLayout {
        mounted: i.mounted.to_vec(),
        panes,
        dividers,
        warm_panes,
        shown,
        linger_id,
        linger_rect,
    }
}

/// The linger timer of `usePaneLayout.ts:31-48`: when the active tab changes, the tab it came from may linger over
/// it for [`NEW_TAB_LINGER_MS`].
#[derive(Clone, Debug, Default)]
pub struct Linger {
    before: Option<String>,
    started: Option<(String, Instant)>,
}

impl Linger {
    /// The tab that lingers now and the time it has left. `lingering_over(from, to)` is `newTabLingeringOver`; a
    /// full-screen tab never lingers.
    pub fn follow(
        &mut self,
        active: Option<&str>,
        fullscreen: bool,
        lingering_over: impl FnOnce(Option<&str>, Option<&str>) -> Option<String>,
        now: Instant,
    ) -> Option<(String, Duration)> {
        if self.before.as_deref() != active {
            let from = self.before.take();
            self.started = if fullscreen {
                None
            } else {
                lingering_over(from.as_deref(), active).map(|tab| (tab, now))
            };
            self.before = active.map(str::to_owned);
        }
        let (tab, since) = self.started.as_ref()?;
        let left = Duration::from_millis(NEW_TAB_LINGER_MS)
            .checked_sub(now.saturating_duration_since(*since))
            .filter(|left| !left.is_zero())?;
        Some((tab.clone(), left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_view::placeholder::{SplitCase, placeholder_split};

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn input<'a>(mounted: &'a [String], warm: &'a [String]) -> PaneInput<'a> {
        PaneInput {
            active: Some("tab-1"),
            split: None,
            fullscreen: None,
            size: [1000.0, 600.0],
            gap: 10.0,
            mounted,
            warm,
            linger: None,
        }
    }

    #[test]
    fn one_tab_fills_the_card_and_a_split_cuts_it() {
        let mounted = ids(&["tab-1", "tab-empty", "tab-3"]);
        let warm = ids(&["tab-3"]);
        let single = pane_layout(input(&mounted, &warm));
        assert_eq!(
            single.panes,
            [("tab-1".to_owned(), Rect::new(0.0, 0.0, 1000.0, 600.0))]
        );
        assert_eq!(
            single.shown,
            ids(&["tab-1", "tab-3"]),
            "the warm tab stays mounted"
        );

        let split = placeholder_split(SplitCase::Two);
        let two = pane_layout(PaneInput {
            split: Some(&split),
            ..input(&mounted, &warm)
        });
        assert_eq!(two.pane("tab-1"), Some(Rect::new(0.0, 0.0, 495.0, 600.0)));
        assert_eq!(
            two.pane("tab-empty"),
            Some(Rect::new(505.0, 0.0, 495.0, 600.0))
        );
        assert_eq!(two.dividers.len(), 1);
        assert_eq!(two.shown, ids(&["tab-1", "tab-empty", "tab-3"]));

        // A full-screen pane covers the card; the other pane stays under it, and the dividers go.
        let full = pane_layout(PaneInput {
            split: Some(&split),
            fullscreen: Some("tab-empty"),
            ..input(&mounted, &warm)
        });
        assert_eq!(
            full.pane("tab-empty"),
            Some(Rect::new(0.0, 0.0, 1000.0, 600.0))
        );
        assert_eq!(full.pane("tab-1"), Some(Rect::new(0.0, 0.0, 495.0, 600.0)));
        assert!(full.dividers.is_empty());
    }

    #[test]
    fn a_lingering_tab_shows_only_once_the_card_has_a_size() {
        let mounted = ids(&["tab-1", "tab-new"]);
        let lingers = PaneInput {
            linger: Some("tab-new"),
            ..input(&mounted, &[])
        };
        let layout = pane_layout(lingers);
        assert_eq!(layout.linger_id.as_deref(), Some("tab-new"));
        assert_eq!(layout.shown, ids(&["tab-1", "tab-new"]));
        assert_eq!(
            layout.pane("tab-new"),
            None,
            "the linger rect is not a pane"
        );
        let unmeasured = pane_layout(PaneInput {
            size: [0.0, 0.0],
            ..lingers
        });
        assert_eq!((unmeasured.linger_id, unmeasured.linger_rect), (None, None));
    }

    #[test]
    fn the_new_tab_page_lingers_400_ms_after_the_active_tab_changes() {
        let start = Instant::now();
        let over = |from: Option<&str>, _: Option<&str>| {
            from.filter(|f| *f == "tab-new").map(str::to_owned)
        };
        let mut linger = Linger::default();
        assert_eq!(linger.follow(Some("tab-new"), false, over, start), None);
        let (tab, left) = linger.follow(Some("tab-1"), false, over, start).unwrap();
        assert_eq!(
            (tab.as_str(), left),
            ("tab-new", Duration::from_millis(400))
        );
        let later = start + Duration::from_millis(250);
        assert_eq!(
            linger.follow(Some("tab-1"), false, over, later).unwrap().1,
            Duration::from_millis(150)
        );
        assert_eq!(
            linger.follow(
                Some("tab-1"),
                false,
                over,
                start + Duration::from_millis(400)
            ),
            None
        );
        // A full-screen tab never lingers.
        let mut full = Linger::default();
        full.follow(Some("tab-new"), false, over, start);
        assert_eq!(full.follow(Some("tab-1"), true, over, start), None);
    }
}
