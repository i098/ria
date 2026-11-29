// Ported from ardia apps/browser/src/components/onboarding/previews/Gallery.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The development gallery of the onboarding previews (`Gallery.tsx`, and its store `state/onboarding/previewGallery`
//! of Ardia): each scene at four fixed frames, a page at a time, the fixed mock windows, and the live mock with its
//! sample settings.
//!
//! Changes from Ardia:
//! - Ardia shows the gallery in a settings sheet and pages it from its dev harness (`devRegister`). Ria opens it on
//!   the route `onboarding-preview-gallery`, in debug builds only, and draws its own bar: the page kind, the page
//!   arrows, and the sample settings of the live mock.
//! - The store is one per UI thread ([`with_gallery`]); its seed is [`gallery_page`] and [`gallery_mock`].
//! - The live mock also sets the system appearance and a custom theme, so the auto badge and the theme backdrop
//!   can be seen without the profile and config stores.

use std::cell::RefCell;

use rune::{Color, Cx, El, ScrollSpec, col, el, row, text};

use super::mock_window::{
    MockProfile, MockWindow, mock_window, sample_mock_profile, sample_mock_settings,
};
use crate::host::Host;
use crate::onboarding::preview_kit::geometry::{HAIRLINE, geo};
use crate::onboarding::preview_kit::look::{look_for, pick};
use crate::onboarding::preview_kit::scene::{PREVIEW_IDS, PreviewId, SceneOpts, SceneProps};
use crate::onboarding::preview_kit::tokens::{hx, mock_ink};
use crate::onboarding::preview_scenes::demos::{demo_for, sample_scene_options};
use crate::ui::controls::{Push, SegmentOption, Segmented};
use crate::ui::theme::look::{TypeSize, WeightName, font, weight};
use crate::ui::theme::tokens::profile_color_spec;
use crate::ui::theme::{ProfileColor, RadiusName, radius, space, use_theme};
use ria_state::kernel::Number;
use ria_state::settings::{
    Settings, SettingsAddressBar, SettingsAppearance, SettingsCommandBarPlacement,
    SettingsTabLayout,
};
use ria_state::shared::profile_look::starting_theme;

/// `FRAME_POINTS` (Gallery.tsx:28): the progress of each frame.
const FRAME_POINTS: [f32; 4] = [0.2, 0.4, 0.65, 1.0];
const FRAMES_PER_PAGE: usize = 4;
/// `FRAME` (Gallery.tsx:30): the size of one frame in points.
const FRAME: (f32, f32) = (186.0, 130.0);
/// The pages of fixed frames.
const FRAME_PAGES: usize = PREVIEW_IDS.len().div_ceil(FRAMES_PER_PAGE);
/// The size of a fixed mock cell and of the live mock (Gallery.tsx:106, :114).
const MOCK_CELL: (f32, f32) = (380.0, 272.0);
const LIVE_CELL: (f32, f32) = (420.0, 300.0);
/// The custom theme the live mock can turn on.
const SAMPLE_THEME: &str = "#7A3150";

/// `GalleryPage` (previewGallery.ts:9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GalleryPage {
    Frames {
        index: usize,
        address_in_sidebar: bool,
    },
    Mock(usize),
    MockLive,
}

/// `GalleryMock` (previewGallery.ts:7): a mock window and its caption.
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryMock {
    pub label: &'static str,
    pub settings: Settings,
    pub profile: MockProfile,
    pub focus: Option<PreviewId>,
}

/// The seed page of the gallery: the first frames (previewGallery.ts:18).
pub fn gallery_page() -> GalleryPage {
    GalleryPage::Frames {
        index: 0,
        address_in_sidebar: false,
    }
}

/// The seed of the live mock: the Dia preset, plum, no focus (previewGallery.ts:19).
pub fn gallery_mock() -> GalleryMock {
    GalleryMock {
        label: "live",
        settings: sample_mock_settings(),
        profile: sample_mock_profile(),
        focus: None,
    }
}

thread_local! {
    // shortcut: one gallery per UI thread; it is a debug screen with no store of its own in Ardia either.
    static GALLERY: RefCell<(GalleryPage, GalleryMock)> = RefCell::new((gallery_page(), gallery_mock()));
}

/// Read or change the page and the live mock of the gallery (`useGallery`, `showGalleryPage`, `setGalleryMock`).
pub fn with_gallery<R>(f: impl FnOnce(&mut GalleryPage, &mut GalleryMock) -> R) -> R {
    GALLERY.with(|g| {
        let mut g = g.borrow_mut();
        let (page, mock) = &mut *g;
        f(page, mock)
    })
}

fn accent(color: ProfileColor) -> Color {
    profile_color_spec(color).swatch
}

/// `ARC` (Gallery.tsx:32).
fn arc() -> Settings {
    Settings {
        tab_layout: SettingsTabLayout::Sidebar,
        address_bar: SettingsAddressBar::Sidebar,
        command_bar_placement: SettingsCommandBarPlacement::Centred,
        appearance: SettingsAppearance::Dark,
        extend_website_color: true,
        ..Settings::default()
    }
}

/// `MOCK_PAGES` (Gallery.tsx:34-47).
fn mock_pages() -> [[GalleryMock; 4]; 2] {
    let dia = sample_mock_settings();
    let mock = |label, settings, color, focus| GalleryMock {
        label,
        settings,
        profile: MockProfile {
            accent: accent(color),
            ..sample_mock_profile()
        },
        focus,
    };
    [
        [
            mock(
                "Dia preset, light, plum",
                dia.clone(),
                ProfileColor::Plum,
                None,
            ),
            mock("Arc preset, dark, blue", arc(), ProfileColor::Blue, None),
            mock(
                "Auto appearance, top tabs, green",
                Settings {
                    tab_layout: SettingsTabLayout::Top,
                    appearance: SettingsAppearance::Auto,
                    extend_website_color: true,
                    ..Settings::default()
                },
                ProfileColor::Green,
                None,
            ),
            mock(
                "Website color off, orange",
                Settings {
                    extend_website_color: false,
                    ..dia.clone()
                },
                ProfileColor::Orange,
                None,
            ),
        ],
        [
            mock(
                "⌘L field, sidebar address",
                Settings {
                    address_bar: SettingsAddressBar::Sidebar,
                    ..dia.clone()
                },
                ProfileColor::Plum,
                Some(PreviewId::CmdlField),
            ),
            mock(
                "⌘L field, toolbar address, dark",
                Settings {
                    appearance: SettingsAppearance::Dark,
                    ..dia.clone()
                },
                ProfileColor::Blue,
                Some(PreviewId::CmdlField),
            ),
            mock(
                "⌘L centred",
                dia.clone(),
                ProfileColor::Purple,
                Some(PreviewId::CmdlCentred),
            ),
            mock(
                "Website color on",
                dia,
                ProfileColor::Plum,
                Some(PreviewId::SitecolorOn),
            ),
        ],
    ]
}

/// `Caption` (Gallery.tsx:49-56).
fn caption(content: impl Into<String>, color: Color) -> El {
    let mut style = font(TypeSize::Tiny);
    style.weight = weight(WeightName::Medium);
    text(content.into()).font(style).color(color)
}

/// `FixedFrame` (Gallery.tsx:58-68): scene `id` held at progress `at`.
fn fixed_frame(id: PreviewId, at: f32, dark: bool, opts: &SceneOpts) -> El {
    let look = look_for(dark, opts.accent, opts.palette.as_ref());
    let edge = hx(pick(&look, mock_ink::FRAME_EDGE));
    let props = SceneProps {
        g: geo(FRAME.0, FRAME.1),
        look,
        p: at,
        opts: opts.clone(),
    };
    el().size(FRAME.0, FRAME.1)
        .radius(radius(RadiusName::Tile))
        .clip_rounded(radius(RadiusName::Tile))
        .border(HAIRLINE, edge)
        .child((demo_for(id).scene)(&props))
}

/// `FramesPage` (Gallery.tsx:70-89): the scenes of page `index`, each with its clock times and four frames.
fn frames_page(index: usize, address_in_sidebar: bool, dark: bool, ink: Color) -> El {
    let opts = sample_scene_options(address_in_sidebar, dark);
    let ids = PREVIEW_IDS
        .iter()
        .skip(index * FRAMES_PER_PAGE)
        .take(FRAMES_PER_PAGE);
    col().gap(space::S).children(ids.map(|&id| {
        let ms = demo_for(id).duration;
        let times: Vec<String> = FRAME_POINTS
            .iter()
            .map(|f| (f * ms).round().to_string())
            .collect();
        let place = if address_in_sidebar {
            " · sidebar address"
        } else {
            ""
        };
        col()
            .gap(space::XXS)
            .child(caption(
                format!(
                    "{} · {ms} ms · {} ms{place}",
                    id.as_str(),
                    times.join(" / ")
                ),
                ink,
            ))
            .child(
                row()
                    .gap(space::M)
                    .children(FRAME_POINTS.map(|at| fixed_frame(id, at, dark, &opts))),
            )
    }))
}

/// `MockCell` (Gallery.tsx:91-100): the caption and the mock window of `state`, `size` points large.
fn mock_cell<S: 'static>(
    cx: &mut Cx<S>,
    key: &str,
    state: &GalleryMock,
    size: (f32, f32),
    ink: Color,
) -> El {
    col()
        .gap(space::XXS)
        .child(caption(state.label, ink))
        .child(el().size(size.0, size.1).child(mock_window(
            cx,
            MockWindow {
                key,
                settings: &state.settings,
                profile: &state.profile,
                focus: state.focus,
            },
        )))
}

/// `MockPage` (Gallery.tsx:102-110): the fixed mocks of page `index`, two to a row.
fn mock_page<S: 'static>(cx: &mut Cx<S>, index: usize, ink: Color) -> El {
    let pages = mock_pages();
    let cells = &pages[index.min(pages.len() - 1)];
    let mut rows = col().gap(space::S);
    for (r, pair) in cells.chunks(2).enumerate() {
        let mut line = row().gap(space::XL);
        for (c, state) in pair.iter().enumerate() {
            let key = format!("preview-gallery-mock-{index}-{r}-{c}");
            line = line.child(mock_cell(cx, &key, state, MOCK_CELL, ink));
        }
        rows = rows.child(line);
    }
    rows
}

/// A segmented control of the gallery bar that sets `value` through `set`.
fn segment<S: 'static>(
    id: &'static str,
    options: &[(&'static str, &'static str)],
    value: &'static str,
    set: impl Fn(&'static str) + 'static,
) -> El {
    let options = options
        .iter()
        .map(|&(v, t)| SegmentOption::new(v, t))
        .collect();
    Segmented::new(id, options, value).build(&use_theme(), move |_: &mut S, v| set(v))
}

/// The arrows and position of a paged list of `count` pages at `index`.
fn pager<S: 'static>(index: usize, count: usize, ink: Color, go: fn(usize)) -> El {
    let theme = use_theme();
    row()
        .gap(space::S)
        .items_center()
        .child(Push::new("Previous").build(&theme, move |_: &mut S| go(index.saturating_sub(1))))
        .child(caption(format!("Page {} of {count}", index + 1), ink))
        .child(Push::new("Next").build(&theme, move |_: &mut S| go((index + 1).min(count - 1))))
}

/// The sample settings of the live mock (`setGalleryMock`).
fn live_controls<S: 'static>(mock: &GalleryMock, ink: Color) -> El {
    let s = &mock.settings;
    let p = &mock.profile;
    let line = |name: &'static str, control: El| {
        row()
            .gap(space::S)
            .items_center()
            .child(caption(name, ink))
            .child(control)
    };
    let focus = mock.focus.map_or("none", PreviewId::as_str);
    let focus_index = mock.focus.map_or(0, |id| id as usize + 1);
    col()
        .gap(space::XS)
        .child(line(
            "Tabs",
            segment::<S>(
                "preview-gallery-tabs",
                &[("sidebar", "Sidebar"), ("top", "Top")],
                if s.tab_layout == SettingsTabLayout::Top {
                    "top"
                } else {
                    "sidebar"
                },
                live(|m, v| {
                    m.settings.tab_layout = if v == "top" {
                        SettingsTabLayout::Top
                    } else {
                        SettingsTabLayout::Sidebar
                    };
                }),
            ),
        ))
        .child(line(
            "Address",
            segment::<S>(
                "preview-gallery-address",
                &[("toolbar", "Toolbar"), ("sidebar", "Sidebar")],
                if s.address_bar == SettingsAddressBar::Sidebar {
                    "sidebar"
                } else {
                    "toolbar"
                },
                live(|m, v| {
                    m.settings.address_bar = if v == "sidebar" {
                        SettingsAddressBar::Sidebar
                    } else {
                        SettingsAddressBar::Toolbar
                    };
                }),
            ),
        ))
        .child(line(
            "Appearance",
            segment::<S>(
                "preview-gallery-appearance",
                &[("auto", "Auto"), ("light", "Light"), ("dark", "Dark")],
                match s.appearance {
                    SettingsAppearance::Auto => "auto",
                    SettingsAppearance::Light => "light",
                    SettingsAppearance::Dark => "dark",
                },
                live(|m, v| {
                    m.settings.appearance = match v {
                        "auto" => SettingsAppearance::Auto,
                        "dark" => SettingsAppearance::Dark,
                        _ => SettingsAppearance::Light,
                    };
                }),
            ),
        ))
        .child(line(
            "System",
            segment::<S>(
                "preview-gallery-system",
                &[("light", "Light"), ("dark", "Dark")],
                if p.system_dark { "dark" } else { "light" },
                live(|m, v| m.profile.system_dark = v == "dark"),
            ),
        ))
        .child(line(
            "Website color",
            segment::<S>(
                "preview-gallery-site",
                &[("on", "On"), ("off", "Off")],
                if s.extend_website_color { "on" } else { "off" },
                live(|m, v| m.settings.extend_website_color = v == "on"),
            ),
        ))
        .child(line(
            "Page frame",
            segment::<S>(
                "preview-gallery-frame",
                &[("0", "0"), ("4", "4"), ("9", "9"), ("12", "12")],
                match s.page_frame.0 as u8 {
                    0 => "0",
                    4 => "4",
                    12 => "12",
                    _ => "9",
                },
                live(|m, v| m.settings.page_frame = Number(v.parse().unwrap_or(9.0))),
            ),
        ))
        .child(line(
            "Accent",
            segment::<S>(
                "preview-gallery-accent",
                &[
                    ("plum", "Plum"),
                    ("blue", "Blue"),
                    ("green", "Green"),
                    ("orange", "Orange"),
                ],
                [
                    ("plum", ProfileColor::Plum),
                    ("blue", ProfileColor::Blue),
                    ("green", ProfileColor::Green),
                    ("orange", ProfileColor::Orange),
                ]
                .into_iter()
                .find(|&(_, c)| accent(c) == p.accent)
                .map_or("plum", |(v, _)| v),
                live(|m, v| {
                    m.profile.accent = accent(match v {
                        "blue" => ProfileColor::Blue,
                        "green" => ProfileColor::Green,
                        "orange" => ProfileColor::Orange,
                        _ => ProfileColor::Plum,
                    });
                }),
            ),
        ))
        .child(line(
            "Custom theme",
            segment::<S>(
                "preview-gallery-theme",
                &[("off", "Off"), ("on", "On")],
                if p.theme.is_some() { "on" } else { "off" },
                live(|m, v| m.profile.theme = (v == "on").then(|| starting_theme(SAMPLE_THEME))),
            ),
        ))
        .child(line(
            "Focus",
            pager::<S>(focus_index, PREVIEW_IDS.len() + 1, ink, |i| {
                with_gallery(|_, m| m.focus = i.checked_sub(1).map(|i| PREVIEW_IDS[i]));
            }),
        ))
        .child(caption(format!("focus: {focus}"), ink))
}

/// The setter of a live mock control: `f` applies the chosen value to the live mock.
fn live(f: fn(&mut GalleryMock, &'static str)) -> impl Fn(&'static str) + 'static {
    move |v| with_gallery(|_, m| f(m, v))
}

/// The page kind, the page arrows and the placement of the frames.
fn bar<S: 'static>(page: GalleryPage, ink: Color) -> El {
    let kind = match page {
        GalleryPage::Frames { .. } => "frames",
        GalleryPage::Mock(_) => "mock",
        GalleryPage::MockLive => "live",
    };
    let mut bar = row().gap(space::L).items_center().child(segment::<S>(
        "preview-gallery-page",
        &[("frames", "Frames"), ("mock", "Mocks"), ("live", "Live")],
        kind,
        |v| {
            with_gallery(|page, _| {
                *page = match v {
                    "mock" => GalleryPage::Mock(0),
                    "live" => GalleryPage::MockLive,
                    _ => gallery_page(),
                };
            });
        },
    ));
    match page {
        GalleryPage::Frames {
            index,
            address_in_sidebar,
        } => {
            bar = bar
                .child(pager::<S>(index, FRAME_PAGES, ink, |i| {
                    with_gallery(|page, _| {
                        if let GalleryPage::Frames { index, .. } = page {
                            *index = i;
                        }
                    });
                }))
                .child(segment::<S>(
                    "preview-gallery-placement",
                    &[
                        ("toolbar", "Toolbar address"),
                        ("sidebar", "Sidebar address"),
                    ],
                    if address_in_sidebar {
                        "sidebar"
                    } else {
                        "toolbar"
                    },
                    |v| {
                        with_gallery(|page, _| {
                            if let GalleryPage::Frames {
                                address_in_sidebar, ..
                            } = page
                            {
                                *address_in_sidebar = v == "sidebar";
                            }
                        });
                    },
                ));
        }
        GalleryPage::Mock(index) => {
            bar = bar.child(pager::<S>(index, mock_pages().len(), ink, |i| {
                with_gallery(|page, _| *page = GalleryPage::Mock(i));
            }));
        }
        GalleryPage::MockLive => {}
    }
    bar
}

/// `PreviewGallery` (Gallery.tsx:117-127), on the route `onboarding-preview-gallery` of a debug build
/// (previews/index.ts:5). A release build draws nothing there.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    if !cfg!(debug_assertions) {
        return el();
    }
    let dark = cx.system_dark();
    let theme = use_theme();
    let ink = theme.roles.text_secondary;
    let (page, mock) = with_gallery(|page, mock| (*page, mock.clone()));
    let body = match page {
        GalleryPage::Frames {
            index,
            address_in_sidebar,
        } => frames_page(index, address_in_sidebar, dark, ink),
        GalleryPage::Mock(index) => mock_page(cx, index, ink),
        GalleryPage::MockLive => row()
            .gap(space::XL)
            .child(mock_cell(cx, "preview-gallery-live", &mock, LIVE_CELL, ink))
            .child(live_controls::<S>(&mock, ink)),
    };
    col()
        .w_full()
        .h_full()
        .fill(theme.roles.card)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .min_h(0.0)
        .child(
            col()
                .gap(space::L)
                .pt(space::HUGE)
                .px(space::XL)
                .pb(space::XL)
                .child(bar::<S>(page, ink))
                .child(body),
        )
}
