// Ported from ardia apps/browser/src/components/omnibox/Omnibox.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The stateful bar: its text, its rows, its keys, and what choosing a row or going does.
//!
//! Changes from Ardia:
//! - The state of the bar is [`BarUi`], a value of the window (`Ui::bar`), in the place of the hooks of one
//!   component. The bar computes its rows in the handlers ([`BarUi::build`]), where the original runs its layout
//!   effects after each render; the view only draws.
//! - What the bar asks of the browser goes through [`BarHost`]: each call is a [`BarCall`]. [`RecordingHost`]
//!   records the calls for the tests; [`LiveHost`] runs them on the [`Host`] of the window.
//! - The rows come from the store source of the thread (`suggestions::set_source`, `DemoSource` until one is set).
//! - The placeholder parts that a store replaces later:
//!   [`FieldMenu`] / [`NoMenu`] (`ria_state::app::menu_choice`), [`dictation_available`] (the platform
//!   dictation), and the bang table, which is not loaded, so a bang goes to its fallback.
//! - Telemetry (`journey*`, `trackSuggestionChosen`, `sampleOmniboxLatency`, `traceOmnibox`) is not ported.
//! - The focus tag claim is Rune's: the field asks for the focus when it mounts ([`rune::El::autofocus`]).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ria_core::omnibox::omnibox::{host_of, is_javascript_url, resolve_input};
use ria_core::omnibox::suggestion::Suggestion;
use ria_core::search::bangs::find_bang;
use ria_core::search::engines::{BUILT_IN_ENGINES, search_url};
use ria_core::search::site_search::{
    KeywordProvider, ScopeKind, ScopeSources, SearchScope, asks_for_backspace, find_scope,
    keyword_by_space, scoped_search_url,
};
use ria_state::browser::NewTabTarget;
use ria_state::omnibox::{ClosePanelToHeroBarReason, Disposition};
use rune::{El, KeyEvent, Tx, col, el};

use super::bar_text::{BarEvent, BarText, Selection, SelectionTracker};
use super::bar_text_hook::{NtpQueries, bar_text};
use super::keys::{
    KeyAction, KeyContext, Modifiers, bar_key_down, bar_key_down_events, key_name, listed,
};
use super::panel_box::RelayoutWatch;
use crate::favicon::PlaceholderFavicons;
use crate::host::{Host, StripAction, TabAction};
use crate::omnibox::field::bar_field::{FieldText, bar_field};
use crate::omnibox::field::frame::{Frame, bottom_row};
use crate::omnibox::field::go_button::{GoState, destination_label, go_button};
use crate::omnibox::field::pulse_ink::StaticScopeInk;
use crate::omnibox::field::scope_pulse::ScopePulse;
use crate::omnibox::field::tokens::bar;
use crate::omnibox::field::{BarChrome, BarVariant, add_chip::add_chip};
use crate::omnibox::suggestions::bar_items::{BarInput, BarItems, BarRows};
use crate::omnibox::suggestions::held_selection::{HeldSelection, ProviderEnter};
use crate::omnibox::suggestions::inline::{EditContext, FieldChange};
use crate::omnibox::suggestions::preview_selection::{PreviewInput, PreviewSelection};
use crate::omnibox::suggestions::rows::{
    RowActions, is_removable, suggestion_icon, suggestion_list,
};
use crate::omnibox::suggestions::suggestions::{BarSettings, SuggestSource, with_source};
use crate::route::Route;
use crate::ui::primitives::symbol;
use crate::ui::theme::look::WeightName;
use crate::ui::theme::use_theme;

/// The key of the field, for a focus request.
pub const FIELD_KEY: &str = "command-bar-field";

/// `INCOGNITO_ICON` (`ntp/IncognitoHeading.tsx:7`).
const INCOGNITO_ICON: &str = "eyeglasses";

/// What the bar asks of the browser (the `BarHost` of the issue).
#[derive(Clone, Debug, PartialEq)]
pub enum BarCall {
    /// `openFromBar`: open `url` with a disposition.
    Go(String, Disposition),
    /// `openFromNewTabBar`: open `url` in the New Tab kind that the bar opens.
    GoNewTab(NewTabTarget, String),
    /// Close the bar: `onDone(reason)`, or `onCancel` with no reason.
    Close(Option<ClosePanelToHeroBarReason>),
    /// `switchFromBar`: show the open tab.
    SwitchTab(String),
    /// `runBarAction`.
    RunAction(String),
    /// `runBarExtension`.
    RunExtension(String),
    /// `runBookmarklet`.
    RunBookmarklet(String),
    /// `copyText`.
    Copy(String),
    /// `removeHistory` of one page.
    RemoveHistory(String),
}

/// The browser behind the bar.
pub trait BarHost {
    fn call(&mut self, call: BarCall);
    /// `barSplitsFrom`: the tab of the bar can open a split.
    fn splits(&self) -> bool;
}

/// A host that records each call, for the tests and the dev driver.
#[derive(Clone, Debug, Default)]
pub struct RecordingHost {
    pub calls: Vec<BarCall>,
    pub splits: bool,
}

impl BarHost for RecordingHost {
    fn call(&mut self, call: BarCall) {
        self.calls.push(call);
    }

    fn splits(&self) -> bool {
        self.splits
    }
}

/// One choice of the field menu (`showFieldMenu`).
#[derive(Clone, Debug, PartialEq)]
pub enum FieldChoice {
    Go(String),
    Edit { text: String, caret: usize },
    SelectAll,
}

/// The context menu of the field (`state/app/menuChoice`).
pub trait FieldMenu {
    fn menu(&self, value: &str, url: Option<&str>) -> Option<FieldChoice>;
}

/// No menu yet: the platform menu replaces it.
pub struct NoMenu;

impl FieldMenu for NoMenu {
    fn menu(&self, _value: &str, _url: Option<&str>) -> Option<FieldChoice> {
        None
    }
}

/// `dictationAvailable` (`state/omnibox/textInput.ts`): Ria has no dictation yet.
pub fn dictation_available() -> bool {
    false
}

/// The sources of the scopes of `source`, as `scopeSources(windowId)` reads them.
fn with_scope_sources<T>(source: &dyn SuggestSource, f: impl FnOnce(&ScopeSources) -> T) -> T {
    let mut seen = HashSet::new();
    let hosts: Vec<String> = source
        .history()
        .iter()
        .map(|h| host_of(&h.url))
        .filter(|h| !h.is_empty() && seen.insert(h.clone()))
        .collect();
    let providers: Vec<KeywordProvider> = source
        .providers()
        .into_iter()
        .filter_map(|p| {
            Some(KeywordProvider {
                keyword: p.keyword?,
                id: p.id,
                title: p.title,
                host: None,
                url: None,
            })
        })
        .collect();
    f(&ScopeSources {
        engines: &BUILT_IN_ENGINES[..],
        sites: None,
        hosts: &hosts,
        providers: &providers,
    })
}

/// `keywordScope` (`state/omnibox/scopes.ts`): the scope a keyword names. A text with a path, query or port
/// sign names none; an engine needs its keyword typed whole.
pub fn keyword_scope(text: &str, source: &dyn SuggestSource) -> Option<SearchScope> {
    let trimmed = text.trim();
    let bare = trimmed
        .split_once("://")
        .filter(|(scheme, _)| scheme.chars().all(|c| c.is_ascii_lowercase()))
        .map_or(trimmed, |(_, rest)| rest);
    let bare = bare.strip_suffix('/').unwrap_or(bare);
    if bare.contains(['/', '?', '#', ':', '@']) {
        return None;
    }
    let scope = with_scope_sources(source, |sources| find_scope(text, sources))?;
    if scope.kind == ScopeKind::Provider || bare.contains('.') {
        return Some(scope);
    }
    if scope.kind != ScopeKind::Engine {
        return None;
    }
    BUILT_IN_ENGINES
        .iter()
        .find(|e| Some(&e.id) == scope.engine_id.as_ref())
        .filter(|e| e.keyword.to_lowercase() == text.to_lowercase())
        .map(|_| scope)
}

/// `Routing`: a space after a keyword enters its scope (`Omnibox.tsx:255-258`).
pub fn scope_keyword(
    typed: &str,
    next: &str,
    source: &dyn SuggestSource,
) -> Option<(SearchScope, String)> {
    let by_space = keyword_by_space(typed, next)?;
    let scope = keyword_scope(by_space.keyword, source)?;
    Some((scope, by_space.from.to_owned()))
}

/// The engine of the bar: the first built-in one until settings choose.
fn engine_url() -> &'static str {
    &BUILT_IN_ENGINES[0].url
}

/// `AddressRule`: the typed text as an address, else a search.
pub fn resolve(text: &str) -> String {
    resolve_input(text, engine_url())
}

/// The state of the command bar of a window (`Omnibox.tsx:46-383`).
#[derive(Clone, Default)]
pub struct BarUi {
    /// The bar mounted: the panel opened and laid out once.
    pub mounted: bool,
    /// The New Tab bar of the page, in the place of the panel bar.
    pub hero: bool,
    /// The New Tab kind the bar opens, for a New Tab bar.
    pub opens_tab: Option<NewTabTarget>,
    pub tab_id: String,
    pub initial_text: String,
    pub text: BarText,
    pub tracker: SelectionTracker,
    pub field: FieldText,
    pub rows: BarRows,
    /// The list is dropped while the panel settles after it opens (`listAway`).
    pub list_away: bool,
    /// The add chip menu shows.
    pub add_menu: bool,
    /// The frame of the panel in the window, `[x, y, width, height]`, for `measure`.
    pub frame: Option<[f32; 4]>,
    pub ntp: NtpQueries,
    items: Rc<RefCell<BarItems>>,
    preview: PreviewSelection,
    held: HeldSelection,
    provider: ProviderEnter,
    relayout: RelayoutWatch,
    now_ms: u64,
}

impl BarUi {
    /// The bar mounts (`useBarText`, `focusOnce`, `Omnibox.tsx:281-290`): a New Tab bar restores its saved
    /// query; the field takes the focus with the text selected.
    pub fn open(&mut self, hero: bool, tab_id: &str, initial_text: &str, now_ms: u64) {
        let (text, tracker) = bar_text(hero, tab_id, initial_text, &self.ntp);
        let ntp = std::mem::take(&mut self.ntp);
        *self = BarUi {
            mounted: true,
            hero,
            tab_id: tab_id.to_owned(),
            initial_text: initial_text.to_owned(),
            text,
            tracker,
            ntp,
            now_ms,
            ..BarUi::default()
        };
        self.field.edit = rune::TextEdit::new(self.text.typed.clone());
        self.field.edit.focused = true;
        self.field.focus_echo = !self.text.typed.is_empty();
        self.build(None);
    }

    /// The bar unmounts: a New Tab bar saves its query (`Omnibox.tsx:119-122`); the rest is dropped.
    pub fn close(&mut self) {
        if self.hero {
            let snapshot = super::bar_text::BarSnapshot {
                typed: self.text.typed.clone(),
                edited: self.text.edited,
                selection: self.tracker.current,
                selected: self.text.selected,
                scope: self.text.scope.clone(),
                scope_from: self.text.scope_from.clone(),
            };
            self.ntp.save(&self.tab_id, Some(snapshot));
        }
        let ntp = std::mem::take(&mut self.ntp);
        *self = BarUi {
            ntp,
            ..BarUi::default()
        };
    }

    /// `registerHeroBar` focus (`Omnibox.tsx:113-117`): focus the field with its whole text selected.
    pub fn focus_hero(&mut self) {
        self.focus_field();
        let end = self.field.value().len();
        self.text.reduce(BarEvent::Select {
            selection: Selection { start: 0, end },
        });
        self.build(None);
    }

    /// `focusField` (`Omnibox.tsx:108-111`).
    fn focus_field(&mut self) {
        if !self.field.value().is_empty() {
            self.field.focus_echo = true;
        }
        self.field.edit.focused = true;
    }

    fn previewing_value(&self) -> Option<&str> {
        self.rows.previewing.then_some(self.rows.value.as_str())
    }

    /// The rows of the bar and the effects that follow each build: the held selection, the provider wait, the
    /// preview caret, the inline selection, the field text and the caret application (`Omnibox.tsx:125-133`).
    /// Returns the provider row to choose when one came for a waiting Enter.
    pub fn build(
        &mut self,
        source: Option<&dyn SuggestSource>,
    ) -> Option<(Suggestion, Disposition)> {
        let Some(source) = source else {
            return with_source(|source| self.build(Some(source)));
        };
        let settings = BarSettings::default();
        let mut rows = self.rows_for(source, &settings);
        if let Some(index) = self.held.update(
            &rows.items,
            &self.text.typed,
            self.text.scope.as_ref(),
            rows.selected_index,
        ) {
            self.text.reduce(BarEvent::Selected { index });
            rows = self.rows_for(source, &settings);
        }
        let provider_row =
            self.provider
                .rows_changed(&rows.items, &self.text.typed, self.text.scope.as_ref());
        self.rows = rows;
        let preview = PreviewInput {
            previewing: self.rows.previewing,
            value: &self.rows.value,
            typed: &self.text.typed,
            shown_completion: &self.rows.shown_completion,
            suppress_completion: self.text.suppress_completion,
            selection: self.tracker.current,
        };
        if let Some(selection) = self.preview.update(preview, self.now_ms) {
            self.text.reduce(BarEvent::Select { selection });
        }
        let previewing = self.previewing_value().map(str::to_owned);
        if let Some(selection) =
            self.items
                .borrow_mut()
                .inline
                .select(&self.text.typed, previewing.as_deref(), false)
        {
            self.text.reduce(BarEvent::Select { selection });
        }
        if self.field.edit.text != self.rows.value {
            self.field.edit.replace_text(self.rows.value.clone());
        }
        if let Some(p) = self.text.pending_selection {
            let end = self.field.value().len();
            self.field
                .edit
                .set_selection(p.start.min(end), p.end.min(end));
            self.tracker.note(p, self.now_ms);
            self.text.reduce(BarEvent::SelectionApplied);
        }
        provider_row
    }

    fn rows_for(&self, source: &dyn SuggestSource, settings: &BarSettings) -> BarRows {
        self.items.borrow_mut().rows(
            BarInput {
                typed: &self.text.typed,
                edited: self.text.edited,
                scope: self.text.scope.as_ref(),
                suppress_completion: self.text.suppress_completion,
                selected: self.text.selected,
                opens_tab: self.opens_tab.is_some(),
                tab_id: Some(&self.tab_id),
                caret: self.tracker.current,
                ..BarInput::default()
            },
            source,
            settings,
        )
    }

    /// `onChangeText` and `onSelection` (`Omnibox.tsx:243-262`, `:303-307`): the field changed to its text now,
    /// with `selection` to report.
    pub fn changed(&mut self, selection: Option<Selection>, host: &mut dyn BarHost) {
        let next = self.field.value().to_owned();
        let value_before = self.rows.value.clone();
        if next == value_before {
            if let Some(next) = selection {
                self.selected(next);
            }
            return;
        }
        self.preview.settle();
        let after = selection.unwrap_or_else(|| self.field.selection());
        let edit = EditContext {
            before: self.tracker.before_edit(self.now_ms),
            after,
        };
        self.tracker.note(after, self.now_ms);
        let previewing = self.previewing_value().map(str::to_owned);
        let change = self.items.borrow_mut().inline.read(
            &self.text.typed,
            previewing.as_deref(),
            false,
            &next,
            Some(edit),
        );
        match change {
            FieldChange::Echo { inline, stale, .. } => {
                if !stale && previewing.is_none() {
                    self.tracker.note(
                        Selection {
                            start: inline.typed.len(),
                            end: next.len(),
                        },
                        self.now_ms,
                    );
                }
                return;
            }
            FieldChange::Typed { typed, suppress } => {
                self.preview.edited();
                self.field.focus_echo = false;
                let input = previewing.unwrap_or_else(|| self.text.typed.clone());
                let keyword = self
                    .text
                    .scope
                    .is_none()
                    .then(|| with_source(|source| scope_keyword(&input, &next, source)))
                    .flatten();
                match keyword {
                    Some((scope, from)) => self.text.reduce(BarEvent::EnteredScope { scope, from }),
                    None => self.text.reduce(BarEvent::Typed {
                        text: typed,
                        suppress,
                        selected: 0,
                    }),
                }
            }
        }
        self.after_build(host);
    }

    /// A caret move of the user (`Omnibox.tsx:303-307`).
    pub fn selected(&mut self, next: Selection) {
        if self
            .preview
            .is_restore_echo(next, &self.rows.value, self.now_ms)
        {
            return;
        }
        self.tracker.note(next, self.now_ms);
        let previewing = self.previewing_value().map(str::to_owned);
        let accepts = self.items.borrow().inline.accepts(
            &self.text.typed,
            previewing.as_deref(),
            false,
            next,
        );
        if accepts {
            self.text.reduce(BarEvent::CaretAccepted {
                text: self.rows.value.clone(),
            });
            self.build(None);
        }
    }

    /// Build, then choose the provider row a waiting Enter asked for.
    fn after_build(&mut self, host: &mut dyn BarHost) {
        if let Some((row, disposition)) = self.build(None) {
            self.choose(Some(row), disposition, false, host);
        }
    }

    /// `reset` (`Omnibox.tsx:135-139`).
    pub fn reset(&mut self) {
        self.text.reduce(BarEvent::Reset);
        self.tracker.collapse();
        self.build(None);
    }

    /// `dismiss` (`Omnibox.tsx:141-144`): a New Tab bar resets, a panel closes.
    fn dismiss(&mut self, host: &mut dyn BarHost) {
        if self.hero {
            self.reset();
        } else {
            host.call(BarCall::Close(None));
        }
    }

    /// `go` (`Omnibox.tsx:146-154`).
    pub fn go(&mut self, url: &str, asked: Disposition, host: &mut dyn BarHost) {
        if url.is_empty() {
            return;
        }
        let disposition = match asked {
            Disposition::Split if !host.splits() => {
                if self.opens_tab.is_some() {
                    Disposition::NewTab
                } else {
                    Disposition::Current
                }
            }
            d => d,
        };
        if let Some(target) = &self.opens_tab
            && !matches!(disposition, Disposition::NewWindow | Disposition::Split)
        {
            host.call(BarCall::GoNewTab(target.clone(), url.to_owned()));
            return;
        }
        host.call(BarCall::Go(url.to_owned(), disposition));
        if disposition != Disposition::Current {
            self.dismiss(host);
        }
    }

    /// `choose` (`Omnibox.tsx:156-201`).
    pub fn choose(
        &mut self,
        s: Option<Suggestion>,
        disposition: Disposition,
        by_enter: bool,
        host: &mut dyn BarHost,
    ) {
        let scope = self.text.scope.clone();
        let typed_search = match &s {
            None => true,
            Some(Suggestion::Search {
                bang, suggested, ..
            }) => by_enter && self.rows.selected_index == 0 && !bang && !suggested,
            Some(_) => false,
        };
        let text = self.chosen_text();
        if scope.is_none() && typed_search && text.contains('!') {
            let fallback = match &s {
                Some(Suggestion::Search { url, .. }) => url.clone(),
                _ => resolve(&text),
            };
            // shortcut: the bang table is not loaded in Ria, so the lookup finds no bang; load it with ria_state::bangs.
            let url = find_bang(&text, None).map_or(fallback, |m| m.url);
            self.go(&url, disposition, host);
            return;
        }
        match s {
            Some(s) => self.choose_row(s, disposition, host),
            None if scope.is_some() => {
                self.provider
                    .enter(&self.text.typed, scope.as_ref(), disposition);
            }
            None => self.go(&resolve(&text), disposition, host),
        }
    }

    /// The text a typed choice acts on: the field value once edited, else the text the bar opened with.
    fn chosen_text(&self) -> String {
        if self.text.edited || self.initial_text.is_empty() {
            self.rows.value.clone()
        } else {
            self.initial_text.clone()
        }
    }

    /// The row part of `choose` (`Omnibox.tsx:176-200`): what each kind of row does.
    fn choose_row(&mut self, s: Suggestion, disposition: Disposition, host: &mut dyn BarHost) {
        match s {
            Suggestion::Page { url, tab_id, .. } => {
                self.choose_page(url, tab_id, disposition, host)
            }
            Suggestion::Search { url, .. } | Suggestion::Create { url, .. } => {
                self.go(&url, disposition, host)
            }
            Suggestion::Provider(p) => self.go(&p.url, disposition, host),
            Suggestion::Calc { value, url, .. } => self.choose_calc(value, url, disposition, host),
            Suggestion::Action { id, .. } => {
                self.dismiss(host);
                host.call(BarCall::RunAction(id));
            }
            Suggestion::Extension { id, .. } => {
                self.dismiss(host);
                host.call(BarCall::RunExtension(id));
            }
        }
    }

    /// A page row: switch to its open tab, run a bookmarklet, or go to its address.
    fn choose_page(
        &mut self,
        url: String,
        tab_id: Option<String>,
        disposition: Disposition,
        host: &mut dyn BarHost,
    ) {
        let new_tab_bar_new_tab = self.opens_tab.is_some() && disposition == Disposition::NewTab;
        if let Some(tab) = tab_id.filter(|_| !new_tab_bar_new_tab) {
            host.call(BarCall::SwitchTab(tab));
            if self.hero && disposition == Disposition::Current {
                self.reset();
            }
            return;
        }
        if is_javascript_url(&url) {
            self.dismiss(host);
            host.call(BarCall::RunBookmarklet(url));
            return;
        }
        self.go(&url, disposition, host);
    }

    /// A calculator row: copy the value and show it in the field, or open the address with a disposition.
    fn choose_calc(
        &mut self,
        value: String,
        url: String,
        disposition: Disposition,
        host: &mut dyn BarHost,
    ) {
        if disposition != Disposition::Current {
            self.go(&url, disposition, host);
            return;
        }
        host.call(BarCall::Copy(value.clone()));
        self.text.reduce(BarEvent::Calculated { text: value });
        self.build(None);
    }

    /// `forceSearch` (`Omnibox.tsx:203-207`).
    pub fn force_search(&mut self, host: &mut dyn BarHost) {
        let text = match self.previewing_value() {
            Some(value) => value.trim().to_owned(),
            None => self.text.typed.trim().to_owned(),
        };
        if text.is_empty() {
            return;
        }
        let url = match &self.text.scope {
            Some(scope) => scoped_search_url(scope, &text, engine_url()),
            None => search_url(engine_url(), &text),
        };
        self.go(&url, Disposition::Current, host);
    }

    /// The key table of the field now (`barKeyDownEvents`).
    fn listed(&self, key: &str, m: Modifiers) -> bool {
        let table = bar_key_down_events(
            asks_for_backspace(self.text.scope.as_ref()),
            is_removable(self.rows.current.as_ref()),
        );
        listed(&table, key, m)
    }

    /// `onKeyDown` (`Omnibox.tsx:209-212`): a key of the table, by its web name. Returns whether the bar took it.
    pub fn key_down(&mut self, key: &str, m: Modifiers, host: &mut dyn BarHost) -> bool {
        if !self.listed(key, m) {
            return false;
        }
        self.preview.settle();
        let previewing = self.previewing_value().map(str::to_owned);
        let input = previewing.unwrap_or_else(|| self.text.typed.clone());
        let action = bar_key_down(
            key,
            m,
            &KeyContext {
                bar: &self.text,
                hero: self.hero,
                shown_completion: &self.rows.shown_completion,
                input: &input,
                item_count: self.rows.items.len(),
                selected_index: self.rows.selected_index,
                previewing: self.rows.previewing,
                current: self.rows.current.as_ref(),
                tab_scope: self.rows.tab_scope.as_ref(),
                rows_held: self.rows.rows_held,
            },
        );
        if let Some(action) = action {
            self.apply(action, host);
        }
        true
    }

    /// Runs what a key asked.
    fn apply(&mut self, action: KeyAction, host: &mut dyn BarHost) {
        match action {
            KeyAction::Event(e) => {
                self.text.reduce(e);
                self.after_build(host);
            }
            KeyAction::ReleaseRows => {
                self.items.borrow_mut().release_rows();
                self.build(None);
            }
            KeyAction::Done(reason) => host.call(BarCall::Close(Some(reason))),
            KeyAction::Reset => self.reset(),
            KeyAction::RemoveRow(url) => {
                self.items.borrow_mut().release_rows();
                host.call(BarCall::RemoveHistory(url));
                self.build(None);
            }
            KeyAction::ForceSearch => self.force_search(host),
            KeyAction::Go(url, disposition) => self.go(&url, disposition, host),
            KeyAction::Choose(disposition) => {
                let current = self.rows.current.clone();
                self.choose(current, disposition, true, host);
            }
        }
    }

    /// `onContextMenu` (`Omnibox.tsx:214-223`): the choice of the field menu, then the focus.
    pub fn field_menu(&mut self, menu: &dyn FieldMenu, host: &mut dyn BarHost) {
        let value = self.field.value().to_owned();
        match menu.menu(&value, self.rows.shown_url.as_deref()) {
            Some(FieldChoice::Go(url)) => return self.go(&url, Disposition::Current, host),
            Some(FieldChoice::Edit { text, caret }) => {
                self.preview.edited();
                self.text.reduce(BarEvent::Edited { text, caret });
            }
            Some(FieldChoice::SelectAll) => self.text.reduce(BarEvent::Select {
                selection: Selection {
                    start: 0,
                    end: value.len(),
                },
            }),
            None => {}
        }
        self.focus_field();
        self.build(None);
    }

    /// Notes a layout of the panel at `now_ms` (`PanelBox.tsx:21`); the one relayout inside the settle time is
    /// logged in a debug build.
    pub fn laid_out(&mut self, frame: [f32; 4], now_ms: f64) {
        self.frame = Some(frame);
        if self.relayout.layout(frame[2], now_ms) {
            #[cfg(debug_assertions)]
            eprintln!(
                "command panel relaid out to {} wide while it opened",
                frame[2]
            );
        }
    }

    /// The clock of the bar, from a handler.
    pub fn tick(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }
}

/// The bar's calls run on the window: a navigation goes through the toolbar's tab actions, a tab switch through
/// the strip, a command through the entry table, and every one that leaves the bar closes the panel.
pub struct LiveHost<'a, S> {
    pub state: &'a mut S,
    pub tx: Option<&'a mut Tx>,
    /// The panel closed.
    pub closed: bool,
}

impl<S: Host> LiveHost<'_, S> {
    fn close_panel(&mut self) {
        self.state
            .ui_mut()
            .overlays
            .retain(|r| *r != Route::CommandBar);
        self.closed = true;
    }

    /// `onDone(reason)`: an Escape on a blank Little Ardia window closes the window too.
    fn close(&mut self, reason: Option<ClosePanelToHeroBarReason>) {
        let little_blank = self.state.ui().kind == crate::windows::WindowKind::Small
            && self.state.address().text.trim().is_empty();
        if reason == Some(ClosePanelToHeroBarReason::Escape) && little_blank {
            self.state
                .ui_mut()
                .windows
                .close(crate::windows::Kind::LittleArdia);
        }
        self.close_panel();
    }

    /// Runs a command row through the entry table.
    fn run_action(&mut self, id: &str) {
        let command = crate::commands::catalog::Cmd::parse(id)
            .and_then(crate::commands::dispatch::entry_command);
        if let Some(command) = command {
            run_entry(self.state, command);
        }
    }
}

impl<S: Host> BarHost for LiveHost<'_, S> {
    fn call(&mut self, call: BarCall) {
        match call {
            BarCall::Go(url, disposition) if !url.is_empty() => {
                // shortcut: Ria's toolbar opens no window or split yet, so each of those opens a tab; the
                // Platform of ria-app takes the disposition when it lands.
                if disposition != Disposition::Current {
                    self.state.tab(TabAction::NewTab);
                }
                self.state.tab(TabAction::Go(url));
                self.close_panel();
            }
            // A New Tab bar opens on its own tab: the address goes there.
            BarCall::GoNewTab(_, url) if !url.is_empty() => {
                self.state.tab(TabAction::Go(url));
                self.close_panel();
            }
            BarCall::Close(reason) => self.close(reason),
            BarCall::SwitchTab(id) => {
                self.state.strip(StripAction::Select(id));
                self.close_panel();
            }
            BarCall::RunAction(id) => self.run_action(&id),
            BarCall::Copy(text) => {
                if let Some(tx) = self.tx.as_deref_mut() {
                    tx.copy(text);
                }
            }
            // shortcut: Ria has no extension runtime, bookmarklet runner or history store yet; their issues wire
            // these calls.
            BarCall::Go(..)
            | BarCall::GoNewTab(..)
            | BarCall::RunExtension(_)
            | BarCall::RunBookmarklet(_)
            | BarCall::RemoveHistory(_) => {}
        }
    }

    fn splits(&self) -> bool {
        false
    }
}

/// Runs an entry command: a tab action on the active tab, else its route.
fn run_entry<S: Host>(state: &mut S, command: crate::entry::Command) {
    use crate::entry::Command;
    let action = match command {
        Command::NewTab => TabAction::NewTab,
        Command::Back => TabAction::Back,
        Command::Forward => TabAction::Forward,
        Command::Reload => TabAction::Reload,
        _ => {
            state.ui_mut().command(command);
            return;
        }
    };
    state.tab(action);
}

/// Runs `f` on the bar of the window with a live host, then keeps the bar, or drops it when the panel closed.
pub fn with_bar<S: Host>(
    state: &mut S,
    tx: Option<&mut Tx>,
    f: impl FnOnce(&mut BarUi, &mut dyn BarHost),
) {
    let now_ms = tx.as_deref().map(|tx| (tx.clock() * 1000.0) as u64);
    let mut bar = std::mem::take(&mut state.ui_mut().bar);
    if let Some(now_ms) = now_ms {
        bar.tick(now_ms);
    }
    let mut host = LiveHost {
        state: &mut *state,
        tx,
        closed: false,
    };
    f(&mut bar, &mut host);
    let closed = host.closed;
    if closed {
        bar.close();
    }
    state.ui_mut().bar = bar;
}

/// The leading icon (`Omnibox.tsx:274-279`): the selected row's icon when a row is selected with text or a scope,
/// else the incognito glasses or the magnifier.
fn leading_icon(bar: &BarUi, incognito: bool, favicons: &dyn crate::favicon::FaviconSource) -> El {
    let theme = use_theme();
    let scope = bar.text.scope.as_ref();
    let shows_row = bar.rows.current.as_ref().filter(|current| {
        (!bar.text.typed.is_empty() || scope.is_some())
            && !matches!(current, Suggestion::Search { .. })
            && !(scope.is_some_and(|s| s.kind == ScopeKind::Provider)
                && matches!(current, Suggestion::Provider(_)))
    });
    if let Some(current) = shows_row {
        return suggestion_icon(&theme, favicons, current, Some(theme.roles.text_primary));
    }
    let colour = if bar.hero {
        theme.roles.text_secondary
    } else {
        theme.roles.text_primary
    };
    let name = if incognito {
        INCOGNITO_ICON
    } else {
        "magnifyingglass"
    };
    symbol(name, bar::LEADING_ICON, WeightName::Medium, colour)
}

/// The bar of the window (`Omnibox.tsx:333-382`) in `variant`, with a header row of `row_height`.
pub fn view<S: Host>(state: &S, variant: BarVariant, row_height: f32, now_ms: f64) -> El {
    let theme = use_theme();
    let bar = &state.ui().bar;
    let hero = variant == BarVariant::Hero;
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let chrome = BarChrome {
        variant,
        floating: true,
        scope: bar.text.scope.clone(),
        ..BarChrome::default()
    };
    let field = bar_field(
        &chrome,
        &bar.field,
        |s: &mut S| &mut s.ui_mut().bar.field,
        |s: &mut S, selection, tx| {
            with_bar(s, Some(tx), |bar, host| bar.changed(selection, host));
        },
    )
    .key(FIELD_KEY)
    .autofocus()
    .on_input_key(|s: &mut S, key: &KeyEvent, tx| {
        let Some((name, m)) = key_name(key) else {
            return false;
        };
        let mut taken = false;
        with_bar(s, Some(tx), |bar, host| {
            taken = bar.key_down(&name, m, host)
        });
        taken
    })
    .on_submit(|s: &mut S, tx| {
        with_bar(s, Some(tx), |bar, host| {
            let current = bar.rows.current.clone();
            bar.choose(current, Disposition::Current, true, host);
        });
    });
    let actions = RowActions::<S> {
        choose: Rc::new(|s: &mut S, row: &Suggestion, tx: &mut Tx| {
            let row = row.clone();
            with_bar(s, Some(tx), |bar, host| {
                bar.choose(Some(row), Disposition::Current, false, host)
            });
        }),
        remove: Rc::new(|s: &mut S, url: &str| {
            let url = url.to_owned();
            with_bar(s, None, |bar, host| {
                bar.apply(KeyAction::RemoveRow(url), host)
            });
        }),
    };
    let trailing = bar
        .rows
        .tab_scope
        .as_ref()
        .map(|s| format!("Search {}  ⇥", s.name));
    let list = if bar.list_away {
        el()
    } else {
        suggestion_list(
            &*favicons,
            &bar.rows.items,
            bar.rows.selected_index,
            trailing.as_deref(),
            false,
            &actions,
        )
    };
    let pulse = ScopePulse::mounted::<StaticScopeInk>(bar.text.scope.as_ref(), &theme);
    let frame = Frame::<S> {
        leading_icon: leading_icon(bar, chrome.incognito, &*favicons),
        scope: bar.text.scope.as_ref(),
        field,
        list,
        pulse: pulse.view(variant, now_ms),
        on_context_menu: Some(Rc::new(|s: &mut S, _: rune::PointerPress, tx: &mut Tx| {
            with_bar(s, Some(tx), |bar, host| bar.field_menu(&NoMenu, host));
        })),
        favicons: &*favicons,
        profile_id: "default",
    };
    let go = go_button(
        destination_label(bar.rows.current.as_ref()),
        GoState::new(hero, &bar.text.typed, bar.rows.previewing),
        |s: &mut S| {
            with_bar(s, None, |bar, host| {
                let current = bar.rows.current.clone();
                bar.choose(current, Disposition::Current, true, host);
            });
        },
    );
    let bottom = bottom_row(
        hero,
        add_chip(|s: &mut S| {
            let bar = &mut s.ui_mut().bar;
            bar.add_menu = !bar.add_menu;
        }),
        dictation_available().then(el),
        go,
    );
    col().w_full().child(frame.panel(hero, row_height, bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(initial: &str) -> BarUi {
        let mut bar = BarUi::default();
        bar.open(false, "t1", initial, 1_000);
        bar
    }

    fn typed(bar: &mut BarUi, text: &str, host: &mut RecordingHost) {
        bar.field.edit.replace_text(text.to_owned());
        bar.field.edit.set_caret(text.len());
        bar.changed(Some(Selection::caret(text.len())), host);
    }

    #[test]
    fn typing_lists_rows_and_enter_goes_to_the_address() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        typed(&mut bar, "zzq.test", &mut host);
        assert_eq!(bar.text.typed, "zzq.test");
        assert!(bar.text.edited);
        assert!(!bar.rows.items.is_empty());
        bar.choose(None, Disposition::Current, true, &mut host);
        assert_eq!(
            host.calls,
            [BarCall::Go(resolve("zzq.test"), Disposition::Current)]
        );
    }

    #[test]
    fn escape_closes_the_panel_and_a_new_tab_bar_resets() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        assert!(bar.key_down("Escape", Modifiers::default(), &mut host));
        assert_eq!(
            host.calls,
            [BarCall::Close(Some(ClosePanelToHeroBarReason::Escape))]
        );
        let mut hero = BarUi::default();
        hero.open(true, "t1", "", 0);
        typed(&mut hero, "abc", &mut host);
        hero.key_down("Escape", Modifiers::default(), &mut host);
        hero.key_down("Escape", Modifiers::default(), &mut host);
        assert_eq!(hero.text.typed, "");
    }

    #[test]
    fn arrows_move_the_selection_and_wrap() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        typed(&mut bar, "git", &mut host);
        let count = bar.rows.items.len();
        assert!(count > 1, "{:?}", bar.rows.items);
        bar.key_down("ArrowUp", Modifiers::default(), &mut host);
        assert_eq!(bar.rows.selected_index, count - 1);
        bar.key_down("ArrowDown", Modifiers::default(), &mut host);
        assert_eq!(bar.rows.selected_index, 0);
        bar.key_down("PageDown", Modifiers::default(), &mut host);
        assert_eq!(bar.rows.selected_index, count - 1);
    }

    #[test]
    fn a_key_off_the_table_goes_to_the_editor() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        assert!(!bar.key_down("a", Modifiers::default(), &mut host));
        assert!(host.calls.is_empty());
    }

    #[test]
    fn ctrl_enter_completes_a_word_to_a_com_address() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        typed(&mut bar, "example", &mut host);
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        bar.key_down("Enter", ctrl, &mut host);
        assert_eq!(
            host.calls.last(),
            Some(&BarCall::Go(
                "https://www.example.com".into(),
                Disposition::Current
            ))
        );
    }

    #[test]
    fn go_rules() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        bar.go("", Disposition::Current, &mut host);
        assert!(host.calls.is_empty(), "no URL does nothing");
        bar.go("https://a.test", Disposition::Split, &mut host);
        assert_eq!(
            host.calls,
            [BarCall::Go("https://a.test".into(), Disposition::Current)]
        );
        host.calls.clear();
        bar.go("https://a.test", Disposition::NewTab, &mut host);
        assert_eq!(
            host.calls,
            [
                BarCall::Go("https://a.test".into(), Disposition::NewTab),
                BarCall::Close(None)
            ]
        );
        host.calls.clear();
        bar.opens_tab = Some(NewTabTarget::List);
        bar.go("https://a.test", Disposition::Current, &mut host);
        assert_eq!(
            host.calls,
            [BarCall::GoNewTab(
                NewTabTarget::List,
                "https://a.test".into()
            )]
        );
    }

    #[test]
    fn choosing_rows() {
        let mut host = RecordingHost::default();
        let mut bar = opened("");
        let calc = Suggestion::Calc {
            expression: "1+1".into(),
            value: "2".into(),
            url: "https://calc.test".into(),
        };
        bar.choose(Some(calc), Disposition::Current, false, &mut host);
        assert_eq!(host.calls, [BarCall::Copy("2".into())]);
        assert_eq!(bar.text.typed, "2");
        host.calls.clear();
        let tab = Suggestion::Page {
            url: "https://a.test".into(),
            title: "A".into(),
            favicon: None,
            tab_id: Some("tab-a".into()),
            bookmarked: false,
            visited: true,
        };
        bar.choose(Some(tab), Disposition::Current, false, &mut host);
        assert_eq!(host.calls, [BarCall::SwitchTab("tab-a".into())]);
        host.calls.clear();
        let action = Suggestion::Action {
            id: "newTab".into(),
            title: "New Tab".into(),
            icon: None,
            hint: None,
        };
        bar.choose(Some(action), Disposition::Current, false, &mut host);
        assert_eq!(
            host.calls,
            [BarCall::Close(None), BarCall::RunAction("newTab".into())]
        );
    }

    #[test]
    fn a_hero_bar_saves_its_query_and_restores_it() {
        let mut host = RecordingHost::default();
        let mut hero = BarUi::default();
        hero.open(true, "t1", "", 0);
        typed(&mut hero, "abc", &mut host);
        hero.close();
        hero.open(true, "t1", "", 0);
        assert_eq!(hero.text.typed, "abc");
        assert!(hero.text.edited);
    }
}
