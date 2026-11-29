// Ported from ardia apps/browser/src/components/window/DevErrorBoundary.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `DevErrorBoundary`: in a debug build, a view that fails to build shows its message and stack in place of a
//! blank window, and the last message stays readable as `globalThis.__lastRenderError` does.
//!
//! Changes from Ardia:
//! - A render error is a panic while a view builds; [`boundary`] catches it (the workspace builds with
//!   `panic = "unwind"`). Ardia mounts the boundary only under `__DEV__`; a release build here runs the body bare.
//! - The stack is the backtrace at the panic: a panic hook keeps it, then runs the hook it replaced.
//! - A React boundary keeps its error until it remounts. A Rune view builds again on each change, so the screen shows
//!   while the view still fails and goes once it builds.
//! - `DEV_ERROR` (`tokens.ts:35-40`) lives here, as `crate::window::card::tokens` notes.

use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, Once};

use rune::{Color, El, ScrollSpec, col, text};

use crate::ui::theme::tokens::from_srgb;
use crate::ui::theme::{TypeSize, font, space, with_mono};

/// `DEV_ERROR.background` (`tokens.ts:36`): `#1b1416`.
pub fn dev_error_background() -> Color {
    from_srgb([27.0, 20.0, 22.0], 1.0)
}

/// `DEV_ERROR.text` (`tokens.ts:37`): `#ff8a8a`.
pub fn dev_error_text() -> Color {
    from_srgb([255.0, 138.0, 138.0], 1.0)
}

/// The text of the dev screens: `DEV_ERROR.fontSize` (`font.body`) in `DEV_ERROR.fontFamily` (`monoFace`).
pub fn dev_error_body(message: impl Into<String>) -> El {
    text(message.into())
        .font(with_mono(font(TypeSize::Body)))
        .color(dev_error_text())
        .wrap()
}

thread_local! {
    /// The backtrace of the last panic on this thread, until a boundary takes it.
    static STACK: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// `globalThis.__lastRenderError`.
static LAST_RENDER_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// `__lastRenderError`: the message and stack of the last render error.
pub fn last_render_error() -> Option<String> {
    LAST_RENDER_ERROR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn keep_stacks() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let stack = std::backtrace::Backtrace::force_capture().to_string();
            STACK.with(|s| *s.borrow_mut() = Some(stack));
            previous(info);
        }));
    });
}

fn message_of(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "Render error".to_owned())
}

/// `DevErrorBoundary` (`DevErrorBoundary.tsx:6-29`): `body`, or the error screen when it panics.
pub fn boundary(body: impl FnOnce() -> El) -> El {
    if !cfg!(debug_assertions) {
        return body();
    }
    keep_stacks();
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(view) => view,
        Err(payload) => {
            let message = message_of(payload.as_ref());
            let stack = STACK.with(|s| s.borrow_mut().take()).unwrap_or_default();
            // `componentDidCatch` (`DevErrorBoundary.tsx:13-15`).
            *LAST_RENDER_ERROR
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some(format!("{message}\n{stack}"));
            view(&message, &stack)
        }
    }
}

/// The error screen (`DevErrorBoundary.tsx:19-27`): the message, a blank line and the stack, in a scroll view.
pub fn view(message: &str, stack: &str) -> El {
    col()
        .key("dev-error")
        .w_full()
        .h_full()
        .fill(dev_error_background())
        .padding(space::XXXL)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(dev_error_body(format!("{message}\n\n{stack}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_shows_its_message_and_keeps_it() {
        let _ = boundary(|| panic!("the view broke"));
        let last = last_render_error().expect("the boundary keeps the last error");
        assert!(last.starts_with("the view broke\n"), "{last}");
        assert!(
            last.len() > "the view broke\n".len(),
            "the stack follows the message"
        );
        let _ = boundary(|| panic!("{}", String::from("an owned message")));
        assert!(
            last_render_error()
                .unwrap()
                .starts_with("an owned message\n")
        );
    }
}
