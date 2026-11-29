// Ported from ardia apps/browser/src/components/onboarding/sourceTiles.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `sourceTiles`: the browsers the source step offers, one tile per group, found or not.
//!
//! Changes from Ardia:
//! - The browsers found come from [`SourceCatalog`], a placeholder (captain order 2026-11-28: UI first, stores
//!   later). [`SourceSeed`] finds Arc, Dia and Chrome; `fileExists` of `state/app/system` and `listBrowsers` of
//!   `state/import/importApi` replace it when those stores land.
//! - `PRESET_NAMES` and `presetFor` (`state/onboarding/presets.ts:7-21`, `:131`) live here, and the fresh preset is
//!   named Ria.

use std::cell::RefCell;

use ria_state::shared::platform_features::{FindsBrowsersBy, PLATFORM_FEATURES};

/// The id of the "Starting fresh" tile (`BrowserSourceId`'s `"fresh"`).
pub const FRESH: &str = "fresh";

/// `SourceCandidate` (sourceTiles.ts:4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceCandidate {
    pub id: &'static str,
    pub name: &'static str,
    pub app: &'static str,
    pub import_id: Option<&'static str>,
    pub only_when_found: bool,
    pub listed_only: bool,
}

const fn app(id: &'static str, name: &'static str, app: &'static str) -> SourceCandidate {
    SourceCandidate {
        id,
        name,
        app,
        import_id: None,
        only_when_found: false,
        listed_only: false,
    }
}

const fn channel(
    id: &'static str,
    name: &'static str,
    path: &'static str,
    import_id: &'static str,
) -> SourceCandidate {
    SourceCandidate {
        import_id: Some(import_id),
        ..app(id, name, path)
    }
}

const fn when_found(id: &'static str, name: &'static str, path: &'static str) -> SourceCandidate {
    SourceCandidate {
        only_when_found: true,
        listed_only: path.is_empty(),
        ..app(id, name, path)
    }
}

/// `SOURCE_CANDIDATES` (sourceTiles.ts:6-30).
pub static SOURCE_CANDIDATES: &[&[SourceCandidate]] = &[
    &[app("arc", "Arc", "/Applications/Arc.app")],
    &[app("dia", "Dia", "/Applications/Dia.app")],
    &[app("chrome", "Chrome", "/Applications/Google Chrome.app")],
    &[
        app(
            "safari",
            "Safari",
            "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app",
        ),
        app("safari", "Safari", "/Applications/Safari.app"),
    ],
    &[app("firefox", "Firefox", "/Applications/Firefox.app")],
    &[
        app("zen", "Zen", "/Applications/Zen.app"),
        app("zen", "Zen", "/Applications/Zen Browser.app"),
        app("zen", "Zen Twilight", "/Applications/Zen Twilight.app"),
    ],
    &[
        app("brave", "Brave", "/Applications/Brave Browser.app"),
        channel(
            "brave",
            "Brave Beta",
            "/Applications/Brave Browser Beta.app",
            "braveBeta",
        ),
        channel(
            "brave",
            "Brave Nightly",
            "/Applications/Brave Browser Nightly.app",
            "braveNightly",
        ),
        app("edge", "Edge", "/Applications/Microsoft Edge.app"),
        channel(
            "edge",
            "Edge Beta",
            "/Applications/Microsoft Edge Beta.app",
            "edgeBeta",
        ),
    ],
    &[when_found("helium", "Helium", "/Applications/Helium.app")],
    &[when_found("chromium", "Chromium", "")],
    &[when_found("vivaldi", "Vivaldi", "")],
    &[when_found("opera", "Opera", "")],
];

/// `SourceTile` (sourceTiles.ts:32). `icon` is the installed app's icon; the port reads none yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceTile {
    pub id: &'static str,
    pub name: String,
    pub found: bool,
    pub app: Option<&'static str>,
    pub import_id: Option<&'static str>,
}

/// `sourceTiles` (sourceTiles.ts:36-48): the first candidate found in each group, else the group under its family
/// names, unless the group shows only when found.
pub fn source_tiles(
    is_found: impl Fn(&SourceCandidate) -> bool,
    finds_by: FindsBrowsersBy,
    hidden: &[&str],
) -> Vec<SourceTile> {
    let keeps_app_paths = finds_by == FindsBrowsersBy::AppBundle;
    SOURCE_CANDIDATES
        .iter()
        .filter(|group| {
            !hidden.contains(&group[0].id) && !(keeps_app_paths && group[0].listed_only)
        })
        .filter_map(|group| {
            if let Some(found) = group.iter().find(|c| is_found(*c)) {
                return Some(SourceTile {
                    id: found.id,
                    name: found.name.to_owned(),
                    found: true,
                    app: keeps_app_paths.then_some(found.app),
                    import_id: found.import_id,
                });
            }
            if group.iter().all(|c| c.only_when_found) {
                return None;
            }
            let mut names: Vec<&str> = Vec::new();
            for c in group.iter().filter(|c| c.import_id.is_none()) {
                if !names.contains(&c.name) {
                    names.push(c.name);
                }
            }
            let families: Vec<&str> = names
                .iter()
                .copied()
                .filter(|name| {
                    !names
                        .iter()
                        .any(|other| other != name && name.starts_with(&format!("{other} ")))
                })
                .collect();
            Some(SourceTile {
                id: group[0].id,
                name: families.join(" or "),
                found: false,
                app: None,
                import_id: None,
            })
        })
        .collect()
}

/// `PRESET_NAMES` (presets.ts:7-21), with the fresh preset named Ria.
pub fn preset_name(id: &str) -> &'static str {
    match id {
        "arc" => "Arc",
        "dia" => "Dia",
        "chrome" => "Chrome",
        "safari" => "Safari",
        "firefox" => "Firefox",
        "zen" => "Zen",
        "brave" => "Brave",
        "edge" => "Edge",
        "helium" => "Helium",
        "chromium" => "Chromium",
        "vivaldi" => "Vivaldi",
        "opera" => "Opera",
        _ => "Ria",
    }
}

/// The browsers the source step offers, and the preset each one starts.
pub trait SourceCatalog {
    /// The tiles, found ones flagged (`detect`, SourceStep.tsx:28-30).
    fn tiles(&self) -> Vec<SourceTile>;
    /// `PRESET_NAMES[presetFor(id)]` (presets.ts:131): Dia when nothing is chosen.
    fn preset_name(&self, id: Option<&str>) -> &'static str {
        preset_name(id.unwrap_or("dia"))
    }
    /// The id of the "Starting fresh" tile.
    fn fresh_id(&self) -> &'static str {
        FRESH
    }
}

/// The browsers that [`SourceSeed`] finds on this computer.
const SEED_FOUND: [&str; 3] = ["chrome", "arc", "dia"];

/// The placeholder catalog: Arc, Dia and Chrome are found, the other groups are offered as others.
/// shortcut: sample detection, call `fileExists` / `listBrowsers` when `state/app/system` and `state/import` land.
pub struct SourceSeed;

impl SourceCatalog for SourceSeed {
    fn tiles(&self) -> Vec<SourceTile> {
        source_tiles(
            |c| SEED_FOUND.contains(&c.id),
            PLATFORM_FEATURES.finds_browsers_by,
            PLATFORM_FEATURES.hidden_browser_sources,
        )
    }
}

thread_local! {
    static CATALOG: RefCell<Box<dyn SourceCatalog>> = RefCell::new(Box::new(SourceSeed));
}

/// Runs `f` on the catalog of this thread.
pub fn with_catalog<R>(f: impl FnOnce(&dyn SourceCatalog) -> R) -> R {
    CATALOG.with_borrow(|c| f(c.as_ref()))
}

/// Replaces the catalog: the store slices of `state/onboarding` and `state/import` call it.
pub fn set_catalog(catalog: Box<dyn SourceCatalog>) {
    CATALOG.with_borrow_mut(|c| *c = catalog);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(tiles: &[SourceTile]) -> Vec<(&str, String, bool)> {
        tiles
            .iter()
            .map(|t| (t.id, t.name.clone(), t.found))
            .collect()
    }

    #[test]
    fn groups_take_the_found_candidate_or_their_family_names() {
        let tiles = source_tiles(
            |c| c.name == "Edge Beta" || c.name == "Arc",
            FindsBrowsersBy::AppBundle,
            &[],
        );
        assert_eq!(
            names(&tiles),
            [
                ("arc", "Arc".to_owned(), true),
                ("dia", "Dia".to_owned(), false),
                ("chrome", "Chrome".to_owned(), false),
                ("safari", "Safari".to_owned(), false),
                ("firefox", "Firefox".to_owned(), false),
                ("zen", "Zen".to_owned(), false),
                ("edge", "Edge Beta".to_owned(), true),
            ]
        );
        assert_eq!(tiles[6].import_id, Some("edgeBeta"));
        assert_eq!(tiles[0].app, Some("/Applications/Arc.app"));
    }

    #[test]
    fn hidden_and_listed_only_groups_drop_out() {
        let tiles = source_tiles(
            |c| c.id == "opera",
            FindsBrowsersBy::ImportList,
            &["safari"],
        );
        let ids: Vec<&str> = tiles.iter().map(|t| t.id).collect();
        assert_eq!(
            ids,
            ["arc", "dia", "chrome", "firefox", "zen", "brave", "opera"]
        );
        assert_eq!(tiles[5].name, "Brave or Edge");
        assert_eq!(tiles[6].app, None);
        assert_eq!(preset_name(FRESH), "Ria");
    }
}
