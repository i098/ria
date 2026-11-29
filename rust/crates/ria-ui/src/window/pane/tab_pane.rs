// Ported from ardia apps/browser/src/components/window/TabPane.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! One tab pane (`TabPane.tsx:35-187`): the pane's rect, its bar, the developer or plugin page bar, the bookmarks
//! bar, the share bar, the page slot, the new tab page, the overlays of the pane, and the auto-hide cover and
//! backdrop. [`view`] is the screen of the route `tab-pane`: the panes of the placeholder window in a card.
//!
//! Changes from Ardia:
//! - The stores are [`PaneStore`] over the placeholder of [`super::state`]; `RIA_PANE` seeds a proof scene.
//! - The toolbar of issue #319 is not built: the bar draws the toolbar row of the window card
//!   ([`crate::window::card::content::toolbar`]), dimmed to half while an unfocused split pane shows it. A
//!   `backdrop` pane draws that row too: the window toolbar sits on the backdrop of the one pane that shows.
//! - `usePrewarm` has no port: a new tab pane that would prewarm mounts its page slot, which draws nothing until a
//!   page loads in it. `markNewTabPane`, `patchPage({ wasNewTab })` and `publishPaneChrome` feed telemetry and the
//!   window toolbar of Ardia, and have no port.
//! - `PageOverlays` (#314) reads its own placeholder store; the pane draws the overlays that it owns
//!   ([`super::overlays`]) and the loading pill until the stores join.
//! - Auto-hide: the group slides up by the cover room (A-078) and the backdrop band shrinks to the strip height
//!   (A-069) on `TOOLBAR_MOTION`, as one tween in place of Ardia's native-driven values; Reduce Motion makes both
//!   instant.

use rune::{Anim, Cx, El, col, el};

use super::overlays::{sad_tab, status_bubble};
use super::state::{PaneStore, WINDOW, with_panes, with_panes_mut};
use super::web_view::{PageProps, web_view};
use crate::bookmarks::bar::source::bookmarks_bar_shown;
use crate::bookmarks::bar::tokens::DEFAULT_BAR_SIZE;
use crate::host::Host;
use crate::media::share::share_bar;
use crate::ntp::page::page::{DemoWindow, new_tab_page};
use crate::plugins::chrome::page_bar::plugin_page_bar;
use crate::split_view::empty_pane;
use crate::ui::motion::{curve, duration, reduce_motion};
use crate::ui::theme::{toolbar_palette, use_theme, use_toolbar_row};
use crate::window::card::chrome::{
    AutoHideBar, CardChrome, ChromeFacts, PaneBar, PaneFacts, card_chrome, developer_bar_shown,
    pane_bar,
};
use crate::window::card::content::{developer, toolbar};
use crate::window::card::empty_card;
use crate::window::card::frame::card_frame_of;
use crate::window::card::geometry::{GeometryOptions, Rect, ToolbarGeometry, toolbar_geometry};
use crate::window::card::theme_scope::{ThemeFacts, profile_theme, theme_scope};
use crate::window::overlays::loading_pill::loading_pill;
use crate::window::overlays::new_tab_drop_area::new_tab_drop_area;
use ria_state::shared::window_layout::PAGE_FRAME;

/// The key of the measured card area of the route.
const AREA: &str = "tab-pane-area";
/// `STRIP_HEIGHT` of the auto-hide toolbar (`toolbarMotion.ts:5`): the band the bar shrinks to.
const STRIP_HEIGHT: f32 = 20.0;
/// The opacity of the bar of an unfocused split pane (`Toolbar.tsx:107`).
const DIMMED: f32 = 0.5;

/// `TOOLBAR_MOTION` (`toolbar/tokens.ts:10`): the dim, hide and show of the bar, on `curve.enter`.
fn toolbar_motion() -> Anim {
    if reduce_motion() == Some(true) {
        Anim::INSTANT
    } else {
        curve::ENTER.tween(duration::BASE).into()
    }
}

/// `pageCover` (`toolbarMotion.ts:45-48`): the room the cover hides at the page top while the bar slides away.
pub fn cover_room(row: f32, extra: f32) -> f32 {
    row + extra - STRIP_HEIGHT
}

/// The facts of one pane that the card hands it (`TabPane` props, `TabPane.tsx:35-60`).
#[derive(Clone, Copy, Debug)]
pub struct PaneProps<'a> {
    pub tab: &'a str,
    /// The pane's rect, `None` when it does not show.
    pub rect: Option<Rect>,
    /// The rect of a warm pane that keeps its layout under the card.
    pub warm: Option<Rect>,
    pub size: [f32; 2],
    pub chrome: CardChrome,
    pub radius: f32,
}

/// What the pane decided from the store, read once per build.
struct Facts {
    visible: bool,
    fills: bool,
    focused: bool,
    in_split: bool,
    fullscreen: bool,
    covered: bool,
    small: bool,
    mounted: bool,
    new_tab: bool,
    empty_card: bool,
    new_tab_shown: bool,
    developer: bool,
    bookmarks: bool,
    bar_away: bool,
    url: String,
}

fn facts(store: &dyn PaneStore, p: &PaneProps) -> Facts {
    let tab = p.tab;
    let visible = p.rect.is_some();
    let url = store.url(tab);
    let new_tab = url.is_empty();
    let fullscreen = store.fullscreen(tab);
    let small = store.small();
    // `inSplit` (`TabPane.tsx:75-77`): a warm pane asks whether its tab is in any split.
    let in_split = store.in_active_split(tab);
    let bookmarks = bookmarks_bar_shown(store.bar_mode(), Some(url.as_str()))
        && !fullscreen
        && !in_split
        && !small;
    Facts {
        visible,
        fills: store.fills(tab),
        focused: store.focused(tab),
        in_split,
        fullscreen,
        covered: store.covered(tab),
        small,
        mounted: store.mounted(tab),
        new_tab,
        empty_card: new_tab && store.new_tab_card(),
        new_tab_shown: store.new_tab_shown(tab),
        developer: store.developer_mode(tab),
        bookmarks,
        bar_away: store.bar_away(tab),
        url,
    }
}

impl Facts {
    /// `usePrewarm(...)` (`TabPane.tsx:82`): a new tab pane that shows warms a page before one loads.
    fn prewarmed(&self) -> bool {
        self.visible
            && self.new_tab
            && !self.empty_card
            && !self.mounted
            && !self.small
            && !self.in_split
    }

    /// The page of the tab shows: no new tab page covers it.
    fn page_shows(&self) -> bool {
        !self.new_tab_shown && !self.new_tab
    }

    /// `focused || !inSplit` (`TabPane.tsx:160`): the bar of an unfocused split pane dims.
    fn bar_opacity(&self) -> f32 {
        if self.focused || !self.in_split {
            1.0
        } else {
            DIMMED
        }
    }
}

/// What the bar layer of one pane draws, decided once.
struct Bars {
    bar: PaneBar,
    away: bool,
    geometry: ToolbarGeometry,
    width: f32,
}

impl Bars {
    fn auto_layout(&self) -> bool {
        matches!(self.bar, PaneBar::AutoHide(_))
    }

    fn hide_bar(&self) -> bool {
        matches!(self.bar, PaneBar::AutoHide(Some(_)))
    }

    /// The toolbar row of the pane.
    fn row(&self, f: &Facts) -> El {
        toolbar(
            self.geometry,
            self.width,
            f.in_split,
            use_toolbar_row(),
            &f.url,
        )
        .opacity(f.bar_opacity())
        .opacity_motion(toolbar_motion())
    }
}

/// `TabPane`: one pane of `props.tab`.
pub fn tab_pane<S: Host>(state: &S, cx: &mut Cx<S>, props: PaneProps) -> El {
    let f = with_panes(|store| facts(store, &props));
    let full = Rect::new(0.0, 0.0, props.size[0], props.size[1]);
    let frame = match props.rect.or(props.warm) {
        Some(rect) if !f.fills => rect,
        _ => full,
    };
    let bar = pane_bar(
        props.chrome,
        PaneFacts {
            visible: f.visible,
            fullscreen: f.fullscreen,
            lingering: false,
        },
    );
    let bars = Bars {
        bar,
        away: matches!(bar, PaneBar::AutoHide(Some(_))) && f.bar_away,
        geometry: toolbar_geometry(GeometryOptions {
            sidebar_button: frame.x == 0.0 && frame.y == 0.0,
            trailing: 0.0,
            card_radius: props.radius,
        }),
        width: frame.width,
    };
    let pane = top_bars(state, cx, &props, &f, &bars);
    // `loadingPill` (`TabPane.tsx:175`): only while no address field shows the load.
    let pill = bar == PaneBar::None || bars.away;
    let page = pane_page(state, cx, &props, &f, pill, frame.width);
    let mut body = col().w_full().grow(1.0);
    if f.visible && !f.fullscreen {
        body = body.child(share_bar::view::<S>());
    }
    let mut group = col().w_full().grow(1.0);
    if bars.auto_layout() && f.bookmarks {
        group = group.child(bookmarks_bar(state, cx, f.visible));
    }
    let (group, tail) = auto_hide_layers(group.child(body.child(page)), &f, &bars);
    pane_frame::<S>(props, &f, frame, pane.child(group).children(tail))
}

/// The bars over the page (`TabPane.tsx:145-152`): the toolbar, its backdrop or a spacer, the developer or plugin
/// page bar, and the bookmarks bar outside auto-hide.
fn top_bars<S: Host>(state: &S, cx: &mut Cx<S>, props: &PaneProps, f: &Facts, bars: &Bars) -> El {
    let mut pane = col().w_full().h_full();
    pane = match bars.bar {
        PaneBar::Toolbar | PaneBar::Backdrop => pane.child(bars.row(f)),
        PaneBar::Spacer => pane.child(el().w_full().h(use_toolbar_row().height)),
        PaneBar::AutoHide(_) | PaneBar::None => pane,
    };
    let page_bar = with_panes(|store| store.page_bar(props.tab));
    if developer_bar_shown(props.chrome, f.developer, f.small, f.fullscreen) {
        pane = pane.child(developer(&f.url));
    } else if let Some(page_bar) = &page_bar {
        pane = pane.child(plugin_page_bar::<S>(WINDOW, props.tab, page_bar));
    }
    if !bars.auto_layout() && f.bookmarks {
        pane = pane.child(bookmarks_bar(state, cx, f.visible));
    }
    pane
}

/// The auto-hide layers (`TabPane.tsx:179-185`): the page cover over the group, then the backdrop band and the
/// sliding bar over the pane.
fn auto_hide_layers(group: El, f: &Facts, bars: &Bars) -> (El, Vec<El>) {
    if !bars.hide_bar() {
        return (group, Vec::new());
    }
    let height = use_toolbar_row().height;
    let extra = if f.bookmarks {
        DEFAULT_BAR_SIZE.height
    } else {
        0.0
    };
    let group = page_cover(group, cover_room(height, extra), bars.away);
    let mut tail = vec![auto_hide_backdrop(height, bars.away, !f.url.is_empty())];
    if matches!(
        bars.bar,
        PaneBar::AutoHide(Some(AutoHideBar::Pane | AutoHideBar::Window))
    ) {
        let lift = if bars.away {
            STRIP_HEIGHT - height
        } else {
            0.0
        };
        tail.push(
            el().absolute(0.0, 0.0)
                .w_full()
                .child(bars.row(f))
                .offset(0.0, lift)
                .offset_motion(toolbar_motion()),
        );
    }
    (group, tail)
}

/// The pane at `frame` (`TabPane.tsx:121-138`): the card fill, the corners, the covered fade, and the pointer
/// events of a pane that shows.
fn pane_frame<S: Host>(props: PaneProps, f: &Facts, frame: Rect, content: El) -> El {
    let mut out = el()
        .key(format!("tab-pane-{}", props.tab))
        .absolute(frame.x, frame.y)
        .size(frame.width, frame.height)
        .clip_rounded(if f.fullscreen { 0.0 } else { props.radius })
        .opacity(if f.covered { 0.0 } else { 1.0 })
        .child(content);
    if f.visible && !f.fullscreen {
        out = out.fill(use_theme().card);
    }
    if !f.visible || f.covered {
        // `pointerEvents="none"` (`TabPane.tsx:123`).
        return out.inert();
    }
    if f.focused {
        return out;
    }
    let tab = props.tab.to_owned();
    out.on_press(move |_: &mut S| with_panes_mut(|p| p.activate(&tab)))
}

/// A-078: the group slides up by `room` while the bar is away, and the cover hides the top of the page.
fn page_cover(group: El, room: f32, away: bool) -> El {
    let theme = use_theme();
    group
        .offset(0.0, if away { -room } else { 0.0 })
        .offset_motion(toolbar_motion())
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(room)
                .fill(theme.card)
                .inert()
                .opacity(if away { 1.0 } else { 0.0 })
                .opacity_motion(toolbar_motion()),
        )
}

/// The page area of a pane (`TabPane.tsx:154-176`): the page slot, the new tab page, and the overlays of the pane.
fn pane_page<S: Host>(
    state: &S,
    cx: &mut Cx<S>,
    props: &PaneProps,
    f: &Facts,
    pill: bool,
    width: f32,
) -> El {
    let tab = props.tab;
    let mut page = el().w_full().grow(1.0);
    if f.mounted || f.prewarmed() {
        page = page.child(web_view::<S>(PageProps {
            tab,
            visible: f.visible && f.page_shows(),
            selected: f.focused,
            warm: props.warm.is_some() && f.page_shows(),
            peek_of: None,
        }));
    }
    if f.visible && f.new_tab && !f.small {
        page = page.child(new_tab_content(state, cx, props, f));
    }
    if !f.visible {
        return page;
    }
    let loading = with_panes(|p| p.is_loading(tab));
    page = page
        .child(status_bubble(tab, (width / 2.0).max(160.0)))
        .child(sad_tab::<S>(tab));
    if pill && !f.new_tab_shown && !f.small {
        page = page.child(loading_pill(loading));
    }
    page
}

/// The page of a tab without an address (`TabPane.tsx:158-162`): the split's empty state, the empty card, or the
/// new tab page, in the new tab drop area.
fn new_tab_content<S: Host>(state: &S, cx: &mut Cx<S>, props: &PaneProps, f: &Facts) -> El {
    let tab = props.tab;
    let content = if f.in_split {
        empty_pane::view::<S>(&state.ui().split, tab, f.focused)
    } else if f.empty_card {
        empty_card::view::<S>(tab)
    } else {
        new_tab_page(state, cx, &DemoWindow, props.chrome != CardChrome::None)
    };
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(new_tab_drop_area::<S>(tab, !f.covered, content))
}

/// The bookmarks bar of the pane; a pane that does not show keeps its height and draws nothing
/// (`placeholder={!visible}`).
fn bookmarks_bar<S: Host>(state: &S, cx: &mut Cx<S>, visible: bool) -> El {
    if visible {
        crate::bookmarks::bar::view(state, cx)
    } else {
        el().w_full().h(DEFAULT_BAR_SIZE.height)
    }
}

/// `AutoHideBackdrop` (`AutoHideToolbar.tsx:129-159`): the band of the bar over the page top; while the bar is
/// away it shrinks to the strip height, with its divider under it for a page with an address.
fn auto_hide_backdrop(height: f32, away: bool, divider: bool) -> El {
    let theme = use_theme();
    let palette = toolbar_palette(&theme, None);
    let lift = if away { STRIP_HEIGHT - height } else { 0.0 };
    let band = el()
        .w_full()
        .h(height)
        .fill(palette.background.unwrap_or(theme.card))
        .offset(0.0, lift)
        .offset_motion(toolbar_motion());
    let mut layer = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h(height)
        .inert()
        .child(band);
    if divider {
        layer = layer.child(
            el().absolute(0.0, height - 1.0)
                .w_full()
                .h(1.0)
                .fill(palette.divider)
                .offset(0.0, lift)
                .offset_motion(toolbar_motion()),
        );
    }
    layer
}

/// The route `tab-pane`: the panes of the placeholder window in a card, under the theme of the tab's profile.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let (dark, profile) =
        with_panes(|p| (p.dark(), p.profile(p.panes().first().map_or("", |t| t))));
    let facts = ThemeFacts {
        dark: dark.unwrap_or_else(|| cx.system_dark()),
        ..ThemeFacts::default()
    };
    let size = cx.layout_size(AREA).unwrap_or([0.0, 0.0]);
    theme_scope(false, profile_theme(&profile, facts), facts, || {
        card::<S>(state, cx, size)
    })
}

fn card<S: Host>(state: &S, cx: &mut Cx<S>, size: [f32; 2]) -> El {
    let frame = card_frame_of(PAGE_FRAME.default, 1.0);
    let radius = frame.page.radius as f32;
    let gap = frame.page.split_gap as f32;
    let (panes, chrome) = with_panes(|p| {
        let panes = p.panes();
        let split = panes.iter().any(|t| p.in_active_split(t));
        let fullscreen = panes.iter().any(|t| p.fullscreen(t));
        let chrome = card_chrome(ChromeFacts {
            small: p.small(),
            split,
            fullscreen,
            hide_while_scrolling: p.auto_hide(),
            ..ChromeFacts::default()
        });
        let panes: Vec<_> = panes
            .into_iter()
            .map(|t| {
                let rect = p.pane_rect(&t, size, gap);
                let warm = p.warm_rect(&t, size);
                (t, rect, warm)
            })
            .collect();
        (panes, chrome)
    });
    let mut area = el().key(AREA).w_full().h_full();
    // No pane draws before the first measure (`ContentCard.tsx:172`).
    if size[0] > 0.0 {
        for (tab, rect, warm) in panes {
            // A pane with no rect and no warm rect draws nothing (`TabPane.tsx:72-73`).
            if rect.is_none() && warm.is_none() {
                continue;
            }
            area = area.child(tab_pane(
                state,
                cx,
                PaneProps {
                    tab: &tab,
                    rect,
                    warm,
                    size,
                    chrome,
                    radius,
                },
            ));
        }
    }
    let theme = use_theme();
    el().key("tab-pane-card")
        .w_full()
        .h_full()
        .padding(frame.page.inset as f32)
        .fill(crate::ui::theme::theme::opaque_tint(&theme.backdrop, theme.dark)[0])
        .child(area)
}
