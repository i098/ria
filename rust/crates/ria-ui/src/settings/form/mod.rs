// Ria original, no Ardia source.

//! The shared Settings form components (issue #240): the parts of `components/settings` that every pane is built
//! from, and the gallery of the route `settings-form-gallery`, which shows each of them in the dark and the light
//! theme. Ardia has no such screen; its panes compose these parts.

pub mod anchors;
pub mod bits;
pub mod colors;
#[allow(clippy::module_inception)]
pub mod form;
pub mod picture;
pub mod placeholder;
pub mod previews;
pub mod selectable;
pub mod tokens;

pub use anchors::{anchor_view, begin_frame, place_anchor, register_anchor};
pub use bits::{
    ChecklistItem, anonymous_avatar, avatar_colors, checklist, pane_sub_page, profile_sub_page,
    use_selected_profile,
};
pub use colors::{settings_ink, use_settings_colors};
pub use form::{
    Anchor, AnchorShape, Row, SectionHeader, anchor_radius, bool_setting, form_field, group,
    hidden_section, hovered, pane_intro, profile_picker, setting_toggle, settings_pane,
    track_hover, use_hidden_setting, use_settings_profile, use_unshown_settings,
    with_settings_pane,
};
pub use picture::{PictureChoice, PictureSize};
pub use previews::{
    FieldPlace, MiniLayout, MiniWindow, MiniWindowLook, address_bar_preview, command_bar_preview,
    ctrl_tab_preview, scroll_toolbar_preview,
};
pub use selectable::SelectableCard;

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::commands::CtrlTabPreset;
use ria_state::settings::{SettingsAddressBar, SettingsCommandBarPlacement};
use rune::{Cx, El, ScrollSpec, col, el, row};

use crate::host::Host;
use crate::settings::index::{PaneTint, SettingId, SettingsPane};
use crate::ui::controls::{Checkbox, ClickModifiers, PickOption, PopUp, Push, PushKind};
use crate::ui::primitives::{Swatch, Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{
    RadiusName, Theme, TypeSize, WeightName, radius, theme_for, use_theme, with_theme_override,
};
use placeholder::{flash_setting, placeholder_avatar, placeholder_unshown};
use tokens::{
    MiniWindowSize, pane_tile, pane_tint, pane_tint_ink, settings_colors, settings_layout,
};

/// What the gallery's choices hold between frames.
struct Picks {
    profile: &'static str,
    card: usize,
    picture: usize,
    icon: usize,
    preset: CtrlTabPreset,
    checks: [bool; 2],
}

thread_local! {
    static PICKS: RefCell<Picks> = const {
        RefCell::new(Picks {
            profile: "p-1",
            card: 0,
            picture: 0,
            icon: 1,
            preset: CtrlTabPreset::Step,
            checks: [true, false],
        })
    };
}

fn picks<R>(read: impl FnOnce(&Picks) -> R) -> R {
    PICKS.with(|p| read(&p.borrow()))
}

fn pick<S: 'static>(change: impl Fn(&mut Picks) + 'static) -> impl Fn(&mut S) + 'static {
    move |_: &mut S| PICKS.with(|p| change(&mut p.borrow_mut()))
}

/// The screen of the route `settings-form-gallery`: the sheet of the system theme over the sheet of the other.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let dark = cx.system_dark();
    begin_frame();
    col()
        .key("settings-form-gallery")
        .w_full()
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .padding(space::XXL)
                .gap(space::XXL)
                .child(sheet::<S>(dark))
                .child(sheet::<S>(!dark)),
        )
}

/// Every part in one theme, at the width of a Settings pane.
fn sheet<S: 'static>(dark: bool) -> El {
    let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
    with_theme_override(theme.clone(), || {
        with_settings_pane(SettingsPane::Tabs, || {
            let suffix = if dark { "dark" } else { "light" };
            col()
                .w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                .padding(space::XXL)
                .pb(settings_layout::PANE_BOTTOM)
                .radius(radius(RadiusName::Sheet))
                .fill(use_settings_colors().window_fill)
                .child(
                    Text::new(if dark { "Dark" } else { "Light" })
                        .size(TypeSize::Title)
                        .weight(WeightName::Semibold)
                        .build(),
                )
                .child(pane_intro(
                    "Every part of the Settings form. Hover the rows and cards, press the toggles, checks and choices, and flash a row as Settings search does.",
                ))
                .children(rows::<S>(&theme, suffix))
                .children(cards::<S>(suffix))
                .children(previews_section::<S>())
                .children(bits_section::<S>(&theme))
                .children(tokens_section::<S>())
        })
    })
}

/// A section header and its group, or nothing when either is hidden.
fn section(header: Option<El>, body: Option<El>) -> Vec<El> {
    header.into_iter().chain(body).collect()
}

fn rows<S: 'static>(theme: &Rc<Theme>, suffix: &'static str) -> Vec<El> {
    let profile = picks(|p| p.profile);
    let profile_id = if suffix == "dark" {
        "form-gallery-profile-dark"
    } else {
        "form-gallery-profile-light"
    };
    let flash = Push::new("Flash a row")
        .kind(PushKind::Default)
        .build(theme, |_: &mut S| {
            flash_setting(SettingId::TabsAutoHideTabs)
        });
    let hidden = placeholder_unshown().into_iter().next();
    let mut out = section(
        SectionHeader::new()
            .anchor(SettingId::TabsAutoHideTabs)
            .description("Rows in a group under a header with an action.")
            .action(flash)
            .build::<S>(),
        group(
            None,
            [
                setting_toggle::<S>(SettingId::TabsAutoHideTabs, None),
                setting_toggle::<S>(
                    SettingId::AppearanceCompactToolbar,
                    Some("A description given by the pane.".into()),
                ),
                profile_picker::<S>(profile_id, profile, |_, id| {
                    PICKS.with(|p| p.borrow_mut().profile = id);
                })
                .and_then(|picker| Row::<S>::new().title("Profile").child(picker).build()),
                Row::<S>::new()
                    .title("A pressable row")
                    .description("Hover for the fill; press opens nothing here.")
                    .icon(symbol(
                        "gearshape",
                        16.0,
                        WeightName::Regular,
                        theme.roles.icon,
                    ))
                    .on_press(|_: &mut S| {})
                    .build(),
                // A hidden anchor drops out of its group.
                hidden.and_then(|id| Row::<S>::new().anchor(id).build()),
            ],
        ),
    );
    out.extend(section(
        SectionHeader::new()
            .title("Fields")
            .description("FormField with the label above, and inline.")
            .build::<S>(),
        Some(
            col()
                .child(form_field(
                    "Label above",
                    false,
                    PopUp::new(
                        if suffix == "dark" {
                            "form-gallery-field-dark"
                        } else {
                            "form-gallery-field-light"
                        },
                        "a",
                        vec![
                            PickOption::new("a", "First choice"),
                            PickOption::new("b", "Second choice"),
                        ],
                    )
                    .build(theme, |_: &mut S, _| {}),
                ))
                .child(form_field(
                    "Inline label",
                    true,
                    Checkbox::new(true)
                        .label("A check")
                        .build(theme, None::<fn(&mut S, bool, ClickModifiers)>),
                )),
        ),
    ));
    out
}

fn cards<S: 'static>(suffix: &'static str) -> Vec<El> {
    let (card, picture, icon) = picks(|p| (p.card, p.picture, p.icon));
    let tile = |label: &str| {
        el().grow(1.0)
            .h(64.0)
            .center()
            .child(Text::new(label).size(TypeSize::Small).build())
    };
    let static_cards = row()
        .gap(space::M)
        .child(SelectableCard::new(true).build(tile("Selected")))
        .child(SelectableCard::new(false).build(tile("Rest")))
        .child(
            SelectableCard::new(false)
                .hovered(true)
                .build(tile("Hovered")),
        )
        .child(SelectableCard::new(false).dashed().build(tile("Dashed")));
    let mut pressable = row().gap(space::M);
    for i in 0..3 {
        pressable = pressable.child(
            SelectableCard::new(card == i)
                .tooltip(format!("Card {}", i + 1))
                .build_pressable::<S>(
                    format!("card-{suffix}-{i}"),
                    tile(&format!("Press me {}", i + 1)),
                    pick(move |p| p.card = i),
                ),
        );
    }
    let look = MiniWindowLook {
        window: use_settings_colors().mini_window,
        bar: use_settings_colors().mini_bar,
        page: use_settings_colors().mini_page,
        field: None,
        accent: Some(use_theme().roles.form_accent),
        edge: None,
    };
    let layouts = [
        ("Sidebar", MiniLayout::Side),
        ("Top", MiniLayout::Top),
        ("None", MiniLayout::None),
    ];
    let mut pictures = row().gap(space::L).items_start();
    for (i, (title, layout)) in layouts.into_iter().enumerate() {
        let size = if i == 2 {
            PictureSize::L
        } else {
            PictureSize::M
        };
        let mut choice =
            PictureChoice::new(title, picture == i, size).tooltip(format!("Choose {title}"));
        if i == 0 {
            choice = choice.caption("A caption of up to two lines, centred under the title.");
        }
        pictures = pictures.child(choice.build::<S>(
            format!("picture-{suffix}-{i}"),
            MiniWindow::new(layout, look).accent_bar(0).build(),
            pick(move |p| p.picture = i),
        ));
    }
    let mut icons = row().gap(space::L).items_start();
    for (i, name) in ["sun.max", "moon", "circle.lefthalf.filled"]
        .into_iter()
        .enumerate()
    {
        icons = icons.child(
            PictureChoice::new(["Light", "Dark", "Auto"][i], icon == i, PictureSize::Icon)
                .build::<S>(
                    format!("icon-{suffix}-{i}"),
                    el().child(symbol(
                        name,
                        28.0,
                        WeightName::Regular,
                        use_theme().roles.icon,
                    )),
                    pick(move |p| p.icon = i),
                ),
        );
    }
    section(
        SectionHeader::new()
            .title("Cards and choices")
            .description("SelectableCard at rest, hovered, selected and dashed; PictureChoice in sizes m, l and icon.")
            .build::<S>(),
        Some(
            col()
                .gap(space::L)
                .child(static_cards)
                .child(pressable)
                .child(pictures)
                .child(icons),
        ),
    )
}

/// A preview in a fixed card, as a pane lays out a choice.
fn preview_card(caption: &str, preview: El) -> El {
    col()
        .grow(1.0)
        .gap(space::XS)
        .child(
            SelectableCard::new(false)
                .no_fill()
                .build(row().h(tokens::picture_choice::M).child(preview)),
        )
        .child(
            Text::new(caption)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        )
}

fn previews_section<S: 'static>() -> Vec<El> {
    let preset = picks(|p| p.preset);
    let pair = |a: El, b: El| row().gap(space::M).child(a).child(b);
    let presets = row().gap(space::L).child(
        PictureChoice::new("Step", preset == CtrlTabPreset::Step, PictureSize::M).build::<S>(
            "ctrl-step",
            ctrl_tab_preview(CtrlTabPreset::Step),
            pick(|p| p.preset = CtrlTabPreset::Step),
        ),
    );
    let presets = presets.child(
        PictureChoice::new(
            "Switcher",
            preset == CtrlTabPreset::Switcher,
            PictureSize::M,
        )
        .build::<S>(
            "ctrl-switcher",
            ctrl_tab_preview(CtrlTabPreset::Switcher),
            pick(|p| p.preset = CtrlTabPreset::Switcher),
        ),
    );
    let colors = use_settings_colors();
    let look = MiniWindowLook {
        window: colors.mini_window,
        bar: colors.mini_bar,
        page: colors.mini_page,
        field: Some(colors.mini_field),
        accent: Some(use_theme().roles.form_accent),
        edge: Some(colors.mini_bar),
    };
    let mut sizes = row().gap(space::M).items_end();
    for (size, name, height) in [
        (MiniWindowSize::S, "s", 48.0),
        (MiniWindowSize::M, "m", 64.0),
        (MiniWindowSize::L, "l", 84.0),
    ] {
        sizes = sizes.child(
            col()
                .grow(1.0)
                .gap(space::XS)
                .items_center()
                .child(
                    row().w_full().h(height).child(
                        MiniWindow::new(MiniLayout::Side, look)
                            .size(size)
                            .right()
                            .field(Some(FieldPlace::Side))
                            .faint_bar(1)
                            .build(),
                    ),
                )
                .child(
                    Text::new(name)
                        .size(TypeSize::Caption)
                        .tone(|r| r.text_secondary)
                        .build(),
                ),
        );
    }
    section(
        SectionHeader::new()
            .title("Previews")
            .description("The choice previews and MiniWindow: sizes s, m and l, sidebar right, field and edge.")
            .build::<S>(),
        Some(
            col()
                .gap(space::L)
                .child(presets)
                .child(pair(
                    preview_card("Address bar in the sidebar", address_bar_preview(SettingsAddressBar::Sidebar)),
                    preview_card("Address bar in the toolbar", address_bar_preview(SettingsAddressBar::Toolbar)),
                ))
                .child(pair(
                    preview_card(
                        "Command bar in the field",
                        command_bar_preview(SettingsCommandBarPlacement::Field, SettingsAddressBar::Toolbar),
                    ),
                    preview_card(
                        "Command bar centred",
                        command_bar_preview(SettingsCommandBarPlacement::Centred, SettingsAddressBar::Sidebar),
                    ),
                ))
                .child(pair(
                    preview_card("Toolbar hides on scroll", scroll_toolbar_preview(true)),
                    preview_card("Toolbar stays", scroll_toolbar_preview(false)),
                ))
                .child(sizes),
        ),
    )
}

fn bits_section<S: 'static>(theme: &Rc<Theme>) -> Vec<El> {
    let checks = picks(|p| p.checks);
    let avatar = placeholder_avatar();
    let avatars = row()
        .gap(space::L)
        .center_y()
        .child(anonymous_avatar(&avatar, 16.0))
        .child(anonymous_avatar(&avatar, 28.0))
        .child(anonymous_avatar(&avatar, 44.0))
        .child(
            Swatch::new(true, theme.roles.form_accent)
                .fill(pane_tint(PaneTint::Blue))
                .build(),
        )
        .child(
            Swatch::new(false, theme.roles.form_accent)
                .fill(pane_tint(PaneTint::Pink))
                .build(),
        );
    let item =
        |key: &str, label: &str, value: bool, mixed: bool, disabled: bool, on: bits::OnCheck<S>| {
            ChecklistItem {
                key: key.to_owned(),
                label: label.to_owned(),
                value,
                mixed,
                disabled,
                on_change: on,
            }
        };
    let items = vec![
        item(
            "on",
            "On",
            checks[0],
            false,
            false,
            Rc::new(|_: &mut S, on| PICKS.with(|p| p.borrow_mut().checks[0] = on)),
        ),
        item(
            "off",
            "Off",
            checks[1],
            false,
            false,
            Rc::new(|_: &mut S, on| PICKS.with(|p| p.borrow_mut().checks[1] = on)),
        ),
        item(
            "mixed",
            "Mixed",
            false,
            true,
            false,
            Rc::new(|_: &mut S, _| {}),
        ),
        item(
            "disabled",
            "Disabled",
            true,
            false,
            true,
            Rc::new(|_: &mut S, _| {}),
        ),
    ];
    let mut out = section(
        SectionHeader::new()
            .title("Avatar")
            .description("AnonymousAvatar at 16, 28 and 44 points beside two kit swatches.")
            .build::<S>(),
        Some(avatars),
    );
    out.extend(section(
        SectionHeader::new()
            .title("Sub-pages and checklist")
            .description(
                "PaneSubPage sets an intro over its children. ProfileSubPage adds a top margin.",
            )
            .build::<S>(),
        Some(pane_sub_page(
            Some("PaneSubPage: an intro over its children."),
            profile_sub_page(
                Text::new(format!(
                    "ProfileSubPage of profile {}.",
                    use_selected_profile(Some(picks(|p| p.profile)))
                ))
                .size(TypeSize::Small)
                .build(),
            ),
        )),
    ));
    out.extend(
        group(None, [checklist::<S>(SettingId::TabsTidyTabs, None, items)])
            .map(|g| el().mt(space::L).child(g)),
    );
    out
}

fn tokens_section<S: 'static>() -> Vec<El> {
    let mut tints = row().gap(space::S);
    for tint in [
        PaneTint::Gray,
        PaneTint::Blue,
        PaneTint::Orange,
        PaneTint::Indigo,
        PaneTint::Purple,
        PaneTint::Pink,
        PaneTint::Teal,
    ] {
        tints = tints.child(
            el().size(pane_tile::SIZE, pane_tile::SIZE)
                .radius(pane_tile::RADIUS)
                .fill(pane_tint(tint))
                .center()
                .child(symbol(
                    "gearshape",
                    pane_tile::SYMBOL,
                    WeightName::Regular,
                    pane_tint_ink(),
                )),
        );
    }
    let colors = settings_colors(use_theme().roles.dark);
    let mut swatches = row().gap(space::S);
    for color in [
        colors.window_fill,
        colors.sidebar_divider,
        colors.mini_window,
        colors.mini_bar,
        colors.mini_field,
        colors.mini_page,
        colors.warning_fill,
        colors.dashed_border,
    ] {
        swatches = swatches.child(
            el().size(28.0, 20.0)
                .radius(radius(RadiusName::Control))
                .fill(color)
                .border(1.0, use_theme().roles.group_border),
        );
    }
    section(
        SectionHeader::new()
            .title("Tokens")
            .description("The pane tints on pane tiles, and the Settings colours of this theme.")
            .build::<S>(),
        Some(col().gap(space::M).child(tints).child(swatches)),
    )
}
