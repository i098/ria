// Ria original, no Ardia source.

//! `Route::DevTools`: the developer tools of the selected tab and its View Source tab (issue #225).
//!
//! [`dev_tools`] runs the commands of View > Developer, [`source_view`] draws the source tab, and [`source`] is the
//! placeholder provider of the tab, its engine, its HTML and its inspector.

pub mod dev_tools;
pub mod source;
pub mod source_view;

use rune::{Cx, El, col, el};

use crate::host::Host;
use crate::ui::primitives::{Divider, Text};
use crate::ui::theme::{TypeSize, WeightName, space};

/// The developer panel over the source tab. The source tab shows its title as its tab does.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let developer = dev_tools::developer();
    let mut screen = col()
        .key("dev-tools")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(dev_tools::panel::<S>(&developer))
        .child(Divider::new().build());
    if let Some(page) = &developer.page {
        screen = screen
            .child(
                el().key("source-title").px(space::L).py(space::S).child(
                    Text::new(page.title.clone())
                        .size(TypeSize::Small)
                        .weight(WeightName::Medium)
                        .lines(1)
                        .build(),
                ),
            )
            .child(source_view::view::<S>(page));
    }
    screen
}
