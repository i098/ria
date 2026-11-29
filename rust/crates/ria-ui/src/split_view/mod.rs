// Ported from ardia apps/browser/src/components/window/ContentCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The split view (`components/split/` of Ardia): the panes of a split, the dividers between them, the focus ring
//! of the active pane, the drop zones of a tab drag, the empty pane and the split toast. `view` composes them as
//! `ContentCard.tsx:150-240` does.
//!
//! Changes from Ardia:
//! - The state of the window is [`SplitState`] in `Ui::split`: the placeholder source and the local state that
//!   Ardia keeps in React (the hovered and dragged divider, the empty pane's field and selection, the time the
//!   drop zones showed). A Rune field binds to the host state, so the field cannot live anywhere else.
//! - Ria draws no page in a pane yet: a pane with a page shows its tab's title and address on the card colour.
//! - ⌃⇧=, ⌃⇧] and ⌃⇧[ go through [`command`]; the entry table of #249 calls it. Until then the split area reads
//!   them while the focus is inside it.

pub mod dividers;
pub mod drop_zones;
pub mod empty_pane;
pub mod focus_ring;
pub mod geometry;
pub mod placeholder;
pub mod toast;
pub mod tokens;

use std::time::{Duration, Instant};

use ria_state::shared::window_layout::{CARD_INSET, PageFrame, page_frame_of};
use rune::{El, Key, KeyEvent, TextEdit, Tx, col, el};

use self::geometry::Rect;
use self::placeholder::{
    DividerKind, PlaceholderSplits, SplitSource, SplitView, WINDOW, even_pair, resize,
    split_geometry,
};
use crate::host::{Host, STRIP_HEIGHT, TOOLBAR_HEIGHT};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, use_theme};

/// The key of the split area: the part of the window under the toolbar.
const AREA: &str = "split-area";
/// The size of the split area before its first layout.
const AREA_FALLBACK: [f32; 2] = [1200.0, 700.0];
/// `CLICK_SLOP` (`SplitChrome.tsx:84`): a press that moves less than this is a click.
const CLICK_SLOP: f32 = 3.0;
/// The macOS window radius. shortcut: a constant, until a platform slice reads `Windows.windowCornerRadius`.
pub const WINDOW_RADIUS: f64 = 16.0;

/// The divider a pointer is on, and the drag of one (`DividerHandle` state, `SplitChrome.tsx:86-92`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DividerUi {
    pub hovered: Option<DividerKind>,
    pub dragging: Option<DividerKind>,
    /// The sizes and stack sizes when the drag started.
    pub start: (Vec<f32>, Option<[f32; 2]>),
    /// The drag moved past the click slop.
    pub dragged: bool,
}

/// The empty pane's field (`SplitEmptyState.tsx:17-19`).
#[derive(Clone, Debug, Default)]
pub struct EmptyUi {
    pub query: TextEdit,
    /// The suggestion that Enter picks, and the text of the field when it was selected.
    pub selected: Option<String>,
    pub selected_query: String,
    /// The empty pane whose row a press turned into the field.
    pub typing: Option<String>,
    /// The focused empty pane whose field Escape closed; its row shows until the focus comes back.
    pub left: Option<String>,
}

/// The split state of one window.
#[derive(Clone, Debug, Default)]
pub struct SplitState {
    pub data: PlaceholderSplits,
    pub divider: DividerUi,
    pub empty: EmptyUi,
    /// When the drop zones showed; they grow `ZONE_SLIDE_MS` later.
    pub zones_since: Option<Instant>,
}

impl SplitState {
    pub fn source(&self) -> &dyn SplitSource {
        &self.data
    }

    pub fn source_mut(&mut self) -> &mut dyn SplitSource {
        &mut self.data
    }

    /// The pane of `tab` types: it is the field's pane, or it is focused and Escape did not close it.
    pub fn typing(&self, tab: &str, focused: bool) -> bool {
        self.empty.typing.as_deref() == Some(tab)
            || (focused && self.empty.left.as_deref() != Some(tab))
    }

    /// The pointer came onto the handle of `divider`, or left it. A handle clears the hover only when the hover
    /// is its own: the hit areas of two dividers overlap, so the pointer can enter one and leave the other.
    pub fn hover(&mut self, divider: DividerKind, on: bool) {
        if on {
            self.divider.hovered = Some(divider);
        } else if self.divider.hovered == Some(divider) {
            self.divider.hovered = None;
        }
    }

    /// A divider drag, from `Phase::Down` to `Phase::Up` (`SplitChrome.tsx:94-131`). `delta` is the pointer travel
    /// across the divider since the press, `extent` the size of the split area along it, and `clicks` the click of
    /// the run: a second click that never dragged evens the pair out.
    pub fn drag_divider(
        &mut self,
        divider: placeholder::Divider,
        extent: f32,
        phase: rune::Phase,
        delta: f32,
        clicks: u32,
    ) {
        let Some(split) = self.source().split(WINDOW) else {
            return;
        };
        let gap = if divider.vertical {
            divider.rect.width
        } else {
            divider.rect.height
        };
        match phase {
            rune::Phase::Down => {
                self.divider.start = (split.sizes(), split.stack_sizes());
                self.divider.dragged = false;
                self.divider.dragging = Some(divider.kind);
            }
            rune::Phase::Move => {
                if delta.abs() > CLICK_SLOP {
                    self.divider.dragged = true;
                }
                let (sizes, stack) = self.divider.start.clone();
                match divider.kind {
                    DividerKind::Root(index) => {
                        self.source_mut()
                            .update_sizes(&split.id, resize(&sizes, index, delta, extent, gap));
                    }
                    DividerKind::Stack => {
                        if let Some(stack) = stack {
                            let next = resize(&stack, 0, delta, extent, gap);
                            self.source_mut()
                                .update_stack(&split.id, [next[0], next[1]]);
                        }
                    }
                }
            }
            rune::Phase::Up => {
                self.divider.dragging = None;
                if clicks >= 2 && !self.divider.dragged {
                    self.even_out(&split, divider.kind);
                }
            }
        }
    }

    /// `evenOut` (`SplitChrome.tsx:123-130`).
    fn even_out(&mut self, split: &SplitView, kind: DividerKind) {
        match kind {
            DividerKind::Root(index) => self
                .source_mut()
                .update_sizes(&split.id, even_pair(&split.sizes(), index)),
            DividerKind::Stack if split.stack_sizes().is_some() => {
                self.source_mut().update_stack(&split.id, [0.5, 0.5])
            }
            DividerKind::Stack => {}
        }
    }

    /// The pointer of the tab drag moved to `x`, `y` of the split area: move the drag, start the grow timer of the
    /// zones, and set the drop target the zones show (`SplitChrome.tsx:197-218`).
    pub fn drag_moved(&mut self, x: f32, y: f32, area: [f32; 2], tx: &mut Tx) {
        self.source_mut().drag_to(x, y);
        if self.zones_since.is_none() {
            self.zones_since = Some(Instant::now());
            tx.wake_after(Duration::from_millis(tokens::ZONE_SLIDE_MS));
        }
        let targets = drop_zones::targets(self, area);
        let hit = targets.as_ref().and_then(|t| t.hit.clone());
        let preview = targets.is_some_and(|t| t.over_page);
        let source = self.source_mut();
        source.set_drop_target(hit);
        source.on_page(preview);
    }

    /// The drag ended: clear the drop target and the on-page flag (`SplitChrome.tsx:219-225`).
    pub fn drag_ended(&mut self) {
        self.zones_since = None;
        let source = self.source_mut();
        source.set_drop_target(None);
        source.on_page(false);
        self.data.drag = None;
    }

    /// The zones grew: `ZONE_SLIDE_MS` passed since they showed.
    pub fn zones_grown(&self) -> bool {
        self.zones_since
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(tokens::ZONE_SLIDE_MS))
    }

    /// Move the focus `delta` panes on; a pane the focus reaches again types (`SplitEmptyState.tsx:24-31`).
    pub fn focus_next(&mut self, delta: i32) {
        self.source_mut().focus_next(WINDOW, delta);
        self.empty.left = None;
        self.empty.typing = None;
    }

    /// `Open Split Pane`: add an empty pane and show the toast of the split.
    pub fn open_pane(&mut self, tx: &mut Tx) {
        let before = self.source().split(WINDOW).map(|s| s.tabs().len());
        self.source_mut().open_pane(WINDOW);
        if self.source().split(WINDOW).map(|s| s.tabs().len()) != before {
            self.empty.left = None;
            self.data.show_toast();
            if let Some(toast) = self.source().toast(WINDOW) {
                tx.wake_after(placeholder::toast_life(&toast));
            }
        }
    }
}

/// The split command of a key chord: ⌃⇧= opens a pane, ⌃⇧] and ⌃⇧[ move the focus (`CommandTable.h:112-114`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    OpenPane,
    FocusNext,
    FocusPrevious,
}

/// The command of `key`, if it is a split chord. Shift turns `=`, `]` and `[` into `+`, `}` and `{` on a US layout.
pub fn chord(key: &KeyEvent) -> Option<Command> {
    let m = key.mods;
    if !(m.ctrl && m.shift) || m.alt || (m.cmd && cfg!(target_os = "macos")) {
        return None;
    }
    let c = match &key.key {
        Key::Command(c) => *c,
        Key::Text(t) if t.chars().count() == 1 => t.chars().next()?,
        _ => return None,
    };
    match c {
        '=' | '+' => Some(Command::OpenPane),
        ']' | '}' => Some(Command::FocusNext),
        '[' | '{' => Some(Command::FocusPrevious),
        _ => None,
    }
}

/// Run a split command on the window. Returns false when the window shows no split.
pub fn command<S: Host>(state: &mut S, command: Command, tx: &mut Tx) -> bool {
    let split = &mut state.ui_mut().split;
    if split.source().split(WINDOW).is_none() {
        return false;
    }
    match command {
        Command::OpenPane => split.open_pane(tx),
        Command::FocusNext => split.focus_next(1),
        Command::FocusPrevious => split.focus_next(-1),
    }
    true
}

/// The card frame of the split (`useCardFrame`, `cardFrame.ts`): the default inset of the page card.
pub fn frame() -> PageFrame {
    page_frame_of(CARD_INSET, WINDOW_RADIUS, None)
}

/// The split view of the window: the panes, the dividers, the focus ring, the drop zones and the toast. A tab
/// that shows its page full screen hides all of the chrome (`ContentCard.tsx:213-223`).
pub fn view<S: Host>(state: &S, cx: &mut rune::Cx<S>) -> El {
    let split_ui = &state.ui().split;
    let source = split_ui.source();
    let Some(split) = source.split(WINDOW) else {
        return el();
    };
    let frame = frame();
    let inset = frame.inset as f32;
    let area = cx.layout_size(AREA).unwrap_or(AREA_FALLBACK);
    let geometry = split_geometry(&split, area[0], area[1], frame.split_gap as f32);
    let active = source.active_tab(WINDOW);
    let fullscreen = source.fullscreen(WINDOW);

    let mut root = el()
        .key(AREA)
        .pin(
            Some(inset),
            Some(STRIP_HEIGHT + TOOLBAR_HEIGHT + inset),
            Some(inset),
            Some(inset),
        )
        .on_key(|s: &mut S, key, tx| chord(key).is_some_and(|c| command(s, c, tx)))
        .children(geometry.panes.iter().map(|(tab, rect)| {
            pane::<S>(
                split_ui,
                tab,
                *rect,
                frame.radius as f32,
                active.as_deref() == Some(tab.as_str()),
            )
        }));
    if !fullscreen {
        root = root
            .children(dividers::view::<S>(split_ui, &geometry.dividers, area))
            .children(active.and_then(|tab| {
                let rect = geometry.panes.iter().find(|(t, _)| *t == tab)?.1;
                let title = source.tab(&tab).map(|t| t.title).unwrap_or_default();
                Some(focus_ring::view(rect, &frame, area, &title))
            }))
            .children(drop_zones::view::<S>(split_ui, area));
    }
    let toast = toast::view::<S>(source);
    col()
        .key("split-view")
        .w_full()
        .h_full()
        .child(root)
        .children(toast)
}

/// One pane: the empty state for a tab with no page, else the tab's title and address in place of its page.
fn pane<S: Host>(split: &SplitState, tab: &str, rect: Rect, radius: f32, focused: bool) -> El {
    let theme = use_theme();
    let card = el()
        .key(format!("pane-{tab}"))
        .absolute(rect.x, rect.y)
        .size(rect.width, rect.height)
        .radius(radius)
        .clip_rounded(radius)
        .fill(theme.card);
    let Some(info) = split.source().tab(tab) else {
        return card;
    };
    if info.url.is_empty() {
        return card.child(empty_pane::view::<S>(split, tab, focused));
    }
    card.child(
        col()
            .w_full()
            .h_full()
            .center()
            .gap(crate::ui::theme::space::XS)
            .px(crate::ui::theme::space::XL)
            .child(Text::new(info.title).size(TypeSize::Title).lines(1).build())
            .child(
                Text::new(info.url)
                    .size(TypeSize::Small)
                    .tone(|r| r.text_tertiary)
                    .lines(1)
                    .build(),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::geometry::Zone;
    use super::placeholder::{SplitCase, TabDrag};
    use super::*;
    use rune::Mods;

    fn key(key: Key, ctrl: bool, shift: bool) -> KeyEvent {
        KeyEvent {
            key,
            mods: Mods {
                ctrl,
                shift,
                ..Mods::default()
            },
        }
    }

    #[test]
    fn chords_need_control_and_shift() {
        assert_eq!(
            chord(&key(Key::Text("+".into()), true, true)),
            Some(Command::OpenPane)
        );
        assert_eq!(
            chord(&key(Key::Command('='), true, true)),
            Some(Command::OpenPane)
        );
        assert_eq!(
            chord(&key(Key::Text("}".into()), true, true)),
            Some(Command::FocusNext)
        );
        assert_eq!(
            chord(&key(Key::Text("[".into()), true, true)),
            Some(Command::FocusPrevious)
        );
        assert_eq!(chord(&key(Key::Text("=".into()), true, false)), None);
        assert_eq!(chord(&key(Key::Text("=".into()), false, true)), None);
    }

    fn two() -> (SplitState, placeholder::Divider) {
        let s = SplitState::default();
        let split = s.source().split(WINDOW).unwrap();
        let d = split_geometry(&split, 1009.0, 600.0, 9.0).dividers[0];
        (s, d)
    }

    #[test]
    fn a_drag_resizes_from_the_start_sizes() {
        let (mut s, d) = two();
        s.drag_divider(d, 1009.0, rune::Phase::Down, 0.0, 1);
        assert_eq!(s.divider.dragging, Some(DividerKind::Root(0)));
        s.drag_divider(d, 1009.0, rune::Phase::Move, 50.0, 1);
        s.drag_divider(d, 1009.0, rune::Phase::Move, 100.0, 1);
        let sizes = s.source().split(WINDOW).unwrap().sizes();
        assert!((sizes[0] - 0.6).abs() < 1e-4, "{sizes:?}");
        s.drag_divider(d, 1009.0, rune::Phase::Up, 100.0, 1);
        assert_eq!(s.divider.dragging, None);
    }

    #[test]
    fn a_double_click_evens_out_unless_it_dragged() {
        let (mut s, d) = two();
        s.source_mut().update_sizes("split-1", vec![0.3, 0.7]);
        s.drag_divider(d, 1009.0, rune::Phase::Down, 0.0, 2);
        s.drag_divider(d, 1009.0, rune::Phase::Move, 2.0, 2);
        s.drag_divider(d, 1009.0, rune::Phase::Up, 2.0, 2);
        assert_eq!(s.source().split(WINDOW).unwrap().sizes(), vec![0.5, 0.5]);

        s.source_mut().update_sizes("split-1", vec![0.3, 0.7]);
        s.drag_divider(d, 1009.0, rune::Phase::Down, 0.0, 2);
        s.drag_divider(d, 1009.0, rune::Phase::Move, 10.0, 2);
        s.drag_divider(d, 1009.0, rune::Phase::Up, 10.0, 2);
        assert_ne!(s.source().split(WINDOW).unwrap().sizes(), vec![0.5, 0.5]);
    }

    #[test]
    fn a_stack_double_click_resets_the_stack() {
        let mut s = SplitState {
            data: PlaceholderSplits::new(SplitCase::Stacked),
            ..SplitState::default()
        };
        s.source_mut().update_stack("split-1", [0.2, 0.8]);
        let split = s.source().split(WINDOW).unwrap();
        let d = split_geometry(&split, 1009.0, 609.0, 9.0).dividers[1];
        assert_eq!(d.kind, DividerKind::Stack);
        s.drag_divider(d, 1009.0, rune::Phase::Down, 0.0, 2);
        s.drag_divider(d, 1009.0, rune::Phase::Up, 0.0, 2);
        assert_eq!(
            s.source().split(WINDOW).unwrap().stack_sizes(),
            Some([0.5, 0.5])
        );
    }

    #[test]
    fn leaving_one_handle_keeps_the_hover_of_the_next() {
        let mut s = SplitState::default();
        s.hover(DividerKind::Root(0), true);
        s.hover(DividerKind::Stack, true);
        s.hover(DividerKind::Root(0), false);
        assert_eq!(s.divider.hovered, Some(DividerKind::Stack));
        s.hover(DividerKind::Stack, false);
        assert_eq!(s.divider.hovered, None);
    }

    #[test]
    fn escape_closes_the_focused_field_until_the_focus_returns() {
        let mut s = SplitState::default();
        assert!(s.typing("tab-empty", true));
        s.empty.left = Some("tab-empty".into());
        assert!(!s.typing("tab-empty", true));
        s.focus_next(1);
        s.focus_next(1);
        assert!(s.typing("tab-empty", true));
    }

    #[test]
    fn ending_a_drag_clears_its_target() {
        let mut s = SplitState::default();
        s.data.drag = Some(TabDrag {
            target: Some(Zone {
                tab: "tab-1".into(),
                side: geometry::Side::Left,
            }),
            ..placeholder::placeholder_drag(1000.0, 600.0)
        });
        s.data.on_page = true;
        s.drag_ended();
        assert_eq!(s.source().drag_state(), None);
        assert!(!s.data.on_page);
    }
}
