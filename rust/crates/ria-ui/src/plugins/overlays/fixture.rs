// Ported from ardia apps/browser/src/state/plugins/surfaces.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin overlays (captain order 2026-11-28: UI first, stores later).
//!
//! [`plugin_overlay_fixture`] gives what `state/plugins/surfaces` and `state/plugins/channelUi` give in Ardia: the
//! open quick pick and input box requests, the command view and the toolbar popover of the window. The
//! `resolve_*` and `close_*` methods stand in for `resolveQuickPick`, `resolveInputBox`, `closePluginCommandView`
//! and `closePluginPopover` of `state/plugins/actions`: they answer in memory and keep a log of the replies.
//!
//! Changes from Ardia:
//! - The `show_*` and `open_*` methods are the local controls of the proof route: they stand in for a plugin that
//!   asks (`channelUi.ts:168-181`) and for a press on its toolbar item (`PluginToolbarItems.tsx:53-57`).
//! - `QuickPickItem` has no `detail` field in Ardia (pluginProtocol.ts:10), so this port has none either.

use crate::plugins::surface_kit::fixture::WINDOW;

/// `QuickPickItem` (pluginProtocol.ts:10).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickPickItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<&'static str>,
    pub badge: Option<String>,
    pub keywords: Vec<String>,
    pub picked: bool,
}

/// `QuickPickOptions` (pluginProtocol.ts:11).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickPickOptions {
    pub title: Option<String>,
    pub placeholder: Option<String>,
    pub can_pick_many: bool,
}

/// `InputBoxOptions` (pluginProtocol.ts:12).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputBoxOptions {
    pub title: String,
    pub message: Option<String>,
    pub placeholder: Option<String>,
    pub value: Option<String>,
    pub password: bool,
    pub confirm_title: Option<String>,
}

/// `QuickPickRequest` (surfaces.ts:16).
#[derive(Clone, Debug, PartialEq)]
pub struct QuickPickRequest {
    pub id: String,
    pub plugin: &'static str,
    pub window_id: &'static str,
    pub items: Vec<QuickPickItem>,
    pub options: QuickPickOptions,
}

/// `InputBoxRequest` (surfaces.ts:17).
#[derive(Clone, Debug, PartialEq)]
pub struct InputBoxRequest {
    pub id: String,
    pub plugin: &'static str,
    pub window_id: &'static str,
    pub options: InputBoxOptions,
}

/// `CommandView` (surfaces.ts:15).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandView {
    pub plugin: &'static str,
    pub command: &'static str,
    pub view_id: &'static str,
    pub title: String,
    pub icon: &'static str,
}

/// `Anchor`: the rect of the toolbar item in window points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// `Popover` (surfaces.ts:14).
#[derive(Clone, Debug, PartialEq)]
pub struct Popover {
    pub plugin: &'static str,
    pub item_id: &'static str,
    pub view_id: &'static str,
    pub anchor: Anchor,
}

/// The plugin store of one window, as the overlays read it.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginOverlayFixture {
    pub window_id: &'static str,
    /// `usePluginWindowEligible`: whether plugin surfaces may show in this window.
    pub eligible: bool,
    pub quick_pick: Option<QuickPickRequest>,
    pub input_box: Option<InputBoxRequest>,
    pub command_view: Option<CommandView>,
    pub popover: Option<Popover>,
    /// The answers the plugins got, oldest first.
    pub replies: Vec<String>,
    seq: u32,
}

/// The fixture at launch: a single-choice quick pick is open, so `RIA_OPEN=plugin-quick-pick` shows one.
pub fn plugin_overlay_fixture() -> PluginOverlayFixture {
    let mut f = PluginOverlayFixture {
        window_id: WINDOW,
        eligible: true,
        quick_pick: None,
        input_box: None,
        command_view: None,
        popover: None,
        replies: Vec::new(),
        seq: 0,
    };
    f.show_quick_pick(false);
    f
}

/// `usePluginTitle`: the title of the manifest of `plugin`.
pub fn plugin_title(plugin: &str) -> Option<&'static str> {
    match plugin {
        "notes" => Some("Notes"),
        "reader" => Some("Reader"),
        _ => None,
    }
}

fn item(
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    icon: Option<&'static str>,
    badge: Option<&str>,
    keywords: &[&str],
) -> QuickPickItem {
    QuickPickItem {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.map(Into::into),
        icon,
        badge: badge.map(Into::into),
        keywords: keywords.iter().map(|k| (*k).into()).collect(),
        picked: false,
    }
}

fn notes() -> Vec<QuickPickItem> {
    vec![
        item(
            "n1",
            "Weekly plan",
            Some("Edited today"),
            Some("doc.text"),
            Some("Pinned"),
            &["todo"],
        ),
        item(
            "n2",
            "Reading list",
            Some("12 links"),
            Some("book"),
            None,
            &["articles"],
        ),
        item(
            "n3",
            "Trip to Lisbon",
            Some("Edited yesterday"),
            Some("airplane"),
            None,
            &["travel"],
        ),
        item(
            "n4",
            "Recipe ideas",
            None,
            Some("star"),
            None,
            &["food", "cooking"],
        ),
        item(
            "n5",
            "Meeting notes",
            Some("Team sync"),
            Some("person.2"),
            Some("Shared"),
            &[],
        ),
        item(
            "n6",
            "Gift ideas",
            None,
            Some("sparkles"),
            None,
            &["birthday"],
        ),
        item(
            "n7",
            "Book quotes",
            Some("From Reader"),
            Some("doc.plaintext"),
            None,
            &[],
        ),
        item(
            "n8",
            "Workout log",
            Some("Edited last week"),
            Some("clock"),
            None,
            &["gym"],
        ),
        item("n9", "Garden plan", None, Some("sun"), None, &["plants"]),
        item(
            "n10",
            "Podcast list",
            Some("8 shows"),
            Some("mic"),
            None,
            &["audio"],
        ),
        item("n11", "Movie night", None, Some("tv"), None, &["films"]),
        item(
            "n12",
            "Ideas inbox",
            Some("Unsorted"),
            Some("folder"),
            Some("New"),
            &[],
        ),
    ]
}

fn tags() -> Vec<QuickPickItem> {
    let mut tags = vec![
        item("t1", "Work", None, Some("hammer"), None, &["job"]),
        item("t2", "Personal", None, Some("person"), None, &["home"]),
        item(
            "t3",
            "Read later",
            Some("Reader queue"),
            Some("bookmark"),
            None,
            &[],
        ),
        item(
            "t4",
            "Research",
            None,
            Some("magnifyingglass"),
            None,
            &["study"],
        ),
        item("t5", "Shopping", None, Some("star"), Some("3"), &["buy"]),
        item(
            "t6",
            "Archive",
            Some("Hidden from lists"),
            Some("archivebox"),
            None,
            &[],
        ),
    ];
    tags[0].picked = true;
    tags[2].picked = true;
    tags
}

impl PluginOverlayFixture {
    fn next_id(&mut self, kind: &str) -> String {
        self.seq += 1;
        format!("{kind}-{}", self.seq)
    }

    /// `showPluginQuickPick`: the notes plugin asks for one note, or for tags with `many`.
    pub fn show_quick_pick(&mut self, many: bool) {
        let id = self.next_id("pick");
        let (items, options) = if many {
            let options = QuickPickOptions {
                title: Some("Tag this page".into()),
                placeholder: Some("Search tags".into()),
                can_pick_many: true,
            };
            (tags(), options)
        } else {
            let options = QuickPickOptions {
                title: Some("Open note".into()),
                placeholder: None,
                can_pick_many: false,
            };
            (notes(), options)
        };
        self.quick_pick = Some(QuickPickRequest {
            id,
            plugin: "notes",
            window_id: self.window_id,
            items,
            options,
        });
    }

    /// `showPluginInputBox`: the notes plugin asks for a name, or for a password with `password`.
    pub fn show_input_box(&mut self, password: bool) {
        let id = self.next_id("input");
        let options = if password {
            InputBoxOptions {
                title: "Sign in to Notes Sync".into(),
                message: Some("Enter the password of your sync account.".into()),
                placeholder: Some("Password".into()),
                value: None,
                password: true,
                confirm_title: Some("Sign In".into()),
            }
        } else {
            InputBoxOptions {
                title: "Rename note".into(),
                message: None,
                placeholder: Some("Note name".into()),
                value: Some("Weekly plan".into()),
                password: false,
                confirm_title: Some("Rename".into()),
            }
        };
        self.input_box = Some(InputBoxRequest {
            id,
            plugin: "notes",
            window_id: self.window_id,
            options,
        });
    }

    /// `openPluginCommandView`: the compose command of the notes plugin.
    pub fn open_command_view(&mut self) {
        self.command_view = Some(CommandView {
            plugin: "notes",
            command: "compose",
            view_id: "compose",
            title: "New note".into(),
            icon: "pencil",
        });
    }

    /// A press on the toolbar item of the reader plugin at `anchor`.
    pub fn open_popover(&mut self, anchor: Anchor) {
        self.popover = Some(Popover {
            plugin: "reader",
            item_id: "reader.toolbar",
            view_id: "parts",
            anchor,
        });
    }

    /// `resolveQuickPick`: `None` is a cancellation. An answer to a request that is no longer open does nothing.
    pub fn resolve_quick_pick(&mut self, id: &str, picked: Option<Vec<String>>) {
        if self.quick_pick.as_ref().is_none_or(|r| r.id != id) {
            return;
        }
        self.quick_pick = None;
        self.replies.push(match picked {
            Some(ids) => format!("{id}: picked [{}]", ids.join(", ")),
            None => format!("{id}: cancelled"),
        });
    }

    /// `resolveInputBox`: `None` is a cancellation.
    pub fn resolve_input_box(&mut self, id: &str, value: Option<String>) {
        if self.input_box.as_ref().is_none_or(|r| r.id != id) {
            return;
        }
        let password = self.input_box.take().is_some_and(|r| r.options.password);
        self.replies.push(match value {
            Some(_) if password => format!("{id}: answered (hidden)"),
            Some(v) => format!("{id}: answered “{v}”"),
            None => format!("{id}: cancelled"),
        });
    }

    /// `closePluginCommandView`.
    pub fn close_command_view(&mut self) {
        self.command_view = None;
    }

    /// `closePluginPopover`.
    pub fn close_popover(&mut self) {
        self.popover = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_answer_does_nothing_and_a_password_stays_hidden() {
        let mut f = plugin_overlay_fixture();
        let first = f.quick_pick.as_ref().unwrap().id.clone();
        f.show_quick_pick(true);
        f.resolve_quick_pick(&first, None);
        assert!(
            f.quick_pick.is_some(),
            "the old request ID no longer answers"
        );
        let id = f.quick_pick.as_ref().unwrap().id.clone();
        f.resolve_quick_pick(&id, Some(vec!["t1".into()]));
        assert_eq!(f.quick_pick, None);
        f.show_input_box(true);
        let id = f.input_box.as_ref().unwrap().id.clone();
        f.resolve_input_box(&id, Some("secret".into()));
        assert!(f.replies.iter().all(|r| !r.contains("secret")));
        assert_eq!(f.replies.len(), 2);
    }
}
