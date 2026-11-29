// Ported from ardia apps/browser/src/components/pages/PageLayout.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The shared frame of the History, Bookmarks and Downloads pages: the toolbar, the header (title, search, actions),
//! the day and time labels of a visit, and the query match.
//!
//! Changes from Ardia:
//! - The page keeps the query as a `rune::TextEdit` in its state and gives the header that edit and its accessor;
//!   the search field edits it in place, so a query change and the clear button need no `onQuery` callback.
//! - `searchRef` is the key [`search_key`]: a page focuses the search with `tx.focus(search_key(title), true)`.
//! - `WindowDragRegion` behind the controls is `El::window_drag` on the toolbar: the controls in it keep their
//!   presses, as Rune documents.
//! - The local clock is a parameter ([`LocalClock`]), so the labels are deterministic in a test.
//! - `appUrlOrigin` and `urlForDisplay` give `Err` where Ardia throws (a line terminator in the fragment of an app
//!   URL); the labels and the match then use the next fallback.

use ria_core::omnibox::omnibox::url_for_display;
use ria_core::url::app_urls::app_url_origin;
use ria_state::shared::url::display_host_of;
use rune::tok::TextStyle;
use rune::{El, TextEdit, Tx, col, el, row, text};

use super::source::LocalClock;
use super::tokens::{PageToolbarSize, page_header};
use crate::ui::controls::{FieldKeys, SearchField};
use crate::ui::primitives::frame::THICK;
use crate::ui::theme::{WeightName, display, space, use_theme, weight};

/// `PAGE_WIDTH` (`PageLayout.tsx:9`): the widest a page's content grows.
pub const PAGE_WIDTH: f32 = 880.0;

/// `PageToolbar` (`PageLayout.tsx:13-32`): a row of `size`, with a divider line on its top edge when `divider`, and
/// the window moving under a press between its controls when `drag`.
pub fn page_toolbar(
    size: PageToolbarSize,
    divider: bool,
    drag: bool,
    children: impl IntoIterator<Item = El>,
) -> El {
    let bar = size.spec();
    let mut toolbar = row()
        .w_full()
        .h(bar.height)
        .items_center()
        .px(bar.pad_x)
        .gap(bar.gap);
    if divider {
        toolbar = toolbar.border_sides([THICK, 0.0, 0.0, 0.0], use_theme().divider);
    }
    if drag {
        toolbar = toolbar.window_drag();
    }
    toolbar.children(children)
}

/// The key of the search field of the header titled `title`: `searchRef` of `PageHeader`.
pub fn search_key(title: &str) -> String {
    format!("page-search-{}", title.to_lowercase())
}

/// What a header's search reports for Arrow Down (1) and Arrow Up (-1): `onArrow` (`PageLayout.tsx:34`).
pub type OnArrow<S> = Box<dyn Fn(&mut S, i8, &mut Tx)>;

/// `PageHeader` (`PageLayout.tsx:34-50`): the title on the left, the search field in the centre, the actions on the
/// right, in a `page` toolbar.
pub struct PageHeader<'a, S: 'static> {
    pub title: &'a str,
    /// The query the page keeps.
    pub query: &'a TextEdit,
    /// Where the query lives in the page's state.
    pub access: Box<dyn Fn(&mut S) -> &mut TextEdit>,
    pub actions: Vec<El>,
    /// With it, Arrow Down in the search enters the list (A-011).
    pub on_arrow: Option<OnArrow<S>>,
}

impl<'a, S: 'static> PageHeader<'a, S> {
    pub fn new(
        title: &'a str,
        query: &'a TextEdit,
        access: impl Fn(&mut S) -> &mut TextEdit + 'static,
    ) -> Self {
        PageHeader {
            title,
            query,
            access: Box::new(access),
            actions: Vec::new(),
            on_arrow: None,
        }
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = El>) -> Self {
        self.actions.extend(actions);
        self
    }

    pub fn on_arrow(mut self, on_arrow: impl Fn(&mut S, i8, &mut Tx) + 'static) -> Self {
        self.on_arrow = Some(Box::new(on_arrow));
        self
    }

    pub fn build(self) -> El {
        let theme = use_theme();
        let title_style = TextStyle {
            weight: weight(WeightName::Semibold),
            ..display::title()
        };
        let title = text(self.title)
            .font(title_style)
            .color(theme.text_primary)
            .w(page_header::SIDE_WIDTH);
        let placeholder = format!("Search {}", self.title.to_lowercase());
        let access = self.access;
        let keys = FieldKeys {
            arrow: self.on_arrow,
            ..FieldKeys::default()
        };
        let field = SearchField::new(self.query, move |s: &mut S| access(s), &placeholder)
            .keys(keys)
            .build(&theme);
        let search = col().grow(1.0).shrink().items_center().child(
            el().key(search_key(self.title))
                .w_full()
                .max_w(page_header::SEARCH_MAX_WIDTH)
                .child(field.w_full()),
        );
        let actions = row()
            .w(page_header::SIDE_WIDTH)
            .gap(space::M)
            .justify_end()
            .items_center()
            .children(self.actions);
        page_toolbar(
            PageToolbarSize::Page,
            false,
            false,
            [title, search, actions],
        )
    }
}

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const DAY_MS: i64 = 86_400_000;

/// The local fields of an instant: year, month (0-11), day (1-31), weekday (0 is Sunday), hours, minutes.
struct Local {
    year: i64,
    month: usize,
    day: i64,
    weekday: usize,
    hours: i64,
    minutes: i64,
}

/// `new Date(ms)` read in local time. The civil date of a day count is Howard Hinnant's `civil_from_days`.
fn local(ms: i64, clock: &dyn LocalClock) -> Local {
    let local_ms = ms + clock.offset_ms(ms);
    let days = local_ms.div_euclid(DAY_MS);
    let in_day = local_ms.rem_euclid(DAY_MS);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    Local {
        year: yoe + era * 400 + i64::from(month <= 2),
        month: (month - 1) as usize,
        day: doy - (153 * mp + 2) / 5 + 1,
        // 1970-01-01 was a Thursday.
        weekday: (days + 4).rem_euclid(7) as usize,
        hours: in_day / 3_600_000,
        minutes: in_day / 60_000 % 60,
    }
}

/// `dayStart` (`PageLayout.tsx:60-63`): the instant of local midnight of the day of `ms`.
pub fn day_start(ms: i64, clock: &dyn LocalClock) -> i64 {
    let off = clock.offset_ms(ms);
    let midnight = (ms + off).div_euclid(DAY_MS) * DAY_MS;
    // The offset at midnight can differ from the offset at `ms` across a daylight-saving change.
    midnight - clock.offset_ms(midnight - off)
}

/// `dayLabel` (`PageLayout.tsx:65-72`): `Today – Sunday, November 29, 2026`, `Yesterday – …`, or the date alone.
pub fn day_label(start: i64, clock: &dyn LocalClock) -> String {
    let d = local(start, clock);
    let full = format!(
        "{}, {} {}, {}",
        DAYS[d.weekday], MONTHS[d.month], d.day, d.year
    );
    let today = day_start(clock.now_ms(), clock);
    if start == today {
        format!("Today – {full}")
    } else if start == day_start(today - 1, clock) {
        format!("Yesterday – {full}")
    } else {
        full
    }
}

/// `timeLabel` (`PageLayout.tsx:74-78`): `3:04 PM`.
pub fn time_label(ms: i64, clock: &dyn LocalClock) -> String {
    let d = local(ms, clock);
    let hour = match d.hours % 12 {
        0 => 12,
        h => h,
    };
    let half = if d.hours < 12 { "AM" } else { "PM" };
    format!("{hour}:{:02} {half}", d.minutes)
}

/// `hostLabel` (`PageLayout.tsx:80`): the app origin of an `ardia://` URL, else the display host, else the URL.
pub fn host_label(url: &str) -> String {
    if let Ok(Some(origin)) = app_url_origin(url)
        && !origin.is_empty()
    {
        return origin;
    }
    let host = display_host_of(url);
    if host.is_empty() {
        url.to_owned()
    } else {
        host
    }
}

/// `queryWords` (`PageLayout.tsx:82`): the lowercase words of the query.
pub fn query_words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// `searchText` (`PageLayout.tsx:84`): the fields joined and lowercased. A field with an encoded (`xn--`) host
/// adds its display form, so a query in the Unicode name matches.
pub fn search_text(fields: &[&str]) -> String {
    fields
        .iter()
        .map(|&field| match url_for_display(field) {
            Ok(shown) if field.to_ascii_lowercase().contains("xn--") => format!("{field} {shown}"),
            _ => field.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `matchesQuery` (`PageLayout.tsx:86-91`): every word of the query is in one of the fields, ignoring case. An
/// empty query matches.
pub fn matches_query(query: &str, fields: &[&str]) -> bool {
    let words = query_words(query);
    if words.is_empty() {
        return true;
    }
    let hay = search_text(fields);
    words.iter().all(|word| hay.contains(word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::layout::source::FixedClock;

    /// 2026-11-29 15:04 UTC, a Sunday.
    const NOW: i64 = 1_795_964_640_000;

    #[test]
    fn day_headings_follow_the_local_day() {
        let utc = FixedClock {
            now_ms: NOW,
            offset_ms: 0,
        };
        let today = day_start(NOW, &utc);
        assert_eq!(today, NOW - (15 * 60 + 4) * 60_000);
        assert_eq!(day_label(today, &utc), "Today – Sunday, November 29, 2026");
        let yesterday = day_start(today - 1, &utc);
        assert_eq!(
            day_label(yesterday, &utc),
            "Yesterday – Saturday, November 28, 2026"
        );
        assert_eq!(
            day_label(day_start(NOW - 3 * DAY_MS, &utc), &utc),
            "Thursday, November 26, 2026"
        );
        assert_eq!(day_label(0, &utc), "Thursday, January 1, 1970");
        // Ten hours east, 15:04 UTC is already Monday the 30th.
        let east = FixedClock {
            now_ms: NOW,
            offset_ms: 10 * 3_600_000,
        };
        let today_east = day_start(NOW, &east);
        assert_eq!(
            day_label(today_east, &east),
            "Today – Monday, November 30, 2026"
        );
        // A leap day, before the epoch.
        assert_eq!(
            day_label(-2_208_988_800_000 + 59 * DAY_MS, &utc),
            "Thursday, March 1, 1900"
        );
        assert_eq!(
            day_label(951_782_400_000, &utc),
            "Tuesday, February 29, 2000"
        );
    }

    #[test]
    fn times_read_on_a_twelve_hour_clock() {
        let utc = FixedClock {
            now_ms: NOW,
            offset_ms: 0,
        };
        let midnight = day_start(NOW, &utc);
        assert_eq!(time_label(NOW, &utc), "3:04 PM");
        assert_eq!(time_label(midnight, &utc), "12:00 AM");
        assert_eq!(time_label(midnight + 12 * 3_600_000, &utc), "12:00 PM");
        assert_eq!(time_label(midnight + 9 * 60_000, &utc), "12:09 AM");
        let west = FixedClock {
            now_ms: NOW,
            offset_ms: -5 * 3_600_000,
        };
        assert_eq!(time_label(NOW, &west), "10:04 AM");
    }

    #[test]
    fn host_labels_prefer_the_app_origin() {
        assert_eq!(host_label("ardia://history?q=x"), "ardia://history");
        assert_eq!(host_label("https://www.example.com/a"), "example.com");
        assert_eq!(
            host_label("https://xn--bcher-kva.example/"),
            "bücher.example"
        );
        assert_eq!(host_label("not a url"), "not a url");
    }

    #[test]
    fn every_query_word_must_match_a_field() {
        let fields = ["Rust Lang", "https://www.rust-lang.org/learn"];
        assert!(matches_query("", &fields));
        assert!(matches_query("   ", &fields));
        assert!(matches_query("RUST learn", &fields));
        assert!(matches_query("lang  ORG", &fields));
        assert!(!matches_query("rust python", &fields));
        // The display form of an encoded host matches; the raw form still does.
        let idn = ["Books", "https://xn--bcher-kva.example/"];
        assert!(matches_query("bücher", &idn));
        assert!(matches_query("xn--bcher", &idn));
        assert!(!matches_query(
            "bücher",
            &["Books", "https://buecher.example/"]
        ));
    }
}
