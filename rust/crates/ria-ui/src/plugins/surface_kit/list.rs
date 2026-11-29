// Ported from ardia apps/browser/src/components/plugins/SurfaceList.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ListNode`: the searchable list of a plugin, its sections, item rows and accessories, and the detail pane of
//! the current item.
//!
//! Changes from Ardia:
//! - The query, the chosen row and the selection report live in [`super::fixture::SurfaceKitUi`] under the
//!   list's node key, in place of `useState` and `useRef`.
//! - `useRevealRow` is Rune's `Tx::scroll_into_view` on the row's key, which also scrolls only as far as needed.
//! - `selectedItemId` sets the first selection; a later change of the prop does not replace the user's pick.

use std::rc::Rc;

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use rune::{El, ScrollSpec, Tx, col, el, row};

use super::basics::{
    context_menu, loading_spinner, menu_button, secondary, surface_icon, tertiary,
};
use super::surface::{Surface, kit, node_prop, render};
use super::tokens;
use crate::host::Host;
use crate::plugins::surface_runtime::nodes::{
    actions_in, bool_, field, fill_tone_of, flatten_nodes, fuzzy_score, handler_ref, prop, records,
    str_, strings,
};
use crate::ui::controls::{FieldKeys, SearchField};
use crate::ui::primitives::{Badge, BadgeTone, Divider, ListRow, Text, empty_state};
use crate::ui::theme::{TypeSize, WeightName, space};

/// One row of the list: a section header or an item.
enum Entry<'a> {
    Section {
        key: String,
        title: Option<String>,
        subtitle: Option<String>,
    },
    Item {
        node: &'a PluginNode,
        id: String,
    },
}

fn item_fields(n: &PluginNode) -> Vec<String> {
    let mut out: Vec<String> = [str_(prop(n, "title")), str_(prop(n, "subtitle"))]
        .into_iter()
        .flatten()
        .collect();
    out.extend(strings(prop(n, "keywords")));
    out
}

/// `itemEntry`: the item's ID, else its node key in its section, else its place.
fn item_entry<'a>(node: &'a PluginNode, fallback: String, scope: &str) -> Entry<'a> {
    let id = str_(prop(node, "id"))
        .or_else(|| {
            node.key
                .as_ref()
                .and_then(|k| str_(Some(k)))
                .map(|k| format!("{scope}k:{k}"))
        })
        .unwrap_or(fallback);
    Entry::Item { node, id }
}

/// `entriesOf` (SurfaceList.tsx:17-36): the sections and items that match `query`; a section without a match
/// drops out.
fn entries_of<'a>(list: &'a PluginNode, query: &str, filtering: bool) -> Vec<Entry<'a>> {
    let matches = |entry: &Entry| match entry {
        Entry::Item { node, .. } if filtering => {
            let fields = item_fields(node);
            let refs: Vec<Option<&str>> = fields.iter().map(|f| Some(f.as_str())).collect();
            fuzzy_score(query, &refs) > 0
        }
        _ => true,
    };
    let keep = |n: &PluginNode| n.r#type == "ListItem" || n.r#type == "ListSection";
    let mut out = Vec::new();
    for (section_index, node) in flatten_nodes(&list.children, &keep).into_iter().enumerate() {
        if node.r#type == "ListItem" {
            let entry = item_entry(node, format!("i{section_index}"), "");
            if matches(&entry) {
                out.push(entry);
            }
            continue;
        }
        let scope = format!("s{section_index}");
        let items: Vec<Entry> = flatten_nodes(&node.children, &|n| n.r#type == "ListItem")
            .into_iter()
            .enumerate()
            .map(|(index, item)| item_entry(item, format!("{scope}i{index}"), &scope))
            .filter(|e| matches(e))
            .collect();
        if items.is_empty() {
            continue;
        }
        out.push(Entry::Section {
            key: scope,
            title: str_(prop(node, "title")),
            subtitle: str_(prop(node, "subtitle")),
        });
        out.extend(items);
    }
    out
}

/// Choose row `id` of the list keyed `key`; a new pick counts as the user's (`choose`, SurfaceList.tsx:71-74).
fn choose<S: Host>(s: &mut S, key: &str, id: &str, effective: Option<&str>) {
    let kit = kit(s);
    if effective != Some(id) {
        kit.effects.borrow_mut().user_picked.insert(key.to_owned());
    }
    kit.selected.insert(key.to_owned(), id.to_owned());
}

/// `activate` (SurfaceList.tsx:84-89): choose the row, then its `onSelect`, else its first action, else the
/// list's first action.
fn activate<S: Host>(
    s: &mut S,
    instance: &str,
    key: &str,
    list: &PluginNode,
    item: &PluginNode,
    id: &str,
) {
    let effective = kit(s).selected.get(key).cloned();
    choose(s, key, id, effective.as_deref());
    let kit = kit(s);
    if let Some(handler) = handler_ref(prop(item, "onSelect")) {
        kit.fire(instance, Some(handler), &[], true);
        return;
    }
    let row_panel = node_prop(item, "actions");
    let list_panel = node_prop(list, "actions");
    let (row_actions, list_actions) = (
        actions_in(row_panel.as_ref()),
        actions_in(list_panel.as_ref()),
    );
    if let Some(action) = row_actions.first().or(list_actions.first()) {
        kit.run(instance, action);
    }
}

fn row_key(key: &str, id: &str) -> String {
    format!("{key}/row:{id}")
}

/// `ListNode` (SurfaceList.tsx:43-131).
pub fn list_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let search_key = format!("{key}/search");
    let search_text = str_(prop(node, "searchText"));
    let fresh = rune::TextEdit::new(search_text.clone().unwrap_or_default());
    let edit = search_edit(cx, node, &search_key, search_text.as_ref(), &fresh);
    let query = edit.text.clone();
    let filtering = !matches!(prop(node, "filtering"), Some(Json::Bool(false)));
    let entries = entries_of(node, &query, filtering);
    let items: Vec<(&PluginNode, &str)> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Item { node, id } => Some((*node, id.as_str())),
            Entry::Section { .. } => None,
        })
        .collect();
    let selected = cx
        .ui
        .selected
        .get(key)
        .cloned()
        .or_else(|| str_(prop(node, "selectedItemId")));
    let current = items
        .iter()
        .find(|(_, id)| Some(*id) == selected.as_deref())
        .or(items.first())
        .copied();
    let effective = current.map(|(_, id)| id.to_owned());
    report_selection(cx, node, key, effective.as_deref());

    let current_node = current.map(|(n, _)| n);
    let row_panel = current_node.and_then(|n| node_prop(n, "actions"));
    let list_panel = node_prop(node, "actions");
    let mut active: Vec<&PluginNode> = actions_in(row_panel.as_ref());
    active.extend(actions_in(list_panel.as_ref()));
    cx.register(key, &active);
    let inner = cx.deeper();

    let at = items
        .iter()
        .position(|(_, id)| Some(*id) == effective.as_deref())
        .unwrap_or(0);
    let keys = list_keys::<S>(inner, node, key, &items, at, effective.as_deref());
    let placeholder = str_(prop(node, "searchBarPlaceholder")).unwrap_or_else(|| "Search".into());
    let search = SearchField::new(
        edit,
        move |s: &mut S| kit(s).search(&search_key, search_text.as_deref()),
        &placeholder,
    )
    .autofocus()
    .keys(keys)
    .build(cx.theme);
    let header = row()
        .w_full()
        .gap(space::S)
        .center_y()
        .child(el().grow(1.0).child(search))
        .children(bool_(prop(node, "isLoading")).then(loading_spinner))
        .children(menu_button::<S>(
            cx,
            list_panel.as_ref(),
            &format!("{key}/menu"),
        ));
    let rows = list_rows::<S>(cx, node, key, &entries, &query, effective.as_deref());
    let detail = current_node
        .filter(|_| bool_(prop(node, "isShowingDetail")))
        .and_then(|n| node_prop(n, "detail"));
    col()
        .w_full()
        .h_full()
        .gap(space::S)
        .child(header)
        .child(list_body::<S>(inner, key, rows, detail))
}

/// The search text of a list: the user's edit, unless the plugin set a new `searchText`. A changed query fires
/// `onSearchTextChange`.
fn search_edit<'a>(
    cx: Surface<'a>,
    node: &PluginNode,
    search_key: &str,
    search_text: Option<&String>,
    fresh: &'a rune::TextEdit,
) -> &'a rune::TextEdit {
    let edit = match cx.ui.edits.get(search_key) {
        Some(edit) if search_text.is_none() || cx.ui.seen_search.get(search_key) == search_text => {
            edit
        }
        _ => fresh,
    };
    if cx.changed(search_key, &edit.text) {
        cx.ui.fire(
            cx.instance,
            handler_ref(prop(node, "onSearchTextChange")),
            &[Json::String(edit.text.clone())],
            true,
        );
    }
    edit
}

/// The keys of the search field: the arrows move the selection, Return activates the row, and the surface's
/// shortcuts pass on.
fn list_keys<S: Host>(
    inner: Surface,
    node: &PluginNode,
    key: &str,
    items: &[(&PluginNode, &str)],
    at: usize,
    effective: Option<&str>,
) -> FieldKeys<S> {
    let ids: Rc<Vec<(PluginNode, String)>> = Rc::new(
        items
            .iter()
            .map(|(n, id)| ((*n).clone(), (*id).to_owned()))
            .collect(),
    );
    let mut keys = FieldKeys {
        extra: inner.field_keys::<S>(),
        ..FieldKeys::default()
    };
    {
        let (ids, key, effective) = (
            Rc::clone(&ids),
            key.to_owned(),
            effective.map(str::to_owned),
        );
        keys.arrow = Some(Box::new(move |s: &mut S, by: i8, tx: &mut Tx| {
            if ids.is_empty() {
                return;
            }
            let len = ids.len() as isize;
            let next = &ids[((at as isize + by as isize + len) % len) as usize].1;
            choose(s, &key, next, effective.as_deref());
            tx.scroll_into_view(row_key(&key, next));
        }));
    }
    let (key, list, instance) = (key.to_owned(), node.clone(), inner.instance.to_owned());
    keys.submit = Some(Box::new(move |s: &mut S, _: bool, _: &mut Tx| {
        if let Some((item, id)) = ids.get(at) {
            activate(s, &instance, &key, &list, item, id);
        }
    }));
    keys
}

/// The section headers and item rows of a list, or its empty view.
fn list_rows<S: Host>(
    cx: Surface,
    node: &PluginNode,
    key: &str,
    entries: &[Entry],
    query: &str,
    effective: Option<&str>,
) -> Vec<El> {
    if entries.is_empty() {
        let empty = node_prop(node, "emptyView").and_then(|view| {
            render::<S>(
                cx.deeper(),
                &PluginChild::Node(view),
                &format!("{key}/empty"),
            )
        });
        let title = if query.is_empty() {
            "Nothing here yet"
        } else {
            "No results"
        };
        return vec![empty.unwrap_or_else(|| empty_state("magnifyingglass", title, None))];
    }
    let list = Rc::new(node.clone());
    let instance: Rc<str> = cx.instance.into();
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Section {
                key: k,
                title,
                subtitle,
            } => section_header(title.clone(), subtitle.clone()).key(format!("{key}/{k}")),
            Entry::Item { node: item, id } => {
                let row =
                    item_row::<S>(cx, item, &row_key(key, id), Some(id.as_str()) == effective);
                let (key, list, item, id, instance) = (
                    key.to_owned(),
                    Rc::clone(&list),
                    (*item).clone(),
                    id.clone(),
                    Rc::clone(&instance),
                );
                row.on_press(move |s: &mut S| activate(s, &instance, &key, &list, &item, &id))
            }
        })
        .collect()
}

/// The scrolling rows, and beside them the detail pane when the current row shows one.
fn list_body<S: Host>(inner: Surface, key: &str, rows: Vec<El>, detail: Option<PluginNode>) -> El {
    let rows = col()
        .key(format!("{key}/rows"))
        .pb(tokens::ICON_BOX)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .children(rows);
    let body = row().w_full().grow(1.0).gap(space::S);
    let Some(detail) = detail else {
        return body.child(rows.grow(1.0));
    };
    let pane = render::<S>(inner, &PluginChild::Node(detail), &format!("{key}/detail"));
    body.child(rows.grow(1.0 - tokens::DETAIL_WIDTH))
        .child(Divider::new().vertical().build())
        .child(
            col()
                .key(format!("{key}/detail-scroll"))
                .grow(1.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .children(pane),
        )
}

/// Report a changed effective selection, with whether the user made it (SurfaceList.tsx:60-68). The first
/// render records the selection without a report.
fn report_selection(cx: Surface, node: &PluginNode, key: &str, effective: Option<&str>) {
    let mut fx = cx.ui.effects.borrow_mut();
    let now = effective.map(str::to_owned);
    let Some(last) = fx.notified.insert(key.to_owned(), now.clone()) else {
        return;
    };
    if last == now {
        return;
    }
    let gesture = fx.user_picked.remove(key);
    drop(fx);
    let arg = match now {
        Some(id) => Json::String(id),
        None => Json::Null,
    };
    cx.ui.fire(
        cx.instance,
        handler_ref(prop(node, "onSelectionChange")),
        &[arg],
        gesture,
    );
}

/// `SectionHeader`: a divider for a section without a title, else its title and subtitle.
fn section_header(title: Option<String>, subtitle: Option<String>) -> El {
    if title.is_none() && subtitle.is_none() {
        return Divider::new().inset(space::S).build();
    }
    row()
        .gap(space::S)
        .px(space::M)
        .py(space::XS)
        .center_y()
        .children(title.map(|t| {
            Text::new(t)
                .size(TypeSize::Caption)
                .weight(WeightName::Semibold)
                .tone(secondary)
                .build()
        }))
        .children(subtitle.map(|t| Text::new(t).size(TypeSize::Caption).tone(tertiary).build()))
}

/// `ItemRow`: the icon, title, subtitle and accessories of an item; a secondary press opens its actions.
fn item_row<S: Host>(cx: Surface, node: &PluginNode, key: &str, selected: bool) -> El {
    let p = |k| prop(node, k);
    let hovered = cx.ui.hover.as_deref() == Some(key);
    let title = str_(p("title")).unwrap_or_default();
    let subtitle = str_(p("subtitle"));
    let icon = surface_icon(cx, str_(p("icon")), None, tokens::ICON);
    let accessories = accessories(cx, node);
    let hover_key = key.to_owned();
    let body = ListRow::new()
        .selected(selected)
        .hovered(hovered)
        .height(tokens::ITEM_HEIGHT)
        .build(|_| {
            row()
                .w_full()
                .gap(space::M)
                .center_y()
                .children(icon)
                .child(
                    row()
                        .grow(1.0)
                        .gap(space::S)
                        .center_y()
                        .child(Text::new(title).lines(1).build().shrink())
                        .children(subtitle.map(|t| {
                            Text::new(t)
                                .size(TypeSize::Small)
                                .tone(secondary)
                                .lines(1)
                                .build()
                                .shrink()
                        })),
                )
                .child(accessories)
        })
        .key(key.to_owned())
        .role("option")
        .on_hover_change(move |s: &mut S, on: bool, _: &mut Tx| {
            let kit = kit(s);
            if on {
                kit.hover = Some(hover_key.clone());
            } else if kit.hover.as_deref() == Some(hover_key.as_str()) {
                kit.hover = None;
            }
        });
    let panel = node_prop(node, "actions");
    context_menu::<S>(cx, body, panel.as_ref())
}

/// `Accessories`: each accessory's icon, tag and text, then the item's badge.
fn accessories(cx: Surface, node: &PluginNode) -> El {
    let roles = &cx.theme.roles;
    let mut out = row().gap(space::S).center_y();
    for a in records(prop(node, "accessories")) {
        let fill = fill_tone_of(field(a, "tone")).map(|role| role(roles));
        let mut one = row()
            .center_y()
            .children(surface_icon(
                cx,
                str_(field(a, "icon")),
                field(a, "tone"),
                tokens::ICON,
            ))
            .children(str_(field(a, "tag")).map(|tag| {
                let mut badge = Badge::new(tag).tone(BadgeTone::Chip);
                if let Some(fill) = fill {
                    badge = badge.fill(fill).color(roles.on_accent);
                }
                badge.build()
            }))
            .children(
                str_(field(a, "text"))
                    .map(|t| Text::new(t).size(TypeSize::Small).tone(tertiary).build()),
            );
        if let Some(tip) = str_(field(a, "tooltip")) {
            one = one.help(tip);
        }
        out = out.child(one);
    }
    out.children(str_(prop(node, "badge")).map(|b| Badge::new(b).tone(BadgeTone::Chip).build()))
}
