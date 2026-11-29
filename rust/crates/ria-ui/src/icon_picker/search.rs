// Ported from ardia apps/browser/src/lib/emoji.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The emoji sections, the search terms and their matching (`lib/emoji.ts`), and the `symbol:` prefix of a
//! custom icon (`lib/customIcon.ts`).
//!
//! Changes from Ardia:
//! - The sections come from the [`super::source::IconSource`] of the picker, not from `lib/emojiData.ts`; the
//!   parse of one tab-separated list is [`EmojiSection::parse`].
//! - [`fold`] removes the accents of Latin-1 and the combining marks; Ardia decomposes every character (NFD).

/// `EmojiEntry`: an emoji, its name, and the folded words of its name and of its keywords.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiEntry {
    pub emoji: String,
    pub name: String,
    pub name_words: String,
    pub words: String,
}

impl EmojiEntry {
    pub fn new(emoji: &str, name: &str, keywords: &str) -> EmojiEntry {
        EmojiEntry {
            emoji: emoji.into(),
            name: name.into(),
            name_words: words_of(name),
            words: format!(" {}", fold(keywords)),
        }
    }
}

/// `EmojiSection`: a titled group of emoji.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiSection {
    pub title: String,
    pub emoji: Vec<EmojiEntry>,
}

impl EmojiSection {
    /// `emojiSections` for one group (`emoji.ts:15-24`): one line per emoji, `emoji<TAB>name<TAB>keywords`.
    pub fn parse(title: &str, list: &str) -> EmojiSection {
        EmojiSection {
            title: title.into(),
            emoji: list
                .lines()
                .map(|line| {
                    let mut parts = line.split('\t');
                    let mut next = || parts.next().unwrap_or("");
                    let (emoji, name, words) = (next(), next(), next());
                    EmojiEntry::new(emoji, name, words)
                })
                .collect(),
        }
    }
}

/// The base letters of U+00C0 to U+00FF, lower case: a letter that NFD does not decompose keeps itself.
const LATIN_1: &str = "aaaaaaæceeeeiiiiðnooooo×øuuuuyþßaaaaaaæceeeeiiiiðnooooo÷øuuuuyþy";

/// `fold` (`emoji.ts:8`): no accents, lower case.
// shortcut: folds Latin-1 and the combining marks only, not every NFD decomposition; add `unicode-normalization` when a source has other accented names.
pub fn fold(text: &str) -> String {
    text.chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c as u32 {
            0xC0..=0xFF => LATIN_1.chars().nth(c as usize - 0xC0).unwrap_or(c),
            _ => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// `wordsOf` (`emoji.ts:10`): the folded text with `.`, `,` and `:` as spaces, after one leading space.
fn words_of(text: &str) -> String {
    format!(" {}", fold(text).replace(['.', ',', ':'], " "))
}

/// `searchTerms` (`emoji.ts:27-31`): the folded query, split on white space, `.`, `,` and `:`.
pub fn search_terms(query: &str) -> Vec<String> {
    fold(query)
        .split(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ':'))
        .filter(|term| !term.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `hasTerms` (`emoji.ts:33`): every term starts a word of `words`.
fn has_terms(words: &str, terms: &[String]) -> bool {
    terms.iter().all(|term| words.contains(&format!(" {term}")))
}

/// `matchesTerms` (`emoji.ts:35`).
pub fn matches_terms(text: &str, terms: &[String]) -> bool {
    has_terms(&words_of(text), terms)
}

/// `searchEmoji` (`emoji.ts:37-48`): every term a whole word of the name first, then a word start of the name,
/// then a word start of the name or of a keyword.
pub fn search_emoji<'a>(sections: &'a [EmojiSection], terms: &[String]) -> Vec<&'a EmojiEntry> {
    let (mut by_word, mut by_name, mut by_keyword) = (Vec::new(), Vec::new(), Vec::new());
    for entry in sections.iter().flat_map(|section| &section.emoji) {
        let name = format!("{} ", entry.name_words);
        if terms.iter().all(|term| name.contains(&format!(" {term} "))) {
            by_word.push(entry);
        } else if has_terms(&entry.name_words, terms) {
            by_name.push(entry);
        } else if has_terms(&(entry.name_words.clone() + &entry.words), terms) {
            by_keyword.push(entry);
        }
    }
    by_word.extend(by_name);
    by_word.extend(by_keyword);
    by_word
}

/// `sameIcon` (`emoji.ts:52`): the same icon once the variation selector U+FE0F is removed.
pub fn same_icon(a: Option<&str>, b: Option<&str>) -> bool {
    let bare = |icon: &str| icon.replace('\u{fe0f}', "");
    match (a, b) {
        (Some(a), Some(b)) => a == b || bare(a) == bare(b),
        (a, b) => a == b,
    }
}

/// `SYMBOL_PREFIX` (`customIcon.ts:1`).
const SYMBOL_PREFIX: &str = "symbol:";

/// `symbolIcon` (`customIcon.ts:3`): the icon value of a symbol.
pub fn symbol_icon(name: &str) -> String {
    format!("{SYMBOL_PREFIX}{name}")
}

/// `iconSymbol` (`customIcon.ts:5`): the symbol name of a `symbol:` icon, `None` for an emoji.
pub fn icon_symbol(icon: Option<&str>) -> Option<&str> {
    icon?.strip_prefix(SYMBOL_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections() -> Vec<EmojiSection> {
        vec![EmojiSection::parse(
            "Food",
            "🍕\tpizza\tcheese slice\n🥧\tpie\tpastry pizza\n🍰\tshortcake\tcake dessert pie\n☕\thot beverage\tcafé coffee",
        )]
    }

    fn found(query: &str) -> Vec<String> {
        let sections = sections();
        search_emoji(&sections, &search_terms(query))
            .into_iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    #[test]
    fn terms_fold_case_and_accents_and_split_on_punctuation() {
        assert_eq!(
            search_terms("  Café, CRÈME.brûlée:x "),
            ["cafe", "creme", "brulee", "x"]
        );
        assert!(search_terms(" .,: ").is_empty());
        assert!(matches_terms("arrow.up.circle", &search_terms("up circ")));
        assert!(!matches_terms("arrow.up.circle", &search_terms("rrow")));
    }

    #[test]
    fn search_ranks_word_then_name_then_keyword() {
        // "pie": a whole name word, then a word start in a keyword ("shortcake" has "pie" as a keyword).
        assert_eq!(found("pie"), ["pie", "shortcake"]);
        // "pi": a name word start (pizza, pie), then the keyword match.
        assert_eq!(found("pi"), ["pizza", "pie", "shortcake"]);
        assert_eq!(found("cafe"), ["hot beverage"]);
        assert!(found("zzz").is_empty());
    }

    #[test]
    fn icons_compare_without_the_variation_selector() {
        assert!(same_icon(Some("❤\u{fe0f}"), Some("❤")));
        assert!(same_icon(None, None));
        assert!(!same_icon(Some("❤"), None));
        assert_eq!(icon_symbol(Some(&symbol_icon("star"))), Some("star"));
        assert_eq!(icon_symbol(Some("⭐")), None);
        assert_eq!(icon_symbol(None), None);
    }
}
