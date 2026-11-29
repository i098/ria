// Ported from ardia apps/browser/src/components/sidebar/FolderPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The folder panel (`FolderPanel.tsx`): the members of an open tile folder in a hover panel under its tile,
//! and the folder menu (`tileFolderContextItems`, `state/sidebar/tileFolderUi.ts:72-92`).
//!
//! Changes from Ardia:
//! - Ardia shows the folder menu as a native menu. Ria has no native menu port yet, so the menu is the kit
//!   popover with menu rows, at the point of the secondary press.
//! - "Rename…" asks for the name in the platform prompt (`platform/dialogs`), which has no port yet; the row
//!   shows and is off until it lands.
//! - The panel is a Rune modal: a press outside it closes it and goes no further, and focus stays in it.
//! - The member rows and the drop tail are drag sources and a drag region of `sidebar-drag`, which is not on
//!   main yet; while a folder is away in a drag the panel would also fade out with no motion.
//! - The open motion is a Rune transition on [`slide`]: scale 0.92 to 1 and the opacity. Closing unmounts it
//!   at once, as Ardia does.

use rune::{El, SpringPair, Transition, col, el};

use super::placeholder::{
    self, FolderPanelState, FolderSource, PinnedFixture, PinnedSource, WINDOW,
};
use super::tile_face::{HIDDEN_SCALE, slide};
use crate::sidebar::kit::hover::Rect;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::sidebar::kit::tokens::tab_row;
use crate::ui::controls::button::press_scale;
use crate::ui::floating::menu::{MenuRow, menu_separator};
use crate::ui::floating::overlays::hover_card;
use crate::ui::floating::popover::{Popover, PopoverWidth};
use crate::ui::motion::press::bounce_press_motion;
use crate::ui::motion::{PressMotion, hover_fill, press_motion};
use crate::ui::theme::{RadiusName, Theme, WeightName, layout, radius, space};
use ria_state::browser::{plural, tab_title};

/// `PANEL_GAP` (`FolderPanel.tsx:23`): the gap between the tile and the panel.
pub const PANEL_GAP: f32 = space::S;

/// The header of the panel (`FolderPanel.tsx:84`).
pub fn header_title(label: &str, members: usize) -> String {
    format!("{label} · {}", plural(members, "tab"))
}

/// The place of the panel in the sidebar root (`FolderPanel.tsx:72-76`): `[left, top, width]`.
pub fn panel_frame(root: Rect, anchor: Rect) -> [f32; 3] {
    let inset = layout::SIDEBAR_INSET;
    [
        inset,
        anchor.y + anchor.height + PANEL_GAP - root.y,
        root.width - inset * 2.0,
    ]
}

/// `FolderPanel` and `PanelBody` (`FolderPanel.tsx:27-96`): nothing until a folder of this window is open and
/// the sidebar root is measured.
pub fn folder_panel<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &PinnedFixture,
) -> Option<El> {
    let open = fixture.open(WINDOW)?;
    let root = fixture.root?;
    let members = fixture.members(WINDOW, &open.folder);
    if members.is_empty() {
        return None;
    }
    let [left, top, width] = panel_frame(root, open.anchor);
    let label = fixture.label(WINDOW, &open.folder);
    let header = {
        let folder = open.folder.clone();
        section_label(
            theme,
            &header_title(&label, members.len()),
            space::S,
            space::XXS,
            space::S,
            None,
        )
        .on_secondary_press(move |_: &mut S, at: rune::PointerPress, _| {
            placeholder::update(|f| f.menu = Some((folder.clone(), [at.x, at.y])))
        })
    };
    let rows = col().gap(layout::row_gap()).children(
        members
            .iter()
            .filter_map(|id| member_row::<S>(theme, images, fixture, id)),
    );
    let body = hover_card(width, Some(space::S)).child(header).child(rows);
    let opening = Transition::scale(HIDDEN_SCALE)
        .combined(Transition::opacity())
        .springs(SpringPair::new(slide(), slide()));
    Some(
        el().key(format!("folder-panel-{}", open.folder))
            .absolute(left, top)
            .w(width)
            .transition(Transition::asymmetric(opening, Transition::none()))
            .child(body.modal(true, |_: &mut S| placeholder::update(|f| f.close()))),
    )
}

/// `MemberRow` (`FolderPanel.tsx:98-132`): the icon and the title of a member at row height, the selected fill
/// when it is the active tab, the hover fill, and the squish of a row. A press closes the panel and activates
/// the tab.
fn member_row<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &PinnedFixture,
    id: &str,
) -> Option<El> {
    let tile = fixture.tile(id)?;
    let hovered = fixture.hovered.as_deref() == Some(id);
    let mut icon = TabIcon::from_facts(&tile, true);
    icon.tab_id = Some(id.to_owned());
    let title = tab_title(&tile.url, &tile.title, None);
    let color = if tile.active {
        theme.text_primary
    } else {
        theme.text_tab
    };
    let fill = hover_fill()
        .shown(hovered && !tile.active)
        .instant(tile.active)
        .color(theme.tab_hover)
        .radius(radius(RadiusName::Tile))
        .build();
    let row = sidebar_list_row(
        layout::row_height(),
        tile.active.then_some(theme.pinned_selected_fill),
        tab_row::CONTENT_LEFT,
        [
            fill,
            tab_icon(theme, images, &icon),
            sidebar_row_label(&title, color, WeightName::Regular, false, tile.sleeping),
        ],
    )
    .press(theme.tab_pressed);
    let squish = press_motion() == PressMotion::Bounce;
    let id = id.to_owned();
    Some(
        press_scale(row, squish, bounce_press_motion::ROW_PRESS_SCALE)
            .key(format!("folder-member-{id}"))
            .label(title)
            .on_hover_change({
                let id = id.clone();
                move |_: &mut S, on, _| placeholder::update(|f| f.hovered = on.then(|| id.clone()))
            })
            .on_press(move |_: &mut S| {
                placeholder::update(|f| {
                    f.close();
                    f.activate(&id);
                })
            }),
    )
}

/// The folder menu (`tileFolderContextItems`, `tileFolderUi.ts:72-80`) at the point of the press that opened
/// it. A choice runs its action and closes the panel (`openTileFolderMenu`, `tileFolderUi.ts:82-92`).
pub fn folder_menu<S: 'static>(fixture: &PinnedFixture) -> Option<El> {
    let (folder, [x, y]) = fixture.menu.clone()?;
    let count = fixture.members(WINDOW, &folder).len();
    if count == 0 {
        return None;
    }
    let choose = |change: fn(&mut PinnedFixture, &str)| {
        let folder = folder.clone();
        move |_: &mut S| {
            placeholder::update(|f| {
                change(f, &folder);
                f.menu = None;
                f.close();
            })
        }
    };
    let rows = vec![
        MenuRow::new(format!("Unpin {}", plural(count, "Tab")))
            .icon("pin.slash")
            .on_press(choose(PinnedFixture::unpin_folder))
            .build(),
        menu_separator(),
        // shortcut: off until the platform prompt (`platform/dialogs`) has a port; then it asks for the name.
        MenuRow::new("Rename…")
            .icon("pencil")
            .disabled(true)
            .build(),
        menu_separator(),
        MenuRow::new("Remove Folder")
            .icon("folder.badge.minus")
            .on_press(choose(PinnedFixture::dissolve_folder))
            .build(),
    ];
    Some(
        Popover::<S>::new(PopoverWidth::S, y)
            .left(x)
            .on_dismiss(|_: &mut S, _| placeholder::update(|f| f.menu = None))
            .build("folder-menu", || col().children(rows)),
    )
}
