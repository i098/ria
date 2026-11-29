// Ria original, no Ardia source.

//! The context menus (`Route::ContextMenus`, issue #251): the page, tab, group, sidebar, bookmark, download and
//! history menus of Ardia, drawn by Rune over the synthetic targets of [`source`] (`RIA_OPEN=context-menus`).
//!
//! Each target opens its menu on a secondary press or Control-click. The line at the top says what the last
//! choice did, and a bulk History removal asks first.

pub mod bookmarks;
pub mod downloads;
pub mod geometry;
pub mod history;
pub mod keyboard;
pub mod page;
pub mod popup;
pub mod sidebar;
pub mod source;
pub mod tabs;

use std::cell::Cell;

use rune::{Cx, El, col, el, row, text};

use crate::host::Host;
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, text_style};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, WeightName};
use popup::{captured, context_area, popup};
use source::{MenuAction, MenuKind, PageHit, read, write};

/// The key of the screen; the menus are placed inside its rectangle.
const ROOT: &str = "context-menus";

thread_local! {
    /// The sidebar captures the secondary presses of its rows (`ContextMenuArea(capturesDescendants: true)`).
    static CAPTURE: Cell<bool> = const { Cell::new(false) };
}

/// The menus screen: the targets, what the last choice did, the open menu and the History confirmation.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let room = cx.window_layout(ROOT).unwrap_or([0.0, 0.0, 1200.0, 800.0]);
    let last = read(|m| m.last.clone());
    let body = col()
        .padding(space::XXL)
        .gap(space::XL)
        .child(
            text(last)
                .font(text_style(TypeSize::Body))
                .color(theme.text_primary),
        )
        .child(
            row()
                .gap(space::XL)
                .items_start()
                .child(sidebar_column::<S>(&theme))
                .child(
                    col()
                        .gap(space::XL)
                        .grow(1.0)
                        .child(page_section::<S>(&theme))
                        .child(bookmarks_section::<S>(&theme))
                        .child(
                            row()
                                .gap(space::XL)
                                .child(downloads_section::<S>(&theme))
                                .child(history_section::<S>(&theme)),
                        ),
                ),
        );
    let mut root = el()
        .key(ROOT)
        .w_full()
        .h_full()
        .fill(theme.card)
        .child(body);
    if let Some(menu) = popup::<S>(room) {
        root = root.child(menu);
    }
    if let Some(rows) = read(|m| m.confirm.clone()) {
        root = root.child(confirm::<S>(&theme, rows.len()));
    }
    root
}

fn section(theme: &Theme, title: &str, body: El) -> El {
    col()
        .gap(space::M)
        .child(
            text(title.to_owned())
                .font(text_style(TypeSize::Caption))
                .color(theme.text_secondary),
        )
        .child(body)
}

/// A target: a labelled plate that opens `kind` on a secondary press.
fn target<S: Host>(
    theme: &Theme,
    label: &str,
    icon: Option<&str>,
    lit: bool,
    kind: MenuKind,
) -> El {
    let mut plate = row()
        .gap(space::S)
        .items_center()
        .px(space::L)
        .py(space::S)
        .radius(6.0)
        .border(1.0, theme.divider)
        .help(format!("Right-click or Control-click: {label}"));
    if lit {
        plate = plate.fill(theme.row_selected);
    }
    if let Some(icon) = icon {
        plate = plate.child(symbol(icon, 13.0, WeightName::Regular, theme.icon));
    }
    plate = plate.child(
        text(label.to_owned())
            .font(text_style(TypeSize::Small))
            .color(theme.text_primary),
    );
    context_area::<S>(plate, kind)
}

/// The sidebar: its tabs and group, a live folder, and its background.
fn sidebar_column<S: Host>(theme: &Theme) -> El {
    let capture = CAPTURE.with(Cell::get);
    let parent = capture.then_some(MenuKind::Sidebar);
    let (tabs, selection, groups) =
        read(|m| (m.tabs.clone(), m.selection.clone(), m.groups.clone()));
    let trip = groups
        .iter()
        .find(|g| g.id == "trip")
        .map_or("Group".into(), |g| g.name.clone());
    let rows = tabs.iter().map(|t| {
        let title = if t.title.is_empty() {
            "New Tab"
        } else {
            t.title.as_str()
        };
        let kind = captured(MenuKind::Tab(t.id.clone()), parent.as_ref());
        target::<S>(theme, title, None, selection.contains(&t.id), kind)
    });
    let toggle = Push::new(if capture {
        "Rows open their own menus"
    } else {
        "Sidebar takes row presses"
    })
    .build(theme, |_: &mut S| CAPTURE.with(|c| c.set(!c.get())));
    let list = col()
        .gap(space::S)
        .child(target::<S>(
            theme,
            &trip,
            Some("folder"),
            false,
            captured(MenuKind::Group("trip".into()), parent.as_ref()),
        ))
        .children(rows)
        .child(target::<S>(
            theme,
            "Pull requests",
            Some("arrow.triangle.pull"),
            false,
            MenuKind::LiveFolder,
        ))
        .child(toggle);
    let background = col()
        .w(240.0)
        .min_h(560.0)
        .padding(space::M)
        .radius(8.0)
        .fill(theme.panel)
        .child(list);
    section(
        theme,
        "Sidebar: tabs (Shop and Pull request 42 are selected), group, live folder, background",
        context_area::<S>(background, MenuKind::Sidebar),
    )
}

/// The page: a link, an image, a video, audio, selected text, a field, and the bare page.
fn page_section<S: Host>(theme: &Theme) -> El {
    let hit = |f: fn(&mut PageHit)| {
        let mut h = PageHit::default();
        f(&mut h);
        MenuKind::Page(h)
    };
    let targets = row()
        .gap(space::M)
        .wrap()
        .child(target::<S>(
            theme,
            "Link",
            Some("link"),
            false,
            hit(|h| h.link = Some("https://guide.example.com/lisbon".into())),
        ))
        .child(target::<S>(
            theme,
            "Image",
            Some("photo"),
            false,
            hit(|h| h.image = Some("https://img.example.com/tram.jpg".into())),
        ))
        .child(target::<S>(
            theme,
            "Linked image",
            Some("photo"),
            false,
            hit(|h| {
                h.link = Some("https://guide.example.com/tram".into());
                h.image = Some("https://img.example.com/tram.jpg".into());
            }),
        ))
        .child(target::<S>(
            theme,
            "Video",
            Some("play.rectangle"),
            false,
            hit(|h| h.video = Some(true)),
        ))
        .child(target::<S>(
            theme,
            "Audio",
            Some("speaker.wave.2"),
            false,
            hit(|h| h.video = Some(false)),
        ))
        .child(target::<S>(
            theme,
            "Selected text",
            Some("text.cursor"),
            false,
            hit(|h| h.selection = "Lisbon trams run until midnight".into()),
        ))
        .child(target::<S>(
            theme,
            "Text field",
            Some("character.cursor.ibeam"),
            false,
            hit(|h| h.editable = true),
        ))
        .child(target::<S>(
            theme,
            "Field with selection",
            Some("character.cursor.ibeam"),
            false,
            hit(|h| {
                h.editable = true;
                h.selection = "tram 28".into();
            }),
        ));
    let page = col()
        .gap(space::L)
        .padding(space::L)
        .radius(8.0)
        .fill(theme.panel)
        .child(targets);
    section(
        theme,
        "Page: right-click the empty page for Back, Forward and Reload",
        context_area::<S>(page, MenuKind::Page(PageHit::default())),
    )
}

/// The bookmarks bar with its background and Import button, and the rows and Organize button of the bookmarks page.
fn bookmarks_section<S: Host>(theme: &Theme) -> El {
    let (bar, rows) = read(|m| (m.bar.clone(), m.rows.clone()));
    let chips = bar.iter().map(|b| {
        let icon = if b.url.is_some() { "globe" } else { "folder" };
        target::<S>(
            theme,
            &b.title,
            Some(icon),
            false,
            MenuKind::BarNode(b.id.clone()),
        )
    });
    let bar_el = row()
        .gap(space::S)
        .padding(space::S)
        .radius(6.0)
        .fill(theme.panel)
        .children(chips)
        .child(target::<S>(
            theme,
            "Import Bookmarks",
            Some("square.and.arrow.down"),
            false,
            MenuKind::ImportButton,
        ));
    let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    let page_rows = rows.iter().map(|r| {
        let icon = if r.url.is_some() { "globe" } else { "folder" };
        target::<S>(
            theme,
            &r.title,
            Some(icon),
            false,
            MenuKind::BookmarkRows {
                ids: vec![r.id.clone()],
                show_path: false,
            },
        )
    });
    let page = row()
        .gap(space::S)
        .wrap()
        .child(target::<S>(
            theme,
            "Organize",
            Some("ellipsis.circle"),
            false,
            MenuKind::Organize,
        ))
        .children(page_rows)
        .child(target::<S>(
            theme,
            "Search result",
            Some("magnifyingglass"),
            false,
            MenuKind::BookmarkRows {
                ids: vec![ids[0].clone()],
                show_path: true,
            },
        ))
        .child(target::<S>(
            theme,
            "All 3 selected",
            Some("checklist"),
            true,
            MenuKind::BookmarkRows {
                ids,
                show_path: false,
            },
        ));
    section(
        theme,
        "Bookmarks: the bar (right-click its background too) and the bookmarks page",
        col()
            .gap(space::M)
            .child(context_area::<S>(bar_el, MenuKind::BarBackground))
            .child(page),
    )
}

fn downloads_section<S: Host>(theme: &Theme) -> El {
    let downloads = read(|m| m.downloads.clone());
    let rows = downloads.iter().map(|d| {
        let label = format!("{} ({:?})", d.name, d.state);
        target::<S>(
            theme,
            &label,
            Some("arrow.down.circle"),
            false,
            MenuKind::Download(d.id.clone()),
        )
    });
    section(theme, "Downloads", col().gap(space::S).children(rows))
}

fn history_section<S: Host>(theme: &Theme) -> El {
    let history = read(|m| m.history.clone());
    let mut rows: Vec<El> = history
        .iter()
        .enumerate()
        .map(|(i, (title, _))| {
            target::<S>(
                theme,
                title,
                Some("clock"),
                false,
                MenuKind::History(vec![i]),
            )
        })
        .collect();
    if history.len() > 1 {
        let all: Vec<usize> = (0..history.len()).collect();
        rows.push(target::<S>(
            theme,
            &format!("All {} selected", all.len()),
            Some("checklist"),
            true,
            MenuKind::History(all),
        ));
    }
    section(theme, "History", col().gap(space::S).children(rows))
}

/// `confirmRemoveSelected` (`historyMenus.ts:3-12`).
fn confirm<S: Host>(theme: &Theme, count: usize) -> El {
    let answer = |yes: bool| {
        move |_: &mut S| {
            write(|m| m.apply(MenuAction::Confirm(yes)));
        }
    };
    Dialog::<S>::new(SheetSize::Xs)
        .on_dismiss(|_: &mut S, _| {
            write(|m| m.apply(MenuAction::Confirm(false)));
        })
        .build("context-menus-confirm", || {
            col()
                .w_full()
                .child(dialog_title(
                    history::CONFIRM_TITLE,
                    None,
                    Some(Subtitle::Text(format!(
                        "{} ({count} pages)",
                        history::CONFIRM_MESSAGE
                    ))),
                ))
                .child(dialog_actions(
                    None,
                    None,
                    vec![
                        Push::new("Cancel").build(theme, answer(false)),
                        Push::new(history::CONFIRM_BUTTON)
                            .kind(PushKind::Destructive)
                            .build(theme, answer(true)),
                    ],
                ))
        })
}
