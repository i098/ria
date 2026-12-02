// Ria original, no Ardia source.

//! The stateful command bar and its floating panel (`Omnibox.tsx`, `CommandPanel.tsx`, `PanelBox.tsx`,
//! `omniboxKeys.ts`, `barText.ts`, `useBarText.ts`, `devDriver.ts`). `Route::CommandBar` draws [`view`].

use rune::{Cx, El};

use crate::host::Host;

pub mod bar_text;
pub mod bar_text_hook;
pub mod command_panel;
pub mod dev_driver;
pub mod keys;
pub mod omnibox;
pub mod panel_box;

/// The command panel over the overlay layer.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    command_panel::view(state, cx)
}
