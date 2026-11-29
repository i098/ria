// Ported from ardia apps/browser/src/components/onboarding/previews/Kit.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The drawing kit of the mock window: labels, glyphs, the tinted backdrop, window buttons, favicons, tab rows,
//! navigation symbols, breadcrumbs, the sidebar field, toolbar bands, page cards, mock surfaces, the window frame,
//! the caret and the selected-URL highlight. Every size is in design points and scales by `g.s`.
//!
//! Changes from Ardia:
//! - Each part returns a Rune element; a scene moves or fades it by chaining `.opacity()` or `.offset()` on the
//!   result instead of passing an animated `style`.
//! - `Surface` of Ardia is a native view; here it is a Rune element with a fill, a border and a box shadow.
//! - `Lights` draws nothing when the window draws no traffic lights, as Ardia does; the caller still adds it.

use rune::{Color, El, Shadow, Span, TextStyle, el, row, text, tok::Family};

use super::content::{NEW_TAB, Tab, tab};
use super::geometry::{
    CRUMB_X, FIELD, Geo, HAIRLINE, Rect, STRIP_H, TOOLBAR_H, TOOLBAR_ICONS, at, at_rect, chip,
    fill, lights_y, row as row_m, row_y,
};
use super::look::Look;
use super::tokens::{borrowed::TRAFFIC_LIGHTS, hx, mock_ink, mock_shadow, tab_tints};
use crate::sidebar::kit::tokens::tab_row;
use crate::ui::primitives::symbol;
use crate::ui::theme::{
    RadiusName, ShadowLevel, ToolbarPalette, TypeSize, WeightName, capsule, font, mix, radius,
    space, weight,
};

/// The type size of `size` in points.
pub fn size_of(size: TypeSize) -> f32 {
    font(size).size
}

/// A line of text (`Label`, Kit.tsx:18-24): `size` points scaled by `g.s`, a 1.3 line height, one line unless
/// [`Label::lines`] asks for more.
pub struct Label {
    content: String,
    size: f32,
    color: Color,
    weight: f32,
    family: Family,
    lines: usize,
    line_height: Option<f32>,
    spans: Vec<Span>,
    s: f32,
}

pub fn label(g: Geo, size: f32, color: Color, content: impl Into<String>) -> Label {
    Label {
        content: content.into(),
        size,
        color,
        weight: 400.0,
        family: Family::Sans,
        lines: 1,
        line_height: None,
        spans: Vec::new(),
        s: g.s,
    }
}

impl Label {
    pub fn weight(mut self, w: WeightName) -> Label {
        self.weight = weight(w);
        self
    }

    /// A numeric weight of Ardia, such as `"700"`.
    pub fn weight_value(mut self, w: f32) -> Label {
        self.weight = w;
        self
    }

    /// `fontFamily`, such as `"Georgia"`.
    pub fn family(mut self, family: &'static str) -> Label {
        self.family = Family::Named(family);
        self
    }

    pub fn lines(mut self, lines: usize) -> Label {
        self.lines = lines;
        self
    }

    /// The line height in design points.
    pub fn line_height(mut self, points: f32) -> Label {
        self.line_height = Some(points);
        self
    }

    /// Append `more` drawn in `color` and, when set, `weight` (a nested `Text` of Ardia).
    pub fn then(mut self, more: &str, color: Color, w: Option<f32>) -> Label {
        let start = self.content.len();
        self.content.push_str(more);
        let mut span = Span::new(start, self.content.len()).color(color);
        if let Some(w) = w {
            span = span.weight(w);
        }
        self.spans.push(span);
        self
    }

    pub fn build(self) -> El {
        let lh = self.line_height.unwrap_or(self.size * 1.3) * self.s;
        let style = TextStyle::new(self.size * self.s, self.weight)
            .family(self.family)
            .lh(lh);
        let e = text(self.content)
            .font(style)
            .color(self.color)
            .spans(self.spans);
        if self.lines == 1 {
            e.truncate()
        } else {
            e.max_lines(self.lines)
        }
    }
}

/// `Glyph` (Kit.tsx:26-29): symbol `name` at `size`, centred in a square of `box_` (`size + 4` when `None`).
pub fn glyph(g: Geo, name: &str, size: f32, color: Color, w: WeightName, box_: Option<f32>) -> El {
    let b = box_.unwrap_or(size + 4.0) * g.s;
    el().size(b, b)
        .items_center()
        .justify_center()
        .child(symbol(name, size * g.s, w, color))
}

/// The number of colour bands of [`backdrop`].
const BANDS: usize = 10;

/// `Backdrop` (Kit.tsx:31-40): the window tint from its top colour to its bottom colour in ten bands.
pub fn backdrop(look: &Look) -> El {
    let [top, bottom] = look.tint;
    fill(el().inert()).children((0..BANDS).map(|i| {
        el().w_full()
            .grow(1.0)
            .fill(mix(top, bottom, i as f32 / (BANDS - 1) as f32))
    }))
}

/// `Lights` (Kit.tsx:42-52): close, minimize and zoom, 12 points wide, 20 apart, centred on `y` from `x`. The
/// default place is `x = 25`, `y = LIGHTS_Y.toolbar`.
pub fn lights(g: Geo, x: f32, y: f32) -> El {
    let frame = at(g, el().inert(), x - 6.0, y - 6.0, 52.0, 12.0);
    if !ria_state::shared::window_chrome::traffic_lights_drawn(None) {
        return frame;
    }
    frame.children(TRAFFIC_LIGHTS.iter().enumerate().map(|(i, color)| {
        at(g, el(), i as f32 * 20.0, 0.0, 12.0, 12.0)
            .radius(capsule(12.0) * g.s)
            .fill(hx(color))
            .border(HAIRLINE, mock_ink::LIGHTS_RIM.color())
    }))
}

/// [`lights`] at its default place.
pub fn lights_default(g: Geo) -> El {
    lights(g, 25.0, lights_y::TOOLBAR)
}

/// `Favicon` (Kit.tsx:54-61): a tinted rounded square with the tab's glyph, or the plus of the New Tab row.
pub fn favicon(g: Geo, t: &Tab, size: f32) -> El {
    let frame = el()
        .size(size * g.s, size * g.s)
        .items_center()
        .justify_center();
    if t.is_new_tab() {
        return frame.child(glyph(
            g,
            "plus",
            size * 0.8,
            hx(tab_tints::NEW_TAB),
            WeightName::Regular,
            Some(size),
        ));
    }
    frame
        .radius(size * 0.25 * g.s)
        .fill(hx(t.color))
        .child(glyph(
            g,
            t.icon,
            size * 0.58,
            hx(mock_ink::GLYPH_ON_TINT),
            WeightName::Semibold,
            Some(size),
        ))
}

/// A Rune box shadow of `color` at `opacity`, `radius` points of blur, offset by `offset`, scaled by `s`.
fn shadow(color: Color, opacity: f32, radius: f32, offset: [f32; 2], s: f32) -> Shadow {
    Shadow {
        x: offset[0] * s,
        y: offset[1] * s,
        blur: radius * s,
        spread: 0.0,
        color: color.alpha(color.a * opacity),
        inset: false,
    }
}

/// `Highlight` (Kit.tsx:63-81): the selected-tab plate at `rect`.
pub fn highlight(g: Geo, look: &Look, r: Rect) -> El {
    let t = &look.t;
    at_rect(g, el().inert(), r)
        .radius(radius(RadiusName::Chrome) * g.s)
        .fill(t.tab_selected)
        .border(HAIRLINE, t.tab_selected_border[0])
        .box_shadow(shadow(
            t.tab_selected_shadow,
            1.0,
            t.tab_selected_shadow_radius,
            [0.0, 0.5],
            g.s,
        ))
}

/// The plate of a sidebar row at `y`, in the default row column.
pub fn row_rect(y: f32) -> Rect {
    Rect {
        x: row_m::X,
        y,
        w: row_m::W,
        h: row_m::H,
    }
}

/// The look of a tab row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowState {
    #[default]
    Regular,
    Selected,
    /// Faded to 40% (`dim`).
    Dimmed,
}

/// `TabRow` (Kit.tsx:83-98): the favicon and title of `t` in `rect`, on the selected plate when `state` asks.
pub fn tab_row(g: Geo, look: &Look, t: &Tab, rect: Rect, state: RowState) -> El {
    let selected = state == RowState::Selected;
    let color = if t.is_new_tab() {
        look.t.text_secondary
    } else if selected {
        look.t.tab_selected_text
    } else {
        look.t.text_tab
    };
    let mut e = at_rect(g, el(), rect);
    if selected {
        e = e.child(highlight(
            g,
            look,
            Rect {
                x: 0.0,
                y: 0.0,
                ..rect
            },
        ));
    }
    let content = fill(row())
        .items_center()
        .pl(tab_row::CONTENT_LEFT * g.s)
        .pr(tab_row::TRAILING * g.s)
        .gap(tab_row::TITLE_GAP * g.s)
        .opacity(if state == RowState::Dimmed { 0.4 } else { 1.0 })
        .child(favicon(g, t, 16.0))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .child(label(g, size_of(TypeSize::Body), color, t.title).build()),
        );
    e.child(content)
}

/// `NewTabButton` (Kit.tsx:100-102).
pub fn new_tab_button(g: Geo, look: &Look, y: f32) -> El {
    tab_row(g, look, &NEW_TAB, row_rect(y), RowState::Regular)
}

/// `Rows` (Kit.tsx:104-111): `n` sample tabs from `from` down from `top`, row `sel` selected, then the New Tab row
/// when `new_tab` is set. Ardia's defaults are `from = 0`, `top = ROW.top` and `new_tab = true`.
pub fn rows(
    g: Geo,
    look: &Look,
    from: usize,
    n: usize,
    sel: Option<usize>,
    top: f32,
    new_tab: bool,
) -> Vec<El> {
    let mut out: Vec<El> = (0..n)
        .map(|i| {
            let state = if Some(i) == sel {
                RowState::Selected
            } else {
                RowState::Regular
            };
            tab_row(g, look, &tab(from + i), row_rect(row_y(i, top)), state)
        })
        .collect();
    if new_tab {
        out.push(new_tab_button(g, look, row_y(n, top)));
    }
    out
}

/// The navigation symbols of a toolbar with four buttons (Kit.tsx:113).
pub const NAV_NAMES: [&str; 4] = [
    "sidebar.left",
    "chevron.left",
    "chevron.right",
    "arrow.clockwise",
];
/// The navigation symbols of a toolbar with three buttons (Kit.tsx:152).
pub const NAV_NAMES_SHORT: [&str; 3] = ["chevron.left", "chevron.right", "arrow.clockwise"];

/// `NavIcons` (Kit.tsx:113-123): symbol `names[i]` centred on `xs[i]`, `y`; a missing name is a circle.
pub fn nav_icons(g: Geo, color: Color, xs: &[f32], y: f32, names: &[&str]) -> El {
    fill(el().inert()).children(xs.iter().enumerate().map(|(i, x)| {
        let name = names.get(i).copied().unwrap_or("circle");
        at(
            g,
            el().items_center().justify_center(),
            x - 10.0,
            y - 10.0,
            20.0,
            20.0,
        )
        .child(glyph(g, name, 14.0, color, WeightName::Medium, Some(20.0)))
    }))
}

/// `Crumb` (Kit.tsx:125-136): the host and, after a slash, the title of `t`, in `palette` (the plain toolbar when
/// `None`).
pub fn crumb(g: Geo, look: &Look, t: &Tab, palette: Option<&ToolbarPalette>) -> El {
    let p = palette.unwrap_or(&look.plain);
    let host = t.host.strip_prefix("www.").unwrap_or(t.host);
    row().items_center().child(
        el().shrink().min_w(0.0).child(
            label(g, size_of(TypeSize::Body), p.text, host)
                .weight(WeightName::Medium)
                .then(&format!("  /  {}", t.title), p.secondary, Some(400.0))
                .build(),
        ),
    )
}

/// `Toolbar` (Kit.tsx:138-148): the toolbar band of a card `w` wide, plain or tinted with the site colour, with
/// its navigation symbols at `icons` and, when `with_crumb`, the breadcrumb of `t` from `crumb_x`. Ardia's
/// defaults are `icons = TOOLBAR_ICONS` and `crumb_x = CRUMB_X`.
#[allow(clippy::too_many_arguments)] // one argument per prop of Ardia's `Toolbar`
pub fn toolbar(
    g: Geo,
    look: &Look,
    w: f32,
    t: &Tab,
    site: bool,
    with_crumb: bool,
    icons: &[f32],
    crumb_x: f32,
) -> El {
    let palette = if site { &look.site } else { &look.plain };
    let names: &[&str] = if icons.len() == 3 {
        &NAV_NAMES_SHORT
    } else {
        &NAV_NAMES
    };
    let mut children = vec![nav_icons(g, palette.icon, icons, 21.2, names)];
    if with_crumb {
        children.push(at(
            g,
            crumb(g, look, t, Some(palette)),
            crumb_x,
            12.0,
            w - crumb_x - 20.0,
            18.0,
        ));
    }
    toolbar_band(
        g,
        TOOLBAR_H,
        palette.background,
        (!site).then_some(palette.divider),
        children,
    )
}

/// [`toolbar`] with Ardia's defaults: a breadcrumb, four icons and the default crumb place.
pub fn toolbar_default(g: Geo, look: &Look, w: f32, t: &Tab, site: bool) -> El {
    toolbar(g, look, w, t, site, true, &TOOLBAR_ICONS, CRUMB_X)
}

/// `FieldPlate` (Kit.tsx:150-152): the resting plate of an address field.
pub fn field_plate(g: Geo, look: &Look, e: El) -> El {
    e.radius(radius(RadiusName::Chrome) * g.s)
        .fill(look.t.pinned_resting)
}

/// `SidebarField` (Kit.tsx:154-160): the sidebar address field holding `content`, or the breadcrumb of `t`.
pub fn sidebar_field(g: Geo, look: &Look, t: &Tab, content: Option<El>) -> El {
    let e = at_rect(g, el(), FIELD)
        .justify_center()
        .px(space::L * g.s)
        .clip_rounded(radius(RadiusName::Chrome) * g.s);
    field_plate(g, look, e).child(content.unwrap_or_else(|| crumb(g, look, t, None)))
}

/// `Card` (Kit.tsx:162-168): the page card at `rect`, clipped, on `bg` (the mock page when `None`).
pub fn card(g: Geo, look: &Look, rect: Rect, bg: Option<Color>, children: Vec<El>) -> El {
    let r = radius(RadiusName::Chrome) * g.s;
    at_rect(g, el(), rect)
        .radius(r)
        .fill(bg.unwrap_or(look.page))
        .border(HAIRLINE, look.t.card_edge)
        .clip_rounded(r)
        .children(children)
}

/// `ToolbarBand` (Kit.tsx:170-179): a band `h` design points tall across the top of its parent, with a hairline
/// `divider` along its bottom.
pub fn toolbar_band(
    g: Geo,
    h: f32,
    background: Option<Color>,
    divider: Option<Color>,
    children: Vec<El>,
) -> El {
    let mut e = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(h * g.s)
        .children(children);
    if let Some(c) = background {
        e = e.fill(c);
    }
    if let Some(d) = divider {
        e = e.child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(HAIRLINE)
                .fill(d),
        );
    }
    e
}

/// `TopTabPlate` (Kit.tsx:181-187): the plate of a top tab at `x`, its top corners rounded.
pub fn top_tab_plate(g: Geo, look: &Look, x: f32, children: Vec<El>) -> El {
    let r = radius(RadiusName::Chrome) * g.s;
    at(g, el(), x, 3.0, chip::W, STRIP_H - 2.0)
        .corners([r, r, 0.0, 0.0])
        .clip_corners([r, r, 0.0, 0.0])
        .fill(look.card)
        .children(children)
}

/// The opacity of a shadow level in the mode of `look`.
pub fn shadow_opacity(look: &Look, level: &ShadowLevel) -> f32 {
    level
        .opacity
        .map_or(0.0, |(dark, light)| if look.dark { dark } else { light })
}

/// `MockSurface` (Kit.tsx:189-204): a panel surface of `radius_` design points with the shadow `level`, on `fill`
/// (the panel when `None`) and edged in `edge` (the panel border when `None`). `e` places it.
pub fn mock_surface(
    g: Geo,
    look: &Look,
    e: El,
    radius_: f32,
    level: &ShadowLevel,
    surface_fill: Option<Color>,
    edge: Option<Color>,
) -> El {
    e.radius(radius_ * g.s)
        .fill(surface_fill.unwrap_or(look.t.panel))
        .border(HAIRLINE, edge.unwrap_or(look.t.panel_border))
        .box_shadow(shadow(
            level.color,
            shadow_opacity(look, level),
            level.radius,
            level.offset,
            g.s,
        ))
}

/// `WindowFrame` (Kit.tsx:206-213): the mock window: a surface on the bottom tint with the window shadow, and
/// `children` clipped to `corner_radius` (Ardia's default is `radius.panel`). `e` sizes and places it.
pub fn window_frame(
    g: Geo,
    look: &Look,
    e: El,
    edge: Color,
    corner_radius: f32,
    children: Vec<El>,
) -> El {
    e.child(mock_surface(
        g,
        look,
        fill(el()),
        corner_radius,
        &mock_shadow::WINDOW,
        Some(look.tint[1]),
        Some(edge),
    ))
    .child(
        fill(el())
            .clip_rounded(corner_radius * g.s)
            .children(children),
    )
}

/// `CARET` (Kit.tsx:210).
const CARET: (f32, f32) = (1.2, 17.0);

/// `Caret` (Kit.tsx:212-214): the accent text caret.
pub fn caret(g: Geo, look: &Look) -> El {
    el().size(CARET.0 * g.s, CARET.1 * g.s)
        .radius(capsule(CARET.0) * g.s)
        .fill(look.t.accent)
}

/// `Selection` (Kit.tsx:216-218): the selected-text highlight behind `child`.
pub fn selection(g: Geo, look: &Look, child: El) -> El {
    el().fill(look.t.selection)
        .radius(radius(RadiusName::Hair) * g.s)
        .child(child)
}
