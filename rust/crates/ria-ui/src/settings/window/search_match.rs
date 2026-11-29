// Ported from ardia apps/browser/src/components/settings/searchMatch.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings search matcher: folding, the matches of one query token in one field, the score of an entry, and
//! the ranked hits of a query.
//!
//! Changes from Ardia:
//! - Ardia indexes UTF-16 units. Here the folded text is a list of `char`s, and every [`SearchRange`] that leaves
//!   this module is a byte range of the raw text, so a caller slices the raw `&str` with it.
//! - The matcher is generic in Ardia; here it is the [`Matcher`] of the settings index, [`SettingsMatcher`].

use std::ops::Range;
use std::sync::Arc;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::settings::index::{Matcher, SettingEntry};

/// `SearchRange` (searchMatch.ts:11): a byte range of the raw text.
pub type SearchRange = Range<usize>;

/// `SearchNote` (searchMatch.ts:12): the keyword or description that matched, when the title did not.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchNote {
    pub text: String,
    pub ranges: Vec<SearchRange>,
}

/// `SearchHit` (searchMatch.ts:13-20).
#[derive(Clone, Debug)]
pub struct SearchHit {
    pub entry: Arc<SettingEntry>,
    pub score: f64,
    pub tier: u8,
    pub title: Vec<SearchRange>,
    pub section: Vec<SearchRange>,
    pub note: Option<SearchNote>,
}

/// `Folded` (searchMatch.ts:22): the folded text, the byte offset in `raw` of each folded char, and which chars
/// start a word.
#[derive(Clone, Debug)]
pub struct Folded {
    pub raw: String,
    text: Vec<char>,
    source: Vec<usize>,
    starts: Vec<bool>,
}

impl Folded {
    /// The folded text.
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }
}

const KEY_SYMBOLS: [char; 4] = ['⌘', '⌥', '⇧', '⌃'];
const APOSTROPHES: [char; 3] = ['\'', '’', '‘'];

/// `WORD_CHAR` (searchMatch.ts:25): a letter or a number.
fn word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// `isWordChar` (searchMatch.ts:29).
fn is_word_char(c: char) -> bool {
    word_char(c) || KEY_SYMBOLS.contains(&c)
}

/// `foldChar` (searchMatch.ts:31-34): NFKD without marks, lower case, when that leaves one char.
fn fold_char(c: char) -> char {
    let mut folded = c
        .nfkd()
        .filter(|m| !is_combining_mark(*m))
        .flat_map(char::to_lowercase);
    if let (Some(one), None) = (folded.next(), folded.next()) {
        return one;
    }
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// `fold` (searchMatch.ts:36-61).
pub fn fold(raw: &str) -> Folded {
    let mut text: Vec<char> = Vec::new();
    let mut source = Vec::new();
    let mut prev: Option<char> = None;
    for (at, c) in raw.char_indices() {
        let skip = APOSTROPHES.contains(&c) && prev.is_some_and(word_char);
        prev = Some(c);
        if skip {
            continue;
        }
        let f = fold_char(c);
        if is_word_char(f) {
            text.push(f);
            source.push(at);
        } else if text.last().is_some_and(|l| *l != ' ') {
            text.push(' ');
            source.push(at);
        }
    }
    if text.last() == Some(&' ') {
        text.pop();
        source.pop();
    }
    let starts = (0..text.len())
        .map(|i| {
            let prev = i.checked_sub(1).map(|p| text[p]);
            text[i] != ' '
                && (prev.is_none_or(|p| p == ' ' || KEY_SYMBOLS.contains(&p))
                    || KEY_SYMBOLS.contains(&text[i]))
        })
        .collect();
    Folded {
        raw: raw.to_owned(),
        text,
        source,
        starts,
    }
}

/// `normalize` (searchMatch.ts:63).
pub fn normalize(text: &str) -> String {
    fold(text).text()
}

/// `editDistance` (searchMatch.ts:65-84): Damerau-Levenshtein, `limit + 1` once it is over `limit`.
pub fn edit_distance(a: &[char], b: &[char], limit: usize) -> usize {
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut prev2: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(prev2[j - 2] + 1);
            }
            row.push(d);
            best = best.min(d);
        }
        if best > limit {
            return limit + 1;
        }
        prev2 = prev;
        prev = row;
    }
    prev[b.len()]
}

const WHOLE: f64 = 1.0;
const PLURAL: f64 = 0.95;
const EXACT_TITLE_BONUS: f64 = 0.5;
const ACRONYM: f64 = 0.65;
const JOINED: f64 = 0.6;
const JOINED_WHOLE: f64 = 0.9;
const TYPO: f64 = 0.45;
const MID_WORD: f64 = 0.3;
const PREFIX_FLOOR: f64 = 0.7;
const STRONG: f64 = 0.7;
const MIN_QUALITY: f64 = 0.2;
const SHORT_QUERY: usize = 4;
/// The most hits of a query (`search`'s default `limit`).
pub const LIMIT: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Word,
    Mid,
    Typo,
    Joined,
    Acronym,
}

/// `TokenMatch` (searchMatch.ts:102): ranges here index the folded chars.
#[derive(Clone, Debug)]
struct TokenMatch {
    score: f64,
    whole: bool,
    kind: Kind,
    ranges: Vec<Range<usize>>,
}

impl TokenMatch {
    fn new(score: f64, whole: bool, kind: Kind, ranges: Vec<Range<usize>>) -> Self {
        TokenMatch {
            score,
            whole,
            kind,
            ranges,
        }
    }

    /// A match of one range of chars.
    fn one(score: f64, whole: bool, kind: Kind, range: Range<usize>) -> Self {
        TokenMatch::new(score, whole, kind, vec![range])
    }
}

/// `indexOf` over chars.
fn find(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&at| hay[at..at + needle.len()] == *needle)
}

fn word_end(f: &Folded, at: usize) -> usize {
    let mut end = at + 1;
    while end < f.text.len() && f.text[end] != ' ' && !f.starts[end] {
        end += 1;
    }
    end
}

fn ends_word(f: &Folded, end: usize) -> bool {
    end >= f.text.len() || f.text[end] == ' ' || f.starts[end]
}

/// `wordStartMatch` (searchMatch.ts:112-134).
fn word_start_match(f: &Folded, token: &[char], mid_word: bool) -> Option<TokenMatch> {
    let mut best: Option<TokenMatch> = None;
    let mut from = 0;
    while let Some(at) = find(&f.text, token, from) {
        from = at + 1;
        let end = at + token.len();
        if !f.starts[at] {
            if mid_word && token.len() >= 4 && best.is_none() {
                best = Some(TokenMatch::one(MID_WORD, false, Kind::Mid, at..end));
            }
            continue;
        }
        if ends_word(f, end) {
            return Some(TokenMatch::one(WHOLE, true, Kind::Word, at..end));
        }
        let m = prefix_match(f, at, end);
        if best.as_ref().is_none_or(|b| m.score > b.score) {
            best = Some(m);
        }
    }
    if best.is_none() && token.len() > 2 {
        return plural_match(f, token);
    }
    best
}

/// The match of a token that ends inside the word starting at `at`: a plural (`s`, `es`) or a prefix.
fn prefix_match(f: &Folded, at: usize, end: usize) -> TokenMatch {
    let word = word_end(f, at);
    let rest = &f.text[end..word];
    let plural = rest == ['s'] || rest == ['e', 's'];
    let score = if plural {
        PLURAL
    } else {
        PREFIX_FLOOR + 0.2 * (end - at) as f64 / (word - at) as f64
    };
    TokenMatch::one(score, plural, Kind::Word, at..end)
}

/// A token that is a whole word plus `s` or `es` (searchMatch.ts:127-132).
fn plural_match(f: &Folded, token: &[char]) -> Option<TokenMatch> {
    (0..f.text.len()).filter(|&at| f.starts[at]).find_map(|at| {
        let end = word_end(f, at);
        let word = &f.text[at..end];
        let plural = |suffix: &[char]| {
            token.len() == word.len() + suffix.len()
                && token.starts_with(word)
                && token.ends_with(suffix)
        };
        (plural(&['s']) || plural(&['e', 's']))
            .then(|| TokenMatch::one(PLURAL, true, Kind::Word, at..end))
    })
}

/// `joinedMatch` (searchMatch.ts:136-158): a token typed without the spaces of the words it covers.
fn joined_match(f: &Folded, token: &[char]) -> Option<TokenMatch> {
    (0..f.text.len())
        .filter(|&at| f.starts[at] && Some(&f.text[at]) == token.first())
        .find_map(|at| joined_at(f, token, at))
}

/// The joined match of `token` from the word that starts at `at`.
fn joined_at(f: &Folded, token: &[char], at: usize) -> Option<TokenMatch> {
    let mut ranges = Vec::new();
    let mut rest = token;
    let mut pos = at;
    while !rest.is_empty() && pos < f.text.len() {
        let end = word_end(f, pos);
        let word = &f.text[pos..end];
        if rest.len() <= word.len() && word.starts_with(rest) {
            ranges.push(pos..pos + rest.len());
            rest = &[];
        } else if rest.starts_with(word) {
            ranges.push(pos..end);
            rest = &rest[word.len()..];
            pos = next_start(f, end);
        } else {
            break;
        }
    }
    let last = ranges.last().cloned()?;
    if !rest.is_empty() || ranges.len() < 2 {
        return None;
    }
    if ends_word(f, last.end) {
        return Some(TokenMatch::new(JOINED_WHOLE, true, Kind::Joined, ranges));
    }
    (last.len() >= 3).then(|| TokenMatch::new(JOINED, false, Kind::Joined, ranges))
}

/// The start of the next word at or after `pos`.
fn next_start(f: &Folded, mut pos: usize) -> usize {
    while pos < f.text.len() && !f.starts[pos] {
        pos += 1;
    }
    pos
}

/// `acronymMatch` (searchMatch.ts:160-170).
fn acronym_match(f: &Folded, token: &[char]) -> Option<TokenMatch> {
    if token.len() < 2 || !token.iter().all(char::is_ascii_lowercase) {
        return None;
    }
    let starts: Vec<usize> = (0..f.text.len())
        .filter(|&i| f.starts[i] && f.text[i].is_ascii_lowercase())
        .collect();
    starts.windows(token.len()).find_map(|window| {
        window
            .iter()
            .zip(token)
            .all(|(&i, c)| f.text[i] == *c)
            .then(|| {
                let ranges = window.iter().map(|&i| i..i + 1).collect();
                TokenMatch::new(ACRONYM, true, Kind::Acronym, ranges)
            })
    })
}

/// `isSubsequence` (searchMatch.ts:172-180).
fn is_subsequence(needle: &[char], hay: &[char]) -> bool {
    let mut rest = hay.iter();
    needle.iter().all(|c| rest.any(|h| h == c))
}

fn sorted(chars: &[char]) -> Vec<char> {
    let mut chars = chars.to_vec();
    chars.sort_unstable();
    chars
}

/// `typoMatch` (searchMatch.ts:182-204).
fn typo_match(f: &Folded, token: &[char]) -> Option<TokenMatch> {
    if token.len() < 3 || !token.iter().any(char::is_ascii_lowercase) {
        return None;
    }
    (0..f.text.len())
        .filter(|&at| f.starts[at] && first_kept(f, token, at))
        .find_map(|at| typo_at(f, token, at))
}

/// Whether the word at `at` starts with the token's first char, or with its first two chars swapped.
fn first_kept(f: &Folded, token: &[char], at: usize) -> bool {
    f.text[at] == token[0]
        || (token.len() > 3 && f.text[at] == token[1] && f.text.get(at + 1) == Some(&token[0]))
}

/// The typo match of `token` against the prefixes of the word at `at`.
fn typo_at(f: &Folded, token: &[char], at: usize) -> Option<TokenMatch> {
    let word = &f.text[at..word_end(f, at)];
    let n = token.len();
    let short = n <= 4;
    let lengths = if short {
        vec![n, n + 1]
    } else {
        vec![n, n - 1, n + 1, n + 2, word.len()]
    };
    lengths
        .into_iter()
        .filter(|&length| length <= word.len() && length >= 3)
        .find(|&length| typo_prefix(token, &word[..length], short))
        .map(|length| TokenMatch::one(TYPO, length == word.len(), Kind::Typo, at..at + length))
}

/// Whether `prefix` is `token` with one typo, or two for a token of 8 or more chars (searchMatch.ts:192-199).
fn typo_prefix(token: &[char], prefix: &[char], short: bool) -> bool {
    let n = token.len();
    if !short {
        let limit = if n >= 8 { 2 } else { 1 };
        return edit_distance(token, prefix, limit) <= limit;
    }
    (prefix.len() == n && edit_distance(token, prefix, 1) == 1 && sorted(token) == sorted(prefix))
        || (prefix.len() == n + 1 && is_subsequence(token, prefix))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Title,
    Keyword,
    Section,
    Pane,
    Description,
}

#[derive(Clone, Debug)]
struct Field {
    role: Role,
    folded: Folded,
    weight: f64,
}

/// `matchField` (searchMatch.ts:209-224).
fn match_field(
    field: &Field,
    token: &[char],
    typos: bool,
    short_query: bool,
) -> Option<TokenMatch> {
    let folded = &field.folded;
    if folded.text.is_empty() {
        return None;
    }
    if field.role == Role::Title {
        let mut m = word_start_match(folded, token, true);
        if m.as_ref().is_none_or(|m| m.kind == Kind::Mid) {
            m = joined_match(folded, token)
                .or_else(|| acronym_match(folded, token))
                .or(m);
        }
        if m.is_none() && typos {
            m = typo_match(folded, token);
        }
        return m;
    }
    let m = word_start_match(folded, token, false).filter(|m| m.kind == Kind::Word)?;
    if field.role == Role::Keyword && short_query && !m.whole {
        return None;
    }
    if field.role == Role::Description && !m.whole && (short_query || token.len() < SHORT_QUERY) {
        return None;
    }
    if token.len() == 1 && field.role != Role::Keyword {
        return None;
    }
    Some(m)
}

/// `Prepared` (searchMatch.ts:226): an entry with its folded fields, title first.
pub struct Prepared {
    pub entry: Arc<SettingEntry>,
    fields: Vec<Field>,
    title_length: usize,
    keyword_phrases: Vec<String>,
}

/// The matcher of the settings index: `prepare` (searchMatch.ts:228-241) for one entry.
pub struct SettingsMatcher;

impl Matcher for SettingsMatcher {
    type Prepared = Prepared;

    fn prepare(entry: &Arc<SettingEntry>) -> Prepared {
        let section_shown = entry.section != entry.title && entry.section != entry.pane_title;
        let field = |role, raw: &str, weight| Field {
            role,
            folded: fold(raw),
            weight,
        };
        let mut fields = vec![field(Role::Title, &entry.title, 1.0)];
        fields.extend(entry.keywords.iter().map(|k| field(Role::Keyword, k, 0.6)));
        fields.push(field(
            Role::Section,
            if section_shown { entry.section } else { "" },
            0.55,
        ));
        fields.push(field(Role::Pane, entry.pane_title, 0.5));
        fields.push(field(
            Role::Description,
            entry.description.as_deref().unwrap_or(""),
            0.4,
        ));
        Prepared {
            entry: Arc::clone(entry),
            fields,
            title_length: entry.title.chars().count(),
            keyword_phrases: entry.keywords.iter().map(|k| normalize(k)).collect(),
        }
    }
}

const FILLER: [&str; 10] = [
    "a", "an", "and", "for", "in", "of", "on", "the", "to", "with",
];

fn filler(token: &str) -> bool {
    FILLER.contains(&token)
}

/// `Scored` (searchMatch.ts:245).
struct Scored {
    hit: SearchHit,
    whole: bool,
    strong: bool,
    order: usize,
    title_length: usize,
    via_pane: bool,
}

/// `toSource` (searchMatch.ts:247-248): folded char ranges as merged byte ranges of the raw text.
fn to_source(f: &Folded, ranges: &[Range<usize>]) -> Vec<SearchRange> {
    let byte_end = |at: usize| {
        let start = f.source[at];
        start + f.raw[start..].chars().next().map_or(0, char::len_utf8)
    };
    merge_ranges(
        ranges
            .iter()
            .map(|r| f.source[r.start]..byte_end(r.end - 1))
            .collect(),
    )
}

/// `mergeRanges` (searchMatch.ts:250-258).
fn merge_ranges(mut ranges: Vec<SearchRange>) -> Vec<SearchRange> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<SearchRange> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// The best field of one token, and whether the token names the entry strongly or whole (searchMatch.ts:276-296).
struct TokenBest {
    value: f64,
    index: usize,
    m: TokenMatch,
    strong: bool,
    whole: bool,
}

fn best_field(p: &Prepared, token: &[char], typos: bool, short_query: bool) -> Option<TokenBest> {
    let mut best: Option<TokenBest> = None;
    let (mut strong, mut whole) = (false, false);
    for (index, field) in p.fields.iter().enumerate() {
        let Some(m) = match_field(field, token, typos, short_query) else {
            continue;
        };
        let weight = if field.role == Role::Keyword && short_query {
            0.8
        } else {
            field.weight
        };
        let value = m.score * weight;
        strong |= names_strongly(field.role, &m);
        whole |=
            matches!(field.role, Role::Title | Role::Keyword) && m.whole && m.kind != Kind::Typo;
        if best.as_ref().is_none_or(|b| value > b.value) {
            best = Some(TokenBest {
                value,
                index,
                m,
                strong: false,
                whole: false,
            });
        }
    }
    best.map(|b| TokenBest { strong, whole, ..b })
}

fn names_strongly(role: Role, m: &TokenMatch) -> bool {
    let named = matches!(role, Role::Title | Role::Keyword) || (role == Role::Pane && m.whole);
    named
        && m.kind != Kind::Typo
        && (m.score >= STRONG || matches!(m.kind, Kind::Joined | Kind::Acronym))
}

/// The sums and ranges of the tokens of one entry so far.
#[derive(Default)]
struct Tally {
    total: f64,
    counted: usize,
    whole: bool,
    strong: bool,
    any_word_start: bool,
    via_pane: bool,
    title_ranges: Vec<Range<usize>>,
    section_ranges: Vec<Range<usize>>,
    notes: Vec<(usize, Vec<Range<usize>>)>,
}

impl Tally {
    /// Count the best field of a token; an `optional` filler token adds to the score only.
    fn add(&mut self, p: &Prepared, b: TokenBest, optional: bool) {
        if matches!(b.m.kind, Kind::Word | Kind::Joined | Kind::Acronym) {
            self.any_word_start = true;
        }
        self.total += b.value;
        self.counted += 1;
        if optional {
            return;
        }
        self.strong &= b.strong;
        self.whole &= b.whole;
        match p.fields[b.index].role {
            Role::Pane => self.via_pane = true,
            Role::Title => self.title_ranges.extend(b.m.ranges),
            Role::Section => self.section_ranges.extend(b.m.ranges),
            Role::Keyword | Role::Description => {
                match self.notes.iter_mut().find(|(i, _)| *i == b.index) {
                    Some((_, ranges)) => ranges.extend(b.m.ranges),
                    None => self.notes.push((b.index, b.m.ranges)),
                }
            }
        }
    }
}

/// The bonus of an exact title, of the phrase inside the title, or of an exact keyword (searchMatch.ts:309-316).
fn title_bonus(p: &Prepared, tokens: &[String], phrase: &str) -> f64 {
    let title = p.fields[0].folded.text();
    if title == phrase {
        EXACT_TITLE_BONUS
    } else if tokens.len() > 1 && format!(" {title} ").contains(&format!(" {phrase} ")) {
        0.25
    } else if p.keyword_phrases.iter().any(|k| k == phrase) {
        0.2
    } else {
        0.0
    }
}

/// The note of a hit whose title did not match: a keyword note before a description note; the sort is stable.
fn first_note(
    p: &Prepared,
    notes: &mut [(usize, Vec<Range<usize>>)],
    title_ranges: &[Range<usize>],
) -> Option<SearchNote> {
    if !title_ranges.is_empty() {
        return None;
    }
    notes.sort_by_key(|(index, _)| u8::from(p.fields[*index].role != Role::Keyword));
    let (index, ranges) = notes.first()?;
    let folded = &p.fields[*index].folded;
    Some(SearchNote {
        text: folded.raw.clone(),
        ranges: to_source(folded, ranges),
    })
}

/// `scoreEntry` (searchMatch.ts:260-331).
fn score_entry(
    p: &Prepared,
    tokens: &[String],
    phrase: &str,
    typos: bool,
    order: usize,
) -> Option<Scored> {
    let meaningful: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|t| !filler(t))
        .collect();
    let filler_optional = !meaningful.is_empty();
    let joined = meaningful.join(" ");
    let short_query = if joined.is_empty() { phrase } else { &joined }
        .chars()
        .count()
        < SHORT_QUERY;
    let mut tally = Tally {
        whole: true,
        strong: true,
        ..Tally::default()
    };
    for token in tokens {
        let optional = filler_optional && filler(token);
        let chars: Vec<char> = token.chars().collect();
        match best_field(p, &chars, typos, short_query) {
            Some(best) => tally.add(p, best, optional),
            None if optional => {}
            None => return None,
        }
    }
    if tally.counted == 0 {
        return None;
    }
    let score = tally.total / tally.counted as f64 + title_bonus(p, tokens, phrase);
    if score < MIN_QUALITY {
        return None;
    }
    let tier = if score >= WHOLE + EXACT_TITLE_BONUS {
        3
    } else if tally.strong {
        2
    } else {
        u8::from(tally.any_word_start)
    };
    let note = first_note(p, &mut tally.notes, &tally.title_ranges);
    let section = p
        .fields
        .iter()
        .find(|f| f.role == Role::Section)
        .expect("every entry has a section field");
    Some(Scored {
        hit: SearchHit {
            entry: Arc::clone(&p.entry),
            score,
            tier,
            title: to_source(&p.fields[0].folded, &tally.title_ranges),
            section: to_source(&section.folded, &tally.section_ranges),
            note,
        },
        whole: tally.whole,
        strong: tally.strong,
        order,
        title_length: p.title_length,
        via_pane: tally.via_pane,
    })
}

const QUOTES: [char; 3] = ['"', '“', '”'];

/// `search` (searchMatch.ts:336-357): the best `limit` hits of `query`, one unnamed hit per pane and section.
pub fn search(index: &[Arc<Prepared>], query: &str, limit: usize) -> Vec<SearchHit> {
    let unquoted = query
        .trim()
        .trim_start_matches(QUOTES)
        .trim_end_matches(QUOTES);
    let phrase = normalize(unquoted);
    let tokens: Vec<String> = phrase
        .split(' ')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let rank = |typos: bool| -> Vec<Scored> {
        index
            .iter()
            .enumerate()
            .filter_map(|(order, p)| score_entry(p, &tokens, &phrase, typos, order))
            .collect()
    };
    let mut hits = rank(false);
    if !hits.iter().any(|h| h.strong) {
        hits = rank(true);
    }
    hits.sort_by(|a, b| {
        b.hit
            .tier
            .cmp(&a.hit.tier)
            .then(b.whole.cmp(&a.whole))
            .then(b.hit.score.total_cmp(&a.hit.score))
            .then(a.title_length.cmp(&b.title_length))
            .then(a.order.cmp(&b.order))
    });
    let top_tier = hits.first().map_or(0, |h| h.hit.tier);
    let shown: Vec<Scored> = hits
        .into_iter()
        .filter(|h| top_tier < 2 || h.hit.tier > 0)
        .collect();
    let place_of = |h: &Scored| (h.hit.entry.pane, h.hit.entry.section);
    let named = |h: &Scored| !h.hit.title.is_empty() || h.via_pane;
    let mut landed: Vec<_> = shown.iter().filter(|h| named(h)).map(place_of).collect();
    shown
        .into_iter()
        .filter(|h| {
            if named(h) {
                return true;
            }
            let place = place_of(h);
            if landed.contains(&place) {
                return false;
            }
            landed.push(place);
            true
        })
        .take(limit)
        .map(|h| h.hit)
        .collect()
}

/// `SearchTextPart` (searchMatch.ts:359).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTextPart<'a> {
    pub text: &'a str,
    pub highlighted: bool,
}

/// `splitByRanges` (searchMatch.ts:361-371).
pub fn split_by_ranges<'a>(text: &'a str, ranges: &[SearchRange]) -> Vec<SearchTextPart<'a>> {
    let mut parts = Vec::new();
    let mut cursor = 0;
    for r in ranges {
        if r.start > cursor {
            parts.push(SearchTextPart {
                text: &text[cursor..r.start],
                highlighted: false,
            });
        }
        parts.push(SearchTextPart {
            text: &text[r.clone()],
            highlighted: true,
        });
        cursor = r.end;
    }
    if cursor < text.len() || parts.is_empty() {
        parts.push(SearchTextPart {
            text: &text[cursor..],
            highlighted: false,
        });
    }
    parts
}

/// The room of [`snippet_around`], in chars.
pub const SNIPPET_ROOM: usize = 48;

/// `snippetAround` (searchMatch.ts:373-380): a long text cut to start a few words before its first range, after
/// an ellipsis, with the ranges moved to match.
pub fn snippet_around(
    text: &str,
    ranges: &[SearchRange],
    room: usize,
) -> (String, Vec<SearchRange>) {
    let chars = |bytes: usize| text[..bytes].chars().count();
    let Some(first) = ranges.first() else {
        return (text.to_owned(), Vec::new());
    };
    if text.chars().count() <= room || chars(first.end) + 8 <= room {
        return (text.to_owned(), ranges.to_vec());
    }
    // 16 chars before the first range, then back to the start of that word.
    let mut start = text[..first.start]
        .char_indices()
        .rev()
        .nth(15)
        .map_or(0, |(at, _)| at);
    while start > 0 && !text[..start].ends_with(' ') {
        start = text[..start]
            .char_indices()
            .next_back()
            .map_or(0, |(at, _)| at);
    }
    let ellipsis = '…'.len_utf8();
    let moved = ranges
        .iter()
        .filter(|r| r.start >= start)
        .map(|r| r.start - start + ellipsis..r.end - start + ellipsis)
        .collect();
    (format!("…{}", &text[start..]), moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::index::SettingsIndex;

    static INDEX: SettingsIndex<SettingsMatcher> = SettingsIndex::new();

    #[test]
    fn fold_drops_marks_case_and_word_apostrophes() {
        assert_eq!(normalize("Café  Déjà-vu"), "cafe deja vu");
        assert_eq!(normalize("Don’t ⌘K"), "dont ⌘k");
        let f = fold("é x");
        // The source of the second word is its byte offset in the raw text.
        assert_eq!(f.source, [0, 2, 3]);
    }

    #[test]
    fn edit_distance_counts_a_transposition_once() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(edit_distance(&c("tbas"), &c("tabs"), 1), 1);
        assert_eq!(edit_distance(&c("abc"), &c("xyzw"), 1), 2);
    }

    #[test]
    fn an_exact_title_ranks_first_with_its_range() {
        let entry = &crate::settings::index::SETTINGS[0];
        let hits = search(INDEX.get(), &entry.title, LIMIT);
        assert_eq!(hits[0].entry.id, entry.id);
        assert_eq!(hits[0].tier, 3);
        assert_eq!(hits[0].title.first().map(|r| r.start), Some(0));
        assert_eq!(hits[0].title.last().map(|r| r.end), Some(entry.title.len()));
    }

    #[test]
    fn empty_and_unknown_queries_find_nothing() {
        assert!(search(INDEX.get(), "", LIMIT).is_empty());
        assert!(search(INDEX.get(), " \"\" ", LIMIT).is_empty());
        assert!(search(INDEX.get(), "zzzzqqqq", LIMIT).is_empty());
        assert!(search(INDEX.get(), "tab", LIMIT).len() <= LIMIT);
    }

    #[test]
    fn ranges_split_and_snippets_cut() {
        let tabs = 5..9;
        let parts = split_by_ranges("Show tabs", &[tabs]);
        assert_eq!(
            parts,
            [
                SearchTextPart {
                    text: "Show ",
                    highlighted: false
                },
                SearchTextPart {
                    text: "tabs",
                    highlighted: true
                }
            ]
        );
        assert_eq!(
            split_by_ranges("", &[]),
            [SearchTextPart {
                text: "",
                highlighted: false
            }]
        );
        let long = "one two three four five six seven eight nine ten eleven twelve";
        let at = long.find("twelve").unwrap();
        let twelve = at..at + 6;
        let (cut, ranges) = snippet_around(long, &[twelve], SNIPPET_ROOM);
        assert!(cut.starts_with('…'));
        assert_eq!(&cut[ranges[0].clone()], "twelve");
        let first = 0..1;
        assert_eq!(snippet_around("short", &[first], SNIPPET_ROOM).0, "short");
    }
}
