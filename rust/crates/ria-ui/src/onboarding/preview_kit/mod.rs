// Ria original, no Ardia source.
//! The onboarding preview drawing kit (`components/onboarding/previews` of Ardia): the geometry, tokens, sample
//! content, looks and scene clock that the preview scenes share, the parts they draw with, the mock pages and the
//! style stage. Ardia has no screen for the kit; [`gallery`] shows its output on the route
//! `onboarding-preview-gallery` until the preview window (issue #259) takes that route.

pub mod content;
pub mod floating;
pub mod geometry;
pub mod kit;
pub mod look;
pub mod mock_pages;
pub mod scene;
pub mod style_preview;
pub mod timeline;
pub mod tokens;

use rune::{El, col, el, row, text, tok};

use content::{NOTES, TRIP, sample_content, tab};
use geometry::{Geo, Rect, geo, row as row_m, side_card, top_card};
use look::{Look, pick, sample_look};
use ria_state::settings::{Settings, SettingsAppearance, SettingsInterfaceStyle};
use style_preview::{STAGE, style_preview};

/// The width of a mock window in the gallery, in points.
const MOCK_W: f32 = 430.0;
/// The corner radius of the gallery's style stages.
/// shortcut: a fixed 16 points (macOS 26); read `windowCornerRadius` from the host when the onboarding window lands.
const STAGE_CORNER: f32 = 16.0;
const GAP: f32 = 16.0;

/// A mock window of `g` drawn with `children`.
fn window(g: Geo, look: &Look, children: Vec<El>) -> El {
    let edge = tokens::hx(pick(look, tokens::mock_ink::WINDOW_EDGE));
    kit::window_frame(
        g,
        look,
        el().size(g.w * g.s, g.h * g.s),
        edge,
        crate::ui::theme::radius(crate::ui::theme::RadiusName::Panel),
        std::iter::once(kit::backdrop(look))
            .chain(children)
            .collect(),
    )
}

/// The sidebar layout with the article `NOTES` in the card.
fn article_window(look: &Look) -> El {
    let g = geo(MOCK_W, MOCK_W * 0.7);
    let c = side_card(g);
    let mut parts = vec![kit::lights_default(g)];
    parts.extend(kit::rows(g, look, 0, 5, Some(0), row_m::TOP, true));
    parts.push(kit::card(
        g,
        look,
        c,
        None,
        vec![
            mock_pages::page(g, look, &NOTES, geometry::TOOLBAR_H, c.w, Vec::new()),
            kit::toolbar_default(g, look, c.w, &tab(0), false),
        ],
    ));
    window(g, look, parts)
}

/// The top-tab layout with the New Tab page, the address field focused and suggestions open.
fn new_tab_window(look: &Look) -> El {
    let g = geo(MOCK_W, MOCK_W * 0.7);
    let c = top_card(g);
    let samples = sample_content();
    let mut parts = vec![kit::lights(g, 25.0, geometry::lights_y::STRIP)];
    parts.push(kit::top_tab_plate(
        g,
        look,
        geometry::chip::X,
        vec![kit::tab_row(
            g,
            look,
            &samples.new_tab,
            Rect {
                x: 0.0,
                y: -1.0,
                w: geometry::chip::W,
                h: row_m::H,
            },
            kit::RowState::Regular,
        )],
    ));
    parts.push(kit::card(
        g,
        look,
        c,
        Some(look.card),
        vec![mock_pages::new_tab_page(g, look, 0.0, c.w)],
    ));
    let panel = Rect {
        x: 230.0,
        y: 90.0,
        w: 400.0,
        h: 52.0 + 3.0 * 36.0 + 12.0,
    };
    let mut rows = vec![floating::input_row(
        g,
        look,
        52.0,
        vec![
            kit::label(
                g,
                kit::size_of(crate::ui::theme::TypeSize::Title),
                look.t.text_primary,
                "coast trail",
            )
            .build(),
            kit::caret(g, look),
        ],
    )];
    rows.extend(
        samples
            .suggestions
            .iter()
            .enumerate()
            .map(|(i, s)| floating::suggestion_row(g, look, s, i == 0)),
    );
    // `SUGGESTION.listX` (`omnibox/tokens.ts:77`) insets the list.
    parts.push(floating::panel_default(
        g,
        look,
        panel,
        vec![col().children(rows).px(8.0 * g.s)],
    ));
    parts.push(floating::keycap(g, g.w - 22.0, g.h - 50.0, "⌘T"));
    parts.push(floating::cursor(g).offset(560.0 * g.s, 200.0 * g.s));
    parts.push(floating::pill(
        g,
        look,
        floating::pill_place(g),
        vec![
            kit::label(
                g,
                kit::size_of(crate::ui::theme::TypeSize::Body),
                look.t.text_primary,
                TRIP.title,
            )
            .build(),
        ],
    ));
    window(g, look, parts)
}

/// A style stage in `style`, light or dark.
fn stage(dark: bool, style: SettingsInterfaceStyle) -> El {
    let settings = Settings {
        appearance: if dark {
            SettingsAppearance::Dark
        } else {
            SettingsAppearance::Light
        },
        interface_style: style,
        ..Settings::default()
    };
    let accent =
        crate::ui::theme::tokens::profile_color_spec(crate::ui::theme::ProfileColor::Plum).swatch;
    style_preview(&settings, accent, None, None, dark, STAGE_CORNER).size(STAGE.0, STAGE.1)
}

/// The kit's output: the article and New Tab mocks and both style stages, in light and in dark.
pub fn gallery(system_dark: bool) -> El {
    let theme = tok::theme(system_dark);
    col().gap(GAP).children([false, true].map(|dark| {
        let look = sample_look(dark);
        let mode = if dark { "Dark" } else { "Light" };
        col()
            .gap(GAP / 2.0)
            .child(text(mode).font(tok::type_::TITLE).color(theme.text))
            .child(
                row()
                    .gap(GAP)
                    .child(article_window(&look))
                    .child(new_tab_window(&look)),
            )
            .child(
                row()
                    .gap(GAP)
                    .child(stage(dark, SettingsInterfaceStyle::Glass))
                    .child(stage(dark, SettingsInterfaceStyle::Classic)),
            )
    }))
}
