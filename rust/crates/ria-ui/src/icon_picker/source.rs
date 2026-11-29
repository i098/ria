// Ria original, no Ardia source.

//! What the icon picker reads from stores that Ria does not have yet.
//!
//! - [`IconSource`] stands in for `useIconPickerCurrent` (state/sidebar/hooks), `rowIcons` (state/pins),
//!   `groupIcons` (state/groups), the tab icons (state/tabs), the symbol list of `components/sidebar/IconPicker.tsx`,
//!   `lib/emojiData.ts`, `setIcon` (state/sidebar/actions), the actions of each caller, and the pressed row or
//!   badge that the picker opens from.
//! - [`PlaceholderIcons`] keeps the chosen icon in memory, so Reset Icon and a choice show at the next open.

use std::cell::RefCell;

use super::search::EmojiSection;

/// `PickerSymbol` (`IconPickerPanel.tsx:10`): a symbol name, and its title when it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerSymbol {
    pub name: String,
    pub title: Option<String>,
}

/// `PickerAction` (`IconPickerPanel.tsx:11`): a chip of the action row. A press chooses `icon`; `None` resets the
/// icon. Ardia passes a callback; here the action is its value, which the source receives through
/// [`IconSource::choose`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerAction {
    pub title: String,
    pub icon: Option<&'static str>,
    pub primary: bool,
    pub choose: Option<String>,
}

/// The frame of the row or badge that the picker opens from, in window points (`Anchor`, `IconPickerPanel.tsx:114`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The data and the choice of the icon picker. A store replaces [`PlaceholderIcons`] with its own implementation.
pub trait IconSource {
    /// The icon of the tab, folder, group or profile `target`, or `None` when it has none.
    fn current(&self, target: &str) -> Option<String>;
    /// The symbols of the Symbols tab.
    fn symbols(&self) -> Vec<PickerSymbol>;
    /// The emoji of the Emoji tab, in sections.
    fn emoji(&self) -> Vec<EmojiSection>;
    /// `setIcon`: set the icon of `target`; `None` resets it.
    fn choose(&mut self, target: &str, icon: Option<String>);
    /// The chips under the grid.
    fn actions(&self, target: &str) -> Vec<PickerAction>;
    /// Where the picker of `target` opens from; `None` opens it at the top centre of the window.
    fn anchor(&self, target: &str) -> Option<AnchorRect>;
}

/// The target of the placeholder picker: the first demo tab.
pub const PLACEHOLDER_TARGET: &str = "tab-1";

/// The names of the sidebar symbol list (`components/sidebar/IconPicker.tsx:13-20`, 78 names).
const SYMBOLS: [&str; 78] = [
    "star",
    "heart",
    "bookmark",
    "flag",
    "pin",
    "bolt",
    "flame",
    "leaf",
    "globe",
    "house",
    "briefcase",
    "cart",
    "bag",
    "creditcard",
    "dollarsign.circle",
    "chart.bar",
    "chart.line.uptrend.xyaxis",
    "calendar",
    "clock",
    "alarm",
    "envelope",
    "bubble.left",
    "phone",
    "video",
    "music.note",
    "headphones",
    "gamecontroller",
    "paintbrush",
    "camera",
    "film",
    "tv",
    "airplane",
    "map",
    "car",
    "fork.knife",
    "cup.and.saucer",
    "figure.run",
    "sportscourt",
    "pawprint",
    "tree",
    "sun.max",
    "moon",
    "cloud",
    "snowflake",
    "sparkles",
    "gift",
    "trophy",
    "target",
    "brain",
    "eye",
    "laptopcomputer",
    "desktopcomputer",
    "keyboard",
    "hammer",
    "wrench.and.screwdriver",
    "gearshape",
    "testtube.2",
    "ant",
    "lock",
    "key",
    "puzzlepiece",
    "shippingbox",
    "folder",
    "archivebox",
    "newspaper",
    "link",
    "magnifyingglass",
    "safari",
    "tag",
    "lightbulb",
    "questionmark.circle",
    "exclamationmark.triangle",
    "book",
    "graduationcap",
    "doc.text",
    "list.bullet",
    "checkmark.circle",
    "person.2",
];

/// Three sections of 20 emoji, the first lines of three groups of `lib/emojiData.ts`.
const EMOJI: [(&str, &str); 3] = [
    (
        "Smileys",
        "😀\tgrinning face\tcheerful cheery grin happy laugh nice smile smiling teeth
😃\tgrinning face with big eyes\tawesome grin happy mouth open smile smiling teeth yay
😄\tgrinning face with smiling eyes\teye grin happy laugh lol mouth open smile
😁\tbeaming face with smiling eyes\teye grin grinning happy nice smile teeth
😆\tgrinning squinting face\tclosed eyes haha hahaha happy laugh lol mouth open rofl smile smiling
😅\tgrinning face with sweat\tcold dejected excited mouth nervous open smile smiling stress stressed
🤣\trolling on the floor laughing\tcrying face funny haha happy hehe hilarious joy laugh lmao lol rofl roflmao tear
😂\tface with tears of joy\tcrying feels funny haha happy hehe hilarious laugh lmao lol rofl roflmao tear
🙂\tslightly smiling face\thappy smile
🙃\tupside-down face\thehe smile
🫠\tmelting face\tdisappear dissolve embarrassed haha heat hot liquid lol melt sarcasm sarcastic
😉\twinking face\tflirt heartbreaker sexy slide tease wink winks
😊\tsmiling face with smiling eyes\tblush eye glad satisfied smile
😇\tsmiling face with halo\tangel angelic angels blessed fairy fairytale fantasy happy innocent peaceful smile spirit tale
🥰\tsmiling face with hearts\t3 adore crush heart ily love romance smile you
😍\tsmiling face with heart-eyes\t143 bae eye feels hearts ily kisses love romance romantic smile xoxo
🤩\tstar-struck\texcited eyes face grinning smile star starry-eyed wow
😘\tface blowing a kiss\tadorbs bae flirt heart ily love lover miss muah romantic smooch xoxo you
😗\tkissing face\t143 date dating flirt ily kiss love smooch smooches xoxo you
☺️\tsmiling face\thappy outlined relaxed smile",
    ),
    (
        "Animals & Nature",
        "🐒\tmonkey\tanimal banana
🦍\tgorilla\tanimal
🦧\torangutan\tanimal ape monkey
🐶\tdog face\tadorbs animal pet puppies puppy
🐕\tdog\tanimal animals dogs pet
🦮\tguide dog\taccessibility animal blind
🐕‍🦺\tservice dog\taccessibility animal assistance
🐩\tpoodle\tanimal dog fluffy
🐺\twolf\tanimal face
🦊\tfox\tanimal face
🦝\traccoon\tanimal curious sly
🐱\tcat face\tanimal kitten kitty pet
🐈\tcat\tanimal animals cats kitten pet
🐈‍⬛\tblack cat\tanimal feline halloween meow unlucky
🦁\tlion\talpha animal face leo mane order rawr roar safari strong zodiac
🐯\ttiger face\tanimal big cat predator
🐅\ttiger\tanimal big cat predator zoo
🐆\tleopard\tanimal big cat predator zoo
🐴\thorse face\tanimal dressage equine farm horses
🫎\tmoose\talces animal antlers elk mammal",
    ),
    (
        "Food & Drink",
        "🍈\tmelon\tcantaloupe fruit
🍉\twatermelon\tfruit
🍊\ttangerine\tc citrus fruit nectarine orange vitamin
🍋\tlemon\tcitrus fruit sour
🍌\tbanana\tfruit potassium
🍍\tpineapple\tcolada fruit pina tropical
🥭\tmango\tfood fruit tropical
🍎\tred apple\tdiet food fruit health ripe
🍏\tgreen apple\tfruit
🍐\tpear\tfruit
🍑\tpeach\tfruit
🍒\tcherries\tberries cherry fruit red
🍓\tstrawberry\tberry fruit
🫐\tblueberries\tberries berry bilberry blue blueberry food fruit
🥝\tkiwi fruit\tfood
🍅\ttomato\tfood fruit vegetable
🫒\tolive\tfood
🥥\tcoconut\tcolada palm piña
🥑\tavocado\tfood fruit
🍆\teggplant\taubergine vegetable",
    ),
];

/// The icons in memory: the demo tab starts with the fox, and a choice replaces it.
pub struct PlaceholderIcons {
    icon: Option<String>,
}

impl Default for PlaceholderIcons {
    fn default() -> Self {
        PlaceholderIcons {
            icon: Some("🦊".into()),
        }
    }
}

impl IconSource for PlaceholderIcons {
    fn current(&self, _target: &str) -> Option<String> {
        self.icon.clone()
    }

    fn symbols(&self) -> Vec<PickerSymbol> {
        SYMBOLS
            .iter()
            .map(|name| PickerSymbol {
                name: (*name).into(),
                title: None,
            })
            .collect()
    }

    fn emoji(&self) -> Vec<EmojiSection> {
        EMOJI
            .iter()
            .map(|(title, list)| EmojiSection::parse(title, list))
            .collect()
    }

    fn choose(&mut self, _target: &str, icon: Option<String>) {
        self.icon = icon;
    }

    fn actions(&self, _target: &str) -> Vec<PickerAction> {
        vec![PickerAction {
            title: "Reset Icon".into(),
            icon: None,
            primary: false,
            choose: None,
        }]
    }

    fn anchor(&self, _target: &str) -> Option<AnchorRect> {
        None
    }
}

thread_local! {
    static SOURCE: RefCell<Box<dyn IconSource>> = RefCell::new(Box::new(PlaceholderIcons::default()));
}

/// Run `f` on the source of this thread.
pub fn with_source<T>(f: impl FnOnce(&mut dyn IconSource) -> T) -> T {
    SOURCE.with(|source| f(source.borrow_mut().as_mut()))
}

/// Put a store in place of the placeholder.
pub fn set_source(source: Box<dyn IconSource>) {
    SOURCE.with(|slot| *slot.borrow_mut() = source);
}
