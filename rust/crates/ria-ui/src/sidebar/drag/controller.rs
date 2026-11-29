// Ported from ardia apps/browser/src/components/sidebar/dragController.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The controller of a sidebar drag (`dragController.ts`): it begins a drag from a row or a tile, follows the
//! pointer, switches the profile on a hold, and applies the drop when the press ends.
//!
//! Changes from Ardia:
//! - `DragGeometry`, `DragTargeting` and `DragController` are one struct; `geometry.rs` and `targeting.rs` hold
//!   the methods of the first two parts.
//! - Measuring is synchronous: [`DragWorld`] gives the frames that the views reported. A newer drag can not start
//!   while a measure runs, so there is no measure token.
//! - Every timer (folder hold, split hold, profile hold, edge hold, auto-scroll, the springs) is a deadline on the
//!   controller's clock in milliseconds. [`DragController::advance`] fires them, and
//!   [`DragController::next_wake`] says when to call it next.
//! - `setGhost` and `setDragPicture` are not callbacks: the view reads [`DragController::ghost`]. The window tab
//!   drag of `state/drag/tabDrag` draws its own picture from the store.
//! - `dropTabsInProfile` relabels the moved sequence with the ids of the placed tabs in Ardia; here the store gets
//!   the sequence with the drop and places it.

use std::rc::Rc;

use ria_state::drag::Drop;
use ria_state::pins::TabPlacement;

use super::geometry::{DragMarks, DragSession, new_drag_session};
use super::items::ItemMap;
use super::model::{
    Applied, DragNote, DragStore, DragWorld, EDGE, EntryKind, Frame, Ghost, HopBy, Item, ItemSpec,
    Kind, NO_DROP, SCROLL_TICK_MS, SECTIONS, Section, SplitAdopted, TailPlace, Value, boxed,
    entry_key, slide, slide_to, tab_cell, tail_key,
};
use super::profiles::{EDGE_HOLD_MS, Edge, HeldTimer, ProfileTargets, edge_at, edge_step};
use crate::ui::theme::layout;

/// The regions that a drag measures.
pub const REGIONS: [&str; 4] = ["tiles", "pinnedGroups", "list", "folder"];

/// The frame of a source that was not measured (`dragController.ts:81`).
const UNMEASURED: (f32, f32) = (176.0, 33.0);

/// The controller of the sidebar drag (`DragController`, `dragController.ts:24`).
pub struct DragController<St: DragStore, W: DragWorld> {
    pub store: St,
    pub world: W,
    pub items: ItemMap,
    /// The offset of the list's scroll view.
    pub scroll_y: f32,
    /// Whether the list has a scroll view to auto-scroll.
    pub scrolls: bool,
    /// The offset that the auto-scroll asks the scroll view to take.
    pub scroll_to: Option<f32>,
    pub tiles_fixed: bool,
    pub tiles_room: f32,
    pub split_view: bool,
    pub split_hold_ms: f64,
    /// The ghost that the view draws (`setGhost`).
    pub ghost: Option<Ghost>,
    pub marks: DragMarks,
    pub profiles: ProfileTargets,
    pub edges: HeldTimer<Edge>,
    /// The profile that the sidebar shows.
    pub profile: Option<String>,
    /// The clock in milliseconds.
    pub now: f64,
    /// Where the last ghost landed (`landed`, a dev record in Ardia).
    pub landed: Option<(String, f32, f32)>,
    pub(super) session: Option<DragSession>,
    pub(super) root_frame: Frame,
    /// The token of the landing slide (`token`); 0 is none.
    token: u64,
    landing: Option<u64>,
    arriving: Option<(String, f32)>,
    pub(super) room: bool,
}

impl<St: DragStore, W: DragWorld> DragController<St, W> {
    pub fn new(store: St, world: W) -> DragController<St, W> {
        let split_view = store.settings().split_view;
        DragController {
            store,
            world,
            items: ItemMap::default(),
            scroll_y: 0.0,
            scrolls: false,
            scroll_to: None,
            tiles_fixed: true,
            tiles_room: f32::INFINITY,
            split_view,
            split_hold_ms: super::model::SPLIT_HOLD_MS,
            ghost: None,
            marks: DragMarks::default(),
            profiles: ProfileTargets::default(),
            edges: HeldTimer::new(EDGE_HOLD_MS),
            profile: None,
            now: 0.0,
            landed: None,
            session: None,
            root_frame: Frame::default(),
            token: 0,
            landing: None,
            arriving: None,
            room: false,
        }
    }

    /// The running session, for a view or a test.
    pub fn session(&self) -> Option<&DragSession> {
        self.session.as_ref()
    }

    /// `create` (`dragController.ts:27-33`): a new item; a split that arrives slides its gap to 0.
    pub fn create(&mut self, key: &str, spec: ItemSpec) -> Rc<Item> {
        let arriving = self.arriving.take_if(|(k, _)| k == key);
        let item = Item::new(key, spec, arriving.as_ref().map_or(0.0, |a| a.1));
        if arriving.is_some() {
            slide_to(&item.gap, self.now, 0.0);
        }
        Rc::new(item)
    }

    /// `splitShift` (`dragController.ts:35-43`): how far the split target shows from where it lands.
    fn split_shift(&self, target_key: Option<&str>) -> f32 {
        let target = target_key.and_then(|k| self.items.get(k));
        let source = self.drag().sources.first();
        let (Some(target), Some(source)) = (target, source) else {
            return 0.0;
        };
        let (Some(tf), Some(sf)) = (target.frame.get(), source.frame.get()) else {
            return 0.0;
        };
        if self.crossed() {
            return 0.0;
        }
        let shown = self.shown(&target).y;
        let natural = self.at(Some(tf), self.still(&target)).map_or(0.0, |f| f.y);
        let leaving = if sf.y < tf.y && source.section() != Section::Folder {
            sf.h + layout::row_gap()
        } else {
            0.0
        };
        shown - (natural - leaving)
    }

    /// `settleSplit` (`dragController.ts:45-53`): the split row settles from its shift to 0.
    fn settle_split(&mut self, tab_id: &str, from: f32) {
        let id = if from != 0.0 {
            self.store.split_id_of(tab_id)
        } else {
            None
        };
        let Some(id) = id else { return };
        let key = entry_key(EntryKind::Split, &id);
        match self.items.get(&key) {
            None => self.arriving = Some((key, from)),
            Some(row) => {
                row.gap.set(from);
                slide_to(&row.gap, self.now, 0.0);
            }
        }
    }

    /// `active`: a drag with sources runs.
    pub fn active(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.sources.is_empty())
    }

    fn unique_tabs(sources: &[Rc<Item>]) -> Vec<String> {
        let mut tabs: Vec<String> = Vec::new();
        for id in sources.iter().flat_map(|s| s.tab_ids()) {
            if !tabs.contains(&id) {
                tabs.push(id);
            }
        }
        tabs
    }

    fn set_active(&mut self) {
        self.items.set_active(self.active());
    }

    /// `begin` (`dragController.ts:59-103`).
    pub fn begin(&mut self, key: &str, x: f32, y: f32) {
        let Some(item) = self.items.get(key) else {
            return;
        };
        if item.is_tail() {
            return;
        }
        let lead = tab_cell(&item)
            .then(|| item.tab_ids().into_iter().next())
            .flatten();
        let moving = lead.map(|l| self.store.tabs_moving(&l)).unwrap_or_default();
        let sources: Vec<Rc<Item>> = if moving.len() > 1 {
            self.items
                .values()
                .into_iter()
                .filter(|i| tab_cell(i) && i.tab_ids().iter().any(|id| moving.contains(id)))
                .collect()
        } else {
            vec![item.clone()]
        };
        self.stop_timers();
        let mut session = new_drag_session(sources, (x, y), self.scroll_y);
        self.store.note(DragNote::Began);
        session.shown = self.profile.clone();
        let crossing = session
            .sources
            .iter()
            .all(|i| tab_cell(i) && i.section() != Section::Folder);
        let tabs = Self::unique_tabs(&session.sources);
        session.home = if crossing {
            self.store.drag_home(&tabs)
        } else {
            None
        };
        self.token += 1;
        self.store.suppress_hover(true);
        session.escapable = true;
        self.store.capture_escape(true);
        if tab_cell(&item) {
            let single = (session.sources.len() == 1)
                .then(|| item.tab_ids().into_iter().next())
                .flatten();
            self.store.begin_tab_drag(single.as_deref(), &tabs);
        }
        self.session = Some(session);
        self.set_active();
        self.measure_all();
        let frame = item
            .frame
            .get()
            .unwrap_or(Frame::new(x, y, UNMEASURED.0, UNMEASURED.1));
        let grab = (x - frame.x, y - frame.y);
        let height = if boxed(&item) {
            frame
                .h
                .min(item.header_frame.get().map_or(UNMEASURED.1, |h| h.h))
        } else {
            frame.h
        };
        let root = self.root_frame;
        let ghost = Ghost {
            item: item.clone(),
            count: tabs.len(),
            width: frame.w,
            height,
            grab,
            position: Rc::new((Value::new(frame.x - root.x), Value::new(frame.y - root.y))),
            landing: false,
        };
        let s = self.drag_mut();
        s.grab = grab;
        s.ghost = Some(ghost.clone());
        for src in s.sources.iter().filter(|s| !s.is_tile()) {
            src.size
                .set(src.frame.get().map_or(0.0, |f| f.h) + layout::row_gap());
        }
        let keys = s.sources.iter().map(|s| s.key.clone()).collect();
        self.marks.landing = None;
        self.marks.sources = keys;
        self.ghost = Some(ghost);
        if boxed(&item) && !item.collapsed() {
            self.marks.folded = Some(item.key.clone());
        }
        self.move_room();
        let s = self.drag_mut();
        s.measured = true;
        let (px, py) = s.pointer;
        self.move_to(px, py);
    }

    /// `beginExternal` (`dragController.ts:105-119`): a drag of tabs from another window, with a count and no
    /// ghost.
    pub fn begin_external(&mut self, count: usize, x: f32, y: f32) {
        if self.active() && self.drag().external == 0 {
            return;
        }
        self.reset();
        self.ghost = None;
        let external = self.create("external", ItemSpec::new(Kind::Row, Section::List, &[]));
        let mut session = new_drag_session(vec![external], (x, y), self.scroll_y);
        self.store.note(DragNote::Began);
        session.shown = self.profile.clone();
        session.external = count.max(1);
        self.token += 1;
        self.store.suppress_hover(true);
        self.session = Some(session);
        self.set_active();
        self.measure_all();
        self.marks.landing = None;
        self.drag_mut().measured = true;
        self.move_to(x, y);
    }

    /// `finishExternal` (`dragController.ts:121-129`): the placement of a committed external drop.
    pub fn finish_external(&mut self, commit: bool) -> Option<TabPlacement> {
        let session = self.session.as_ref().filter(|s| s.external > 0)?;
        let drop = if session.measured {
            session.drop.clone()
        } else {
            NO_DROP
        };
        self.reset();
        self.token = 0;
        self.marks.landing = None;
        match drop.drop {
            Drop::Tabs { placement } if commit => Some(placement),
            _ => None,
        }
    }

    /// `tilesLaidOut` (`dragController.ts:131-137`): the tiles moved; measure them again.
    pub fn tiles_laid_out(&mut self) {
        let frame = self.world.region("tiles");
        let Some(s) = self.session.as_mut() else {
            return;
        };
        s.set_region("tiles", frame);
        self.retarget();
    }

    /// `measureAll` (`dragController.ts:139-160`): every frame of the sidebar in one pass.
    fn measure_all(&mut self) {
        let scroll_y = self.scroll_y;
        if let Some(root) = self.world.root() {
            self.root_frame = root;
        }
        let viewport = self.world.viewport();
        let items = self.items.values();
        for i in &items {
            let (frame, header) = self.world.item_frames(&i.key);
            i.frame.set(frame);
            i.header_frame.set(header);
        }
        let regions: Vec<_> = REGIONS.iter().map(|n| (*n, self.world.region(n))).collect();
        let profiles = self
            .drag()
            .home
            .is_some()
            .then(|| self.world.profile_targets());
        let s = self.drag_mut();
        s.viewport = viewport;
        s.start_scroll_y = scroll_y;
        for (name, frame) in regions {
            s.set_region(name, frame);
        }
        s.grid_base = if items.iter().any(|i| i.is_tile()) {
            s.region("tiles")
        } else {
            None
        };
        s.grid_growth = 0.0;
        if let Some(frames) = profiles {
            self.profiles.use_frames(frames);
        }
    }

    /// `profileShown` (`dragController.ts:162-173`): the sidebar shows another profile.
    pub fn profile_shown(&mut self, profile_id: &str) {
        self.profile = Some(profile_id.to_owned());
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if s.shown.as_deref() == Some(profile_id) {
            return;
        }
        let was = s.shown.replace(profile_id.to_owned());
        if was.is_none() {
            return;
        }
        if s.home.is_none() && s.external == 0 {
            return self.abandon();
        }
        if s.home.is_some() {
            let by = s
                .hopping
                .as_ref()
                .filter(|(id, _)| id == profile_id)
                .map(|(_, by)| *by);
            self.store.note(DragNote::ProfileSwitch(by));
        }
        self.drag_mut().hopping = None;
        self.remeasure();
    }

    /// `abandon` (`dragController.ts:175-181`).
    pub fn abandon(&mut self) {
        if !self.active() || self.drag().external > 0 {
            return;
        }
        self.end(false);
        self.token = 0;
        self.marks.landing = None;
        self.ghost = None;
    }

    /// `remeasure` (`dragController.ts:183-198`): a crossed drag measures the profile that shows.
    fn remeasure(&mut self) {
        self.stop_timers();
        self.stop_room();
        for i in self.items.values() {
            i.gap.set(0.0);
        }
        let s = self.drag_mut();
        s.measured = false;
        s.gap_key = None;
        s.pitch = 0.0;
        s.into = None;
        s.drop_key = None;
        s.drop = NO_DROP;
        s.over_profile = None;
        s.region_frames.clear();
        s.closed_in_frames = s
            .home
            .as_ref()
            .is_some_and(|h| s.shown.as_deref() == Some(h.profile_id.as_str()));
        s.measures += 1;
        self.marks.clear_targets();
        self.measure_all();
        let s = self.drag_mut();
        s.measured = true;
        let (x, y) = s.pointer;
        self.move_to(x, y);
    }

    /// `aimProfile` (`dragController.ts:200-212`): hold over another profile icon.
    fn aim_profile(&mut self, x: f32, y: f32) {
        let over = if self.drag().home.is_some() {
            self.profiles.under(x, y)
        } else {
            None
        };
        let shown = self.drag().shown.clone();
        self.drag_mut().over_profile = over.clone();
        self.marks.over_profiles = over.is_some();
        self.profiles
            .timer
            .hold(over.filter(|o| Some(o) != shown.as_ref()), self.now);
        self.marks.profile_hold = self.profiles.timer.held().cloned();
    }

    /// The profile icon was held (`aimProfile`'s `onHeld`).
    fn hop_icon(&mut self, id: String) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        let Some(home) = s.home.clone() else { return };
        if s.shown.as_deref() == Some(id.as_str()) {
            return;
        }
        s.hopping = Some((id.clone(), HopBy::Icon));
        self.store.haptic_tick();
        self.store.switch_profile(&home.window_id, &id);
    }

    /// `aimEdge` (`dragController.ts:214-228`): hold in the edge band of the sidebar.
    fn aim_edge(&mut self, x: f32, y: f32) {
        let root = self.root_frame;
        let s = self.drag();
        let side = if s.home.is_some() && s.over_profile.is_none() {
            edge_at(root, x, y)
        } else {
            None
        };
        let beside = match (&side, s.edge_spent || side.is_none(), &s.shown) {
            (Some(side), false, Some(shown)) => self.store.profile_beside(shown, edge_step(*side)),
            _ => None,
        };
        let s = self.drag_mut();
        if side.is_none() {
            s.edge_spent = false;
        }
        s.edge = side;
        self.edges.hold(side.filter(|_| beside.is_some()), self.now);
        self.marks.edge_hold = self.edges.held().copied();
    }

    /// The edge band was held (`aimEdge`'s `onHeld`).
    fn hop_edge(&mut self, held: Edge) {
        let Some(s) = self.session.as_ref() else {
            return;
        };
        let (Some(home), Some(shown)) = (s.home.clone(), s.shown.clone()) else {
            return;
        };
        let Some(next) = self.store.profile_beside(&shown, edge_step(held)) else {
            return;
        };
        let s = self.drag_mut();
        s.edge_spent = true;
        s.hopping = Some((next.clone(), HopBy::Edge));
        self.store.haptic_tick();
        self.store.switch_profile(&home.window_id, &next);
    }

    /// `move` (`dragController.ts:230-240`): the pointer moved to window point (`x`, `y`).
    pub fn move_to(&mut self, x: f32, y: f32) {
        if let Some(s) = self.session.as_mut() {
            s.pointer = (x, y);
        }
        self.store.update_tab_drag(x, y);
        let Some(s) = self.session.as_ref() else {
            return;
        };
        if !s.measured || (s.ghost.is_none() && s.external == 0) {
            return;
        }
        if let Some(ghost) = &s.ghost {
            let gx = self.ghost_x(x);
            ghost.position.0.set(gx);
            ghost.position.1.set(y - s.grab.1 - self.root_frame.y);
        }
        self.aim_profile(x, y);
        self.aim_edge(x, y);
        let over = self.drag().over_profile.is_some();
        self.auto_scroll(if over { None } else { Some(y) });
        self.retarget();
    }

    /// `interrupt`: the press was taken away.
    pub fn interrupt(&mut self) {
        self.end_with(false, true);
    }

    /// `end` (`dragController.ts:246-313`).
    pub fn end(&mut self, commit: bool) {
        self.end_with(commit, false);
    }

    fn end_with(&mut self, commit: bool, interrupted: bool) {
        if self.session.as_ref().is_some_and(|s| s.external > 0) {
            self.finish_external(false);
            return;
        }
        if !self.active() {
            self.store.end_held_tab_press(&[]);
            return;
        }
        let session = self.drag().clone();
        let DragSession {
            sources,
            drop,
            ghost,
            measured,
            into,
            home,
            shown,
            over_profile,
            gap_key,
            ..
        } = &session;
        let crossed = home
            .as_ref()
            .is_some_and(|h| shown.as_deref() != Some(h.profile_id.as_str()));
        let to_icon = home
            .as_ref()
            .zip(over_profile.as_ref())
            .filter(|(h, o)| commit && *measured && **o != h.profile_id)
            .map(|(_, o)| o.clone());
        let elsewhere = crossed || to_icon.is_some();
        let split_drop = if commit && to_icon.is_none() {
            self.store.end_tab_drag()
        } else {
            self.store.cancel_tab_drag();
            false
        };
        let left_panel = sources
            .first()
            .is_some_and(|s| s.section() == Section::Folder)
            && self.marks.folder_away;
        let folded = self.marks.folded.clone();
        let source = &sources[0];
        let lands = !split_drop
            && !elsewhere
            && *measured
            && ghost.is_some()
            && sources.len() == 1
            && !source.is_tile()
            && source.section() != Section::Folder
            && into.is_none()
            && !matches!(drop.drop, Drop::Split { .. } | Drop::Folder { .. });
        let spot = if lands {
            self.landing_spot(if commit {
                drop.drop.clone()
            } else {
                Drop::None
            })
        } else {
            None
        };
        let dragged: Vec<String> = sources.iter().flat_map(|i| i.tab_ids()).collect();
        let dropped = commit && !split_drop && *measured && !sources.is_empty();
        let mut settled: Option<(String, f32)> = None;
        if dropped && drop.is_none() && to_icon.is_none() {
            self.store.note(DragNote::WithoutDrop);
        }
        if let (Some(home), Some(icon)) = (home, &to_icon) {
            self.store.apply_drop(Applied::InProfile {
                tab_ids: dragged.clone(),
                profile: icon.clone(),
                drop: NO_DROP,
                from: home.profile_id.clone(),
                icon: true,
            });
        } else if let (Some(home), true) = (home, crossed) {
            if dropped && drop.tabs().is_some() {
                self.store.apply_drop(Applied::InProfile {
                    tab_ids: dragged.clone(),
                    profile: shown.clone().unwrap_or_default(),
                    drop: drop.clone(),
                    from: home.profile_id.clone(),
                    icon: false,
                });
            } else if !split_drop && !interrupted {
                self.store.switch_profile(&home.window_id, &home.profile_id);
            }
        } else if let (true, Drop::Split { target_id, side }) = (dropped, &drop.drop) {
            let shift = self.split_shift(self.marks.split.as_ref().map(|s| s.key.as_str()));
            let made = self.store.apply_drop(Applied::Split {
                tab_id: dragged[0].clone(),
                target_id: target_id.clone(),
                side: *side,
            });
            if made.is_some() {
                settled = Some((dragged[0].clone(), shift));
                let name = if *side == ria_state::drag::SplitDropSide::Left {
                    "split_left"
                } else {
                    "split_right"
                };
                self.store.note(DragNote::Drop(name));
            }
            match made {
                Some(SplitAdopted::Row) => self.store.note(DragNote::Drop("split_pinned")),
                Some(SplitAdopted::List) => self.store.note(DragNote::Drop("split_unpinned")),
                _ => {}
            }
        } else if dropped {
            let kind = if self.marks.tile.is_some() {
                Some("tile")
            } else if gap_key.is_some() {
                Some("gap")
            } else {
                None
            };
            if let Some(kind) = kind.filter(|_| !drop.is_none()) {
                self.store.note(DragNote::Drop(kind));
            }
            self.store.apply_drop(Applied::Tabs {
                tab_ids: dragged.clone(),
                drop: drop.clone(),
            });
        }
        self.reset();
        if let Some((tab, shift)) = settled {
            self.settle_split(&tab, shift);
        }
        self.store.end_held_tab_press(&dragged);
        if left_panel {
            self.store.close_folder_panel();
        }
        let unfold = |marks: &mut DragMarks| {
            if folded.is_some() && marks.folded == folded {
                marks.folded = None;
            }
        };
        let (Some(at), Some(ghost)) = (spot, ghost.clone()) else {
            self.token = 0;
            self.marks.landing = None;
            self.ghost = None;
            unfold(&mut self.marks);
            return;
        };
        self.token += 1;
        self.marks.landing = Some(ghost.item.key.clone());
        self.landed = Some((ghost.item.key.clone(), at.0, at.1));
        let root = self.root_frame;
        ghost.position.0.spring_to(self.now, at.0 - root.x, slide());
        ghost.position.1.spring_to(self.now, at.1 - root.y, slide());
        self.ghost = Some(Ghost {
            landing: true,
            ..ghost
        });
        self.landing = Some(self.token);
    }

    /// The landing slide came to rest (`done`, `dragController.ts:300-306`).
    fn landed_done(&mut self, token: u64) {
        let folded = self.marks.folded.clone();
        if folded.is_some() {
            self.marks.folded = None;
        }
        if self.token != token {
            return;
        }
        self.token = 0;
        self.marks.landing = None;
        self.ghost = None;
    }

    /// `stopTimers` (`dragController.ts:315-321`).
    fn stop_timers(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.scroll = None;
        }
        self.clear_hold();
        self.clear_split_hold();
        self.profiles.timer.release();
        self.edges.release();
    }

    /// `reset` (`dragController.ts:323-337`).
    fn reset(&mut self) {
        let now = self.now;
        self.stop_room();
        self.stop_timers();
        for i in self.items.values() {
            i.gap.set(0.0);
        }
        let session = self.session.take();
        for i in session.iter().flat_map(|s| &s.sources) {
            i.size.stop(now);
        }
        self.set_active();
        if session.is_some_and(|s| s.escapable) {
            self.store.capture_escape(false);
        }
        self.store.suppress_hover(false);
        self.marks.sources.clear();
        self.marks.clear_targets();
        self.marks.profile_hold = None;
        self.marks.over_profiles = false;
        self.marks.edge_hold = None;
    }

    /// `landingSpot` (`dragController.ts:339-366`): where the ghost slides to, in window points.
    fn landing_spot(&self, drop: Drop) -> Option<(f32, f32)> {
        let s = self.drag();
        let source = &s.sources[0];
        if let Drop::Tabs { placement } = &drop
            && placement.pinned
            && placement.row != Some(true)
        {
            return None;
        }
        let target = s
            .gap_key
            .as_deref()
            .filter(|_| drop != Drop::None)
            .and_then(|k| self.items.get(k));
        let reference = target.clone().unwrap_or_else(|| source.clone());
        let top = reference.frame.get()?.y;
        let now = self.now;
        let items = self.items.values();
        let mut closing: f32 = items
            .iter()
            .filter(|i| {
                i.frame.get().is_some_and(|f| {
                    i.section() != Section::Tiles && (Rc::ptr_eq(i, &reference) || f.y < top)
                })
            })
            .map(|i| i.gap.get(now))
            .sum();
        let parent = source.parent_group();
        let group = parent
            .as_deref()
            .and_then(|g| self.items.get(&entry_key(EntryKind::Group, g)));
        let inside_group = parent.as_deref().is_some_and(|g| {
            reference.parent_group().as_deref() == Some(g)
                || reference.key == tail_key(TailPlace::Group(g))
        });
        let emptied = group.as_ref().is_some_and(|g| {
            !inside_group
                && g.tab_ids().iter().all(|id| source.tab_ids().contains(id))
                && g.frame.get().is_some_and(|f| f.y < top)
                && !Rc::ptr_eq(g, &reference)
        });
        if !emptied
            && !Rc::ptr_eq(source, &reference)
            && source.frame.get().is_some_and(|f| f.y < top)
        {
            closing += source.size.get(now);
        }
        let container = if reference.is_tail() {
            items.iter().find(|i| {
                !Rc::ptr_eq(i, source)
                    && !i.is_tail()
                    && i.frame.get().is_some()
                    && i.section() == reference.section()
                    && i.parent_group() == reference.parent_group()
            })
        } else {
            Some(&reference)
        };
        if target.is_none() {
            return self
                .at(source.frame.get(), self.still(source))
                .map(|h| (h.x, h.y));
        }
        let f = self.world.item_frames(&reference.key).0?;
        let gone = if emptied {
            group.and_then(|g| self.world.item_frames(&g.key).0)
        } else {
            None
        };
        let x = container.and_then(|c| c.frame.get()).map_or(f.x, |c| c.x);
        let tail = if reference.is_tail() {
            layout::row_gap()
        } else {
            0.0
        };
        Some((
            x,
            f.y - closing - gone.map_or(0.0, |g| g.h + layout::row_gap()) + tail,
        ))
    }

    /// `autoScroll` (`dragController.ts:368-382`): the list scrolls in the 28 point band at the viewport's edge.
    fn auto_scroll(&mut self, y: Option<f32>) {
        let now = self.now;
        let s = self.drag_mut();
        let speed = match (s.viewport, y) {
            (Some(v), Some(y)) if y < v.y + EDGE => -((v.y + EDGE - y) / 4.0).ceil(),
            (Some(v), Some(y)) if y > v.y + v.h - EDGE => ((y - (v.y + v.h - EDGE)) / 4.0).ceil(),
            _ => 0.0,
        };
        let running = s.scroll.filter(|(v, _)| *v == speed);
        s.scroll = None;
        if speed == 0.0 || !self.scrolls {
            return;
        }
        // A new speed starts its interval over, as `setInterval` does.
        let s = self.drag_mut();
        s.scroll = Some(running.unwrap_or((speed, now + SCROLL_TICK_MS)));
        if running.is_none() {
            s.scroll = Some((speed, now + SCROLL_TICK_MS));
        }
    }

    /// One tick of the auto-scroll.
    fn scroll_tick(&mut self, speed: f32) {
        let next = (self.scroll_y + speed).max(0.0);
        if next == self.scroll_y {
            return;
        }
        self.scroll_to = Some(next);
        self.scroll_y = next;
        self.retarget();
    }

    /// `ghostX` (`dragController.ts:384-390`): a boxed ghost keeps its home x.
    fn ghost_x(&self, x: f32) -> f32 {
        let s = self.drag();
        let left = x - s.grab.0 - self.root_frame.x;
        match s.sources.first() {
            Some(source) if boxed(source) => source
                .frame
                .get()
                .map_or(left, |home| home.x - self.root_frame.x),
            _ => left,
        }
    }

    /// Fires every timer due by `now` (milliseconds): the holds, the auto-scroll, the end of the room and the
    /// landing slide.
    pub fn advance(&mut self, now: f64) {
        self.now = now;
        if self.room
            && self
                .items
                .values()
                .iter()
                .all(|i| !i.gap.moving(now) && !i.size.moving(now))
        {
            self.room = false;
            for i in self.items.values() {
                i.gap.settle(now);
                i.size.settle(now);
            }
        }
        if let Some(token) = self.landing
            && self
                .ghost
                .as_ref()
                .is_none_or(|g| !g.position.0.moving(now) && !g.position.1.moving(now))
        {
            self.landing = None;
            self.landed_done(token);
        }
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if s.hold.due.is_some_and(|due| due <= now) {
            s.hold.due = None;
            if !s.sources.is_empty() {
                s.hold.ready = s.hold.key.clone();
                self.retarget();
            }
        }
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if s.split_hold.due.is_some_and(|due| due <= now) {
            s.split_hold.due = None;
            s.split_hold.ready = true;
            self.retarget();
        }
        if let Some(id) = self.profiles.timer.fire(now) {
            self.marks.profile_hold = None;
            self.hop_icon(id);
        }
        if let Some(edge) = self.edges.fire(now) {
            self.marks.edge_hold = None;
            self.hop_edge(edge);
        }
        while let Some((speed, due)) = self
            .session
            .as_ref()
            .and_then(|s| s.scroll)
            .filter(|(_, due)| *due <= now)
        {
            if let Some(s) = self.session.as_mut() {
                s.scroll = Some((speed, due + SCROLL_TICK_MS));
            }
            self.scroll_tick(speed);
        }
    }

    /// When [`DragController::advance`] must run next, in milliseconds: a timer's deadline, or the next frame
    /// while a spring moves.
    pub fn next_wake(&self) -> Option<f64> {
        let now = self.now;
        let frame = now + SCROLL_TICK_MS;
        let springs = self.room
            || self.landing.is_some()
            || self
                .items
                .values()
                .iter()
                .any(|i| i.gap.moving(now) || i.size.moving(now));
        let s = self.session.as_ref();
        [
            springs.then_some(frame),
            s.and_then(|s| s.hold.due),
            s.and_then(|s| s.split_hold.due),
            s.and_then(|s| s.scroll.map(|(_, due)| due)),
            self.profiles.timer.due(),
            self.edges.due(),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
    }

    /// The items that the sections of [`DragWorld::source_items`] give, registered on the live page.
    pub fn register_world(&mut self) {
        for section in SECTIONS {
            for (key, spec) in self.world.source_items(section) {
                let item = self.create(&key, spec);
                self.items.set(item);
            }
        }
    }
}
