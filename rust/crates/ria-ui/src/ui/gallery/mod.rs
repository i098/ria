// Ria original, no Ardia source.
//! The kit gallery (`KitGallery` of Ardia): one section per part of the kit, each drawn by the `gallery` of the
//! module that owns it. A kit issue fills only its own `gallery`.

use rune::{Cx, El, col, text, tok};

use crate::host::{GAP, Host};

type Section = (&'static str, fn() -> El);

/// The parts of the kit and of the favicon set, in the order of the gallery.
const SECTIONS: &[Section] = &[
    ("Theme", crate::ui::theme::gallery),
    ("Motion", crate::ui::motion::gallery),
    ("Primitives", crate::ui::primitives::gallery),
    ("Controls", crate::ui::controls::gallery),
    ("Floating", crate::ui::floating::gallery),
    ("Favicon", crate::favicon::gallery),
];

/// The screen of the route `kit-gallery`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let dark = cx.system_dark();
    let theme = tok::theme(dark);
    let mut sections = col().gap(GAP as f32);
    for (name, gallery) in SECTIONS {
        sections = sections
            .child(text(*name).font(tok::type_::TITLE).color(theme.text))
            .child(gallery());
    }
    col()
        .key("kit-gallery")
        .w_full()
        .h_full()
        .px(GAP as f32)
        .py(GAP as f32)
        .gap(GAP as f32)
        .child(
            text("Kit gallery")
                .font(tok::type_::TITLE)
                .color(theme.text),
        )
        .child(sections)
}
