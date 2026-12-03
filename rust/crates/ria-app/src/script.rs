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
//! - `type=<text>`: type the text into the field that shows, as a user does: the Search Tabs field when that panel
//!   shows (`RIA_OPEN=search-tabs`), else the command bar, which opens first. The bar lists its suggestions.
//! - `newtab`: open a new tab, as the New Tab button does.
//! - `close`: close the first tab, as its close button does; Search Tabs lists it as recently closed.
//! - `menu=<id>`: run the main menu row of command `<id>` (`newIncognitoWindow`), as a click on it does. The later
//!   steps act on the window that the row opened.
//! - `shot=<name>`: write `<name>.png` of the browser window to the `RIA_LIVE_SHOT` folder, offscreen.
//! - `wait=<ms>`: wait longer before the next step.
//! - `profile=<name>`: load the engine profile `name`, as `ArdiaHost.WithProfile` does; the engine makes its
//!   `Profile <name>` folder when it is new.
//! - `deleteprofile=<name>`: delete the data of profile `name`, as `ArdiaHost deleteProfileData:` does; the log
//!   tells what is left.
//! - `releaseprofile=<name>`: release profile `name` from the engine, as `ArdiaHost releaseProfile:` does.
//! - `swipe=back|forward`: swipe over the middle of the window with synthetic trackpad events through `NSApp`; the
//!   log holds the trace and whether the page hooks are installed. `swipe=sidebar-back|sidebar-forward` swipes over
//!   the sidebar, where the profile pager takes it.
//! - `hide=<profile>:<filter>` / `restore=<profile>:<filter>`: hide an element by its cosmetic filter, or show it
//!   again, in the content blocker of `<profile>` (`""` is `Default`, `incognito1@` a private window), as the context
//!   menu and the hidden-elements panel do; the log tells the result.
//! - `peek`: shift-click the middle of the page, as a user peeks a link there; the log tells whether the card opened.
//! - `stall=<ms>`: block the main thread for `ms` milliseconds; the freeze watch logs an `ardiaFreeze` record.
//! - `probes`: run one hover check and log the hover probe line, the paint probe line and the profile pager of the browser window.
//! - `quit`: quit as the Quit menu item does, so the engine saves its stores.

use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::Retained;
use objc2_foundation::NSString;
use ria_engine::domains::data::navigation_downloads::NavigationDownloads;
use ria_host_mac::core::bindings::{Engine, Tab};
use ria_host_mac::core::content_blocker;
use ria_host_mac::diagnostics::ardia_hover_probe::{hover_probe_dev, hover_probe_line};
use ria_host_mac::launch::host_launch::{after, quit};
use ria_host_mac::launch::profile_swipe::pager_key;
use ria_host_mac::launch::script_input::{
    close_first_tab, menu_command, new_tab, shift_click, shot, swipe, type_text,
};
use ria_host_mac::launch::system_signals;
use ria_host_mac::launch::window_host::WindowHost;
use ria_host_mac::swipe::pager::Pager;
use ria_ui::bookmarks::bar::source::{
    self as bar, BAR_ROOT, BookmarkBarAction, BookmarkBarSource, DropSpot, DroppedLink,
};
use ria_ui::settings::form::placeholder::update_placeholder_settings;
use serde_json::Value;

/// The time between two steps: the engine and the stores have started, and a page has loaded.
const GAP: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq)]
enum Step {
    Bookmark(String),
    Open(String),
    Setting(String, Value),
    Type(String),
    NewTab,
    Close,
    Shot(String),
    Wait(Duration),
    Profile(ProfileStep, String),
    /// Whether the swipe goes back, and whether it runs over the sidebar (the profile pager) or the page.
    Swipe(bool, bool),
    Probe(Probe),
    Menu(String),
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
                Some(("type", text)) => Some(Step::Type(text.to_owned())),
                Some(("shot", name)) => Some(Step::Shot(name.to_owned())),
                Some(("wait", ms)) => ms.parse().ok().map(Duration::from_millis).map(Step::Wait),
                Some(("menu", id)) => Some(Step::Menu(id.to_owned())),
                Some(("swipe", way)) => swipe_step(way),
                Some(("stall", ms)) => ms
                    .parse()
                    .ok()
                    .map(|ms| Step::Probe(Probe::Stall(Duration::from_millis(ms)))),
                Some((key, name)) => PROFILE_STEPS
                    .iter()
                    .find(|(known, _)| *known == key)
                    .map(|&(_, kind)| Step::Profile(kind, name.to_owned())),
                None => bare_step(step),
            };
            if parsed.is_none() {
                eprintln!("[ria] script: unknown step {step:?}");
            }
            parsed
        })
        .collect()
}

fn bare_step(step: &str) -> Option<Step> {
    Some(match step {
        "newtab" => Step::NewTab,
        "close" => Step::Close,
        "peek" => Step::Probe(Probe::Peek),
        "probes" => Step::Probe(Probe::Lines),
        "quit" => Step::Quit,
        _ => return None,
    })
}

/// Run the steps of `RIA_SCRIPT`, when it is set, on the first tab of the first browser window.
pub fn run(host: &Rc<WindowHost>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    let Ok(text) = std::env::var("RIA_SCRIPT") else {
        return;
    };
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let window = host.main();
    let profile = window.as_ref().and_then(|window| window.active_profile());
    let Some(tab) = window
        .zip(profile)
        .and_then(|(window, profile)| window.tabs_for_profile(&profile).firstObject())
    else {
        return eprintln!("[ria] script: the browser window has no tab");
    };
    let mut steps = parse(&text);
    steps.reverse();
    next(steps, tab, Rc::downgrade(host), GAP);
}

fn next(mut steps: Vec<Step>, tab: Retained<Tab>, host: Weak<WindowHost>, delay: Duration) {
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
            Step::Setting(key, value) => update_setting(&key, value),
            Step::Type(text) => done(type_text(&text)),
            Step::NewTab => done(new_tab()),
            Step::Close => done(close_first_tab()),
            Step::Shot(name) => done(write_shot(&name)),
            Step::Wait(time) => time,
            Step::Profile(kind, name) => done(profile_step(name, kind)),
            Step::Swipe(back, sidebar) => done(swipe(back, sidebar)),
            Step::Probe(probe) => done(host.upgrade().is_some_and(|host| probe.run(&host))),
            Step::Menu(id) => done(menu_command(&id)),
            Step::Quit => return quit(),
        };
        next(steps, tab, host, delay);
    });
}

fn update_setting(key: &str, value: Value) -> Duration {
    update_placeholder_settings(|settings| {
        let mut fields = serde_json::to_value(&*settings).unwrap_or_default();
        fields[key] = value;
        match serde_json::from_value(fields) {
            Ok(changed) => *settings = changed,
            Err(error) => eprintln!("[ria] script setting {key}: {error}"),
        }
    });
    GAP
}

/// The gap after a step; a step that found no window, field or tab is logged.
fn done(ok: bool) -> Duration {
    if !ok {
        eprintln!("[ria] script: the step had no effect");
    }
    GAP
}

/// The step of `swipe=<way>`: `back`, `forward`, `sidebar-back` or `sidebar-forward`.
fn swipe_step(way: &str) -> Option<Step> {
    let (sidebar, way) = way
        .strip_prefix("sidebar-")
        .map_or((false, way), |way| (true, way));
    (way == "back" || way == "forward").then(|| Step::Swipe(way == "back", sidebar))
}

/// A step that drives the freeze watch or reads the probes of the browser window.
#[derive(Debug, PartialEq)]
enum Probe {
    Peek,
    /// Block the main thread for this long, a freeze the freeze watch records.
    Stall(Duration),
    /// Run one hover check over the browser window, as the `hoverProbe` dev action does, and log the hover and
    /// paint probe lines, the profile pager of the window and the window's profile.
    Lines,
}

impl Probe {
    /// False when the window or its pager is missing.
    fn run(self, host: &WindowHost) -> bool {
        match self {
            Probe::Stall(time) => {
                std::thread::sleep(time);
                true
            }
            Probe::Lines => probe_lines(host),
            Probe::Peek => shift_click(),
        }
    }
}

fn probe_lines(host: &WindowHost) -> bool {
    let Some(window) = host.main() else {
        return false;
    };
    let check = hover_probe_dev(&window.window(), Some("check:100,100"));
    eprintln!(
        "[ria] script probes hover check {check:?}: {}",
        hover_probe_line().replace('\n', " | ")
    );
    eprintln!(
        "[ria] script probes paint: {}",
        host.paint_line().replace('\n', " | ")
    );
    let profile = window
        .active_profile()
        .map(|profile| profile.name().to_string());
    let pager = Pager::existing(&pager_key(&window)).map(|pager| pager.borrow().debug());
    eprintln!("[ria] script probes profile {profile:?} pager {pager:?}");
    pager.is_some()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ProfileStep {
    Load,
    Delete,
    Release,
    Hide,
    Restore,
}

/// The script key of each profile step.
const PROFILE_STEPS: [(&str, ProfileStep); 5] = [
    ("profile", ProfileStep::Load),
    ("deleteprofile", ProfileStep::Delete),
    ("releaseprofile", ProfileStep::Release),
    ("hide", ProfileStep::Hide),
    ("restore", ProfileStep::Restore),
];

/// Loads, deletes or releases the profile `name` through the app's profile registry, or hides or restores the filter
/// of `name` (`<profile>:<filter>`), and logs the result. False when the engine is not running.
fn profile_step(name: String, step: ProfileStep) -> bool {
    let Some(signals) = system_signals::current() else {
        return false;
    };
    // `ArdiaHost.dataDirectory` of the profile folders: the Chromium user-data folder that holds `Default`.
    let Some(data) = Engine::shared().and_then(|engine| {
        let default = std::path::PathBuf::from(engine.default_profile().path().to_string());
        default.parent().map(std::path::Path::to_path_buf)
    }) else {
        return false;
    };
    let profiles = signals.profiles();
    match step {
        ProfileStep::Load => profiles.with_profile(&name.clone(), move |profile| {
            let path = profile.map(|profile| profile.path());
            eprintln!("[ria] script profile {name:?}: loaded at {path:?}");
        }),
        ProfileStep::Delete => profiles.delete_profile_data(&name.clone(), &data, move |left| {
            eprintln!("[ria] script deleteprofile {name:?}: left {left:?}");
        }),
        ProfileStep::Release => {
            profiles.release_profile(&name, &NavigationDownloads::new(&data));
            let loaded = profiles.loaded_profile_names();
            eprintln!("[ria] script releaseprofile {name:?}: loaded now {loaded:?}");
        }
        ProfileStep::Hide | ProfileStep::Restore => {
            return hidden(step == ProfileStep::Hide, &name);
        }
    }
    true
}

/// Hides the filter of `pair` (`<profile>:<filter>`), or shows it again, in the content blocker of its profile, and
/// logs the result. False when the pair has no `:` or the blocker is not ready.
fn hidden(hide: bool, pair: &str) -> bool {
    let (Some((profile, filter)), Some(blocker)) =
        (pair.split_once(':'), content_blocker::blocker())
    else {
        return false;
    };
    let filters = [filter.to_owned()];
    let way = if hide { "hide" } else { "restore" };
    let name = profile.to_owned();
    let log = Box::new(move |error: Option<String>| {
        eprintln!(
            "[ria] script {way} {name:?}: {}",
            error.as_deref().unwrap_or("ok")
        );
    });
    if hide {
        blocker.hide_elements(&filters, profile, log);
    } else {
        blocker.restore_elements(&filters, profile, log);
    }
    true
}

/// Writes `<name>.png` of the browser window to the `RIA_LIVE_SHOT` folder.
fn write_shot(name: &str) -> bool {
    let Some(dir) = std::env::var_os("RIA_LIVE_SHOT") else {
        eprintln!("[ria] script: shot={name} needs RIA_LIVE_SHOT");
        return false;
    };
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    let result = shot(&path);
    match &result {
        Ok(()) => eprintln!("[ria] shot {}", path.display()),
        Err(error) => eprintln!("[ria] shot {}: {error}", path.display()),
    }
    result.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_step_and_skips_unknown_ones() {
        let steps = parse(
            "bookmark=https://a.test/x?q=1; open=https://b.test ;setting=searchEngine=\"bing\";\
             setting=restoreSession=false;setting=searchEngine=duckduckgo;type=rust book;newtab;close;\
             shot=typed;wait=500;nope=1;profile=Work;deleteprofile=Work;releaseprofile=Home;swipe=back;\
             swipe=forward;swipe=up;swipe=sidebar-forward;stall=600;probes;hide=:127.0.0.1##h1;restore=incognito1@:127.0.0.1##[id=a];\
             menu=newIncognitoWindow;peek;quit;",
        );
        assert_eq!(
            steps,
            [
                Step::Bookmark("https://a.test/x?q=1".into()),
                Step::Open("https://b.test".into()),
                Step::Setting("searchEngine".into(), Value::from("bing")),
                Step::Setting("restoreSession".into(), Value::Bool(false)),
                Step::Setting("searchEngine".into(), Value::from("duckduckgo")),
                Step::Type("rust book".into()),
                Step::NewTab,
                Step::Close,
                Step::Shot("typed".into()),
                Step::Wait(Duration::from_millis(500)),
                Step::Profile(ProfileStep::Load, "Work".into()),
                Step::Profile(ProfileStep::Delete, "Work".into()),
                Step::Profile(ProfileStep::Release, "Home".into()),
                Step::Swipe(true, false),
                Step::Swipe(false, false),
                Step::Swipe(false, true),
                Step::Probe(Probe::Stall(Duration::from_millis(600))),
                Step::Probe(Probe::Lines),
                Step::Profile(ProfileStep::Hide, ":127.0.0.1##h1".into()),
                Step::Profile(ProfileStep::Restore, "incognito1@:127.0.0.1##[id=a]".into()),
                Step::Menu("newIncognitoWindow".into()),
                Step::Probe(Probe::Peek),
                Step::Quit,
            ]
        );
    }
}
