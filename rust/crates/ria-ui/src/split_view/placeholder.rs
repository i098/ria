// Ported from ardia apps/browser/src/components/window/geometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the split view: the split model, the pane geometry of `window/geometry.ts`, and
//! [`SplitSource`], the stand-in for `state/splits/splits`, `state/splits/actions`, `state/splits/hooks`,
//! `state/drag/tabDrag` and `state/app/toasts`. [`PlaceholderSplits`] keeps everything in memory, so a write
//! changes what the screen draws.
//!
//! Changes from Ardia: a split names its panes by tab id, as Ardia does, but a window is a number, as in the tab
//! provider. `splitGeometry` returns the panes in slot order, not as a record.

use std::time::{Duration, Instant};

use super::geometry::{Rect, Zone};

/// `geometry.ts:6`: the smallest pane a resize leaves.
const MIN_PANE: f32 = 220.0;

/// How the slots of a split run: side by side, or one above the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// One slot of a split (`SplitSlot`, `types.ts:124`): a pane, or two panes stacked across the split.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Pane {
        size: f32,
        tab: String,
    },
    Stack {
        size: f32,
        stack: [String; 2],
        stack_sizes: [f32; 2],
    },
}

impl Slot {
    pub fn size(&self) -> f32 {
        match self {
            Slot::Pane { size, .. } | Slot::Stack { size, .. } => *size,
        }
    }
}

/// A split of one window (`SplitView`, `types.ts:126-131`).
#[derive(Clone, Debug, PartialEq)]
pub struct SplitView {
    pub id: String,
    pub orientation: Orientation,
    pub slots: Vec<Slot>,
}

impl SplitView {
    /// The sizes of the slots.
    pub fn sizes(&self) -> Vec<f32> {
        self.slots.iter().map(Slot::size).collect()
    }

    /// The sizes of the stacked pair, when the split has one.
    pub fn stack_sizes(&self) -> Option<[f32; 2]> {
        self.slots.iter().find_map(|slot| match slot {
            Slot::Stack { stack_sizes, .. } => Some(*stack_sizes),
            Slot::Pane { .. } => None,
        })
    }

    /// The tabs of the panes, in slot order.
    pub fn tabs(&self) -> Vec<String> {
        self.slots
            .iter()
            .flat_map(|slot| match slot {
                Slot::Pane { tab, .. } => vec![tab.clone()],
                Slot::Stack { stack, .. } => stack.to_vec(),
            })
            .collect()
    }
}

/// The kind of a divider (`Divider`, `geometry.ts:8`): between slot `index` and the next, or inside the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DividerKind {
    Root(usize),
    Stack,
}

/// A divider and the gap it fills. `vertical`: the divider runs down, so a drag moves it across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    pub kind: DividerKind,
    pub rect: Rect,
    pub vertical: bool,
}

/// The panes of a split, in slot order, and its dividers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitGeometry {
    pub panes: Vec<(String, Rect)>,
    pub dividers: Vec<Divider>,
}

/// `cut` (`geometry.ts:12-23`): the start and size of each part of `total`, `gap` apart. The last part takes the
/// rounding left over.
fn cut(total: f32, sizes: &[f32], gap: f32) -> Vec<(f32, f32)> {
    let free = (total - gap * (sizes.len() as f32 - 1.0)).max(0.0);
    let (mut at, mut used) = (0.0, 0.0);
    sizes
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let size = if i == sizes.len() - 1 {
                free - used
            } else {
                (free * f).round()
            };
            let out = (at, size);
            at += size + gap;
            used += size;
            out
        })
        .collect()
}

/// The rect of a part of the split: `main` is its start and size along the main axis of the split, and `across`
/// its start and size across that axis. A horizontal split runs left to right, so its main axis is `x`.
fn rect(horizontal: bool, main: (f32, f32), across: (f32, f32)) -> Rect {
    if horizontal {
        Rect::new(main.0, across.0, main.1, across.1)
    } else {
        Rect::new(across.0, main.0, across.1, main.1)
    }
}

/// `splitGeometry` (`geometry.ts:25-59`).
pub fn split_geometry(split: &SplitView, width: f32, height: f32, gap: f32) -> SplitGeometry {
    let horizontal = split.orientation == Orientation::Horizontal;
    let (along, across) = if horizontal {
        (width, height)
    } else {
        (height, width)
    };
    let main = cut(along, &split.sizes(), gap);
    let mut out = SplitGeometry::default();
    for (i, slot) in split.slots.iter().enumerate() {
        match slot {
            Slot::Pane { tab, .. } => out
                .panes
                .push((tab.clone(), rect(horizontal, main[i], (0.0, across)))),
            Slot::Stack {
                stack, stack_sizes, ..
            } => stacked(
                horizontal,
                main[i],
                across,
                stack,
                stack_sizes,
                gap,
                &mut out,
            ),
        }
        if i + 1 < split.slots.len() {
            let edge = (main[i].0 + main[i].1, gap);
            let rect = rect(horizontal, edge, (0.0, across));
            out.dividers.push(Divider {
                kind: DividerKind::Root(i),
                vertical: horizontal,
                rect,
            });
        }
    }
    out
}

/// The two panes of a stacked slot, cut across the main axis of the split, and the divider between them.
fn stacked(
    horizontal: bool,
    main: (f32, f32),
    across: f32,
    tabs: &[String; 2],
    sizes: &[f32; 2],
    gap: f32,
    out: &mut SplitGeometry,
) {
    let inner = cut(across, sizes, gap);
    for (id, pane) in tabs.iter().zip(&inner) {
        out.panes.push((id.clone(), rect(horizontal, main, *pane)));
    }
    let divider = rect(horizontal, main, (inner[0].1, gap));
    out.dividers.push(Divider {
        kind: DividerKind::Stack,
        vertical: !horizontal,
        rect: divider,
    });
}

/// `resize` (`geometry.ts:61-71`): move the edge between part `index` and the next by `delta` points of `extent`,
/// keep both at least the smaller of `MIN_PANE` and their size, and keep the total.
pub fn resize(sizes: &[f32], index: usize, delta: f32, extent: f32, gap: f32) -> Vec<f32> {
    let free = (extent - gap * (sizes.len() as f32 - 1.0)).max(1.0);
    let mut px: Vec<f32> = sizes.iter().map(|f| f * free).collect();
    let pair = px[index] + px[index + 1];
    let min = MIN_PANE.min(px[index]).min(px[index + 1]);
    let left = (px[index] + delta).max(min).min(pair - min);
    px[index] = left;
    px[index + 1] = pair - left;
    px.iter().map(|p| p / free).collect()
}

/// `evenPair` (`geometry.ts:73-77`): parts `index` and the next share their total evenly.
pub fn even_pair(sizes: &[f32], index: usize) -> Vec<f32> {
    if index + 1 >= sizes.len() {
        return sizes.to_vec();
    }
    let half = (sizes[index] + sizes[index + 1]) / 2.0;
    sizes
        .iter()
        .enumerate()
        .map(|(i, size)| {
            if i == index || i == index + 1 {
                half
            } else {
                *size
            }
        })
        .collect()
}

/// A tab as the split reads it. An empty `url` is a tab with no page: its pane shows the empty state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
}

/// A tab drag (`useTabDrag` of `state/drag/tabDrag.ts`), as the drop targets read it. `x` and `y` are in the points
/// of the split area.
#[derive(Clone, Debug, PartialEq)]
pub struct TabDrag {
    pub tab: String,
    pub x: f32,
    pub y: f32,
    /// Whether the drag lifted out of the strip; `None` before the strip says.
    pub lifted: Option<bool>,
    pub outside: bool,
    /// The dragged tab is of another profile than the window.
    pub foreign: bool,
    /// The zone the drop goes to.
    pub target: Option<Zone>,
}

/// A toast of the window (`Toast` of `state/app/toasts.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct SplitToastData {
    pub id: u64,
    pub title: String,
    pub message: Option<String>,
    pub icon: Option<String>,
    pub action: Option<String>,
    pub sticky: bool,
}

/// Where the split view reads its state and sends its writes. A later port of `state/splits/*`,
/// `state/drag/tabDrag` and `state/app/toasts` replaces [`PlaceholderSplits`].
pub trait SplitSource {
    /// The split of the window, if it shows one.
    fn split(&self, window: usize) -> Option<SplitView>;
    /// The tab of the focused pane.
    fn active_tab(&self, window: usize) -> Option<String>;
    fn tab(&self, id: &str) -> Option<SplitTab>;
    /// `useSplitSuggestions`: up to five tabs with a page that are in no pane of the split of `tab`.
    fn suggestions(&self, tab: &str) -> Vec<String>;
    /// `useDragFallbackPane`: the tab a one-pane split offers to the dragged tab of its own pane.
    fn fallback_pane(&self, window: usize) -> Option<String>;
    fn update_sizes(&mut self, split: &str, sizes: Vec<f32>);
    fn update_stack(&mut self, split: &str, stack: [f32; 2]);
    /// `replaceSplitPane`: the pane of `tab` shows `with`.
    fn replace_pane(&mut self, tab: &str, with: &str);
    fn navigate(&mut self, tab: &str, text: &str);
    /// Move the focus `delta` panes on, round the ends.
    fn focus_next(&mut self, window: usize, delta: i32);
    /// `Open Split Pane`: add an empty pane beside the focused one, when the split has room.
    fn open_pane(&mut self, window: usize);
    fn drag_state(&self) -> Option<TabDrag>;
    /// Move the pointer of the drag that shows, in split area points.
    fn drag_to(&mut self, x: f32, y: f32);
    fn set_drop_target(&mut self, zone: Option<Zone>);
    fn on_page(&mut self, flag: bool);
    /// The toast of the window, while it shows.
    fn toast(&self, window: usize) -> Option<SplitToastData>;
    fn hide_toast(&mut self, window: usize, id: u64);
    /// Whether a tab of the window shows its page full screen.
    fn fullscreen(&self, window: usize) -> bool;
}

/// The window of the placeholder split.
pub const WINDOW: usize = 1;

/// A placeholder case of the split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitCase {
    /// Two panes side by side at 0.5 / 0.5; the right pane is empty.
    Two,
    /// Three panes: one, and a stacked pair.
    Stacked,
    /// Three panes side by side: the split is full.
    Full,
}

/// `placeholderSplit`: the split of a case.
pub fn placeholder_split(case: SplitCase) -> SplitView {
    let pane = |size: f32, tab: &str| Slot::Pane {
        size,
        tab: tab.to_owned(),
    };
    let slots = match case {
        SplitCase::Two => vec![pane(0.5, "tab-1"), pane(0.5, "tab-empty")],
        SplitCase::Stacked => vec![
            pane(0.5, "tab-1"),
            Slot::Stack {
                size: 0.5,
                stack: ["tab-2".into(), "tab-3".into()],
                stack_sizes: [0.5, 0.5],
            },
        ],
        SplitCase::Full => vec![
            pane(1.0 / 3.0, "tab-1"),
            pane(1.0 / 3.0, "tab-2"),
            pane(1.0 / 3.0, "tab-3"),
        ],
    };
    SplitView {
        id: "split-1".into(),
        orientation: Orientation::Horizontal,
        slots,
    }
}

/// `placeholderToast`: the toast of a split that opened a tab.
pub fn placeholder_toast() -> SplitToastData {
    SplitToastData {
        id: 1,
        title: "Split View".into(),
        message: Some("Tab opened beside this pane".into()),
        icon: None,
        action: Some("Undo".into()),
        sticky: false,
    }
}

/// `placeholderDrag`: the tab "Design notes" drags with the pointer inside the right pane of an area `width` by
/// `height`.
pub fn placeholder_drag(width: f32, height: f32) -> TabDrag {
    TabDrag {
        tab: "tab-design".into(),
        x: width * 0.8,
        y: height * 0.5,
        lifted: Some(true),
        outside: false,
        foreign: false,
        target: None,
    }
}

fn tabs() -> Vec<SplitTab> {
    let tab = |id: &str, title: &str, url: &str| SplitTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        favicon: None,
    };
    vec![
        tab("tab-1", "Ria", "https://github.com/i098/ria"),
        tab("tab-empty", "New Tab", ""),
        tab("tab-2", "Rune", "https://github.com/anomalyco/rune"),
        tab("tab-3", "Hacker News", "https://news.ycombinator.com"),
        tab(
            "tab-design",
            "Design notes",
            "https://notes.example.com/design",
        ),
        tab(
            "tab-4",
            "Rust Documentation",
            "https://doc.rust-lang.org/std/",
        ),
        tab(
            "tab-5",
            "A very long title of a page that a narrow pane must cut short",
            "https://en.wikipedia.org/wiki/Split_screen_(computing)",
        ),
    ]
}

/// The in-memory split state: the split of the case, the tabs, the focused pane, the drag, the toast, and a log of
/// each write that has no state here (a navigation, a drop target).
#[derive(Clone, Debug)]
pub struct PlaceholderSplits {
    pub split: Option<SplitView>,
    pub tabs: Vec<SplitTab>,
    pub active: String,
    pub drag: Option<TabDrag>,
    pub on_page: bool,
    pub toast: Option<(SplitToastData, Instant)>,
    pub fullscreen: bool,
    pub log: Vec<String>,
}

impl PlaceholderSplits {
    /// The split of `case`, focused on its last pane. The two-pane case focuses the empty pane.
    pub fn new(case: SplitCase) -> PlaceholderSplits {
        let split = placeholder_split(case);
        let active = split.tabs().last().cloned().unwrap_or_default();
        PlaceholderSplits {
            split: Some(split),
            tabs: tabs(),
            active,
            drag: None,
            on_page: false,
            toast: None,
            fullscreen: false,
            log: Vec::new(),
        }
    }

    /// Show the toast of [`placeholder_toast`].
    pub fn show_toast(&mut self) {
        self.toast = Some((placeholder_toast(), Instant::now()));
    }

    fn split_mut(&mut self, id: &str) -> Option<&mut SplitView> {
        self.split.as_mut().filter(|split| split.id == id)
    }
}

impl Default for PlaceholderSplits {
    fn default() -> Self {
        PlaceholderSplits::new(SplitCase::Two)
    }
}

/// `TOAST_MS`, `TOAST_ACTION_MS` (`tokens.ts:45-46`): how long a toast shows, without and with an action.
pub fn toast_life(toast: &SplitToastData) -> Duration {
    Duration::from_millis(if toast.action.is_some() {
        super::tokens::TOAST_ACTION_MS
    } else {
        super::tokens::TOAST_MS
    })
}

impl SplitSource for PlaceholderSplits {
    fn split(&self, window: usize) -> Option<SplitView> {
        self.split.clone().filter(|_| window == WINDOW)
    }

    fn active_tab(&self, window: usize) -> Option<String> {
        (window == WINDOW).then(|| self.active.clone())
    }

    fn tab(&self, id: &str) -> Option<SplitTab> {
        self.tabs.iter().find(|tab| tab.id == id).cloned()
    }

    fn suggestions(&self, tab: &str) -> Vec<String> {
        let in_split = self
            .split
            .as_ref()
            .map(SplitView::tabs)
            .filter(|tabs| tabs.iter().any(|id| id == tab))
            .unwrap_or_else(|| vec![tab.to_owned()]);
        self.tabs
            .iter()
            .filter(|t| !t.url.is_empty() && !in_split.contains(&t.id))
            .take(5)
            .map(|t| t.id.clone())
            .collect()
    }

    fn fallback_pane(&self, window: usize) -> Option<String> {
        let drag = self.drag.as_ref()?;
        let split = self.split(window)?;
        if split.tabs() != [drag.tab.clone()] {
            return None;
        }
        self.tabs
            .iter()
            .find(|t| t.id != drag.tab && !t.url.is_empty())
            .map(|t| t.id.clone())
    }

    fn update_sizes(&mut self, split: &str, sizes: Vec<f32>) {
        if let Some(view) = self.split_mut(split) {
            for (slot, size) in view.slots.iter_mut().zip(sizes) {
                match slot {
                    Slot::Pane { size: s, .. } | Slot::Stack { size: s, .. } => *s = size,
                }
            }
        }
    }

    fn update_stack(&mut self, split: &str, stack: [f32; 2]) {
        if let Some(view) = self.split_mut(split) {
            for slot in &mut view.slots {
                if let Slot::Stack { stack_sizes, .. } = slot {
                    *stack_sizes = stack;
                }
            }
        }
    }

    fn replace_pane(&mut self, tab: &str, with: &str) {
        self.log.push(format!("replace {tab} {with}"));
        let Some(view) = self.split.as_mut() else {
            return;
        };
        for slot in &mut view.slots {
            match slot {
                Slot::Pane { tab: t, .. } if t == tab => *t = with.to_owned(),
                Slot::Stack { stack, .. } => {
                    for t in stack.iter_mut().filter(|t| *t == tab) {
                        *t = with.to_owned();
                    }
                }
                _ => {}
            }
        }
        if self.active == tab {
            self.active = with.to_owned();
        }
    }

    fn navigate(&mut self, tab: &str, text: &str) {
        self.log.push(format!("navigate {tab} {text:?}"));
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
            t.url = format!("https://www.google.com/search?q={}", text.replace(' ', "+"));
            t.title = text.to_owned();
        }
    }

    fn focus_next(&mut self, window: usize, delta: i32) {
        let Some(tabs) = self.split(window).map(|split| split.tabs()) else {
            return;
        };
        let at = tabs.iter().position(|t| *t == self.active).unwrap_or(0) as i32;
        let n = tabs.len() as i32;
        self.active = tabs[(at + delta).rem_euclid(n) as usize].clone();
    }

    fn open_pane(&mut self, window: usize) {
        let Some(view) = self.split.as_mut().filter(|_| window == WINDOW) else {
            return;
        };
        if view.tabs().len() >= 3 {
            return;
        }
        let id = format!("tab-new-{}", self.tabs.len());
        self.tabs.push(SplitTab {
            id: id.clone(),
            title: "New Tab".into(),
            url: String::new(),
            favicon: None,
        });
        let at = view
            .slots
            .iter()
            .position(|slot| matches!(slot, Slot::Pane { tab, .. } if *tab == self.active))
            .map_or(view.slots.len(), |i| i + 1);
        let even = 1.0 / (view.slots.len() + 1) as f32;
        view.slots.insert(
            at,
            Slot::Pane {
                size: even,
                tab: id.clone(),
            },
        );
        for slot in &mut view.slots {
            match slot {
                Slot::Pane { size, .. } | Slot::Stack { size, .. } => *size = even,
            }
        }
        self.active = id;
    }

    fn drag_state(&self) -> Option<TabDrag> {
        self.drag.clone()
    }

    fn drag_to(&mut self, x: f32, y: f32) {
        if let Some(drag) = self.drag.as_mut() {
            drag.x = x;
            drag.y = y;
        }
    }

    fn set_drop_target(&mut self, zone: Option<Zone>) {
        if let Some(drag) = self.drag.as_mut() {
            drag.target = zone;
        }
    }

    fn on_page(&mut self, flag: bool) {
        self.on_page = flag;
    }

    fn toast(&self, window: usize) -> Option<SplitToastData> {
        let (toast, at) = self.toast.as_ref().filter(|_| window == WINDOW)?;
        (toast.sticky || at.elapsed() < toast_life(toast)).then(|| toast.clone())
    }

    fn hide_toast(&mut self, window: usize, id: u64) {
        if window == WINDOW && self.toast.as_ref().is_some_and(|(t, _)| t.id == id) {
            self.toast = None;
        }
    }

    fn fullscreen(&self, window: usize) -> bool {
        window == WINDOW && self.fullscreen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32]) {
        assert_eq!(a.len(), b.len());
        assert!(
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4),
            "{a:?} != {b:?}"
        );
    }

    #[test]
    fn resize_moves_the_edge_and_keeps_the_total() {
        // 1009 points, one 9 point gap: 1000 free.
        close(&resize(&[0.5, 0.5], 0, 100.0, 1009.0, 9.0), &[0.6, 0.4]);
        close(&resize(&[0.5, 0.5], 0, -100.0, 1009.0, 9.0), &[0.4, 0.6]);
        // Three parts: only the pair moves.
        let three = resize(&[0.3, 0.3, 0.4], 1, 50.0, 1018.0, 9.0);
        close(&three, &[0.3, 0.35, 0.35]);
        assert!((three.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn resize_stops_at_the_smallest_pane() {
        // The pair keeps 220 points each.
        close(&resize(&[0.5, 0.5], 0, 900.0, 1009.0, 9.0), &[0.78, 0.22]);
        close(&resize(&[0.5, 0.5], 0, -900.0, 1009.0, 9.0), &[0.22, 0.78]);
        // A pane already under 220 points keeps its own size as the floor.
        close(&resize(&[0.1, 0.9], 0, -50.0, 1009.0, 9.0), &[0.1, 0.9]);
    }

    #[test]
    fn even_pair_shares_the_pair_and_ignores_a_last_index() {
        close(&even_pair(&[0.2, 0.4, 0.4], 0), &[0.3, 0.3, 0.4]);
        close(&even_pair(&[0.2, 0.3, 0.5], 1), &[0.2, 0.4, 0.4]);
        close(&even_pair(&[0.7, 0.3], 1), &[0.7, 0.3]);
    }

    #[test]
    fn geometry_cuts_slots_stacks_and_dividers() {
        let g = split_geometry(&placeholder_split(SplitCase::Stacked), 1009.0, 609.0, 9.0);
        assert_eq!(
            g.panes,
            vec![
                ("tab-1".to_owned(), Rect::new(0.0, 0.0, 500.0, 609.0)),
                ("tab-2".to_owned(), Rect::new(509.0, 0.0, 500.0, 300.0)),
                ("tab-3".to_owned(), Rect::new(509.0, 309.0, 500.0, 300.0)),
            ]
        );
        assert_eq!(
            g.dividers,
            vec![
                Divider {
                    kind: DividerKind::Root(0),
                    rect: Rect::new(500.0, 0.0, 9.0, 609.0),
                    vertical: true,
                },
                Divider {
                    kind: DividerKind::Stack,
                    rect: Rect::new(509.0, 300.0, 500.0, 9.0),
                    vertical: false,
                },
            ]
        );
    }

    #[test]
    fn writes_change_what_the_split_reads() {
        let mut s = PlaceholderSplits::new(SplitCase::Two);
        assert_eq!(s.active_tab(WINDOW).as_deref(), Some("tab-empty"));
        // The suggestions skip the panes and the tabs with no page.
        assert_eq!(
            s.suggestions("tab-empty"),
            ["tab-2", "tab-3", "tab-design", "tab-4", "tab-5"]
        );
        s.update_sizes("split-1", vec![0.7, 0.3]);
        assert_eq!(s.split(WINDOW).unwrap().sizes(), [0.7, 0.3]);
        s.replace_pane("tab-empty", "tab-2");
        assert_eq!(s.split(WINDOW).unwrap().tabs(), ["tab-1", "tab-2"]);
        assert_eq!(s.active, "tab-2");
        s.focus_next(WINDOW, 1);
        assert_eq!(s.active, "tab-1");
        s.focus_next(WINDOW, -1);
        assert_eq!(s.active, "tab-2");
        s.open_pane(WINDOW);
        let split = s.split(WINDOW).unwrap();
        assert_eq!(split.tabs().len(), 3);
        assert_eq!(split.tabs()[2], s.active);
        // A full split opens no fourth pane.
        s.open_pane(WINDOW);
        assert_eq!(s.split(WINDOW).unwrap().tabs().len(), 3);
        s.show_toast();
        assert_eq!(s.toast(WINDOW).unwrap().title, "Split View");
        s.hide_toast(WINDOW, 1);
        assert_eq!(s.toast(WINDOW), None);
    }
}
