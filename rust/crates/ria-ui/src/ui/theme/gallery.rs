// Ria original, no Ardia source.
// The theme section of the kit gallery (issue #218). Ardia has no screen that shows the tokens.

//! The theme section of the kit gallery: every colour role and profile colour, the type scale, the radii and the
//! shadows, drawn once in dark and once in light. The scaffold's `Route::KitGallery` stacks it.

use rune::{Color, El, col, el, row, text, tok};

use super::look::{self, RadiusName, TypeSize};
use super::roles::colors;
use super::theme::{Theme, theme_for};
use super::tokens::{self, PROFILE_COLORS, ink, profile_color_spec, shadow, space};

/// `gallery()` of the theme: a column with a dark and a light section, at its natural height (the scaffold
/// stacks the sections of the kit gallery).
pub fn gallery() -> El {
    let dark = theme_for("plum:dark", None);
    let light = theme_for("plum:light", None);
    col()
        .w_full()
        .px(space::XL)
        .py(space::XL)
        .gap(space::XXL)
        .child(section(&dark, "Dark"))
        .child(section(&light, "Light"))
}

/// One mode: the roles on the panel colour, then the profile colours, the type, the radii and the shadows.
fn section(theme: &Theme, title: &str) -> El {
    col()
        .w_full()
        .px(space::L)
        .py(space::L)
        .radius(look::radius(RadiusName::Panel))
        .fill(theme.panel)
        .border(tokens::hairline::PANEL, theme.panel_border)
        .gap(space::L)
        .child(
            text(title)
                .font(look::with_face(tok::TextStyle::new(15.0, 600.0)))
                .color(theme.text_primary),
        )
        .child(group(
            theme,
            "Colour roles",
            swatches(theme, colors(&theme.roles)),
        ))
        .child(group(theme, "Profile colours", profile_swatches(theme)))
        .child(group(theme, "Type scale", type_scale(theme)))
        .child(group(theme, "Radii", radii(theme)))
        .child(group(theme, "Shadows", shadows(theme)))
        .child(
            text(format!(
                "plum {} · Ardia tokens.ts 551d3c13c",
                if theme.dark { "dark" } else { "light" }
            ))
            .font(look::with_face(
                tok::TextStyle::new(11.0, 500.0).tracking(0.4),
            ))
            .color(theme.text_tertiary),
        )
}

/// A labelled group of rows.
fn group(theme: &Theme, title: &str, content: El) -> El {
    col()
        .w_full()
        .gap(space::S)
        .child(
            text(title)
                .font(look::with_face(
                    tok::TextStyle::new(11.0, 600.0).tracking(tokens::tracking::CAPS),
                ))
                .color(theme.text_secondary),
        )
        .child(content)
}

/// The label of one swatch: its name and its value.
fn label(theme: &Theme, name: &str, value: &str) -> El {
    col()
        .gap(1.0)
        .child(
            text(name)
                .font(look::with_face(tok::TextStyle::new(10.0, 400.0)))
                .color(theme.text_primary),
        )
        .child(
            text(value)
                .font(look::with_mono(tok::TextStyle::new(9.0, 400.0)))
                .color(theme.text_tertiary),
        )
}

fn swatch(theme: &Theme, color: Color, name: &'static str) -> El {
    let light = tokens::is_light(theme.panel);
    row()
        .gap(space::S)
        .items_center()
        .child(
            el().size(tokens::swatch::SIZE, tokens::swatch::SIZE)
                .radius(look::radius(RadiusName::Control))
                .fill(color)
                .border(
                    tokens::swatch::RING,
                    if light {
                        ink::BLACK.alpha(0.12)
                    } else {
                        ink::WHITE.alpha(0.14)
                    },
                ),
        )
        .child(label(theme, name, &tokens::hex(color)))
}

fn wrap(items: impl IntoIterator<Item = El>) -> El {
    row().w_full().flex_wrap().gap(space::M).children(items)
}

fn swatches(theme: &Theme, colors: Vec<(&'static str, Color)>) -> El {
    wrap(
        colors
            .into_iter()
            .map(|(name, color)| swatch(theme, color, name)),
    )
}

fn profile_swatches(theme: &Theme) -> El {
    wrap(PROFILE_COLORS.iter().map(|color| {
        let spec = profile_color_spec(*color);
        swatch(theme, spec.swatch, spec.name)
    }))
}

fn type_scale(theme: &Theme) -> El {
    col().w_full().gap(2.0).children(TypeSize::ALL.map(|size| {
        let style = look::font(size);
        let lh = look::line_height(size);
        row()
            .w_full()
            .gap(space::M)
            .items_center()
            .px(space::S)
            .radius(look::radius(RadiusName::Control))
            .fill(theme.group_fill)
            .child(
                text("The quick brown fox")
                    .font(style.lh(lh))
                    .color(theme.text_primary)
                    .w(260.0),
            )
            .child(label(
                theme,
                &format!("{size:?}"),
                &format!("{} / {lh}", style.size),
            ))
    }))
}

fn radii(theme: &Theme) -> El {
    wrap(
        [
            (RadiusName::None, "none"),
            (RadiusName::Hair, "hair"),
            (RadiusName::Control, "control"),
            (RadiusName::Tile, "tile"),
            (RadiusName::Panel, "panel"),
            (RadiusName::Sheet, "sheet"),
            (RadiusName::Hero, "hero"),
            (RadiusName::Chrome, "chrome"),
            (RadiusName::Toolbar, "toolbar"),
            (RadiusName::Pinned, "pinned"),
        ]
        .into_iter()
        .map(|(name, label_)| {
            let r = look::radius(name);
            row()
                .gap(space::S)
                .items_center()
                .child(
                    el().size(40.0, 40.0)
                        .radius(r)
                        .fill(theme.control)
                        .border(tokens::hairline::RING, theme.control_border),
                )
                .child(label(theme, label_, &format!("{r}")))
        }),
    )
}

fn shadows(theme: &Theme) -> El {
    wrap(
        [
            ("tooltip", &shadow::TOOLTIP),
            ("popover", &shadow::POPOVER),
            ("dialog", &shadow::DIALOG),
            ("card", &shadow::CARD),
            ("sheet", &shadow::SHEET),
            ("peek", &shadow::PEEK),
        ]
        .into_iter()
        .map(|(name, level)| {
            let opacity = super::theme::shadow_opacity_of(level, theme);
            row()
                .gap(space::S)
                .items_center()
                .child(
                    el().size(72.0, 44.0)
                        .radius(look::radius(RadiusName::Tile))
                        .fill(theme.panel)
                        .border(tokens::hairline::PANEL, theme.panel_border)
                        .box_shadow(rune::Shadow {
                            x: level.offset[0],
                            y: level.offset[1],
                            blur: level.radius,
                            spread: 0.0,
                            color: level.color.alpha(opacity),
                            inset: false,
                        }),
                )
                .child(label(
                    theme,
                    name,
                    &format!("{opacity:.2} / {}", level.radius),
                ))
        }),
    )
}
