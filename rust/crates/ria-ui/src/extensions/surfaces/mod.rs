// Ported from ardia apps/browser/src/components/extensions/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The extension surfaces (issue #260) and the screen of `Route::ExtensionSurfaces`: a window with its toolbar
//! actions, its page that takes CRX drops and its side panel rail, under the popup, install and pin overlays of
//! [`overlays`], over the placeholder provider of [`fixture`].
//!
//! Changes from Ardia: the screen is a demonstration for development. Its controls stand in for what reaches the
//! surfaces in Ardia: the window and tab switches, the Pin Extensions… command, the install requests of the Web Store
//! and of a folder, the end of an install, a dropped file, and a hidden page that crashes. `tokens.ts` lives here.

pub mod action_popup;
pub mod crx_drop;
pub mod fixture;
pub mod install;
pub mod overlays;
pub mod side_panel;

use std::path::PathBuf;

use rune::{Color, Cx, El, Tx, col, el, row};

use crate::extensions::toolbar::anchors;
use crate::extensions::toolbar::fixture::{icon_pixels, toolbar_order};
use crate::host::Host;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconLook, Lit, Pill};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, ink, space, use_theme, with_alpha};
use action_popup::page_key;
use fixture::{MAIN, PRIVATE, SETTINGS, Sample, SurfacesFixture, fixture, update};

/// `EXTENSION_ICON` (`tokens.ts:13`): the icon beside the install title.
pub const EXTENSION_ICON: f32 = 36.0;
/// `PERMISSIONS_MAX_HEIGHT` and `PIN_LIST_MAX_HEIGHT` (`tokens.ts:14-15`).
pub const PERMISSIONS_MAX_HEIGHT: f32 = 180.0;
pub const PIN_LIST_MAX_HEIGHT: f32 = 300.0;
/// `SIDE_PANEL_HEADER_PAD_RIGHT` (`tokens.ts:12`).
pub const SIDE_PANEL_HEADER_PAD_RIGHT: f32 = space::XS;
/// `EXTENSION_PAGE_BACKGROUND` (`tokens.ts:11`): an extension page draws on white in both modes.
pub const EXTENSION_PAGE_BACKGROUND: Color = ink::WHITE;
/// The text of a local preview page, on [`EXTENSION_PAGE_BACKGROUND`].
pub const PAGE_TEXT: Color = ink::BLACK;

/// `popupBorder` (`tokens.ts:4-9`).
pub fn popup_border(dark: bool) -> Color {
    if dark {
        with_alpha(ink::WHITE, 0.16)
    } else {
        with_alpha(ink::BLACK, 0.14)
    }
}

/// The toolbar's height in the demonstration window.
const TOOLBAR: f32 = 40.0;
/// The page and side panel area of the demonstration window.
const WINDOW_BODY: f32 = 460.0;

fn caption(content: impl Into<String>) -> El {
    Text::new(content)
        .size(TypeSize::Caption)
        .tone(|r| r.text_secondary)
        .build()
}

fn chip<S: 'static>(title: &str, on: bool, act: impl Fn(&mut SurfacesFixture) + 'static) -> El {
    Pill::chip(title)
        .primary(on)
        .build(&use_theme(), move |_: &mut S| update(&act))
}

fn prompt<S: 'static>(title: &str, act: impl Fn(&mut SurfacesFixture) + 'static) -> El {
    Pill::prompt(title).build(&use_theme(), move |_: &mut S| update(&act))
}

fn controls(label: &str, items: Vec<El>) -> El {
    row()
        .gap(space::S)
        .items_center()
        .child(el().w(96.0).child(caption(label)))
        .children(items)
}

/// The window and tab switches.
fn switches<S: 'static>(f: &SurfacesFixture) -> El {
    let windows = [(MAIN, "Main"), (PRIVATE, "Private"), (SETTINGS, "Settings")]
        .map(|(id, title)| chip::<S>(title, f.window == id, move |f| f.show_window(id)));
    let tabs = f.tabs.iter().map(|tab| {
        let id = tab.clone();
        chip::<S>(tab, f.tab == *tab, move |f| {
            f.show_tab(&id);
        })
    });
    row()
        .gap(space::S)
        .items_center()
        .child(caption("Window"))
        .children(windows)
        .child(el().w(space::XL))
        .child(caption("Tab"))
        .children(tabs)
}

/// The toolbar actions of the pinned extensions: a press opens the side panel or the popup of its extension.
fn toolbar<S: 'static>(f: &SurfacesFixture) -> El {
    let theme = use_theme();
    let pinned = toolbar_order(&f.window_extensions());
    let mut buttons = row().gap(2.0).items_center();
    for ext in &pinned {
        let id = ext.id.clone();
        let side_panel = ext.side_panel;
        let face = el()
            .size(16.0, 16.0)
            .pixels(&icon_pixels(ext.action_icon.as_deref().unwrap_or(&ext.id)));
        let open = f.popup.as_ref().is_some_and(|p| p.extension == ext.id);
        let button = IconButton::new("puzzlepiece.extension")
            .look(IconLook::Extension)
            .active(open)
            .tooltip(ext.name.clone())
            .toolbar()
            .child(face)
            .build(
                &theme,
                &Lit::new(false),
                move |_: &mut S, _| {
                    update(|f| {
                        if side_panel {
                            f.open_side_panel(&id)
                        } else {
                            f.open_popup(&id)
                        }
                    })
                },
                None,
            );
        buttons = buttons.child(anchors::measured::<S>(
            el().key(format!("surfaces-action-{}-{}-{}", f.window, f.tab, ext.id))
                .child(button),
            &f.window,
            &f.tab,
            &ext.id,
        ));
    }
    let field = el()
        .grow(1.0)
        .h(28.0)
        .radius(14.0)
        .fill(theme.roles.url_pill)
        .pl(space::L)
        .center_y()
        .child(caption(format!("https://example.com/{}", f.tab)));
    row()
        .h(TOOLBAR)
        .w_full()
        .items_center()
        .gap(space::M)
        .px(space::M)
        .child(field)
        .child(buttons)
}

/// The page of the shown tab, which takes CRX drops outside a private window.
fn page<S: 'static>(f: &SurfacesFixture) -> El {
    let hint = if f.private() {
        "A private window takes no extension packages."
    } else if f.drop_over {
        "Release to add the extension."
    } else {
        "Drop a .crx file here to add an extension."
    };
    let page = col()
        .key(page_key(&format!("window-{}", f.window)))
        .grow(1.0)
        .h_full()
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(EXTENSION_PAGE_BACKGROUND)
        .center()
        .gap(space::S)
        .focusable(true)
        .no_focus_ring()
        .label("Page")
        .child(
            Text::new(format!("example.com \u{b7} {}", f.tab))
                .color(PAGE_TEXT)
                .build(),
        )
        .child(
            Text::new(hint)
                .size(TypeSize::Small)
                .color(with_alpha(PAGE_TEXT, 0.6))
                .build(),
        );
    crx_drop::crx_drop_area::<S>(f.private(), page)
}

/// The demonstration browser window: toolbar, then the page beside the side panel rail.
fn browser_window<S: 'static>(f: &SurfacesFixture) -> El {
    col()
        .w_full()
        .h(TOOLBAR + WINDOW_BODY)
        .radius(12.0)
        .fill(use_theme().roles.panel)
        .child(toolbar::<S>(f))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(space::M)
                .pb(space::M)
                .child(page::<S>(f))
                .child(side_panel::view::<S>(f)),
        )
}

/// The demonstration Settings window: a request asked there shows in its sheet.
fn settings_window<S: 'static>(f: &SurfacesFixture) -> El {
    let sheet = if f.utility_sheet {
        "The install sheet shows."
    } else {
        "No sheet."
    };
    col()
        .w_full()
        .h(TOOLBAR + WINDOW_BODY)
        .radius(12.0)
        .fill(use_theme().roles.panel)
        .padding(space::XL)
        .gap(space::M)
        .child(Text::new("Profile Extensions").build())
        .child(caption(sheet))
        .child(prompt::<S>("Add Unpacked Extension\u{2026}", |f| {
            f.ask_install(Sample::Unpacked, SETTINGS);
        }))
}

fn ask<S: 'static>(title: &str, sample: Sample) -> El {
    prompt::<S>(title, move |f| {
        let window = f.window.clone();
        f.ask_install(sample, &window);
    })
}

/// The inputs that stand in for the triggers of the surfaces.
fn inputs<S: 'static>(f: &SurfacesFixture) -> El {
    let theme = use_theme();
    let focus = Pill::prompt("Focus Side Panel").build(&theme, |_: &mut S| {});
    let focus = focus.on_press_tx(|_: &mut S, tx: &mut Tx| {
        if let Some(key) = update(|f| f.panel_focus()) {
            tx.focus(page_key(&key), true);
        }
    });
    let busy = f.install.as_ref().is_some_and(|r| r.busy());
    col()
        .gap(space::S)
        .child(controls(
            "Install",
            vec![
                ask::<S>("Web Store", Sample::WebStore),
                ask::<S>("No Permissions", Sample::NoPermissions),
                ask::<S>("Unpacked", Sample::Unpacked),
                ask::<S>("Re-enable", Sample::ReEnable),
                ask::<S>("New Permissions", Sample::Permissions),
                ask::<S>("Error", Sample::Error),
                prompt::<S>("Ask in Settings", |f| {
                    f.ask_install(Sample::WebStore, SETTINGS);
                }),
            ],
        ))
        .child(controls(
            "Adding",
            vec![
                Pill::prompt("Install Succeeds")
                    .disabled(!busy)
                    .build(&theme, |_: &mut S| update(|f| f.finish_install(None))),
                Pill::prompt("Install Fails")
                    .disabled(!busy)
                    .build(&theme, |_: &mut S| {
                        update(|f| {
                            f.finish_install(Some("The package is not valid: CRX_HEADER_INVALID."))
                        })
                    }),
            ],
        ))
        .child(controls(
            "Pin & drop",
            vec![
                prompt::<S>("Pin Extensions\u{2026}", |f| f.open_pin_dialog()),
                prompt::<S>("Drop Grammar Helper.crx + notes.txt", |f| {
                    f.drop_crx(&[
                        PathBuf::from("/Users/me/Downloads/Grammar Helper.crx"),
                        PathBuf::from("/Users/me/Downloads/notes.txt"),
                    ]);
                }),
            ],
        ))
        .child(controls(
            "Side panel",
            vec![
                prompt::<S>("Open Notes", |f| f.open_side_panel("notes")),
                prompt::<S>("Open Reader", |f| f.open_side_panel("reader")),
                focus,
                prompt::<S>("Crash Hidden Card", |f| f.drop_hidden_crash()),
            ],
        ))
}

/// What the surfaces show and the newest action results.
fn status(f: &SurfacesFixture) -> El {
    let popup = f.popup.as_ref().map_or("none".to_string(), |p| {
        format!("{} on {} ({})", p.extension, p.window, p.tab)
    });
    let install = f.install.as_ref().map_or("none".to_string(), |r| {
        let state = match r.status {
            fixture::Status::Error(_) => "error",
            fixture::Status::Ready(_) => "ready",
            fixture::Status::Installing(_) => "installing",
            fixture::Status::Prompt(_) => "prompt",
        };
        format!("{state} in {}", r.window)
    });
    let line = format!(
        "Popup: {popup} \u{b7} Install: {install} \u{b7} Panel: {:?}, {} pt wide, {} cards",
        f.panel_state(&f.window),
        f.rail_width().round(),
        f.rendered_cards(&f.window).len(),
    );
    let log = f.log.iter().rev().take(4).map(|l| caption(l.clone()));
    col().gap(2.0).child(caption(line)).children(log)
}

/// The screen of `Route::ExtensionSurfaces`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let f = fixture();
    let window = if f.window == SETTINGS {
        settings_window::<S>(&f)
    } else {
        browser_window::<S>(&f)
    };
    let content = col()
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(space::M)
        .child(switches::<S>(&f))
        .child(window)
        .child(inputs::<S>(&f))
        .child(status(&f));
    let layers: Vec<El> = if f.window == SETTINGS {
        overlays::install_dialog_host::<S>(&f).into_iter().collect()
    } else {
        overlays::overlays::<S>(&f, &f.window)
    };
    el().key("extension-surfaces")
        .w_full()
        .h_full()
        .fill(use_theme().roles.card)
        .child(content)
        .children(layers)
}
