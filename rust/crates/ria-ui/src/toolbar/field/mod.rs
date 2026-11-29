// Ria original, no Ardia source.
//! The auto-hide toolbar, the developer bar and the field load fill of Ardia's `components/toolbar/` (issue #322).
//! [`view`] is the screen of `Route::ToolbarField`: each auto-hide mode over a sample page, the developer bar in
//! light and dark, and the address field loading at 40 percent, from the placeholder store of [`state`].

pub mod auto_hide;
pub mod developer_bar;
pub mod developer_tools;
#[cfg(test)]
mod glow_calibration;
pub mod glow_fill;
pub mod icons;
pub mod load_fill;
pub mod state;

use rune::{Cx, El, col, el};

use crate::host::Host;
use crate::toolbar::bar::row::with_store_row;
use crate::toolbar::bar::state::{Pane, with_store as with_toolbar};
use crate::toolbar::bar::toolbar::{geometry, laid_width, pane_palette};
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};

/// The window of the screen's bars.
const WINDOW: &str = "toolbar-field";
/// The height of the sample page under an auto-hide bar.
const PAGE_HEIGHT: f32 = 60.0;
/// The width of the sample field of the load fill.
const FIELD_WIDTH: f32 = 420.0;

fn caption(label: &str) -> El {
    let theme = use_theme();
    Text::new(label)
        .size(TypeSize::Caption)
        .color(theme.text_secondary)
        .build()
        .px(space::M)
}

fn pane(tab: &str) -> Option<Pane> {
    with_toolbar(|s| s.panes().iter().find(|p| p.tab == tab).cloned())
}

/// The address field of `pane` with its load fill: the pill of the site palette and the fill in the accent.
fn loading_field(pane: &Pane) -> El {
    let theme = use_theme();
    let palette = pane_palette(&theme, pane);
    let (height, radius) = with_store_row(|r| (r.field, r.field_radius));
    el().key("toolbar-field-loading")
        .w(FIELD_WIDTH)
        .h(height)
        .mx(space::M)
        .corners([radius; 4])
        .fill(palette.pill)
        .child(load_fill::load_fill(
            &pane.tab,
            theme.accent,
            FIELD_WIDTH,
            height,
            radius,
        ))
}

/// The screen of `Route::ToolbarField`. Auto-hide is on in every scene, whatever `hideToolbarWhileScrolling` says,
/// so that each mode shows.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let at = geometry(true);
    let mut screen = col()
        .key("toolbar-field-screen")
        .w_full()
        .fill(use_theme().card)
        .gap(space::S)
        .py(space::M);
    for (tab, label) in [
        ("rest", "Shown"),
        ("band", "Collapsed, with the page cover"),
        ("hover", "Peeking"),
    ] {
        if let Some(p) = pane(tab) {
            screen = screen
                .child(caption(label))
                .child(auto_hide::auto_hide::<S>(
                    &p,
                    &at,
                    true,
                    laid_width(cx, tab),
                    PAGE_HEIGHT,
                ));
        }
    }
    if let Some(p) = pane("rest") {
        for key in ["plum:light", "plum:dark"] {
            // The bar draws no band of its own, so each theme's window colour goes behind it.
            let bar = with_theme_override(theme_for(key, None), || {
                el().w_full()
                    .fill(use_theme().card)
                    .child(developer_bar::developer_bar::<S>(WINDOW, &p))
            });
            screen = screen
                .child(caption(&format!("Developer bar, {}", &key[5..])))
                .child(bar);
        }
    }
    if let Some(p) = pane("loading") {
        screen = screen
            .child(caption("Field load fill at 40 percent"))
            .child(loading_field(&p));
    }
    screen
}
