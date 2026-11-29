// Ported from ardia apps/browser/src/components/sidebar/Fold.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The fold of a block of rows (`Fold.tsx`), which the list and the live folders share. A fold opens and closes
//! its members over 150 ms (A-108). Kept rows, such as the active tab of a folded group, stay in place while the
//! other members fold away.
//!
//! Changes from Ardia:
//! - `useFold` runs a timing animation and tracks when it moves. Rune animates each change of layout and opacity
//!   itself, so [`fold`] only sets the open or closed values. The opacity moves on `curve.enter` over
//!   `SIDEBAR_MOTION.fold`. The layout moves on a spring of the same duration with no bounce, because Rune gives an
//!   element its layout motion as a spring; both ease out.
//! - The first paint lands at once, and the fold mounts with no transition, so the first mount does not move
//!   (`Fold.tsx:20-23`).
//! - Every member stays mounted while the block is folded, hidden and inert. Ardia unmounts the members that it
//!   does not keep once the fold settles.
//! - A row has a fixed height that the caller gives (`rowHeight`); `estimate`, the measuring path, `padTop`,
//!   `padBottom`, `indent` and `mountClosed` are not ported. A caller pads the fold from outside.
//! - The fold clips its members while open too, because Rune does not tell the view when a motion ends.

use rune::{El, Spring, Transition, col, el};

use crate::sidebar::kit::tokens::sidebar_motion;
use crate::ui::motion::curve;
use crate::ui::theme::layout;

/// One entry of a fold (`FoldEntry`, `Fold.tsx:36`).
pub struct FoldMember {
    pub key: String,
    pub node: El,
    /// A ghost of a row that left (`GhostSlot`). It draws over the members and takes no height of the fold.
    pub ghost: bool,
    /// The row stays in place while the block is folded (`keep`, `Fold.tsx:72`).
    pub kept: bool,
}

/// The layout spring of a fold: `SIDEBAR_MOTION.fold` with no bounce.
fn fold_spring() -> Spring {
    Spring::new(sidebar_motion::FOLD / 1000.0, 0.0)
}

/// The height, the bottom margin and the opacity of a member that folds (`Fold.tsx:78-98`): the row height, no
/// margin and full opacity when open; no height, a margin of minus the row gap and no opacity when closed.
pub fn member_fold(collapsed: bool, row_height: f32, gap: f32) -> (f32, f32, f32) {
    if collapsed {
        (0.0, -gap, 0.0)
    } else {
        (row_height, 0.0, 1.0)
    }
}

/// The height of the open members (`total`, `Fold.tsx:76-77`): each row that is not a ghost, with the row gap
/// between them.
pub fn fold_height(members: &[FoldMember], row_height: f32, gap: f32) -> f32 {
    let rows = members.iter().filter(|m| !m.ghost).count();
    rows as f32 * row_height + gap * rows.saturating_sub(1) as f32
}

/// `Fold` (`Fold.tsx:38-128`): the members of a block at `row_height` with the row gap between them, then the
/// footer. A folded block keeps its kept rows in place and folds each other member; with no kept row the whole
/// block folds. A folded member takes no pointer.
pub fn fold(
    key: &str,
    collapsed: bool,
    members: Vec<FoldMember>,
    row_height: f32,
    footer: Option<El>,
) -> El {
    let gap = layout::row_gap();
    let has_members = !members.is_empty();
    let open_height = fold_height(&members, row_height, gap);
    let folding = members.iter().any(|m| m.kept && !m.ghost);
    let fade = curve::ENTER.tween(sidebar_motion::FOLD);
    // The footer is a child of the same gap box as the members (`Fold.tsx:103`, `:127`).
    let footer = footer.map(|f| if has_members { f.mt(gap) } else { f });
    let slots = members.into_iter().map(
        |FoldMember {
             key,
             node,
             ghost,
             kept,
         }| {
            let slot = el().key(key).w_full();
            if ghost {
                return slot.absolute(0.0, 0.0).child(node);
            }
            if !folding || kept {
                return slot.h(row_height).child(node);
            }
            let (h, mb, opacity) = member_fold(collapsed, row_height, gap);
            let slot = slot
                .h(h)
                .mb(mb)
                .opacity(opacity)
                .opacity_motion(fade)
                .clip_rounded(0.0)
                .child(node);
            if collapsed { slot.inert() } else { slot }
        },
    );
    let members = col().w_full().gap(gap).children(slots);
    let block = col()
        .key(key.to_owned())
        .w_full()
        .motion(fold_spring())
        .transition(Transition::none());
    if folding {
        // The folded members shrink one by one; the kept rows hold the height.
        return block.child(members).children(footer);
    }
    if !collapsed {
        // Open, the members take `open_height`, so a ghost adds nothing.
        return block.child(members.h(open_height)).children(footer);
    }
    block
        .h(0.0)
        .opacity(0.0)
        .opacity_motion(fade)
        .clip_rounded(0.0)
        .inert()
        .child(members.h(open_height))
        .children(footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(key: &str, ghost: bool) -> FoldMember {
        FoldMember {
            key: key.into(),
            node: el(),
            ghost,
            kept: false,
        }
    }

    #[test]
    fn a_member_folds_its_height_margin_and_opacity_together() {
        assert_eq!(member_fold(false, 30.0, 2.0), (30.0, 0.0, 1.0));
        assert_eq!(member_fold(true, 30.0, 2.0), (0.0, -2.0, 0.0));
    }

    #[test]
    fn a_ghost_takes_no_height_of_the_fold() {
        let rows = [member("a", false), member("g", true), member("b", false)];
        assert_eq!(fold_height(&rows, 30.0, 2.0), 62.0);
        assert_eq!(fold_height(&[member("g", true)], 30.0, 2.0), 0.0);
    }
}
