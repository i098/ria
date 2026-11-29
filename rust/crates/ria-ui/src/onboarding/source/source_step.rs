// Ported from ardia apps/browser/src/components/onboarding/SourceStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SourceStep`: "Where are you coming from?", the browsers found on this Mac and the others as radio tiles, the
//! import card of a found browser, the setup-code link, and a preview of the chosen browser handing over to Ria.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). The browsers come from
//!   [`super::tiles::SourceCatalog`], the import window from [`ImportLauncher`]; `source` and `redoSource` of
//!   `state/onboarding/onboarding` live in this module per onboarding session, and Continue records the picked-answer
//!   line ([`picked_source`]) in place of `confirmAnswer("source", sourcePatch(), …)`.
//! - `redoSource` is the source the session started with (`RIA_ONBOARDING_SOURCE`, else none).
//! - Ria has no web demo, so `isWebDemo` is always false: the import card and the setup-code link always show.
//! - `noteOnboardingImport` (telemetry) is not sent: Ria has no usage telemetry.
//! - The subtitle names Ria.
//! - `RIA_ONBOARDING_SOURCE` picks a sample source (`chrome`, `fresh`, any tile id) and `RIA_ONBOARDING_SETUP_CODE`
//!   a sample setup-code state (`error` or `applied`), so each state can be opened without input.

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::image::Pixels;
use rune::{Cx, El, TextEdit, col, el, row};

use super::browser_icons::{browser_icon, icon_radius};
use super::setup_code_step::{self, SAMPLE_CODE, setup_code_link, with_setup_code};
use super::setup_lines::app_icon;
use super::tiles::{SourceTile, with_catalog};
use crate::host::Host;
use crate::onboarding::frame::buttons::secondary_button;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::parts::{
    SelectTile, TileRole, card, close, colors, section_label, tag,
};
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::route::Route;
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers, Lit};
use crate::ui::floating::glass::{GlassSurface, use_glass};
use crate::ui::primitives::{IconTile, Text, TileSize, symbol};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space, use_theme};

/// Opens the import window for a browser (`openImport`, `state/settings/settingsWindows.ts:87`).
pub trait ImportLauncher {
    /// The route that imports from `import_id`.
    fn open_import(&self, import_id: &str) -> Route;
}

/// The placeholder launcher: the import window, which does not preselect the browser yet.
/// shortcut: opens `Route::Import` only, pass the browser when `state/import` lands.
pub struct ImportSeed;

impl ImportLauncher for ImportSeed {
    fn open_import(&self, _import_id: &str) -> Route {
        Route::Import
    }
}

/// The step's state for one onboarding session: what `useOnboarding` and the component keep.
pub(super) struct State {
    session: u32,
    /// `source`: a tile id, or none.
    pub source: Option<&'static str>,
    /// `redoSource`.
    redo_source: Option<&'static str>,
    /// `importing`.
    importing: Option<&'static str>,
    /// `pastingCode`.
    pub pasting_code: bool,
    /// The error of the setup-code field and the text it was shown for (`error`).
    pub code_error: Option<(String, String)>,
    /// The lines of an applied setup code (`applied`).
    pub applied: Option<Vec<String>>,
    /// The hover handle of the setup-code link.
    pub link: Lit,
    recorded: Option<Vec<String>>,
}

impl State {
    fn fresh(session: u32) -> State {
        let sample = std::env::var("RIA_ONBOARDING_SOURCE").ok().and_then(|id| {
            let fresh = with_catalog(|c| c.fresh_id());
            if id == fresh {
                return Some(fresh);
            }
            with_catalog(|c| c.tiles())
                .into_iter()
                .find(|t| t.id == id)
                .map(|t| t.id)
        });
        let (code_error, applied) = match std::env::var("RIA_ONBOARDING_SETUP_CODE").as_deref() {
            Ok("error") => (
                with_setup_code(|c| c.apply("ria"))
                    .err()
                    .map(|e| (String::new(), e)),
                None,
            ),
            Ok("applied") => (None, with_setup_code(|c| c.apply(SAMPLE_CODE)).ok()),
            _ => (None, None),
        };
        State {
            session,
            source: sample,
            redo_source: sample,
            importing: None,
            pasting_code: code_error.is_some() || applied.is_some(),
            code_error,
            applied,
            link: Lit::new(false),
            recorded: None,
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static IMPORT: RefCell<Box<dyn ImportLauncher>> = RefCell::new(Box::new(ImportSeed));
}

/// Runs `f` on the step's state, fresh for each onboarding session (`key={session}`).
pub(super) fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let session = with_flow(|flow| flow.session());
    STATE.with_borrow_mut(|s| {
        if s.as_ref().is_none_or(|s| s.session != session) {
            *s = Some(State::fresh(session));
        }
        f(s.as_mut().expect("the state was set above"))
    })
}

/// Replaces the import launcher: the store slice of `state/settings/settingsWindows` calls it.
pub fn set_import_launcher(launcher: Box<dyn ImportLauncher>) {
    IMPORT.with_borrow_mut(|i| *i = launcher);
}

/// Shows the setup-code step (`setPastingCode(true)`) with an empty field.
pub fn paste_code<S: Host>(s: &mut S) {
    s.ui_mut().setup_code = TextEdit::new("");
    with_state(|st| {
        st.pasting_code = true;
        st.code_error = None;
        st.applied = None;
    });
}

/// The picked-answer line that Continue recorded in this session (`confirmAnswer("source", …)`).
pub fn picked_source() -> Option<Vec<String>> {
    with_state(|st| st.recorded.clone())
}

/// `chooseSource` (onboarding.ts:144-149).
fn choose(id: &'static str) {
    with_state(|st| st.source = Some(id));
}

/// `SourceStep` (SourceStep.tsx:32-117).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let (source, importing, pasting) = with_state(|st| (st.source, st.importing, st.pasting_code));
    if pasting {
        return setup_code_step::view(state, cx);
    }
    let (tiles, fresh_id) = with_catalog(|c| (c.tiles(), c.fresh_id()));
    let (found, others): (Vec<SourceTile>, Vec<SourceTile>) =
        tiles.iter().cloned().partition(|t| t.found);
    let chosen = tiles.iter().find(|t| Some(t.id) == source).cloned();
    let fresh = source == Some(fresh_id);

    let lines = match &chosen {
        Some(t) => vec![format!("Coming from {}", t.name)],
        None if fresh => vec!["Starting fresh".to_owned()],
        None => Vec::new(),
    };
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        with_state(|st| st.recorded = Some(lines.clone()));
        if !with_flow(|f| f.next()) {
            close(s);
        }
    });
    actions.disabled = source.is_none();
    actions.on_skip = Some(Rc::new(|s: &mut S| {
        let redo = with_flow(|f| f.redo());
        with_state(|st| st.source = if redo { st.redo_source } else { None });
        if !with_flow(|f| f.skip()) {
            close(s);
        }
    }));
    let mut action_row = actions.build();
    action_row.push(el().grow(1.0));
    let link = with_state(|st| st.link.clone());
    action_row.push(setup_code_link::<S>(&link, paste_code::<S>));

    let preview = source_preview(chosen.as_ref(), fresh, &found);
    let body = source_body::<S>(&found, &others, source, fresh_id);
    let footer = chosen
        .as_ref()
        .filter(|t| t.found)
        .map(|t| import_card::<S>(t, importing == Some(t.id)));
    let mut layout = StepLayout::new("Where are you coming from?", body, action_row, preview);
    layout.subtitle = Some("Ria sets itself up the way you're used to.".into());
    layout.footer = footer;
    layout.preview_optional = true;
    layout.build(cx)
}

/// The tile grids: the browsers found on this computer, then the others with the fresh tile (SourceStep.tsx:74-89).
fn source_body<S: Host>(
    found: &[SourceTile],
    others: &[SourceTile],
    source: Option<&'static str>,
    fresh_id: &'static str,
) -> El {
    let mut body = col().w_full().gap(if card().compact() {
        space::L
    } else {
        space::XL
    });
    if !found.is_empty() {
        body = body.child(
            col()
                .gap(space::M)
                .child(section_label(
                    &format!("Found on this {}", PLATFORM_TERMS.computer),
                    None,
                ))
                .child(tile_grid::<S>(found, source, None)),
        );
    }
    let others_title = if found.is_empty() {
        "Browsers"
    } else {
        "Others"
    };
    body.child(
        col()
            .gap(space::M)
            .child(section_label(others_title, None))
            .child(tile_grid::<S>(others, source, Some(fresh_id))),
    )
}

/// The import card under the actions (SourceStep.tsx:91-105): bring the stuff, or the import running.
fn import_card<S: Host>(tile: &SourceTile, importing: bool) -> El {
    let c = colors();
    let theme = use_theme();
    let (title, subtitle) = if importing {
        (
            format!("Importing from {}", tile.name),
            "It runs in its own window. Carry on here.",
        )
    } else {
        (
            format!("Bring your stuff from {}", tile.name),
            "Bookmarks, history, passwords and tabs.",
        )
    };
    let end = if importing {
        Checkbox::new(true)
            .look(CheckLook::Ring)
            .size(CheckSize::M)
            .build(&theme, None::<fn(&mut S, bool, ClickModifiers)>)
    } else {
        let id = tile.id;
        let import_id = tile.import_id.unwrap_or(tile.id);
        // `startImport` (SourceStep.tsx:61-65).
        secondary_button::<S>("onboarding-import", "Import…", true, move |s: &mut S| {
            let route = IMPORT.with_borrow(|i| i.open_import(import_id));
            s.ui_mut().open(route);
            with_state(|st| st.importing = Some(id));
        })
    };
    ChoiceCard::new(radius(RadiusName::Panel))
        .build(row())
        .center_y()
        .gap(space::L)
        .padding(space::L)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(space::XXS)
                .child(
                    Text::new(title)
                        .weight(WeightName::Medium)
                        .color(c.title)
                        .build(),
                )
                .child(
                    Text::new(subtitle)
                        .size(TypeSize::Small)
                        .color(c.row_subtitle)
                        .build(),
                ),
        )
        .child(end)
}

/// `TileGrid` (SourceStep.tsx:120-131): the tiles of a section, then "Starting fresh" when `fresh` names its id.
fn tile_grid<S: Host>(
    tiles: &[SourceTile],
    selected: Option<&'static str>,
    fresh: Option<&'static str>,
) -> El {
    row()
        .w_full()
        .flex_wrap()
        .gap(space::M)
        .role("radiogroup")
        .children(tiles.iter().map(|t| {
            source_tile::<S>(
                t.id,
                &t.name,
                browser_icon(t.id),
                "globe",
                selected == Some(t.id),
            )
        }))
        .children(fresh.map(|id| {
            source_tile::<S>(id, "Starting fresh", None, "sparkles", selected == Some(id))
        }))
}

/// `SOURCE_TILE` (SourceStep.tsx:133): the tile height and the icon side, regular or compact.
fn tile_size(compact: bool) -> (f32, f32) {
    if compact { (56.0, 26.0) } else { (68.0, 30.0) }
}

/// `SourceTile` (SourceStep.tsx:135-153): the browser's mark, or a symbol tile, over its name.
fn source_tile<S: Host>(
    id: &'static str,
    title: &str,
    icon: Option<Pixels>,
    glyph: &'static str,
    selected: bool,
) -> El {
    let c = colors();
    let (height, side) = tile_size(card().compact());
    let mut tile = SelectTile::new(format!("source-tile-{id}"), title, height);
    tile.selected = selected;
    tile.role = TileRole::Radio;
    tile.title_pad = space::XS;
    tile.title_lines = 1;
    // `useImageRing` (GlassBacking.tsx): a ring while selected, on glass, for a tile with an image.
    tile.ring = selected && icon.is_some() && use_glass(GlassSurface::Controls);
    tile.build::<S>(
        move |_| match icon {
            Some(px) => el().size(side, side).radius(icon_radius(side)).pixels(&px),
            None => el().padding(space::XXS).child(
                IconTile::new(TileSize::S)
                    .symbol(glyph)
                    .fill(c.icon_container)
                    .glyph(c.subtitle)
                    .build(),
            ),
        },
        move |_| choose(id),
    )
}

/// `SourcePreview` (SourceStep.tsx:155-184): the chosen browser, or the browsers found, over the Ria icon, and the
/// preset the choice starts.
fn source_preview(tile: Option<&SourceTile>, fresh: bool, found: &[SourceTile]) -> El {
    let c = colors();
    let preset = with_catalog(|cat| {
        let id = tile.map(|t| t.id).or(fresh.then_some(cat.fresh_id()));
        cat.preset_name(id)
    });
    let one = tile.is_some();
    let from: Vec<&SourceTile> = match tile {
        Some(t) => vec![t],
        None if fresh => Vec::new(),
        None => found.iter().take(6).collect(),
    };
    let mut out = col().items_center().gap(space::XXXL);
    if !from.is_empty() {
        let marks = from.into_iter().map(|t| preview_mark(t, one));
        out = out
            .child(
                row()
                    .flex_wrap()
                    .justify_center()
                    .gap(space::XL)
                    .max_w(300.0)
                    .children(marks),
            )
            .child(el().size(24.0, 24.0).center().child(symbol(
                "arrow.down",
                18.0,
                WeightName::Medium,
                c.steps,
            )));
    }
    out = out.child(app_icon(if one || fresh { 96.0 } else { 72.0 }));
    if one || fresh {
        out = out.child(tag(&format!("Starts out {preset}-style")));
    }
    out
}

/// One browser over its name in the preview: its mark, else a globe tile (SourceStep.tsx:166-173).
fn preview_mark(tile: &SourceTile, one: bool) -> El {
    let c = colors();
    let mark = match browser_icon(tile.id) {
        Some(px) => {
            let side = if one { 88.0 } else { 56.0 };
            el().size(side, side).radius(icon_radius(side)).pixels(&px)
        }
        None => el()
            .size(72.0, 72.0)
            .radius(radius(RadiusName::Hero))
            .center()
            .fill(c.icon_container)
            .child(el().size(36.0, 36.0).center().child(symbol(
                "globe",
                28.0,
                WeightName::Regular,
                c.subtitle,
            ))),
    };
    col()
        .items_center()
        .gap(space::S)
        .w(if one { 96.0 } else { 72.0 })
        .child(mark)
        .child(
            Text::new(tile.name.clone())
                .size(TypeSize::Caption)
                .color(c.subtitle)
                .build(),
        )
}
