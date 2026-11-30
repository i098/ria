// Ria original, no Ardia source.

//! The sidebar of the browser window (issue #480). Ardia's default layout is the sidebar (`tabLayout: "sidebar"`,
//! `state/settings/settings.ts:68`): a column of the default width at the left of the window, with no fill, so the
//! window backdrop shows through (`SidebarDock.tsx:372`). The column draws the host's tabs with the parts of the
//! sidebar routes: the pinned tabs as Top Apps tiles, the clear divider, a row for each other tab, then the New Tab
//! row, at the places of `geometry.ts` for the default traffic lights.
//!
//! The rows and the tiles run in the window [`HOST_WINDOW`], so a press selects or closes the host's tab and the
//! New Tab row opens a tab, as the strip and the toolbar did.

use ria_state::drag::SplitDropSide;
use ria_state::shared::window_layout::DEFAULT_SIDEBAR_WIDTH;
use ria_state::sidebar::Target;
use rune::{El, ScrollSpec, TextEdit, col, el};

use super::kit::geometry::{LIGHTS_CENTER, list_top_gap, sidebar_header_of};
use super::kit::hover::RowHoverCell;
use super::kit::row_look::SidebarRowLook;
use super::kit::tokens::sidebar_tokens;
use super::list::clear_divider::{DividerParts, band_height, clear_divider};
use super::list::group_block::{ListCx, sidebar_entry};
use super::list::model::{self, ListClock, ListEntry, Page, SystemClock};
use super::list::page_layout::GLOW_ROOM;
use super::live::LiveCx;
use super::pinned::pinned_grid::pinned_grid;
use super::pinned::placeholder::{self as pinned, PinnedFixture, TileData, TileEntry};
use super::rows::new_tab_row::new_tab_row;
use super::rows::placeholder::{
    CloseControl, NewTabInfo, RenameTarget, RowData, RowEntry, RowFlags, RowSource, RowUi,
    hover_cell_of,
};
use super::rows::tab_row_view::press_actions;
use super::rows::{ACTIVE, HOST_WINDOW, RowCx};
use super::search_tabs::result_row::Favicons;
use crate::favicon::source::PlaceholderFavicons;
use crate::host::{Host, StripTab};
use crate::live::tokens::live_colors;
use crate::ui::theme::{layout, use_theme};

/// The host's tabs as the rows read them: the tabs that are not pinned, in the order of the window.
struct HostTabs {
    tabs: Vec<StripTab>,
    rename: TextEdit,
}

impl HostTabs {
    fn tab(&self, key: &str) -> Option<&StripTab> {
        self.tabs.iter().find(|t| t.key == key && !t.pinned)
    }
}

impl RowSource for HostTabs {
    fn row(&self, tab_id: &str) -> Option<RowData> {
        self.tab(tab_id).map(|t| RowData {
            title: t.title.clone(),
            url: t.url.clone(),
            close_control: Some(CloseControl::close()),
            pane_ids: t.split.as_ref().map_or_else(Vec::new, |split| {
                self.tabs
                    .iter()
                    .filter(|p| p.split.as_ref() == Some(split))
                    .map(|p| p.key.clone())
                    .collect()
            }),
            ..RowData::default()
        })
    }
    fn rows(&self) -> Vec<RowEntry> {
        self.tabs
            .iter()
            .filter(|t| !t.pinned)
            .map(|t| RowEntry::Tab(t.key.clone()))
            .collect()
    }
}

impl HostTabs {
    /// The entries of the list and the groups of the host (`listSequence`): a group stands at the place of its
    /// first member and holds its members, and a split stands at the place of its first pane.
    fn list(&self) -> (Vec<ListEntry>, Vec<model::Group>) {
        let mut entries = Vec::new();
        let mut groups: Vec<model::Group> = Vec::new();
        let mut splits: Vec<&str> = Vec::new();
        for t in self.tabs.iter().filter(|t| !t.pinned) {
            let entry = match &t.split {
                Some(split) if splits.contains(&split.as_str()) => continue,
                Some(split) => {
                    splits.push(split);
                    ListEntry::Split(t.key.clone())
                }
                None => ListEntry::Tab(t.key.clone()),
            };
            let Some(g) = &t.group else {
                entries.push(entry);
                continue;
            };
            match groups.iter_mut().find(|group| group.id == g.id) {
                Some(group) => group.members.push(entry),
                None => {
                    entries.push(ListEntry::Group(g.id.clone()));
                    groups.push(model::Group {
                        id: g.id.clone(),
                        name: g.name.clone(),
                        color: g.color,
                        icon: None,
                        collapsed: g.collapsed,
                        shared: false,
                        shown_tab_ids: Vec::new(),
                        members: vec![entry],
                    });
                }
            }
        }
        (entries, groups)
    }
}

impl RowFlags for HostTabs {
    fn flags(&self, tab_id: &str) -> u32 {
        self.tab(tab_id)
            .map_or(0, |t| if t.active { ACTIVE } else { 0 })
    }
}

impl RowUi for HostTabs {
    fn renaming(&self) -> Option<RenameTarget> {
        None
    }
    fn quiet(&self) -> bool {
        false
    }
    fn hover_cell(&self, window: &str, target: &Target) -> RowHoverCell {
        hover_cell_of(window, target)
    }
    fn split_side(&self, _tab_id: &str) -> Option<SplitDropSide> {
        None
    }
    fn rename_text(&self) -> &TextEdit {
        &self.rename
    }
}

impl NewTabInfo for HostTabs {
    fn cleaned_count(&self) -> usize {
        0
    }
    fn split_view_available(&self) -> bool {
        false
    }
}

/// The pinned tabs as Top Apps tiles, with the tile under the pointer that the tiles keep in the pinned store.
fn tiles(tabs: &[StripTab]) -> PinnedFixture {
    let pinned: Vec<&StripTab> = tabs.iter().filter(|t| t.pinned).collect();
    PinnedFixture {
        cells: pinned
            .iter()
            .map(|t| TileEntry::Tab(t.key.clone()))
            .collect(),
        tabs: pinned
            .iter()
            .map(|t| {
                let data = TileData {
                    title: t.title.clone(),
                    url: t.url.clone(),
                    active: t.active,
                    ..TileData::default()
                };
                (t.key.clone(), data)
            })
            .collect(),
        hovered: pinned::fixture().hovered,
        ..PinnedFixture::default()
    }
}

/// The sidebar column of the browser window.
pub fn view<S: Host>(state: &S) -> El {
    let theme = use_theme();
    let width = DEFAULT_SIDEBAR_WIDTH as f32;
    let inset = layout::SIDEBAR_INSET;
    let tabs = state.tabs();
    let images = Favicons(PlaceholderFavicons::themed(theme.dark));
    let grid = pinned_grid::<S>(
        &theme,
        &images,
        &tiles(&tabs),
        press_actions::<S>(HOST_WINDOW),
        width - inset * 2.0,
        false,
        false,
    );
    let header = sidebar_header_of(false, LIGHTS_CENTER[1], false);
    // With no tiles, the divider sits right above the first row, at `firstRowTopOf` (`geometry.ts:56-58`).
    let top = if grid.is_some() {
        header
    } else {
        header + list_top_gap(false) - band_height()
    };
    let host = HostTabs {
        tabs,
        rename: TextEdit::default(),
    };
    let cx = RowCx {
        window_id: HOST_WINDOW,
        tokens: sidebar_tokens(theme.dark, theme.high_contrast_text),
        theme: theme.clone(),
        look: SidebarRowLook::default(),
        source: &host,
        flags: &host,
        ui: &host,
        images: &images,
        width,
    };
    let divider = clear_divider::<S>(
        &model::fixture(),
        DividerParts {
            lift: 0.0,
            clear: false,
            tidy: false,
            pinned: None,
        },
    );
    // The list keeps `GLOW_ROOM` around the rows, so the scroll view does not cut the glow of the selected row
    // (`SidebarPage.tsx:194,214`).
    let (entries, groups) = host.list();
    let fixture = model::ListFixture {
        list: entries,
        groups,
        ..model::fixture()
    };
    let page = Page {
        fixture: &fixture,
        rows: &host,
    };
    let lcx = ListCx {
        live: LiveCx {
            theme: theme.clone(),
            tokens: cx.tokens,
            colors: live_colors(),
            look: SidebarRowLook::default(),
            rows: cx,
        },
        page: &page,
        now: SystemClock.now_ms(),
        animated: false,
        band: None,
        drop_into: None,
    };
    let list = col()
        .key("window-sidebar-rows")
        .w_full()
        .px(inset)
        .pt(GLOW_ROOM)
        .gap(layout::row_gap())
        .children(
            fixture
                .list
                .iter()
                .map(|e| page.resolve(e).unwrap_or_else(|| e.clone()))
                .map(|entry| sidebar_entry::<S>(&lcx, &entry)),
        )
        .child(new_tab_row::<S>(&lcx.live.rows, &host));
    col()
        .key("window-sidebar")
        .w(width)
        .h_full()
        .pt(top)
        .child(col().w_full().px(inset).children(grid).child(divider))
        .child(
            el().w_full()
                .grow(1.0)
                .min_h(0.0)
                .mt(-GLOW_ROOM)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Env, Runtime};

    use super::*;
    use crate::host::{StripAction, TabAction, Ui};
    use crate::menus::source::MenuKind;

    #[derive(Default)]
    struct Window {
        ui: Ui,
        address: TextEdit,
        tabs: Vec<StripTab>,
        sent: Rc<RefCell<Vec<String>>>,
    }

    impl Host for Window {
        fn ui(&self) -> &Ui {
            &self.ui
        }
        fn ui_mut(&mut self) -> &mut Ui {
            &mut self.ui
        }
        fn address(&self) -> &TextEdit {
            &self.address
        }
        fn address_mut(&mut self) -> &mut TextEdit {
            &mut self.address
        }
        fn can_go_back(&self) -> bool {
            false
        }
        fn can_go_forward(&self) -> bool {
            false
        }
        fn tabs(&self) -> Vec<StripTab> {
            self.tabs.clone()
        }
        fn strip(&mut self, action: StripAction) {
            self.sent.borrow_mut().push(format!("{action:?}"));
        }
        fn tab(&mut self, action: TabAction) {
            self.sent.borrow_mut().push(format!("{action:?}"));
        }
    }

    fn tab(key: &str, active: bool, pinned: bool) -> StripTab {
        StripTab {
            key: key.into(),
            url: format!("https://{key}.example/"),
            title: format!("Title {key}"),
            active,
            pinned,
            ..StripTab::default()
        }
    }

    #[test]
    fn the_rows_tiles_and_new_tab_row_drive_the_host_tabs() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let state = Window {
            tabs: vec![
                tab("mail", false, true),
                tab("a", true, false),
                tab("b", false, false),
            ],
            sent: sent.clone(),
            ..Window::default()
        };
        let mut rt = Runtime::new(
            state,
            |s: &Window, _cx: &mut rune::Cx<Window>| view(s),
            (1360.0, 860.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let width = DEFAULT_SIDEBAR_WIDTH as f32;
        let inset = layout::SIDEBAR_INSET;
        // The tile row sits at `pinnedTop`, then the divider, then the rows at the row pitch.
        let tile = (
            inset + 8.0,
            layout::PINNED_TOP + layout::pinned_height() / 2.0,
        );
        let first_row = layout::PINNED_TOP + layout::pinned_height() + band_height();
        let row = |i: f32| {
            let y = first_row + (layout::row_height() + layout::row_gap()) * i;
            (width / 2.0, y + layout::row_height() / 2.0)
        };
        for (x, y) in [tile, row(1.0), row(2.0)] {
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(
            *sent.borrow(),
            ["Select(\"mail\")", "Select(\"b\")", "NewTab"],
            "a tile and a row select their tab, and the New Tab row opens one"
        );
        for ((x, y), key) in [(row(0.0), "a"), (tile, "mail")] {
            rt.pointer_move(x, y);
            rt.secondary_down(x, y);
            rt.secondary_up(x, y);
            rt.frame(1.0 / 60.0);
            let kind = crate::menus::source::read(|m| m.open.as_ref().map(|o| o.kind.clone()));
            assert!(
                matches!(&kind, Some(MenuKind::Tab(k)) if k == key),
                "a secondary press on {key} opens its tab menu, got {kind:?}"
            );
            crate::menus::source::write(|m| m.open = None);
        }
    }

    #[test]
    fn a_group_and_a_split_stand_at_their_first_tab() {
        let group = crate::host::StripGroup {
            id: "g".into(),
            name: "Work".into(),
            color: None,
            collapsed: false,
            tab_count: 2,
        };
        let mut tabs = vec![
            tab("a", true, false),
            tab("b", false, false),
            tab("c", false, false),
            tab("d", false, false),
        ];
        for t in &mut tabs[..2] {
            t.split = Some("s".into());
        }
        for t in &mut tabs[2..] {
            t.group = Some(group.clone());
        }
        let host = HostTabs {
            tabs,
            rename: TextEdit::default(),
        };
        let (entries, groups) = host.list();
        assert_eq!(
            entries,
            [ListEntry::Split("a".into()), ListEntry::Group("g".into())]
        );
        assert_eq!(
            groups[0].members,
            [ListEntry::Tab("c".into()), ListEntry::Tab("d".into())]
        );
        assert_eq!(host.row("b").unwrap().pane_ids, ["a", "b"]);
    }
}
