// Ria original, no Ardia source.

//! `RIA_SCRIPT`: scripted input for the installed app, so a test adds data, quits, relaunches and takes a
//! `RIA_LIVE_SHOT` of the kept data (issue #542). Each step goes through the path a user takes, so the stores save it
//! as they save a user's change.
//!
//! The value is steps separated by `;`, run one [`GAP`] apart, the first one [`GAP`] after the window opens:
//! - `bookmark=<url>`: drop the link at the end of the bookmarks bar.
//! - `open=<url>`: load the URL in the launch tab, as the omnibox does: a page adds a visit to the history, a file
//!   starts a download.
//! - `setting=<key>=<value>`: change one setting by its `session.json` key; the value is JSON, else text.
//! - `wait=<ms>`: wait longer before the next step.
//! - `quit`: quit as the Quit menu item does, so the engine saves its stores.

use std::rc::Rc;
use std::time::Duration;

use objc2::Message;
use objc2::rc::Retained;
use objc2_foundation::NSString;
use ria_ui::bookmarks::bar::source::{
    self as bar, BAR_ROOT, BookmarkBarAction, BookmarkBarSource, DropSpot, DroppedLink,
};
use ria_ui::settings::form::placeholder::update_placeholder_settings;
use serde_json::Value;

use super::host_launch::{after, quit};
use crate::core::bindings::Tab;

/// The time between two steps: the engine and the stores have started, and a page has loaded.
const GAP: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq)]
enum Step {
    Bookmark(String),
    Open(String),
    Setting(String, Value),
    Wait(Duration),
    Quit,
}

/// The steps of `text`. An unknown step is logged and left out.
fn parse(text: &str) -> Vec<Step> {
    text.split(';')
        .map(str::trim)
        .filter(|step| !step.is_empty())
        .filter_map(|step| {
            let parsed = match step.split_once('=') {
                Some(("bookmark", url)) => Some(Step::Bookmark(url.to_owned())),
                Some(("open", url)) => Some(Step::Open(url.to_owned())),
                Some(("setting", pair)) => pair.split_once('=').map(|(key, value)| {
                    let value = serde_json::from_str(value).unwrap_or_else(|_| Value::from(value));
                    Step::Setting(key.to_owned(), value)
                }),
                Some(("wait", ms)) => ms.parse().ok().map(Duration::from_millis).map(Step::Wait),
                None if step == "quit" => Some(Step::Quit),
                _ => None,
            };
            if parsed.is_none() {
                eprintln!("[ria] script: unknown step {step:?}");
            }
            parsed
        })
        .collect()
}

/// Run the steps of `RIA_SCRIPT`, when it is set, on the launch tab; `redraw` draws the screens again after a step.
pub(super) fn after_launch(tab: &Tab, redraw: impl Fn() + 'static) {
    let Ok(text) = std::env::var("RIA_SCRIPT") else {
        return;
    };
    let mut steps = parse(&text);
    steps.reverse();
    next(steps, tab.retain(), Rc::new(redraw), GAP);
}

fn next(mut steps: Vec<Step>, tab: Retained<Tab>, redraw: Rc<dyn Fn()>, delay: Duration) {
    let Some(step) = steps.pop() else { return };
    after(delay, move || {
        eprintln!("[ria] script {step:?}");
        let delay = match step {
            Step::Bookmark(url) => {
                bar::with_source(|b| {
                    b.act(BookmarkBarAction::DropLinks {
                        links: vec![DroppedLink { url, text: None }],
                        spot: DropSpot::Into(BAR_ROOT.into()),
                    })
                });
                GAP
            }
            Step::Open(url) => {
                tab.load_url(&NSString::from_str(&url), true);
                GAP
            }
            Step::Setting(key, value) => {
                update_placeholder_settings(|settings| {
                    let mut fields = serde_json::to_value(&*settings).unwrap_or_default();
                    fields[&key] = value;
                    match serde_json::from_value(fields) {
                        Ok(changed) => *settings = changed,
                        Err(error) => eprintln!("[ria] script setting {key}: {error}"),
                    }
                });
                GAP
            }
            Step::Wait(time) => time,
            Step::Quit => return quit(),
        };
        redraw();
        next(steps, tab, redraw, delay);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_step_and_skips_unknown_ones() {
        let steps = parse(
            "bookmark=https://a.test/x?q=1; open=https://b.test ;setting=searchEngine=\"bing\";\
             setting=restoreSession=false;setting=searchEngine=duckduckgo;wait=500;nope=1;quit;",
        );
        assert_eq!(
            steps,
            [
                Step::Bookmark("https://a.test/x?q=1".into()),
                Step::Open("https://b.test".into()),
                Step::Setting("searchEngine".into(), Value::from("bing")),
                Step::Setting("restoreSession".into(), Value::Bool(false)),
                Step::Setting("searchEngine".into(), Value::from("duckduckgo")),
                Step::Wait(Duration::from_millis(500)),
                Step::Quit,
            ]
        );
    }
}
