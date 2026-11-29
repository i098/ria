// Ria original, no Ardia source.
// scaffold stub: the issue of this screen replaces this file.

use rune::{Cx, El, el};

use crate::host::Host;

pub mod fixture;
pub mod hidden_elements;
pub mod selection;

/// The screen of this module. It draws nothing until its issue replaces the stub.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    el()
}
