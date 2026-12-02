// Ported from ardia apps/browser/src/components/settings/Form.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The building blocks of every Settings pane: the hidden rules, `Group`, `Anchor`, `SectionHeader`, `Row`,
//! `SettingToggle`, `ProfilePicker`, `PaneIntro` and `FormField`.
//!
//! Changes from Ardia:
//! - A component that Ardia renders as `null` builds to `None`, so [`group`] drops a hidden row by flattening and
//!   needs no look at its children's props.
//! - `SettingsPaneContext` is a scope: [`with_settings_pane`] runs the pane body, [`settings_pane`] reads it.
//! - `useHover` is [`hovered`] plus [`track_hover`]: Rune keeps no hover state for a view, so the hover of each
//!   pressable part lives here under a key and its `on_hover_change` writes it.
//! - `SettingToggle` takes any id and maps it to its boolean field with [`bool_setting`]; Ardia's type limits it to
//!   boolean keys, so an id without a boolean field panics.
//! - The stores are the placeholders of `placeholder.rs` until they land.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

use ria_state::settings::Settings;
use rune::{Beat, El, Sequence, col, el, row};

use super::anchors::{place_anchor, register_anchor};
use super::placeholder::{
    ProfileSummary, placeholder_flash, placeholder_profiles, placeholder_settings,
    placeholder_unshown, update_placeholder_settings,
};
use super::tokens::settings_motion;
use crate::settings::index::{SettingEntry, SettingId, SettingsPane, section_entries, setting};
use crate::ui::controls::{Knob, PickOption, PopUp, Switch};
use crate::ui::motion::curve;
use crate::ui::primitives::{Content, Row as PlainRow, Text, group as plain_group};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, line_height, radius, use_theme};

thread_local! {
    static PANE: Cell<Option<SettingsPane>> = const { Cell::new(None) };
    static HOVERED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static KNOBS: RefCell<HashMap<SettingId, Knob>> = RefCell::new(HashMap::new());
}

/// `SettingsPaneContext.Provider` (Form.tsx:26): build `body` with `pane` as the current pane.
pub fn with_settings_pane<R>(pane: SettingsPane, body: impl FnOnce() -> R) -> R {
    let outer = PANE.with(|p| p.replace(Some(pane)));
    let built = body();
    PANE.with(|p| p.set(outer));
    built
}

/// `useContext(SettingsPaneContext)`: the pane that the Settings window builds, if any.
pub fn settings_pane() -> Option<SettingsPane> {
    PANE.with(Cell::get)
}

/// Whether the pointer is over the part with `key` (`useHover().hovered`).
pub fn hovered(key: &str) -> bool {
    HOVERED.with(|h| h.borrow().contains(key))
}

/// `useHover().hoverProps`: `el` records the hover of the part with `key`.
pub fn track_hover<S: 'static>(el: El, key: impl Into<String>) -> El {
    let key = key.into();
    el.on_hover_change(move |_: &mut S, on, _| {
        HOVERED.with(|h| {
            let mut h = h.borrow_mut();
            if on {
                h.insert(key.clone());
            } else {
                h.remove(&key);
            }
        });
    })
}

/// `useUnshownSettings` (Form.tsx:28-35): the ids whose `shown` rule is false.
pub fn use_unshown_settings() -> BTreeSet<SettingId> {
    placeholder_unshown()
}

/// `useHiddenSetting` (Form.tsx:37-40): whether an entry is hidden. No entry is never hidden.
pub fn use_hidden_setting() -> impl Fn(Option<&SettingEntry>) -> bool {
    let unshown = use_unshown_settings();
    move |entry| entry.is_some_and(|entry| unshown.contains(&entry.id))
}

/// `useHiddenSection` (Form.tsx:42-47): a section is hidden when it has entries and each of them is hidden.
pub fn hidden_section(pane: Option<SettingsPane>, section: Option<&str>) -> bool {
    let (Some(pane), Some(section)) = (pane, section) else {
        return false;
    };
    let hidden = use_hidden_setting();
    let mut entries = section_entries(pane, section).peekable();
    entries.peek().is_some() && entries.all(|entry| hidden(Some(entry)))
}

/// `Group` (Form.tsx:49-57): the shown rows in a plain group, or nothing when the `of` anchor is hidden or no row is
/// left. A hidden anchored row builds to `None`, so it drops out here.
pub fn group(of: Option<SettingId>, rows: impl IntoIterator<Item = Option<El>>) -> Option<El> {
    if of.is_some_and(|id| use_hidden_setting()(Some(setting(id)))) {
        return None;
    }
    let rows: Vec<El> = rows.into_iter().flatten().collect();
    (!rows.is_empty()).then(|| plain_group(rows))
}

/// `AnchorShape` (Form.tsx:59): the radius of the search flash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorShape {
    Row,
    Card,
}

/// `ANCHOR_RADIUS` (Form.tsx:61), and 0 with no shape (Form.tsx:67).
pub fn anchor_radius(shape: Option<AnchorShape>) -> f32 {
    match shape {
        Some(AnchorShape::Row) => radius(RadiusName::Control),
        Some(AnchorShape::Card) => radius(RadiusName::Panel),
        None => 0.0,
    }
}

/// The search flash (motion A-196): in on `curve.enter`, a hold, out on `curve.move`.
static FLASH: LazyLock<[Beat; 4]> = LazyLock::new(|| {
    let at_in = f64::from(settings_motion::SEARCH_FLASH_IN) / 1000.0;
    let at_hold = at_in + f64::from(settings_motion::SEARCH_FLASH_HOLD) / 1000.0;
    let at_out = at_hold + f64::from(settings_motion::SEARCH_FLASH_OUT) / 1000.0;
    [
        Beat::new(0.0).opacity(0.0),
        Beat::new(at_in).opacity(1.0).easing(curve::ENTER.easing()),
        Beat::new(at_hold).opacity(1.0).easing(rune::Easing::LINEAR),
        Beat::new(at_out).opacity(0.0).easing(curve::MOVE.easing()),
    ]
});

/// `Anchor` (Form.tsx:63-97): a part that Settings search can scroll to and flash.
#[derive(Clone, Copy, Debug, Default)]
pub struct Anchor {
    id: Option<SettingId>,
    shape: Option<AnchorShape>,
    keep: bool,
}

impl Anchor {
    pub fn new(id: Option<SettingId>) -> Self {
        Anchor {
            id,
            ..Anchor::default()
        }
    }
    pub fn shape(mut self, shape: AnchorShape) -> Self {
        self.shape = Some(shape);
        self
    }
    /// Draw the anchor even when its setting is hidden.
    pub fn keep(mut self) -> Self {
        self.keep = true;
        self
    }

    /// Nothing when the id is hidden and not kept; else `child`, registered under the id with the flash under it.
    /// Without an id only `child` draws (Form.tsx:90).
    pub fn build<S: 'static>(self, child: El) -> Option<El> {
        let Some(id) = self.id else {
            return Some(child);
        };
        if !self.keep && use_hidden_setting()(Some(setting(id))) {
            return None;
        }
        register_anchor(id);
        // The rect is the only thing that changes, so a scroll frame runs no view (Rune `El::on_layout_tx`).
        let mut anchor = col().on_layout_tx(move |_: &mut S, rect, tx| {
            place_anchor(id, rect);
            tx.live_only();
        });
        if let Some((_, stamp)) = placeholder_flash().filter(|(flashed, _)| *flashed == id) {
            // A new key per flash replays the sequence (Form.tsx:80-81).
            anchor = anchor.child(
                el().key(format!("flash-{id}-{stamp}"))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(anchor_radius(self.shape))
                    .fill(use_theme().roles.search_flash)
                    .inert()
                    .sequence(Sequence::new(&*FLASH)),
            );
        }
        Some(anchor.child(child))
    }
}

/// `SectionHeader` (Form.tsx:99-118).
#[derive(Default)]
pub struct SectionHeader {
    title: Option<String>,
    /// `None` is Ardia's `undefined` (the entry's description), `Some(None)` its `null`.
    description: Option<Option<String>>,
    action: Option<El>,
    anchor: Option<SettingId>,
}

impl SectionHeader {
    pub fn new() -> Self {
        SectionHeader::default()
    }
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(Some(description.into()));
        self
    }
    /// No description, not even the anchored entry's.
    pub fn no_description(mut self) -> Self {
        self.description = Some(None);
        self
    }
    /// The part at the trailing edge.
    pub fn action(mut self, action: El) -> Self {
        self.action = Some(action);
        self
    }
    pub fn anchor(mut self, anchor: SettingId) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Nothing when its whole section is hidden.
    pub fn build<S: 'static>(self) -> Option<El> {
        let entry = self.anchor.map(setting);
        let section = self.title.as_deref().or(entry.map(|e| e.section));
        if hidden_section(
            entry.map(|e| e.pane).or(settings_pane()),
            entry.map(|e| e.section).or(section),
        ) {
            return None;
        }
        let text = self
            .title
            .clone()
            .or(entry.map(|e| e.section.to_owned()))
            .unwrap_or_default();
        let detail = match self.description {
            Some(description) => description,
            None => entry.and_then(|e| e.description.clone()),
        };
        let mut words = col()
            .grow(1.0)
            .min_w(0.0)
            .child(Text::new(text).weight(WeightName::Semibold).build());
        if let Some(detail) = detail {
            words = words.child(
                el().mt(space::XS).child(
                    Text::new(detail)
                        .size(TypeSize::Small)
                        .tone(|r| r.text_secondary)
                        .line_height(line_height(TypeSize::Body))
                        .build(),
                ),
            );
        }
        let mut header = row()
            .items_end()
            .mt(space::XXL)
            .mb(space::S)
            .px(space::S)
            .child(words);
        if let Some(action) = self.action {
            header = header.child(action);
        }
        Anchor::new(self.anchor)
            .keep()
            .shape(AnchorShape::Row)
            .build::<S>(header)
    }
}

/// The press handler of a row.
type OnPress<S> = Rc<dyn Fn(&mut S)>;

/// `Row` (Form.tsx:120-142): a plain group row whose title and description fall back to its anchored entry.
pub struct Row<S> {
    title: Option<Content>,
    description: Option<Content>,
    children: Vec<El>,
    icon: Option<El>,
    on_press: Option<OnPress<S>>,
    anchor: Option<SettingId>,
}

impl<S: 'static> Default for Row<S> {
    fn default() -> Self {
        Row {
            title: None,
            description: None,
            children: Vec::new(),
            icon: None,
            on_press: None,
            anchor: None,
        }
    }
}

impl<S: 'static> Row<S> {
    pub fn new() -> Self {
        Row::default()
    }
    pub fn title(mut self, title: impl Into<Content>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<Content>) -> Self {
        self.description = Some(description.into());
        self
    }
    /// A control at the trailing edge.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }
    pub fn icon(mut self, icon: El) -> Self {
        self.icon = Some(icon);
        self
    }
    /// The row takes presses: a hover fill (kit A-015) and a chevron.
    pub fn on_press(mut self, on_press: impl Fn(&mut S) + 'static) -> Self {
        self.on_press = Some(Rc::new(on_press));
        self
    }
    pub fn anchor(mut self, anchor: SettingId) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Nothing when its anchor is hidden.
    pub fn build(self) -> Option<El> {
        let entry = self.anchor.map(setting);
        let mut plain = PlainRow::new();
        let title = self.title.or(entry.map(|e| Content::Text(e.title.clone())));
        // The hover key: the anchor id, else the title text.
        let key = match (entry, &title) {
            (Some(e), _) => format!("row:{}", e.id),
            (None, Some(Content::Text(t))) => format!("row:{t}"),
            (None, _) => "row".to_owned(),
        };
        if let Some(title) = title {
            plain = plain.title(title);
        }
        let description = self.description.or(entry
            .filter(|e| e.explained)
            .and_then(|e| e.description.clone())
            .map(Content::Text));
        if let Some(description) = description {
            plain = plain.description(description);
        }
        if let Some(icon) = self.icon {
            plain = plain.icon(icon);
        }
        for child in self.children {
            plain = plain.trailing(child);
        }
        let built = match self.on_press {
            Some(on_press) => {
                let row = plain.pressable().hovered(hovered(&key)).build();
                track_hover::<S>(row.on_press(move |s: &mut S| on_press(s)), key)
            }
            None => plain.build(),
        };
        Anchor::new(self.anchor).build::<S>(built)
    }
}

/// The boolean field of `Settings` that a setting id names after its dot, or `None` when it names no boolean.
pub fn bool_setting(id: SettingId) -> Option<fn(&mut Settings) -> &mut bool> {
    match id {
        SettingId::GeneralSeparateDownloadFolders => Some(|s| &mut s.separate_download_folders),
        SettingId::ProfilesShowProfileDots => Some(|s| &mut s.show_profile_dots),
        SettingId::ProfilesSpacesFollowAppearance => Some(|s| &mut s.spaces_follow_appearance),
        SettingId::ProfilesShowSelectionSearch => Some(|s| &mut s.show_selection_search),
        SettingId::TabsAutoHideTabs => Some(|s| &mut s.auto_hide_tabs),
        SettingId::TabsHideToolbarWhileScrolling => Some(|s| &mut s.hide_toolbar_while_scrolling),
        SettingId::TabsKeepTopAppsRunning => Some(|s| &mut s.keep_top_apps_running),
        SettingId::TabsClosedTopAppTiles => Some(|s| &mut s.closed_top_app_tiles),
        SettingId::TabsBalancedTopApps => Some(|s| &mut s.balanced_top_apps),
        SettingId::TabsTopAppFolders => Some(|s| &mut s.top_app_folders),
        SettingId::TabsTabReorderHaptics => Some(|s| &mut s.tab_reorder_haptics),
        SettingId::TabsSwipeBetweenTabs => Some(|s| &mut s.swipe_between_tabs),
        SettingId::TabsShowTabHoverMenu => Some(|s| &mut s.show_tab_hover_menu),
        SettingId::TabsShowFullUrlInTabHoverMenu => {
            Some(|s| &mut s.show_full_url_in_tab_hover_menu)
        }
        SettingId::TabsAutoPictureInPicture => Some(|s| &mut s.auto_picture_in_picture),
        SettingId::TabsPlayingNowAcrossProfiles => Some(|s| &mut s.playing_now_across_profiles),
        SettingId::TabsVideoUpscaling => Some(|s| &mut s.video_upscaling),
        SettingId::TabsAppLinksFirst => Some(|s| &mut s.app_links_first),
        SettingId::TabsShareTabsAcrossWindows => Some(|s| &mut s.share_tabs_across_windows),
        SettingId::TabsOpenLinksInLittleArdia => Some(|s| &mut s.open_links_in_little_ardia),
        SettingId::TabsLittleArdiaOpensNewTabLinks => {
            Some(|s| &mut s.little_ardia_opens_new_tab_links)
        }
        SettingId::TabsLittleArdiaShortcutFromAnyApp => {
            Some(|s| &mut s.little_ardia_shortcut_from_any_app)
        }
        SettingId::TabsPeekLinksToOtherSites => Some(|s| &mut s.peek_links_to_other_sites),
        SettingId::TabsPopupsOpenAsTabs => Some(|s| &mut s.popups_open_as_tabs),
        SettingId::TabsSuggestCleanUp => Some(|s| &mut s.suggest_clean_up),
        SettingId::TabsTidyTabs => Some(|s| &mut s.tidy_tabs),
        SettingId::AppearanceElementOutlines => Some(|s| &mut s.element_outlines),
        SettingId::AppearanceExtendWebsiteColor => Some(|s| &mut s.extend_website_color),
        SettingId::AppearanceCompactToolbar => Some(|s| &mut s.compact_toolbar),
        SettingId::AppearanceMinimalismMode => Some(|s| &mut s.minimalism_mode),
        SettingId::ShortcutsUndoReopensClosedTab => Some(|s| &mut s.undo_reopens_closed_tab),
        SettingId::ShortcutsCmdClickCreatesTabGroup => Some(|s| &mut s.cmd_click_creates_tab_group),
        SettingId::ShortcutsOptShiftClickOpensInGroup => {
            Some(|s| &mut s.opt_shift_click_opens_in_group)
        }
        SettingId::AdvancedShowFullUrl => Some(|s| &mut s.show_full_url),
        SettingId::AdvancedMemorySaver => Some(|s| &mut s.memory_saver),
        SettingId::AdvancedOfferWebKitForProtectedVideo => {
            Some(|s| &mut s.offer_web_kit_for_protected_video)
        }
        SettingId::AdvancedEngineSwitchKeepsPage => Some(|s| &mut s.engine_switch_keeps_page),
        SettingId::AdvancedEngineSwitchAsksAboutUnsavedWork => {
            Some(|s| &mut s.engine_switch_asks_about_unsaved_work)
        }
        SettingId::AdvancedEngineSwitchCarriesSiteData => {
            Some(|s| &mut s.engine_switch_carries_site_data)
        }
        SettingId::AdvancedWebKitFraudWarnings => Some(|s| &mut s.web_kit_fraud_warnings),
        SettingId::AdvancedCompactCliPill => Some(|s| &mut s.compact_cli_pill),
        _ => None,
    }
}

/// `SettingToggle` (Form.tsx:144-154): a row with a toggle (kit A-019) bound to the boolean setting of its anchor.
///
/// # Panics
///
/// Panics when the anchor names no boolean setting.
pub fn setting_toggle<S: 'static>(anchor: SettingId, description: Option<Content>) -> Option<El> {
    let field = bool_setting(anchor).unwrap_or_else(|| panic!("{anchor} names no boolean setting"));
    let value = *field(&mut placeholder_settings());
    let knob = KNOBS.with(|k| k.borrow_mut().entry(anchor).or_default().clone());
    let toggle = Switch::new(value)
        .label(setting(anchor).title.clone())
        .build(&use_theme(), &knob, move |_: &mut S, on| {
            update_placeholder_settings(|s| *field(s) = on)
        });
    let mut row = Row::<S>::new().anchor(anchor).child(toggle);
    if let Some(description) = description {
        row = row.description(description);
    }
    row.build()
}

/// `useSettingsProfile` (Form.tsx:156): the first value of a profile choice, the default profile without one.
pub fn use_settings_profile(initial: Option<&str>) -> String {
    initial.map_or_else(|| placeholder_settings().default_profile_id, str::to_owned)
}

/// `ProfilePicker` (Form.tsx:158-162): a pop-up of the profiles (kit A-012), nothing with fewer than two. `id` is the
/// pop-up's id, unique in the window.
pub fn profile_picker<S: 'static>(
    id: &'static str,
    value: &str,
    on_change: impl Fn(&mut S, &'static str) + 'static,
) -> Option<El> {
    let profiles = placeholder_profiles();
    if profiles.len() < 2 {
        return None;
    }
    let value = profiles.iter().find(|p| p.id == value).map_or("", |p| p.id);
    let options = profiles
        .iter()
        .map(|&ProfileSummary { id, name }| PickOption::new(id, name))
        .collect();
    Some(PopUp::new(id, value, options).build(&use_theme(), on_change))
}

/// `PaneIntro` (Form.tsx:167-175): small secondary text at the top of a pane.
pub fn pane_intro(intro: impl Into<String>) -> El {
    el().mt(space::XXL).child(
        Text::new(intro)
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .line_height(crate::ui::theme::look::prose_line_height::small())
            .build(),
    )
}

/// `FormField` (Form.tsx:177-190): a caption over `field`, or beside it when `inline`.
pub fn form_field(label: impl Into<String>, inline: bool, field: El) -> El {
    let caption = Text::new(label)
        .size(TypeSize::Caption)
        .tone(|r| r.text_secondary)
        .build();
    if inline {
        row()
            .mt(space::L)
            .center_y()
            .gap(space::ML)
            .child(caption)
            .child(field)
    } else {
        col()
            .mt(space::L)
            .child(el().mb(space::XS).child(caption))
            .child(field)
    }
}

#[cfg(test)]
mod tests {
    use super::super::placeholder::update_placeholder_env;
    use super::*;
    use crate::settings::index::SETTINGS;

    #[test]
    fn every_bool_setting_names_a_row() {
        let with_field = SETTINGS
            .iter()
            .filter(|e| bool_setting(e.id).is_some())
            .count();
        assert_eq!(with_field, 41);
    }

    #[test]
    fn a_hidden_anchor_drops_from_its_group_and_an_empty_group_draws_nothing() {
        // In the sidebar layout the top-only row is hidden.
        update_placeholder_env(|env| env.top = false);
        let hidden: Vec<_> = use_unshown_settings().into_iter().collect();
        let id = *hidden.first().expect("a placeholder env hides a row");
        assert!(Row::<()>::new().anchor(id).build().is_none());
        assert!(group(None, [Row::<()>::new().anchor(id).build()]).is_none());
        assert!(group(Some(id), [Some(el())]).is_none());
        assert!(group(None, [Row::<()>::new().anchor(id).build(), Some(el())]).is_some());
        // A kept anchor draws even when hidden.
        assert!(Anchor::new(Some(id)).keep().build::<()>(el()).is_some());
    }

    #[test]
    fn a_section_is_hidden_only_when_every_entry_is() {
        let env_top = |top| update_placeholder_env(|env| env.top = top);
        env_top(false);
        let unshown = use_unshown_settings();
        let entry = setting(*unshown.first().unwrap());
        let all_hidden =
            section_entries(entry.pane, entry.section).all(|e| unshown.contains(&e.id));
        assert_eq!(
            hidden_section(Some(entry.pane), Some(entry.section)),
            all_hidden
        );
        assert!(!hidden_section(None, Some(entry.section)));
        assert!(!hidden_section(Some(entry.pane), Some("no such section")));
    }

    #[test]
    fn the_settings_profile_defaults_to_the_default_profile() {
        assert_eq!(use_settings_profile(None), "p-1");
        assert_eq!(use_settings_profile(Some("p-2")), "p-2");
    }
}
