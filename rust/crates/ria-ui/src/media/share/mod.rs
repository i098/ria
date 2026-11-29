// Ported from ardia apps/browser/src/components/media/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::SharePicker` (issue #261): screen sharing and Cast over the placeholder media store of [`fixture`]. The
//! route draws the Share Bar of the visible tab, the Share picker of its pending request and its Cast picker.
//!
//! - [`share_picker`]: `SharePicker.tsx`, the source picker of a page's share request.
//! - [`cast_picker`]: `CastPicker.tsx`, the Cast sinks of the visible tab.
//! - [`share_bar`]: `ShareBar.tsx`, the bar over a page that a share involves.
//!
//! Changes from Ardia:
//! - The three surfaces are one overlay route. `RIA_OPEN=share-picker` opens it on the sample page's share request;
//!   [`request_share`] and [`cast`] are the page request and the "Cast…" command of a host. `RIA_SHARE_SCENE` (see
//!   [`fixture::Scene`]) launches another state.
//! - The local state of the React components (`useState`, the "last bar" ref) lives in [`Share`], beside the store.
//! - The refresh timers run in [`poll`], which the owner's poll calls with the clock of the frame.
//! - This file ports the share tokens of `tokens.ts` (`shareBarBorder`, `iconTile`, `pickerSelected`,
//!   `previewBorder`, `previewFill`); the player tokens are in `media::players::tokens`.

pub mod cast_picker;
pub mod fixture;
pub mod share_bar;
pub mod share_picker;

use std::cell::RefCell;

use rune::{Color, Cx, El, Link, LinkPaint, el, rich};

use self::fixture::{MediaShareFixture, Scene, TabShare, media_share_fixture};
use self::share_picker::{Picker, Segment};
use crate::host::Host;
use crate::route::Route;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// The share tokens of `MediaTokens` (`tokens.ts:7-35`).
#[derive(Clone, Copy, Debug)]
pub struct ShareTokens {
    pub share_bar_border: Color,
    pub icon_tile: Color,
    pub picker_selected: Color,
    pub preview_border: Color,
    pub preview_fill: Color,
}

/// The share tokens of the theme in scope: `rgba(0,0,0,0.08)` is `#00000014`, and so on.
pub fn share_tokens() -> ShareTokens {
    let hex = |value: &str| rune::color::hex(value).expect("static colour");
    if use_theme().dark {
        ShareTokens {
            share_bar_border: hex("#FFFFFF1A"),
            icon_tile: hex("#FFFFFF14"),
            picker_selected: hex("#FFFFFF24"),
            preview_border: hex("#FFFFFF26"),
            preview_fill: hex("#FFFFFF0D"),
        }
    } else {
        ShareTokens {
            share_bar_border: hex("#00000014"),
            icon_tile: hex("#0000000D"),
            picker_selected: hex("#00000014"),
            preview_border: hex("#0000001F"),
            preview_fill: hex("#00000008"),
        }
    }
}

/// The state of the share surfaces: the placeholder store and the local state of the mounted components.
pub struct Share {
    pub fixture: MediaShareFixture,
    pub picker: Picker,
    /// `screen` of the Cast picker (CastPicker.tsx:20), with the dialog it was chosen in: a new dialog resets it.
    cast_screen: (u32, bool),
    /// `last` of the Share Bar (ShareBar.tsx:25-27): the bar keeps its content while it closes.
    bar_last: Option<(String, TabShare)>,
}

impl Share {
    fn new(fixture: MediaShareFixture) -> Share {
        let mut share = Share {
            fixture,
            picker: Picker::default(),
            cast_screen: (0, false),
            bar_last: None,
        };
        share.settle();
        share
    }

    /// Bring the local state in line with the store, as the effects of the components do.
    fn settle(&mut self) {
        self.picker.settle(&self.fixture);
        if let Some(found) = self.fixture.share_for(&self.fixture.tab_id) {
            self.bar_last = Some(found);
        }
    }

    /// Whether the Cast picker of `dialog` casts the screen.
    pub fn cast_screen(&self, dialog: u32) -> bool {
        self.cast_screen.0 == dialog && self.cast_screen.1
    }

    fn set_cast_screen(&mut self, dialog: u32, screen: bool) {
        self.cast_screen = (dialog, screen);
    }
}

/// The store in the scene of `RIA_SHARE_SCENE`. The picker scenes open on their segment.
fn launch() -> Share {
    let scene = Scene::parse(std::env::var("RIA_SHARE_SCENE").as_deref().unwrap_or(""));
    let mut share = Share::new(media_share_fixture(scene));
    let segment = match scene {
        Scene::Windows | Scene::Denied => Segment::Windows,
        Scene::Screen => Segment::Screen,
        _ => Segment::Tabs,
    };
    share.picker.pick_segment(segment);
    share.settle();
    share
}

thread_local! {
    // shortcut: the share state lives here because `Ui` has no field for it; move it into the host state when the
    // media store gives the screens their state.
    static SHARE: RefCell<Share> = RefCell::new(launch());
}

/// Runs `f` on the share state of this thread.
pub fn with_share<R>(f: impl FnOnce(&mut Share) -> R) -> R {
    SHARE.with(|s| f(&mut s.borrow_mut()))
}

/// Runs an action of a surface, then the effects that follow it.
fn act(f: impl FnOnce(&mut Share)) {
    with_share(|s| {
        f(s);
        s.settle();
    });
}

/// A page asks to share its screen (`requestDisplayMedia`, screenShare.ts:113-117): the picker opens.
pub fn request_share<S: Host>(state: &mut S) {
    act(|s| s.fixture.request_display_media());
    state.ui_mut().open(Route::SharePicker);
}

/// The "Cast…" command (`commandCatalog.ts:74`): the Cast picker of the visible tab opens.
pub fn cast<S: Host>(state: &mut S) {
    act(|s| s.fixture.show_cast_dialog());
    state.ui_mut().open(Route::SharePicker);
}

/// The poll of the share surfaces, for the poll of the owner: `now` is the clock of the frame in seconds. Runs the
/// refresh timers of an open picker; `true` when the picker changed, so the owner runs its view again.
pub fn poll(now: f64) -> bool {
    with_share(|s| {
        let changed = s.picker.poll(&s.fixture, now);
        if changed {
            s.settle();
        }
        changed
    })
}

/// The layer of the route, which also measures the pane.
const LAYER: &str = "share-layer";

/// The route: the Share Bar at the top of the pane, and the pickers once the width of the pane is known.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let pane = cx.layout_size(LAYER).map(|[width, _]| width);
    let mut layer = el()
        .key(LAYER)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(share_bar::view::<S>());
    if let Some(pane) = pane {
        layer = layer
            .children(share_picker::view::<S>(pane))
            .children(cast_picker::view::<S>(pane));
    }
    layer
}

/// The small accent link of a notice (SharePicker.tsx:270-274, CastPicker.tsx:117-121): underlined while hovered.
fn text_link<S: 'static>(title: &'static str, on_press: impl Fn(&mut Share) + 'static) -> El {
    let accent = use_theme().accent;
    rich(title, Vec::new())
        .font(crate::ui::controls::font(
            TypeSize::Small,
            WeightName::Medium,
        ))
        .color(accent)
        .link(Link::new(0..title.len(), title).hover(LinkPaint::new().underline(accent)))
        .on_link(move |_: &mut S, _, _| act(&on_press))
        .label(title)
}
