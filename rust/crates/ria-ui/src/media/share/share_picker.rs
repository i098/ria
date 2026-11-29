// Ported from ardia apps/browser/src/components/media/SharePicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SharePicker` (`SharePicker.tsx`): the source picker of a page's share request, centred in the pane.
//!
//! Changes from Ardia:
//! - The component state (`useState`, the effects on `request.id`, the lone source and the preview key) is
//!   [`Picker`], which [`Picker::settle`] brings in line with the store after each action, and whose timers run in
//!   [`Picker::poll`].
//! - The list is keyed by the request and the segment and takes the focus after its first layout, in place of the
//!   50 ms `focusList` timeout.
//! - A card reads as a `radio` of a `radiogroup`: Rune has no `selected` state for a button.
//! - `startSharePreviews` and `noteScreenRecordingMissing` count usage; the telemetry has no port.
//! - SF Symbols missing from the kit draw as their nearest kit glyph: `display` as `desktopcomputer` and
//!   `rectangle.inset.filled.and.person.filled` as `macwindow.on.rectangle`.

use rune::{El, Key, KeyEvent, Pixels, ScrollSpec, SurfaceFit, Tx, col, el, row};

use super::fixture::{
    DisplayAudio, DisplayRequest, DisplaySource, MediaShareFixture, SourceKind, WindowAudio,
};
use super::{Share, act, share_tokens, text_link, with_share};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::ui::controls::{Checkbox, Pill, SegmentOption, Segmented};
use crate::ui::floating::popover::panel;
use crate::ui::floating::{POPOVER_MARGIN, PanelHeader, Popover, PopoverWidth};
use crate::ui::primitives::{Badge, BadgeSize, BadgeTone, Text, symbol};
use crate::ui::theme::tokens::hairline;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space, use_theme};

/// `WIDTH` (SharePicker.tsx:26).
const WIDTH: f32 = 600.0;
/// Below this width the grid has two columns, else three (SharePicker.tsx:207).
const THREE_COLUMNS: f32 = 560.0;
/// `REFRESH_MS` (SharePicker.tsx:27), in seconds.
const REFRESH: f64 = 2.5;
/// `PREVIEW_REFRESH_MS` (SharePicker.tsx:28), in seconds.
const PREVIEW_REFRESH: f64 = 5.0;
/// `TAB` (SharePicker.tsx:31): the prefix of a tab card's id.
const TAB: &str = "tab:";
/// `ASPECT` (SharePicker.tsx:32).
const ASPECT: f32 = 10.0 / 16.0;
/// `SELECTED_RING` (SharePicker.tsx:33).
const SELECTED_RING: f32 = 2.0;
/// `AUDIO_SHARED_BY_DEFAULT` (SharePicker.tsx:34), by [`SourceKind::index`].
const AUDIO_SHARED_BY_DEFAULT: [bool; 3] = [true, false, false];
/// The max height of the list (SharePicker.tsx:222).
const LIST_MAX_HEIGHT: f32 = 360.0;
const HEADER_ICON: &str = "macwindow.on.rectangle";
const SCREEN_ICON: &str = "desktopcomputer";
const WINDOW_ICON: &str = "macwindow";

/// `Segment` (SharePicker.tsx:37).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Segment {
    #[default]
    Tabs,
    Windows,
    Screen,
}

impl Segment {
    const ALL: [Segment; 3] = [Segment::Tabs, Segment::Windows, Segment::Screen];

    fn value(self) -> &'static str {
        match self {
            Segment::Tabs => "tabs",
            Segment::Windows => "windows",
            Segment::Screen => "screen",
        }
    }

    /// `SEGMENTS` (SharePicker.tsx:39-43).
    fn title(self) -> &'static str {
        match self {
            Segment::Tabs => "Tabs",
            Segment::Windows => "Windows",
            Segment::Screen => "Entire Screen",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// `Card` (SharePicker.tsx:279).
#[derive(Clone)]
struct Card {
    id: String,
    title: String,
    url: String,
    badge: Option<&'static str>,
    kind: SourceKind,
    /// The app icon of a window.
    icon: Option<Pixels>,
    /// The tab's last picture, else the supplied thumbnail.
    preview: Option<Pixels>,
}

/// The local state of the picker (SharePicker.tsx:55-67).
#[derive(Default)]
pub struct Picker {
    /// The request the state belongs to: a new request resets it (SharePicker.tsx:69-102).
    request: Option<u32>,
    segment: Segment,
    /// The selection of each segment, by [`Segment::index`].
    picked: [Option<String>; 3],
    sources: Vec<DisplaySource>,
    /// The audio choice of each kind, by [`SourceKind::index`].
    share_audio: [bool; 3],
    screen_access: Option<bool>,
    /// `runningAppIcon` by process id; `None` when the app has no icon.
    icons: Vec<(u32, Option<Pixels>)>,
    thumbs: Vec<(String, Pixels)>,
    preview_key: String,
    next_refresh: Option<f64>,
    next_preview: Option<f64>,
    /// Counts the opens and segment changes: the key of the list, which takes the focus when it changes.
    focus: u32,
}

impl Picker {
    /// The effects of the component (SharePicker.tsx:69-142): reset on a new request, load the missing app icons,
    /// select a lone source and fetch the previews of a new set of sources.
    pub(super) fn settle(&mut self, f: &MediaShareFixture) {
        let Some(request) = &f.display_request else {
            self.request = None;
            return;
        };
        if self.request != Some(request.id) {
            *self = Picker {
                request: Some(request.id),
                picked: [Some(format!("{TAB}{}", f.tab_id)), None, None],
                sources: request.sources.clone(),
                share_audio: AUDIO_SHARED_BY_DEFAULT,
                screen_access: Some(f.screen_recording),
                focus: self.focus + 1,
                ..Picker::default()
            };
        }
        for source in &self.sources {
            if let Some(pid) = source.pid
                && !self.icons.iter().any(|(known, _)| *known == pid)
            {
                self.icons.push((pid, f.running_app_icon(pid)));
            }
        }
        let cards = self.cards(f);
        if let [lone] = cards.as_slice()
            && !self.needs_access()
        {
            self.picked[self.segment.index()] = Some(lone.id.clone());
        }
        let key = self.preview_key(&cards);
        if key != self.preview_key {
            self.preview_key = key;
            self.next_preview = None;
            self.fetch_previews(f);
        }
    }

    /// The timers of an open picker (SharePicker.tsx:85-92, 135-137): the sources and the permission every 2.5
    /// seconds, and the previews every five seconds. `true` when the state changed.
    pub(super) fn poll(&mut self, f: &MediaShareFixture, now: f64) -> bool {
        if self.request.is_none() {
            return false;
        }
        let mut changed = false;
        if now >= *self.next_refresh.get_or_insert(now + REFRESH) {
            self.next_refresh = Some(now + REFRESH);
            let (sources, access) = (f.display_media_sources(), Some(f.screen_recording));
            changed |= sources != self.sources || access != self.screen_access;
            self.sources = sources;
            self.screen_access = access;
        }
        if !self.preview_key.is_empty()
            && now >= *self.next_preview.get_or_insert(now + PREVIEW_REFRESH)
        {
            self.next_preview = Some(now + PREVIEW_REFRESH);
            changed |= self.fetch_previews(f);
        }
        changed
    }

    /// `fetchPreviews` (SharePicker.tsx:122-133): merge the thumbnails found for the preview key.
    fn fetch_previews(&mut self, f: &MediaShareFixture) -> bool {
        let ids: Vec<String> = self.preview_key.lines().map(str::to_owned).collect();
        let mut changed = false;
        for (id, px) in f.display_media_thumbnails(&ids) {
            match self.thumbs.iter_mut().find(|(known, _)| *known == id) {
                Some(slot) => slot.1 = px,
                None => {
                    self.thumbs.push((id, px));
                    changed = true;
                }
            }
        }
        changed
    }

    /// Show `segment`; the list takes the focus (`pickSegment`, SharePicker.tsx:201-204).
    pub(super) fn pick_segment(&mut self, segment: Segment) {
        self.segment = segment;
        self.focus += 1;
    }

    /// `needsAccess` (SharePicker.tsx:114).
    fn needs_access(&self) -> bool {
        self.segment != Segment::Tabs && self.screen_access == Some(false)
    }

    /// `previewKey` (SharePicker.tsx:116).
    fn preview_key(&self, cards: &[Card]) -> String {
        if self.segment == Segment::Tabs || self.screen_access != Some(true) {
            return String::new();
        }
        cards
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The cards of the shown segment (SharePicker.tsx:104-112).
    fn cards(&self, f: &MediaShareFixture) -> Vec<Card> {
        let allowed = self.screen_access == Some(true);
        let thumb = |id: &str| {
            self.thumbs
                .iter()
                .find(|(known, _)| known == id)
                .map(|(_, px)| px.clone())
        };
        match self.segment {
            Segment::Tabs => {
                let mut tabs = f.shareable_tabs();
                tabs.sort_by(|a, b| {
                    (b.id == f.tab_id)
                        .cmp(&(a.id == f.tab_id))
                        .then(b.last_active_at.cmp(&a.last_active_at))
                });
                tabs.into_iter()
                    .map(|t| Card {
                        id: format!("{TAB}{}", t.id),
                        title: if t.title.is_empty() {
                            t.url.clone()
                        } else {
                            t.title.clone()
                        },
                        badge: (t.id == f.tab_id).then_some("This Tab"),
                        kind: SourceKind::Tab,
                        icon: None,
                        preview: f.last_picture(&t.id),
                        url: t.url,
                    })
                    .collect()
            }
            Segment::Screen if allowed => self
                .sources
                .iter()
                .filter(|s| s.kind == SourceKind::Screen)
                .enumerate()
                .map(|(index, s)| Card {
                    id: s.id.clone(),
                    title: screen_title(&s.name, index),
                    url: String::new(),
                    badge: None,
                    kind: SourceKind::Screen,
                    icon: None,
                    preview: thumb(&s.id),
                })
                .collect(),
            Segment::Windows if allowed => self
                .sources
                .iter()
                .filter(|s| s.kind == SourceKind::Window)
                .map(|s| Card {
                    id: s.id.clone(),
                    title: [&s.name, &s.app]
                        .into_iter()
                        .find(|name| !name.is_empty())
                        .cloned()
                        .unwrap_or_else(|| "Window".into()),
                    url: String::new(),
                    badge: None,
                    kind: SourceKind::Window,
                    icon: s
                        .pid
                        .and_then(|pid| self.icons.iter().find(|(known, _)| *known == pid))
                        .and_then(|(_, icon)| icon.clone()),
                    preview: thumb(&s.id),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn selected(&self) -> Option<&String> {
        self.picked[self.segment.index()].as_ref()
    }

    /// `select` (SharePicker.tsx:117).
    fn select(&mut self, id: String) {
        self.picked[self.segment.index()] = Some(id);
    }

    /// `audioFor` (SharePicker.tsx:144): whether a share of `kind` carries audio.
    fn audio_for(&self, kind: SourceKind, audio: Option<DisplayAudio>) -> bool {
        audio_offered(kind, audio) && self.share_audio[kind.index()]
    }
}

/// `screenTitle` (SharePicker.tsx:244-247): a display's name, or "Display N" for a missing or generic one.
fn screen_title(name: &str, index: usize) -> String {
    let name = name.trim();
    let generic = name
        .strip_prefix("Screen ")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if name.is_empty() || generic {
        format!("Display {}", index + 1)
    } else {
        name.to_owned()
    }
}

/// `audioLabel` (SharePicker.tsx:46-47).
fn audio_label(kind: SourceKind, audio: DisplayAudio) -> &'static str {
    match kind {
        SourceKind::Tab => "Also share tab audio",
        SourceKind::Window if audio.window == Some(WindowAudio::Application) => {
            "Also share application audio"
        }
        _ => "Also share system audio",
    }
}

/// `audioOffered` (SharePicker.tsx:49-50).
fn audio_offered(kind: SourceKind, audio: Option<DisplayAudio>) -> bool {
    audio.is_some_and(|a| match kind {
        SourceKind::Tab => a.tab,
        SourceKind::Screen => a.screen,
        SourceKind::Window => a.window.is_some(),
    })
}

/// `originForSecurityDisplay` (`lib/url.ts:35-43`): the host of an https origin, else the scheme and the host.
pub(super) fn origin_for_security_display(origin: &str) -> String {
    let Some((scheme, rest)) = origin.split_once("://") else {
        return origin.to_owned();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() {
        origin.to_owned()
    } else if scheme.eq_ignore_ascii_case("https") {
        host.to_owned()
    } else {
        format!("{}://{host}", scheme.to_ascii_lowercase())
    }
}

/// `receiver` (SharePicker.tsx:209-210): who sees the share, naming a cross-origin frame.
fn receiver(request: &DisplayRequest) -> String {
    let page = origin_for_security_display(&request.origin);
    match request
        .frame_origin
        .as_deref()
        .map(origin_for_security_display)
    {
        Some(frame) if !frame.is_empty() && frame != page => {
            format!("{frame}, a frame on this page,")
        }
        _ => page,
    }
}

/// The subtitle of the header (SharePicker.tsx:217-223).
fn subtitle(
    receiver: &str,
    audio_on: bool,
    audio: Option<DisplayAudio>,
    selected: Option<SourceKind>,
) -> String {
    if audio_on {
        format!("{receiver} will see and hear what you choose.")
    } else if audio.is_some_and(|a| !a.screen && a.window.is_none())
        && selected != Some(SourceKind::Tab)
    {
        format!("{receiver} will see what you choose. Only tabs share their audio.")
    } else {
        format!("{receiver} will see what you choose.")
    }
}

/// The card an arrow key moves to (SharePicker.tsx:234-241): none selected picks the first, else a step of one
/// column or one row, clamped to the grid.
fn step(at: Option<usize>, len: usize, columns: usize, key: &Key) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let Some(at) = at else { return Some(0) };
    let delta: isize = match key {
        Key::Right => 1,
        Key::Left => -1,
        Key::Down => columns as isize,
        Key::Up => -(columns as isize),
        _ => 0,
    };
    Some((at as isize + delta).clamp(0, len as isize - 1) as usize)
}

/// `share` (SharePicker.tsx:145-150): answer with the card `id`, or with the selection.
fn share(s: &mut Share, id: Option<String>) {
    let Some(request) = s.fixture.display_request.clone() else {
        return;
    };
    let cards = s.picker.cards(&s.fixture);
    let Some(id) = id.or_else(|| s.picker.selected().cloned()) else {
        return;
    };
    let Some(kind) = cards.iter().find(|c| c.id == id).map(|c| c.kind) else {
        return;
    };
    let audio = s.picker.audio_for(kind, request.audio);
    match id.strip_prefix(TAB) {
        Some(tab) if kind == SourceKind::Tab => s.fixture.share_tab(tab, audio),
        _ => s.fixture.answer_display_media(Some(&id), audio),
    }
}

/// `cancel` (SharePicker.tsx:151).
fn cancel(s: &mut Share) {
    s.fixture.answer_display_media(None, false);
}

/// What the view reads of the state, taken out so that no handler borrows it while the view builds.
struct Shown {
    request: DisplayRequest,
    segment: Segment,
    cards: Vec<Card>,
    selected: Option<String>,
    needs_access: bool,
    share_audio: [bool; 3],
    list_key: String,
}

/// The picker of the pending request, centred in a pane `pane` points wide, or `None` without one.
pub fn view<S: 'static>(pane: f32) -> Option<El> {
    let shown = with_share(|s| {
        let request = s.fixture.display_request.clone()?;
        let picker = &s.picker;
        Some(Shown {
            segment: picker.segment,
            cards: picker.cards(&s.fixture),
            selected: picker.selected().cloned(),
            needs_access: picker.needs_access(),
            share_audio: picker.share_audio,
            list_key: format!("share-list-{}-{}", request.id, picker.focus),
            request,
        })
    })?;
    let width = WIDTH.min(pane - 24.0);
    let columns = if width < THREE_COLUMNS { 2 } else { 3 };
    let card_width = ((width - 2.0 * panel::ROW_INSET - (columns - 1) as f32 * space::M)
        / columns as f32)
        .floor();
    let key = format!("share-picker-{}", shown.request.id);
    Some(
        Popover::<S>::new(PopoverWidth::Points(width), POPOVER_MARGIN)
            .left((pane - width) / 2.0)
            .on_dismiss(|_: &mut S, _: &mut Tx| act(cancel))
            .build(&key, || panel_body::<S>(&shown, columns, card_width)),
    )
}

/// The content of the popover (SharePicker.tsx:213-266).
fn panel_body<S: 'static>(shown: &Shown, columns: usize, card_width: f32) -> El {
    let theme = use_theme();
    let request = &shown.request;
    let selected_kind = shown
        .cards
        .iter()
        .find(|c| Some(&c.id) == shown.selected.as_ref())
        .map(|c| c.kind);
    let audio_on = selected_kind
        .is_some_and(|k| audio_offered(k, request.audio) && shown.share_audio[k.index()]);
    let header = PanelHeader::new(
        symbol(
            HEADER_ICON,
            panel::ICON_SIZE,
            WeightName::Regular,
            theme.icon,
        ),
        "Share your screen",
    )
    .subtitle(subtitle(
        &receiver(request),
        audio_on,
        request.audio,
        selected_kind,
    ))
    .build();

    let segments = Segmented::new(
        "share-segment",
        Segment::ALL
            .iter()
            .map(|s| SegmentOption::new(s.value(), s.title()))
            .collect(),
        shown.segment.value(),
    )
    .fill()
    .build(&theme, |_: &mut S, value: &'static str| {
        let next = Segment::ALL
            .into_iter()
            .find(|s| s.value() == value)
            .unwrap_or_default();
        act(|s| s.picker.pick_segment(next));
    })
    .w_full();

    let mut footer = row()
        .items_center()
        .gap(space::M)
        .px(panel::INSET)
        .mt(space::L);
    if let (Some(kind), Some(audio)) = (selected_kind, request.audio)
        && audio_offered(kind, Some(audio))
    {
        footer = footer.child(
            Checkbox::new(shown.share_audio[kind.index()])
                .label(audio_label(kind, audio))
                .build(
                    &theme,
                    Some(move |_: &mut S, on: bool, _| {
                        act(|s| s.picker.share_audio[kind.index()] = on)
                    }),
                ),
        );
    }
    footer = footer
        .child(el().grow(1.0))
        .child(Pill::chip("Cancel").build(&theme, |_: &mut S| act(cancel)))
        .child(
            Pill::chip("Share")
                .primary(true)
                .disabled(selected_kind.is_none())
                .build(&theme, |_: &mut S| act(|s| share(s, None))),
        );

    // The surface does not stretch its content, so the body takes the panel width for the grid to wrap in.
    col()
        .w_full()
        .pb(panel::INSET)
        .child(header)
        .child(
            el().px(panel::INSET)
                .mt(space::XS)
                .mb(space::M)
                .child(segments),
        )
        .child(source_list::<S>(shown, columns, card_width))
        .child(footer)
}

/// The focusable list of sources (SharePicker.tsx:226-262): Escape cancels, Enter shares and the arrows move the
/// selection.
fn source_list<S: 'static>(shown: &Shown, columns: usize, card_width: f32) -> El {
    let theme = use_theme();
    let body = if shown.needs_access {
        screen_recording_needed::<S>()
    } else if shown.cards.is_empty() {
        let note = if shown.segment == Segment::Tabs {
            "No other tabs can be shared right now."
        } else {
            "Nothing can be shared right now."
        };
        el().px(panel::INSET).pt(space::XS).child(
            Text::new(note)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
    } else {
        let tokens = share_tokens();
        row()
            .flex_wrap()
            .gap(space::M)
            .role("radiogroup")
            .children(shown.cards.iter().map(|card| {
                let selected = Some(&card.id) == shown.selected.as_ref();
                source_card::<S>(card, card_width, selected, &theme, &tokens)
            }))
    };
    let ids: Vec<String> = shown.cards.iter().map(|c| c.id.clone()).collect();
    let focus_key = shown.list_key.clone();
    col()
        .w_full()
        .key(shown.list_key.clone())
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .max_h(LIST_MAX_HEIGHT)
        .px(panel::ROW_INSET)
        .focusable(true)
        .no_focus_ring()
        .on_layout_tx(move |_: &mut S, _, tx: &mut Tx| tx.focus(focus_key.clone(), false))
        .on_key(move |_: &mut S, e: &KeyEvent, _: &mut Tx| match &e.key {
            Key::Escape => {
                act(cancel);
                true
            }
            Key::Enter => {
                act(|s| share(s, None));
                true
            }
            key @ (Key::Left | Key::Right | Key::Up | Key::Down) => {
                act(|s| {
                    let at = s
                        .picker
                        .selected()
                        .and_then(|id| ids.iter().position(|known| known == id));
                    if let Some(next) = step(at, ids.len(), columns, key) {
                        s.picker.select(ids[next].clone());
                    }
                });
                true
            }
            _ => false,
        })
        .child(body)
}

/// `ScreenRecordingNeeded` (SharePicker.tsx:249-266).
fn screen_recording_needed<S: 'static>() -> El {
    col()
        .px(panel::INSET)
        .pt(space::XS)
        .gap(space::XS)
        .items_start()
        .child(
            Text::new(
                "To share a window or your entire screen, turn on Ria in System Settings › Privacy & Security › \
                 Screen Recording, then quit and reopen Ria.",
            )
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .build(),
        )
        .child(text_link::<S>("Open System Settings", |s| s.fixture.ask_for_screen_recording()))
}

/// A favicon of the placeholder favicons.
fn favicon_of(url: &str, size: f32) -> El {
    let mut props = FaviconProps::new(url);
    props.size = size;
    favicon(&*PlaceholderFavicons::themed(use_theme().dark), &props)
}

/// The icon of a card: a favicon, a window's app icon or the fallback symbol (SharePicker.tsx:311-325).
fn card_icon(card: &Card, favicon_size: f32, box_size: f32, glyph: f32, color: rune::Color) -> El {
    match (card.kind, &card.icon) {
        (SourceKind::Tab, _) => favicon_of(&card.url, favicon_size),
        (SourceKind::Window, Some(icon)) => el()
            .size(box_size, box_size)
            .pixels_fit(icon, SurfaceFit::Fit),
        (kind, _) => el().size(box_size, box_size).center().child(symbol(
            if kind == SourceKind::Screen {
                SCREEN_ICON
            } else {
                WINDOW_ICON
            },
            glyph,
            WeightName::Regular,
            color,
        )),
    }
}

/// `SourceCard` (SharePicker.tsx:284-335): the preview, the icon, the title and the This Tab badge. A press selects
/// the card and a double press shares it.
fn source_card<S: 'static>(
    card: &Card,
    width: f32,
    selected: bool,
    theme: &crate::ui::theme::Theme,
    tokens: &super::ShareTokens,
) -> El {
    let preview_width = width - 2.0 * space::M;
    let preview_height = preview_width * ASPECT;
    let control = radius(RadiusName::Control);
    let picture = match &card.preview {
        Some(px) => el()
            .size(preview_width, preview_height)
            .pixels_fit(px, SurfaceFit::Fill),
        None => card_icon(card, 32.0, 28.0, 20.0, theme.text_secondary),
    };
    let preview = el()
        .size(preview_width, preview_height)
        .radius(control)
        .border(hairline::PANEL, tokens.preview_border)
        .fill(tokens.preview_fill)
        .center()
        .clip_rounded(control)
        .child(picture);
    let mut name = row()
        .mt(space::S)
        .items_center()
        .gap(space::S)
        .child(card_icon(card, 16.0, 16.0, 12.0, theme.text_secondary))
        .child(
            el().shrink().min_w(0.0).child(
                Text::new(card.title.clone())
                    .size(TypeSize::Small)
                    .lines(1)
                    .build(),
            ),
        );
    if let Some(badge) = card.badge {
        name = name.child(
            Badge::new(badge)
                .size(BadgeSize::S)
                .tone(BadgeTone::Accent)
                .build(),
        );
    }
    let mut face = col()
        .w(width)
        .px(space::M)
        .py(space::M)
        .radius(radius(RadiusName::Tile))
        .role("radio")
        .checked(selected)
        .label(card.title.clone())
        .child(preview)
        .child(name);
    face = if selected {
        face.fill(tokens.picker_selected)
            .border(SELECTED_RING, theme.form_accent)
    } else {
        face.hover(theme.row_hover)
    };
    let (pick, double) = (card.id.clone(), card.id.clone());
    face.on_press(move |_: &mut S| {
        let id = pick.clone();
        act(|s| s.picker.select(id));
    })
    .on_double_press(move |_: &mut S| {
        let id = double.clone();
        act(|s| share(s, Some(id)));
    })
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{Scene, media_share_fixture};
    use super::*;

    #[test]
    fn arrows_move_by_column_and_row_and_stop_at_the_edges() {
        assert_eq!(step(None, 4, 3, &Key::Right), Some(0));
        assert_eq!(step(Some(0), 4, 3, &Key::Left), Some(0));
        assert_eq!(step(Some(0), 4, 3, &Key::Down), Some(3));
        assert_eq!(step(Some(2), 4, 3, &Key::Down), Some(3));
        assert_eq!(step(Some(3), 4, 3, &Key::Up), Some(0));
        assert_eq!(step(Some(1), 0, 3, &Key::Up), None);
    }

    #[test]
    fn displays_and_windows_get_fallback_names() {
        assert_eq!(screen_title("Screen 1", 0), "Display 1");
        assert_eq!(screen_title("  ", 1), "Display 2");
        assert_eq!(screen_title("LG UltraFine", 1), "LG UltraFine");
        let f = media_share_fixture(Scene::Windows);
        let mut picker = Picker::default();
        picker.settle(&f);
        picker.pick_segment(Segment::Windows);
        let titles: Vec<String> = picker.cards(&f).into_iter().map(|c| c.title).collect();
        assert_eq!(titles, ["Quarterly plan.key", "Terminal"]);
    }

    #[test]
    fn this_tab_comes_first_then_the_most_recent_tabs() {
        let f = media_share_fixture(Scene::Tabs);
        let mut picker = Picker::default();
        picker.settle(&f);
        let ids: Vec<String> = picker.cards(&f).into_iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            [
                "tab:tab-meet",
                "tab:tab-news",
                "tab:tab-docs",
                "tab:tab-mail"
            ]
        );
        assert_eq!(picker.selected().map(String::as_str), Some("tab:tab-meet"));
    }

    #[test]
    fn a_new_request_resets_to_tabs_and_each_segment_keeps_its_choice() {
        let mut f = media_share_fixture(Scene::Tabs);
        let mut picker = Picker::default();
        picker.settle(&f);
        picker.pick_segment(Segment::Screen);
        picker.select("screen:2".into());
        picker.pick_segment(Segment::Tabs);
        assert_eq!(picker.selected().map(String::as_str), Some("tab:tab-meet"));
        picker.pick_segment(Segment::Screen);
        assert_eq!(picker.selected().map(String::as_str), Some("screen:2"));
        f.request_display_media();
        picker.settle(&f);
        assert_eq!(picker.segment, Segment::Tabs);
        assert_eq!(picker.picked[Segment::Screen.index()], None);
    }

    #[test]
    fn the_receiver_names_a_cross_origin_frame() {
        assert_eq!(
            origin_for_security_display("https://meet.example.com"),
            "meet.example.com"
        );
        assert_eq!(
            origin_for_security_display("http://a.test:8080/x"),
            "http://a.test:8080"
        );
        let mut request = media_share_fixture(Scene::Tabs).display_request.unwrap();
        assert_eq!(receiver(&request), "meet.example.com");
        request.frame_origin = Some("https://embed.example.net".into());
        assert_eq!(
            receiver(&request),
            "embed.example.net, a frame on this page,"
        );
        let audio = request.audio;
        assert_eq!(
            subtitle("x", false, audio, Some(SourceKind::Window)),
            "x will see what you choose."
        );
    }
}
