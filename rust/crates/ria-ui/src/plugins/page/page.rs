// Ported from ardia apps/browser/src/components/plugins/PluginPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginPage`: the page of a plugin in a tab. It shows the view panel the path selects, the plugin's file page,
//! or a centred notice with "Open Plugin Settings".
//!
//! Changes from Ardia:
//! - The hooks read [`super::fixture`]; `panelOfPath`, `pagePanelAt` and `pageViewUrl` of `state/plugins/pages`
//!   are ported here, beside their only reader.
//! - The view and the file page mount as surfaces of the surface kit (`plugins::surface_kit`). The file page is a
//!   themed `WebView` node, which draws the page model `PluginFileView` passes on; it shows no page context.
//! - The effect of PluginPage.tsx:48-50 runs as the page renders; the fixture keeps one wake per `(name, path)`.

use ria_core::search::js_text::encode_uri_component;
use ria_state::plugins::ProcessState;
use ria_state::shared::plugin_contributions::{PanelSpec, page_panel_of};
use ria_state::shared::plugin_names::is_page_path;
use ria_state::shared::plugin_protocol::PluginNode;
use rune::{El, col, el};

use super::fixture::{Manifest, with_fixture};
use crate::host::Host;
use crate::plugins::surface_kit::basics::secondary;
use crate::plugins::surface_kit::fixture::{Mount, SurfaceCase, WINDOW};
use crate::plugins::surface_kit::surface::{kit, plugin_surface};
use crate::plugins::surface_runtime::actions::action_menu;
use crate::plugins::surface_runtime::shortcuts::panel_shortcuts;
use crate::settings::index::SettingsPane;
use crate::settings::window::nav::open_settings;
use crate::ui::controls::Push;
use crate::ui::primitives::Text;
use crate::ui::theme::{Theme, TypeSize, WeightName, space, use_theme};

/// `PANEL_PARAM` (pages.ts:65).
const PANEL_PARAM: &str = "ardiaPanel";
/// The action menu's distance from the right of the page.
const MENU_RIGHT: f32 = 24.0;

/// A JS-truthy optional string: present and not empty.
fn set(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|v| !v.is_empty())
}

/// `isPagePanel` (PluginPage.tsx:26).
fn is_page_panel(p: &PanelSpec) -> bool {
    p.mode == "tab" || p.mode == "split"
}

/// `panelOfPath` (pages.ts:66-68): the first `ardiaPanel` parameter of 1 to 40 of `[A-Za-z0-9_-]`, ended by `&`
/// or the end of the path.
pub fn panel_of_path(path: &str) -> Option<&str> {
    let key = format!("{PANEL_PARAM}=");
    path.match_indices(&key).find_map(|(at, _)| {
        if at == 0 || !matches!(path.as_bytes()[at - 1], b'?' | b'&') {
            return None;
        }
        let rest = &path[at + key.len()..];
        let end = rest.find('&').unwrap_or(rest.len());
        let id = &rest[..end];
        let ok = (1..=40).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        ok.then_some(id)
    })
}

/// `viewPanelOf` (PluginPage.tsx:28-33): the view panel the path selects; else none when a file page is declared;
/// else the first page panel with a view.
pub fn view_panel_of<'a>(panels: &'a [PanelSpec], path: &str) -> Option<&'a PanelSpec> {
    if let Some(id) = panel_of_path(path) {
        return panels
            .iter()
            .find(|p| p.id == id && is_page_panel(p) && set(&p.view) && !set(&p.file));
    }
    if panels.iter().any(|p| is_page_panel(p) && set(&p.file)) {
        return None;
    }
    panels.iter().find(|p| is_page_panel(p) && set(&p.view))
}

/// `pagePanelAt` (pages.ts:72-75).
fn page_panel_at<'a>(panels: &'a [PanelSpec], path: &str) -> Option<&'a PanelSpec> {
    match panel_of_path(path) {
        Some(id) => panels.iter().find(|p| p.id == id && is_page_panel(p)),
        None => page_panel_of(panels),
    }
}

/// `pageFileOf` (pages.ts:77-79).
fn page_file_of<'a>(m: &'a Manifest, path: &str) -> Option<&'a str> {
    page_panel_at(&m.panels, path)?
        .file
        .as_deref()
        .filter(|f| !f.is_empty())
}

/// `withParam` (pages.ts:59-63).
fn with_param(url: &str, key: &str, value: &str) -> String {
    let (head, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let sep = if head.contains('?') { '&' } else { '?' };
    format!("{head}{sep}{key}={}{fragment}", encode_uri_component(value))
}

/// `pageViewUrl` (pages.ts:88-94): the URL of the file page at `path`, or `None` without one.
pub fn page_view_url(m: Option<&Manifest>, name: &str, path: &str) -> Option<String> {
    let source = m.filter(|_| is_page_path(path))?;
    let source = page_file_of(source, path)?;
    let parts: Vec<String> = source.split('/').map(encode_uri_component).collect();
    let file = format!("ardia-plugin://{name}/{}", parts.join("/"));
    Some(if path.is_empty() {
        file
    } else {
        with_param(&file, "ardiaPath", path)
    })
}

/// `Notice` (PluginPage.tsx:14-24): a centred title, detail and "Open Plugin Settings", which selects the plugin.
fn notice<S: Host>(theme: &Theme, name: &str, title: String, detail: &str) -> El {
    let name = name.to_owned();
    col()
        .w_full()
        .h_full()
        .center()
        .padding(space::XL)
        .gap(space::M)
        .fill(theme.roles.card)
        .child(
            Text::new(title)
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(Text::new(detail).tone(secondary).build())
        .child(
            Push::new("Open Plugin Settings").build(theme, move |s: &mut S| {
                // shortcut: the host opens no Settings window yet, so the window `open_settings` asks for is dropped,
                // as every other Settings entry does.
                let _ = open_settings(
                    s.ui_mut(),
                    Some(SettingsPane::Plugins),
                    None,
                    Some(name.clone()),
                );
            }),
        )
}

/// A surface of the page against the themed card (PluginPage.tsx:55-59, 67-69), with its action menu.
fn surface<S: Host>(state: &S, theme: &Theme, case: SurfaceCase, instance: String, pad: f32) -> El {
    // shortcut: the page mounts its surface into a copy of the kit's provider on each render, under its own
    // instance, so the kit's handlers (which write the shared provider) keep its state; a plugin surface store
    // replaces the copy.
    let mut ui = state.ui().surface_kit.clone();
    ui.mounts.push(Mount {
        plugin: case.plugin.into(),
        view: case.view.into(),
        kind: case.kind.into(),
        window: WINDOW.into(),
        context: case.context.clone(),
        instance: instance.clone(),
    });
    ui.cases.push(case);
    let body = plugin_surface::<S>(&ui, theme, ui.cases.len() - 1);
    let mut out = el()
        .w_full()
        .h_full()
        .fill(theme.roles.card)
        .child(col().w_full().h_full().padding(pad).child(body));
    if let Some(menu) = ui.menu.as_ref().filter(|m| m.instance == instance) {
        let actions: Vec<&PluginNode> = menu.actions.iter().collect();
        let hints = panel_shortcuts(&actions, &[]);
        let owned = menu.actions.clone();
        out = out.child(action_menu::<S>(
            &actions,
            &hints,
            menu.top,
            MENU_RIGHT,
            move |s: &mut S, index| {
                let kit = kit(s);
                kit.menu = None;
                if let Some(action) = owned.get(index) {
                    kit.run(&instance, action);
                }
            },
            |s: &mut S, _| kit(s).menu = None,
        ));
    }
    out
}

/// `PluginPage` (PluginPage.tsx:35-71) of plugin `name` in tab `tab_id`, whose page path is `path`.
pub fn plugin_page<S: Host>(state: &S, tab_id: &str, name: &str, path: &str) -> El {
    let theme = use_theme();
    let (eligible, spec, manifest, process) = with_fixture(|f| {
        (
            f.eligible,
            f.page_spec(name).cloned(),
            f.manifest(name).cloned(),
            f.process(name).cloned(),
        )
    });
    let active = manifest.is_some();
    let view_panel = manifest
        .as_ref()
        .and_then(|m| view_panel_of(&m.panels, path));
    let url = page_view_url(manifest.as_ref(), name, path);
    let title = spec
        .as_ref()
        .map(|s| s.title.clone())
        .or_else(|| view_panel.map(|p| p.title.clone()))
        .or_else(|| manifest.as_ref().map(|m| m.title.clone()))
        .unwrap_or_else(|| name.to_owned());
    if eligible && active && url.is_some() {
        with_fixture(|f| f.wake_for_file_page(name, path));
    }
    if !eligible {
        return notice::<S>(
            &theme,
            name,
            "Plugins aren't available in private windows".into(),
            "Open this plugin in a regular window.",
        );
    }
    if !active || (spec.is_none() && view_panel.is_none()) {
        return notice::<S>(
            &theme,
            name,
            format!("{title} is off"),
            "Turn the plugin on in Settings › Plugins to use its page.",
        );
    }
    if let Some(panel) = view_panel.filter(|p| set(&p.view) && url.is_none()) {
        let case = with_fixture(|f| f.view_case(name, panel, tab_id));
        let view = panel.view.as_deref().unwrap_or_default();
        return match case {
            Some(case) => surface(state, &theme, case, format!("{view}@{tab_id}"), space::M),
            None => el().w_full().h_full().fill(theme.roles.card),
        };
    }
    let Some(url) = url else {
        let failed = matches!(
            process,
            Some(ProcessState::Crashed { .. } | ProcessState::Failed { .. })
        );
        return if failed {
            notice::<S>(
                &theme,
                name,
                format!("{title} stopped"),
                "Its program isn't running. Restart it from Settings › Plugins.",
            )
        } else {
            notice::<S>(
                &theme,
                name,
                format!("{title} is starting…"),
                "Its program is getting the page ready.",
            )
        };
    };
    let file = manifest
        .as_ref()
        .and_then(|m| page_file_of(m, path))
        .unwrap_or_default();
    match with_fixture(|f| f.file_case(name, file, tab_id)) {
        Some(case) => surface(state, &theme, case, format!("page@{tab_id}"), 0.0),
        None => el()
            .w_full()
            .h_full()
            .fill(theme.roles.card)
            .child(Text::new(url).build()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(id: &str, view: Option<&str>, file: Option<&str>) -> PanelSpec {
        PanelSpec {
            id: id.into(),
            title: id.into(),
            icon: String::new(),
            mode: "tab",
            file: file.map(Into::into),
            view: view.map(Into::into),
            retain_context: false,
            side: None,
        }
    }

    #[test]
    fn the_path_selects_a_view_panel_and_a_file_page_wins_without_one() {
        let panels = [
            panel("chart", None, Some("views/chart.html")),
            panel("list", Some("list"), None),
        ];
        assert_eq!(panel_of_path("?x=1&ardiaPanel=list"), Some("list"));
        assert_eq!(panel_of_path("?ardiaPanel=list&x=1"), Some("list"));
        assert_eq!(panel_of_path("?xardiaPanel=list"), None);
        assert_eq!(panel_of_path("?ardiaPanel=a.b"), None);
        assert_eq!(
            view_panel_of(&panels, "?ardiaPanel=list").unwrap().id,
            "list"
        );
        assert!(view_panel_of(&panels, "").is_none(), "a file page wins");
        assert_eq!(view_panel_of(&panels[1..], "").unwrap().id, "list");
        assert!(view_panel_of(&panels, "?ardiaPanel=chart").is_none());
    }

    #[test]
    fn the_page_url_carries_the_path() {
        let m = Manifest {
            title: "Reader".into(),
            page: None,
            panels: vec![panel("page", None, Some("views/a b.html"))],
        };
        assert_eq!(
            page_view_url(Some(&m), "reader", "").as_deref(),
            Some("ardia-plugin://reader/views/a%20b.html")
        );
        assert_eq!(
            page_view_url(Some(&m), "reader", "/x?y=1").as_deref(),
            Some("ardia-plugin://reader/views/a%20b.html?ardiaPath=%2Fx%3Fy%3D1")
        );
        assert_eq!(page_view_url(None, "reader", ""), None);
    }
}
