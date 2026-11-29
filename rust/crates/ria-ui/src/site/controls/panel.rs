// Ported from ardia apps/browser/src/components/site/SiteControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SiteControlsPanel`: the 288-point glass panel of the page's site. It has the action tiles, the extensions,
//! the Settings section of an origin, and the footer with the connection chip and More.
//!
//! Changes from Ardia:
//! - The settings, blocker, engine and media state are the fixture's ([`super::fixture`]). Share, Find, Cast,
//!   the Settings window and the toast of Copy Clean Link write a line to the fixture log in place of their surface.
//! - The Share tile keeps its window rect in the fixture on each layout, so the press reads it before the panel
//!   closes (`measureInWindow`, SiteControls.tsx:135-139).
//! - A choice menu drops from the row that opened it, not from the pointer.
//! - The Developer Mode row is not built: Ardia's `DEVELOPER_BAR_IN_CORE` (`developerMode.ts:53`) is false, so Ardia
//!   never shows it.

use std::collections::BTreeMap;

use ria_core::url::clean_url::clean_url;
use ria_state::browser::tab_label;
use ria_state::shared::url::is_web_page_url;
use rune::{El, PopupItem, PopupMenu, Tx, col, el, row};

use super::connection::{certificate_details, connection_chip, connection_row};
use super::fixture::{
    ALL_UNREAD_TITLE, Engine, Expanded, Fixture, PERMISSIONS, Permission, Setting, SettingType,
    SettingValue, Tab, WINDOW, blocker_label, choice_title, fixture, update,
};
use super::parts::{
    Press, action_tile, grid_columns, more_button, setting_row, site_panel, tile_row,
};
use super::reader::{reader_look_row, reader_row};
use super::site_extensions::site_extensions;
use super::translate::translate_rows;
use super::zoom::zoom_stepper;
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::plugins::chrome::site_switch_rows::{SettingRowArgs, site_switch_rows};
use crate::sidebar::kit::labels::section_label;
use crate::ui::controls::{Knob, Switch, SwitchKind};
use crate::ui::floating::popover::panel as metrics;
use crate::ui::floating::popover::popover_value;
use crate::ui::floating::{MenuRow, PanelHeader, Popover, PopoverWidth, menu_separator};
use crate::ui::primitives::Divider;
use crate::ui::theme::{Theme, space};

thread_local! {
    static UNREAD_KNOB: Knob = Knob::new();
    static FULL_URL_KNOB: Knob = Knob::new();
}

/// `close` (SiteControls.tsx:81): `setPopover(tabId, null)`.
fn close<S>(_: &mut S) {
    update(|f| f.panel_open = false);
}

/// `canShare` (`share.ts:5`).
fn can_share(tab: &Tab) -> bool {
    let url = tab.url.to_ascii_lowercase();
    url.starts_with("http:") || url.starts_with("https:")
}

/// `canChooseSiteUnread` (`unreadSites.ts:37`).
fn can_choose_unread(tab: &Tab) -> bool {
    !tab.private && !tab.host().is_empty()
}

/// The value of a permission row: its choice title, or an ellipsis while the settings load.
fn permission_title(
    f: &Fixture,
    tab: &Tab,
    settings: Option<&BTreeMap<SettingType, Setting>>,
    p: &Permission,
) -> String {
    match settings {
        None => "\u{2026}".into(),
        Some(s) => {
            let value = f
                .permission_value(tab, p.kind, Some(s))
                .unwrap_or(SettingValue::Ask);
            choice_title(p.kind, value).into()
        }
    }
}

/// `pickPermission` (SiteControls.tsx:117-123): the choices with the current one checked, dropped from `anchor`.
fn pick_permission<S: 'static>(tx: &mut Tx, tab: &str, p: Permission, anchor: String) {
    let f = fixture();
    let Some(t) = f.tab(tab) else {
        return;
    };
    let settings = f.settings_of(t);
    let current = f.permission_value(t, p.kind, settings.as_ref());
    let menu =
        PopupMenu::new().items(p.choices.iter().map(|v| {
            PopupItem::new(v.id(), choice_title(p.kind, *v)).checked(Some(*v) == current)
        }));
    let tab = tab.to_string();
    tx.popup_menu(menu, anchor, move |_: &mut S, picked, _| {
        if let Some(value) = picked.and_then(SettingValue::from_id) {
            update(|f| f.set_permission(&tab, p.kind, value));
        }
    });
}

/// `recommendedTitle` (SiteControls.tsx:93).
fn recommended_title(engine: Engine, streaming: bool) -> String {
    if streaming {
        format!("Recommended ({})", engine.name())
    } else {
        format!("Default ({})", engine.name())
    }
}

/// `opensIn` (SiteControls.tsx:155): the page engine in a private window, else the rule or the default.
pub fn opens_in(f: &Fixture, tab: &Tab) -> String {
    let (recommended, streaming) = f.recommended(tab);
    if tab.private {
        return tab.engine.name().into();
    }
    match f.engine_rules.get(&tab.host()) {
        Some(rule) => rule.name().into(),
        None => recommended_title(recommended, streaming),
    }
}

/// `pickEngine` (SiteControls.tsx:156-170): a private window has no persistent default choice.
pub fn engine_menu(f: &Fixture, tab: &Tab) -> PopupMenu {
    let rule = f.engine_rules.get(&tab.host()).copied();
    let checked = |engine: Engine| {
        if tab.private {
            tab.engine == engine
        } else {
            rule == Some(engine)
        }
    };
    let mut menu = PopupMenu::new();
    if !tab.private {
        let (recommended, streaming) = f.recommended(tab);
        menu = menu
            .item(
                PopupItem::new("default", recommended_title(recommended, streaming))
                    .checked(rule.is_none()),
            )
            .separator();
    }
    menu.items([Engine::Chromium, Engine::Webkit].map(|e| {
        PopupItem::new(
            if e == Engine::Webkit {
                "webkit"
            } else {
                "chromium"
            },
            e.name(),
        )
        .checked(checked(e))
    }))
}

fn pick_engine<S: 'static>(tx: &mut Tx, tab: &str) {
    let f = fixture();
    let Some(t) = f.tab(tab) else {
        return;
    };
    let tab = tab.to_string();
    tx.popup_menu(
        engine_menu(&f, t),
        "site-setting-engine",
        move |s: &mut S, picked, _| {
            let Some(choice) = picked else {
                return;
            };
            close(s);
            update(|f| {
                let Some(t) = f.tab(&tab).cloned() else {
                    return;
                };
                match choice {
                    "default" => f.open_page_in(&tab, f.recommended(&t).0, None),
                    "webkit" => f.open_page_in(&tab, Engine::Webkit, Some(Engine::Webkit)),
                    _ => f.open_page_in(&tab, Engine::Chromium, Some(Engine::Chromium)),
                }
            });
        },
    );
}

/// `toggle` (SiteControls.tsx:171): one footer section at a time.
fn toggle(section: Expanded) {
    update(|f| {
        f.expanded = if f.expanded == Some(section) {
            None
        } else {
            Some(section)
        }
    });
}

/// The action tiles (SiteControls.tsx:173-217): Share, Copy Clean Link, Find on Page, then Picture in Picture for
/// a video or Cast for a site.
fn tiles<S: 'static>(theme: &Theme, tab: &Tab) -> Vec<El> {
    let mut tiles = Vec::new();
    if can_share(tab) {
        let url = tab.url.clone();
        let share = action_tile(
            theme,
            "share",
            "square.and.arrow.up",
            "Share\u{2026}",
            None,
            move |s: &mut S, _| {
                close(s);
                update(|f| {
                    let [x, y, w, h] = f.share_anchor;
                    f.note(format!("Share {url} from {x:.0},{y:.0} {w:.0}x{h:.0}"));
                });
            },
        )
        .on_layout(|_: &mut S, rect| update(|f| f.share_anchor = rect));
        tiles.push(share);
    }
    let url = tab.url.clone();
    tiles.push(action_tile(
        theme,
        "copy",
        "link",
        "Copy Clean Link",
        None,
        move |s: &mut S, tx| {
            close(s);
            let clean = clean_url(&url);
            tx.copy(clean.clone());
            // The title of the toast of `copyPageUrl` (`selection.ts:124`).
            update(|f| {
                f.note(if clean != url {
                    "Copied a clean link without trackers"
                } else {
                    "Copied Current URL"
                })
            });
        },
    ));
    if is_web_page_url(&tab.url) {
        let id = tab.id.clone();
        tiles.push(action_tile(
            theme,
            "find",
            "text.magnifyingglass",
            "Find on Page",
            None,
            move |s: &mut S, _| {
                close(s);
                update(|f| f.note(format!("Find on page in {id}")));
            },
        ));
    }
    if tab.video || tab.pip {
        let id = tab.id.clone();
        let (icon, label) = if tab.pip {
            ("pip.exit", "Exit Picture in Picture")
        } else {
            ("pip.enter", "Picture in Picture")
        };
        tiles.push(action_tile(
            theme,
            "pip",
            icon,
            label,
            Some(tab.pip),
            move |s: &mut S, _| {
                update(|f| f.toggle_pip(&id));
                close(s);
            },
        ));
    } else if tab.origin.is_some() {
        tiles.push(action_tile(
            theme,
            "cast",
            "tv.and.mediabox",
            "Cast\u{2026}",
            None,
            cast::<S>,
        ));
    }
    tiles
}

fn cast<S>(s: &mut S, _: &mut Tx) {
    close(s);
    update(|f| f.note(format!("Opened the cast picker of {WINDOW}")));
}

/// The Settings section of an origin (SiteControls.tsx:226-253): the blocker, the plugin switches, Opens in and
/// the featured permissions.
fn settings_section<S: 'static>(theme: &Theme, f: &Fixture, tab: &Tab) -> El {
    let top_gap =
        site_panel::SECTION_GAP - (site_panel::SETTING_HEIGHT - site_panel::SETTING_BADGE) / 2.0;
    let mut section = col().w_full().child(section_label(
        theme,
        "Settings",
        metrics::INSET,
        site_panel::SECTION_TOP,
        top_gap,
        None,
    ));
    let blocker = f.blocker(tab);
    let host = tab.host();
    let blocker_press: Option<Press<S>> = match blocker {
        None => None,
        Some(b) if b.enabled => Some(Box::new(move |_: &mut S, _| {
            update(|f| f.set_blocking(&host, !b.allowed));
        })),
        Some(_) => Some(Box::new(|s: &mut S, _| {
            close(s);
            update(|f| f.note("Opened Settings: General"));
        })),
    };
    section = section.child(setting_row(
        theme,
        "blocker",
        "shield.lefthalf.filled",
        "Block Ads & Trackers",
        &blocker_label(blocker, tab.blocked),
        blocker.is_some_and(|b| b.enabled && !b.allowed),
        blocker_press,
    ));
    if let Some(plugin_tab) = tab.plugin_tab {
        section = section.child(site_switch_rows::<S>(
            plugin_tab,
            |args: SettingRowArgs<S>| {
                let press = args.on_press.clone();
                setting_row(
                    theme,
                    &args.key,
                    &args.icon,
                    &args.title,
                    args.value,
                    args.on,
                    Some(Box::new(move |s: &mut S, _| press(s))),
                )
            },
        ));
    }
    let id = tab.id.clone();
    section = section.children(tab.can_switch_engine().then(|| {
        setting_row(
            theme,
            "engine",
            tab.engine.symbol(),
            "Opens in",
            &opens_in(f, tab),
            f.engine_rules.contains_key(&tab.host()),
            Some(Box::new(move |_: &mut S, tx| pick_engine::<S>(tx, &id))),
        )
    }));
    let featured = f.featured.clone().unwrap_or_default();
    let settings = f.settings_of(tab);
    for p in PERMISSIONS.iter().filter(|p| featured.contains(&p.kind)) {
        let (id, p) = (tab.id.clone(), *p);
        let key = format!("{:?}", p.kind).to_lowercase();
        let anchor = format!("site-setting-{key}");
        let on = f.permission_value(tab, p.kind, settings.as_ref()) == Some(SettingValue::Allow);
        section = section.child(setting_row(
            theme,
            &key,
            p.badge,
            p.title,
            &permission_title(f, tab, settings.as_ref(), &p),
            on,
            Some(Box::new(move |_: &mut S, tx| {
                pick_permission::<S>(tx, &id, p, anchor.clone())
            })),
        ));
    }
    section
}

/// The connection section (SiteControls.tsx:255-266): the header, the connection row and the certificate.
fn connection_section(theme: &Theme, tab: &Tab) -> El {
    let mut props = FaviconProps::new(tab.url.clone());
    props.size = metrics::ICON_SLOT;
    let icon = favicon(&*PlaceholderFavicons::themed(theme.dark), &props);
    let title = tab_label(&tab.url, &tab.title, None);
    let mut section = col()
        .w_full()
        .child(menu_separator())
        .child(
            PanelHeader::new(icon, title)
                .subtitle(tab.title.clone())
                .build(),
        )
        .child(connection_row(theme, tab.security.as_ref()));
    if let Some(security) = tab.security.as_ref().filter(|s| s.certificate.is_some()) {
        section = section.child(certificate_details(theme, security));
    }
    section.key("site-connection")
}

/// `clearData` (SiteControls.tsx:131-135): the confirmation asks first; the result shows under the row.
pub fn cleared_title(cookies: u32) -> String {
    match cookies {
        0 => "Cleared site data".into(),
        1 => "Cleared 1 cookie and site data".into(),
        n => format!("Cleared {n} cookies and site data"),
    }
}

/// The More section (SiteControls.tsx:268-319): the zoom row, then the rows of a site origin, then the unread and
/// full URL rows.
fn more_section<S: 'static>(theme: &Theme, f: &Fixture, tab: &Tab, cast_tile: bool) -> El {
    let origin = tab.origin.is_some();
    col()
        .w_full()
        .key("site-more-rows")
        .child(menu_separator())
        .child(
            MenuRow::new("Zoom")
                .icon("plus.magnifyingglass")
                .accessory(zoom_stepper::<S>(theme, &tab.id, tab.zoom, true))
                .build(),
        )
        .children((origin && !cast_tile).then(|| {
            MenuRow::new("Cast\u{2026}")
                .icon("tv.and.mediabox")
                .action(|row| row.on_press_tx(cast::<S>))
                .build()
        }))
        .children(origin.then(|| origin_rows::<S>(theme, f, tab)))
        .children((origin && can_choose_unread(tab)).then(|| unread_row::<S>(theme, f, tab)))
        .child(
            MenuRow::new("Show Full URL")
                .icon("text.alignleft")
                .accessory(panel_switch(
                    theme,
                    f.show_full_url,
                    &FULL_URL_KNOB,
                    |_: &mut S, on| update(|f| f.show_full_url = on),
                ))
                .build(),
        )
}

/// A panel toggle that turns a value on and off (`Toggle look="panel"`).
fn panel_switch<S: 'static>(
    theme: &Theme,
    value: bool,
    knob: &'static std::thread::LocalKey<Knob>,
    on_change: impl Fn(&mut S, bool) + 'static,
) -> El {
    knob.with(|knob| {
        Switch::new(value)
            .kind(SwitchKind::Panel)
            .build(theme, knob, on_change)
    })
}

/// The rows of a site origin: the other engine, Reader, translation, the other permissions, the Site Settings
/// link of Chromium and the clear-data row (SiteControls.tsx:281-305).
fn origin_rows<S: 'static>(theme: &Theme, f: &Fixture, tab: &Tab) -> El {
    let other = tab.engine.other();
    let id = tab.id.clone();
    let mut rows = col().w_full().children(tab.can_switch_engine().then(|| {
        MenuRow::new(format!("Open Page in {}", other.name()))
            .icon(other.symbol())
            .on_press(move |s: &mut S| {
                close(s);
                update(|f| f.toggle_page_engine(&id));
            })
            .build()
    }));
    rows = rows
        .child(menu_separator())
        .children(reader_row::<S>(tab, close::<S>))
        .children(reader_look_row::<S>(
            theme,
            tab,
            f.reader_size,
            f.reader_serif,
        ))
        .children(translate_rows::<S>(theme, f, tab, close::<S>));
    let featured = f.featured.clone().unwrap_or_default();
    let settings = f.settings_of(tab);
    rows = rows.children(
        PERMISSIONS
            .iter()
            .filter(|p| !featured.contains(&p.kind))
            .map(|p| {
                let (id, p) = (tab.id.clone(), *p);
                let key = format!("site-permission-{:?}", p.kind).to_lowercase();
                let value = popover_value::<S>(
                    &permission_title(f, tab, settings.as_ref(), &p),
                    None,
                    None,
                    move |_| {},
                )
                .key(key.clone())
                .on_press_tx(move |_: &mut S, tx| pick_permission::<S>(tx, &id, p, key.clone()));
                MenuRow::new(p.title)
                    .icon(p.icon)
                    .accessory(value)
                    .build()
                    .key(format!("site-permission-row-{:?}", p.kind).to_lowercase())
            }),
    );
    if tab.engine == Engine::Chromium {
        let origin = tab.origin.clone().unwrap_or_default();
        rows = rows.child(
            MenuRow::new("Site Settings\u{2026}")
                .icon("slider.horizontal.3")
                .on_press(move |s: &mut S| {
                    close(s);
                    update(|f| f.note(format!("Opened Settings: site settings of {origin}")));
                })
                .build(),
        );
    }
    let mut clear = MenuRow::new("Clear Cookies and Site Data\u{2026}")
        .icon("trash")
        .on_press(|_: &mut S| update(|f| f.confirm_clear = true));
    if let Some(cleared) = f.cleared.clone() {
        clear = clear.detail(cleared);
    }
    rows.child(menu_separator())
        .child(clear.build().key("site-clear"))
}

/// The unread row (SiteControls.tsx:306-316): the count of this site when the counts are on, else the switch
/// that turns the counts on for all sites.
fn unread_row<S: 'static>(theme: &Theme, f: &Fixture, tab: &Tab) -> El {
    let host = tab.host();
    let row = if f.show_unread_counts {
        MenuRow::new("Show Unread Count")
            .icon("app.badge")
            .accessory(panel_switch(
                theme,
                !f.unread_hidden.contains(&host),
                &UNREAD_KNOB,
                move |_: &mut S, on| {
                    update(|f| {
                        if on {
                            f.unread_hidden.remove(&host);
                        } else {
                            f.unread_hidden.insert(host.clone());
                        }
                    })
                },
            ))
    } else {
        MenuRow::new(ALL_UNREAD_TITLE)
            .icon("app.badge")
            .detail("All sites")
            .accessory(panel_switch(theme, false, &UNREAD_KNOB, |_: &mut S, on| {
                update(|f| f.show_unread_counts = on)
            }))
    };
    row.build()
}

/// `SiteControlsPanel` (SiteControls.tsx:50-329) for the shown tab of `f`, `top` points down and `left` points
/// from the leading edge of the overlay layer.
pub fn site_controls_panel<S: 'static>(theme: &Theme, f: &Fixture, top: f32, left: f32) -> El {
    let tab = f.current();
    Popover::<S>::new(PopoverWidth::Points(site_panel::WIDTH), top)
        .left(left)
        .on_dismiss(|s: &mut S, _| close(s))
        .fit_height(true)
        .glass(true)
        .build("site-controls", || {
            let tiles = tiles::<S>(theme, tab);
            let columns = grid_columns(tiles.len());
            let cast_tile = !(tab.video || tab.pip) && tab.origin.is_some();
            let expanded = f.expanded;
            let footer_top = if tab.origin.is_some() {
                space::M
            } else {
                space::XL
            };
            // The panel's width, not `w_full`: a long row then wraps inside the panel instead of
            // pushing the popover's scroll column past its surface.
            let mut body = col()
                .w(site_panel::WIDTH)
                .pt(metrics::INSET)
                .child(tile_row(tiles))
                .child(site_extensions::<S>(theme, WINDOW, columns, close::<S>));
            if tab.origin.is_some() {
                body = body.child(settings_section::<S>(theme, f, tab));
            }
            match expanded {
                Some(Expanded::Connection) => body = body.child(connection_section(theme, tab)),
                Some(Expanded::More) => {
                    body = body.child(more_section::<S>(theme, f, tab, cast_tile))
                }
                None => {}
            }
            let chip = connection_chip::<S>(
                theme,
                tab.security.as_ref(),
                expanded == Some(Expanded::Connection),
                |_: &mut S, _| toggle(Expanded::Connection),
            );
            let more = more_button::<S>(theme, expanded == Some(Expanded::More), |_: &mut S| {
                toggle(Expanded::More)
            });
            body.child(
                el().w_full()
                    .mt(footer_top)
                    .child(Divider::new().inset(space::XL).build()),
            )
            .child(
                row()
                    .w_full()
                    .items_center()
                    .px(metrics::INSET)
                    .pt(space::ML)
                    .pb(space::L)
                    .child(chip)
                    .child(el().grow(1.0))
                    .child(more),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::super::fixture::site_controls_fixture;
    use super::*;

    #[test]
    fn opens_in_names_the_rule_or_the_default() {
        let mut f = site_controls_fixture();
        let secure = f.tab("secure").cloned().unwrap();
        assert_eq!(opens_in(&f, &secure), "Default (Chromium)");
        let video = f.tab("video").cloned().unwrap();
        assert_eq!(opens_in(&f, &video), "Recommended (WebKit)");
        f.open_page_in("secure", Engine::Webkit, Some(Engine::Webkit));
        let secure = f.tab("secure").cloned().unwrap();
        assert_eq!(opens_in(&f, &secure), "WebKit");
        let private = f.tab("private").cloned().unwrap();
        assert_eq!(opens_in(&f, &private), "Chromium");
    }

    #[test]
    fn a_private_window_has_no_default_engine_choice() {
        let f = site_controls_fixture();
        let private = f.tab("private").cloned().unwrap();
        assert!(engine_menu(&f, &private).find("default").is_none());
        let secure = f.tab("secure").cloned().unwrap();
        assert!(
            engine_menu(&f, &secure)
                .find("default")
                .is_some_and(|i| i.is_checked())
        );
    }

    #[test]
    fn the_clear_result_counts_cookies() {
        assert_eq!(cleared_title(0), "Cleared site data");
        assert_eq!(cleared_title(1), "Cleared 1 cookie and site data");
        assert_eq!(cleared_title(14), "Cleared 14 cookies and site data");
    }
}
