//! Liquid Glass - black and yellow, with the glass kept for the ask bar and
//! the auto-hiding edge drawer.
//!
//! Solid graphite panes sit on a near-black canvas lit by one warm yellow
//! glow; glass is reserved for the composer, the model pill, the session
//! drawer, and the nav rail. GPUI 0.2.2 has no in-app backdrop blur, so frost
//! is approximated with translucent fills, specular edges, and long shadows.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{
    canvas, deferred, div, ease_out_quint, fill, linear_color_stop, linear_gradient, point,
    pulsating_between, px, rgb, rgba, Animation, AnimationExt, AnyElement, AnyView, App,
    Background, Bounds, BoxShadow, ClipboardItem, Context, Div, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, FontWeight, HighlightStyle, IntoElement, KeyDownEvent,
    Keystroke, MouseMoveEvent, PathBuilder, PathPromptOptions, Pixels, Point, Rgba, ScrollHandle,
    SharedString, Stateful, StyleRefinement, StyledText, UTF16Selection, UnderlineStyle, Window,
    WindowControlArea,
};
use va_core::local_node::LocalNodeStatus;
use va_core::modes::{ExecutionMode, LanguageLens, ReasoningEffort};
use va_core::router_client::{GatewayModel, WireFormat};

use crate::branding;
use crate::design::icon::{icon, icon_img, icon_wide};
use crate::spell;
use crate::state::WorkbenchState;
use crate::theme;
use crate::ui_kit::InputSelection;

// ------------------------------------------------------------------ palette

// One window runs one sample, and the palette is read during render, so a
// theme flip only needs a notify. Night is the shipped default.
static DAY_MODE: AtomicBool = AtomicBool::new(false);

fn day() -> bool {
    DAY_MODE.load(Ordering::Relaxed)
}

fn veil(base: u32, alpha: u8) -> Rgba {
    rgba((base << 8) | alpha as u32)
}

/// Hairlines and washes: white on night, warm ink on paper.
fn tint(alpha: u8) -> Rgba {
    if day() {
        veil(0x2B2200, alpha)
    } else {
        veil(0xFFFFFF, alpha)
    }
}

fn ink() -> Rgba {
    if day() {
        rgb(0x241F17)
    } else {
        rgb(0xF4F1E8)
    }
}
fn ink_soft() -> Rgba {
    if day() {
        rgb(0x524B3E)
    } else {
        rgb(0xC8C3B6)
    }
}
fn ink_muted() -> Rgba {
    if day() {
        rgb(0x6F6757)
    } else {
        rgb(0x9A9588)
    }
}
fn brand() -> Rgba {
    rgb(0xFDCC02)
}
// Brand yellow is unreadable on paper; links and small labels deepen to gold.
fn brand_text() -> Rgba {
    if day() {
        rgb(0x7A6200)
    } else {
        brand()
    }
}
fn brand_hover() -> Rgba {
    rgb(0xFFD83D)
}
fn brand_press() -> Rgba {
    rgb(0xE0B400)
}
fn brand_ink() -> Rgba {
    rgb(0x2B2200)
}
fn brand_tint() -> Rgba {
    rgba(0xFDCC0224)
}
fn brand_line() -> Rgba {
    rgba(0xFDCC0259)
}
fn success() -> Rgba {
    if day() {
        rgb(0x17713C)
    } else {
        rgb(0x4ADE80)
    }
}
fn success_tint() -> Rgba {
    if day() {
        rgba(0x21854A24)
    } else {
        rgba(0x4ADE8024)
    }
}
fn success_line() -> Rgba {
    if day() {
        rgba(0x17713C59)
    } else {
        rgba(0x4ADE8059)
    }
}
fn warning() -> Rgba {
    if day() {
        rgb(0x8A5E00)
    } else {
        rgb(0xF5B301)
    }
}
fn warning_tint() -> Rgba {
    if day() {
        rgba(0xB07A0026)
    } else {
        rgba(0xF5B30126)
    }
}
fn danger() -> Rgba {
    if day() {
        rgb(0xB22D45)
    } else {
        rgb(0xFB7185)
    }
}
fn danger_tint() -> Rgba {
    if day() {
        rgba(0xC23A5226)
    } else {
        rgba(0xFB718526)
    }
}
fn hover_wash() -> Rgba {
    tint(if day() { 0x12 } else { 0x10 })
}
fn press_wash() -> Rgba {
    tint(0x1F)
}

// Panel gradient stops. The edge fades borrow these so a fade's opaque end
// always matches the panel where it lands.
const PANEL_DAY_TOP: u32 = 0xFCFAF5;
const PANEL_DAY_BOTTOM: u32 = 0xF2EDE3;
const PANEL_NIGHT_TOP: u32 = 0x141416;
const PANEL_NIGHT_BOTTOM: u32 = 0x0C0C0E;

fn panel_top_base() -> u32 {
    if day() {
        PANEL_DAY_TOP
    } else {
        PANEL_NIGHT_TOP
    }
}

fn panel_bottom_base() -> u32 {
    if day() {
        PANEL_DAY_BOTTOM
    } else {
        PANEL_NIGHT_BOTTOM
    }
}

// Panels are solid; glass is a deliberate accent, not the default surface.
fn panel_fill() -> Background {
    if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(PANEL_DAY_TOP), 0.0),
            linear_color_stop(rgb(PANEL_DAY_BOTTOM), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(PANEL_NIGHT_TOP), 0.0),
            linear_color_stop(rgb(PANEL_NIGHT_BOTTOM), 1.0),
        )
    }
}
fn panel_border() -> Rgba {
    tint(0x17)
}
fn panel_border_soft() -> Rgba {
    tint(0x0D)
}
fn card_fill() -> Rgba {
    if day() {
        rgba(0xFFFFFFC0)
    } else {
        rgba(0xFFFFFF08)
    }
}
fn well() -> Rgba {
    if day() {
        rgb(0xEDE7DB)
    } else {
        rgb(0x08080A)
    }
}

fn glass_fill() -> Background {
    if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFFFFFFB8), 0.0),
            linear_color_stop(rgba(0xFFFFFF80), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFFFFFF18), 0.0),
            linear_color_stop(rgba(0xFFFFFF08), 1.0),
        )
    }
}

fn glass_fill_strong() -> Background {
    if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFFFFFFE6), 0.0),
            linear_color_stop(rgba(0xFFFFFFC8), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFFFFFF26), 0.0),
            linear_color_stop(rgba(0xFFFFFF0F), 1.0),
        )
    }
}

fn nav_fill() -> Background {
    // The capsule stays black in both themes, matching the chrome reference:
    // white line icons read cleanly over the frosted drawer underneath.
    linear_gradient(
        180.0,
        linear_color_stop(rgba(0x1C1C1FFA), 0.0),
        linear_color_stop(rgba(0x08080AF8), 1.0),
    )
}
fn glass_border() -> Rgba {
    if day() {
        tint(0x24)
    } else {
        rgba(0xFFFFFF3D)
    }
}
// The drawer floats over chat content, and GPUI 0.2.2 cannot blur what is
// behind it - so it stays effectively opaque, glass only at its edges.
fn drawer_fill() -> Background {
    if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xFDFAF4), 0.0),
            linear_color_stop(rgb(0xF2EDE3), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x17171A), 0.0),
            linear_color_stop(rgb(0x0E0E10), 1.0),
        )
    }
}

// Same constraint for the search sheet: mostly frosted, never see-through
// enough to read the chat beneath it.
fn sheet_fill() -> Background {
    if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFDFBF6F7), 0.0),
            linear_color_stop(rgba(0xF0EBE1FA), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0x2A2A2EF0), 0.0),
            linear_color_stop(rgba(0x131316FA), 1.0),
        )
    }
}

fn panel_top_fade(alpha: u8) -> Rgba {
    veil(panel_top_base(), alpha)
}
fn panel_bottom_fade(alpha: u8) -> Rgba {
    veil(panel_bottom_base(), alpha)
}
fn drawer_top_fade(alpha: u8) -> Rgba {
    veil(if day() { 0xFDFAF4 } else { 0x17171A }, alpha)
}
fn drawer_bottom_fade(alpha: u8) -> Rgba {
    veil(if day() { 0xF2EDE3 } else { 0x0E0E10 }, alpha)
}
fn sheet_scrim() -> Rgba {
    if day() {
        rgba(0x3A332680)
    } else {
        rgba(0x050505A6)
    }
}
fn raised() -> Rgba {
    if day() {
        rgb(0xFFFFFF)
    } else {
        rgb(0x1B1B1D)
    }
}
fn bubble() -> Rgba {
    if day() {
        rgb(0xFFFFFF)
    } else {
        rgb(0x1E1E20)
    }
}
fn status_fill() -> Rgba {
    if day() {
        rgba(0xF4EFE6E6)
    } else {
        rgba(0x040404D9)
    }
}

// ------------------------------------------------------------------- syntax

fn syn_keyword() -> Rgba {
    if day() {
        rgb(0x8A6414)
    } else {
        rgb(0xD8CBAF)
    }
}
fn syn_call() -> Rgba {
    if day() {
        rgb(0x2F6D86)
    } else {
        rgb(0xAFC4CC)
    }
}
fn syn_type() -> Rgba {
    if day() {
        rgb(0x3F7A55)
    } else {
        rgb(0xABC2AC)
    }
}
fn syn_number() -> Rgba {
    if day() {
        rgb(0x9A6414)
    } else {
        rgb(0xD8B67C)
    }
}
fn syn_comment() -> Rgba {
    if day() {
        rgb(0x8C8577)
    } else {
        rgb(0x7C786E)
    }
}
fn punct() -> Rgba {
    if day() {
        rgb(0x6E685C)
    } else {
        rgb(0xA5A096)
    }
}

fn kw(text: &'static str) -> (&'static str, Rgba) {
    (text, syn_keyword())
}
fn fx(text: &'static str) -> (&'static str, Rgba) {
    (text, syn_call())
}
fn ty(text: &'static str) -> (&'static str, Rgba) {
    (text, syn_type())
}
fn nu(text: &'static str) -> (&'static str, Rgba) {
    (text, syn_number())
}
fn cm(text: &'static str) -> (&'static str, Rgba) {
    (text, syn_comment())
}
fn p(label: &'static str) -> (&'static str, Rgba) {
    (label, punct())
}

// ------------------------------------------------------------------- metric

const R_SM: f32 = 8.0;
const R_LG: f32 = 18.0;
const TITLEBAR: f32 = 56.0;
const STATUS: f32 = 30.0;
const NAV_ITEM: f32 = 36.0;
const NAV_W: f32 = 56.0;
// The model pill never sizes to its label: model and level names change
// length on every selection, and a content-sized pill would drag the
// centred header — and the menu panel anchored to the pill — sideways each
// time. 248 fits "Sonnet 4.6 · Balanced (coerced)" at 12px medium plus the
// sparkles, chevron, gaps and padding; anything longer truncates inside.
const MODEL_PILL_W: f32 = 248.0;
const MODEL_PILL_W_COMPACT: f32 = 168.0;
/// The compact pill must stay narrower than the full one — the header
/// centres on whichever width the layout mode picks, so the ordering is
/// load-bearing. Checked at compile time, not in a test.
const _: () = assert!(MODEL_PILL_W_COMPACT < MODEL_PILL_W);
// The edge nav is drawn as a blade: a straight left edge, a top scooped away
// by a wide S-curve, a rounded bottom-left corner and a taper that ends in a
// point at the lower right. The context arc curls off beside that point.
const BLADE_W: f32 = 48.3;
const BLADE_H: f32 = 292.5;
// The scoop is one cubic whose tangents are vertical at both ends, so it
// leaves the right edge and rejoins the straight left edge without a corner.
const BLADE_SCOOP_C1_Y: f32 = 30.2;
const BLADE_SCOOP_C2_Y: f32 = 14.7;
const BLADE_LEFT_TOP: f32 = 44.3;
const BLADE_LEFT_BOTTOM: f32 = 246.0;
const BLADE_CORNER_R: f32 = 24.0;
const BLADE_TAPER_R: f32 = 37.8;
const BLADE_TIP_X: f32 = 48.3;
const BLADE_TIP_Y: f32 = 292.5;
const BLADE_ICON_TOP: f32 = 40.0;
const CONTEXT_ARC_R: f32 = 15.8;
const CONTEXT_ARC_CX: f32 = 24.8;
const CONTEXT_ARC_CY: f32 = 291.6;
const CONTEXT_ARC_START: f32 = -108.4;
const CONTEXT_ARC_SPAN: f32 = 126.8;
// On hover the context arc morphs into a full ring around the same centre:
// radius, start and span all interpolate to these values, so the filled
// fraction is preserved (filled = span * used at every point of the morph).
// The ring is anchored to the blade: CONTEXT_ARC_CX + CONTEXT_RING_R +
// CONTEXT_RING_STROKE / 2 = 48.1, within 0.25 of BLADE_W (48.3), so the
// expanded ring's outer stroke edge kisses the blade's right edge line.
const CONTEXT_RING_R: f32 = 22.0;
const CONTEXT_RING_STROKE: f32 = 2.6;
const CONTEXT_RING_START: f32 = -90.0;
const NAV_STACK_H: f32 = 308.0;
// The drawer floats 12px off the window edge and its cards run the full
// width; the nav rides on top of them, flush with the window edge.
const EDGE_INSET: f32 = 12.0;
const NAV_INSET: f32 = 0.0;
const DRAWER_W: f32 = 408.0;
// Card surfaces stay full-bleed under the floating nav, but their text stops
// this far from the card's right edge so stats and row links are never hidden
// (or click-blocked) by the 52px nav capsule.
const DRAWER_CARD_RIGHT: f32 = 62.0;
const CHAT_ROW: f32 = 44.0;

fn soft_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: if day() {
            rgba(0x3A332614)
        } else {
            rgba(0x00000059)
        }
        .into(),
        offset: point(px(0.0), px(8.0)),
        blur_radius: px(22.0),
        spread_radius: px(0.0),
    }]
}

fn panel_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: if day() {
            rgba(0x3A332621)
        } else {
            rgba(0x00000099)
        }
        .into(),
        offset: point(px(0.0), px(18.0)),
        blur_radius: px(44.0),
        spread_radius: px(0.0),
    }]
}

fn glass_shadow() -> Vec<BoxShadow> {
    let (deep, close) = if day() {
        (rgba(0x3A33261F), rgba(0x3A33260F))
    } else {
        (rgba(0x000000B3), rgba(0x0000004D))
    };
    vec![
        BoxShadow {
            color: deep.into(),
            offset: point(px(0.0), px(12.0)),
            blur_radius: px(30.0),
            spread_radius: px(0.0),
        },
        BoxShadow {
            color: close.into(),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(8.0),
            spread_radius: px(0.0),
        },
    ]
}

fn brand_glow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0xFDCC0259).into(),
        offset: point(px(0.0), px(6.0)),
        blur_radius: px(20.0),
        spread_radius: px(0.0),
    }]
}

// -------------------------------------------------------------------- motion

/// Windows' "Animation effects" setting, read once at startup. When it is off
/// the sample snaps between states instead of sliding, and pulsing indicators
/// hold still.
static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn prefers_reduced_motion() -> bool {
    #[link(name = "user32")]
    #[allow(non_snake_case)]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            out: *mut std::ffi::c_void,
            win_ini: u32,
        ) -> i32;
    }
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && enabled == 0
}

#[cfg(not(windows))]
fn prefers_reduced_motion() -> bool {
    false
}

fn calm() -> bool {
    REDUCE_MOTION.load(Ordering::Relaxed)
}

fn motion(ms: u64) -> Duration {
    Duration::from_millis(if calm() { 1 } else { ms })
}

// ------------------------------------------------------- pixel dissolve

/// Workspace switches cross through a dot-matrix dissolve (the owner's
/// "pixel waves"): a wavefront of square cells sweeps the thread region
/// in the destination's colour, the context swaps at peak coverage, and
/// the wave recedes. The whole effect is one canvas painting quads,
/// stepped by a background timer at ~30 steps a second — never a
/// `.repeat()` animation, which would redraw the window at full refresh
/// for as long as it lived. Between steps nothing redraws, and when the
/// transition ends the timer is gone: zero idle cost.
const DISSOLVE_TOTAL: Duration = Duration::from_millis(700);
const DISSOLVE_COVER: Duration = Duration::from_millis(300);
const DISSOLVE_STEP: Duration = Duration::from_millis(33);
/// The cover's share of the timeline; the swap lands exactly here.
const DISSOLVE_COVER_FRAC: f32 = 300.0 / 700.0;
/// Soft edge of the wavefront, in sweep-coordinate units.
const DISSOLVE_FEATHER: f32 = 0.16;
/// Per-cell scatter of the wavefront, in sweep-coordinate units.
const DISSOLVE_JITTER: f32 = 0.05;
/// Cells are ~12px on a side; the pitch grows on huge panels so the
/// grid never exceeds this count by construction.
const DISSOLVE_MIN_PITCH: f32 = 12.0;
const DISSOLVE_MAX_CELLS: usize = 4096;
/// Painted alpha snaps to this many discrete steps — stepped levels
/// are both cheaper and truer to the dot-matrix look.
const DISSOLVE_LEVELS: f32 = 5.0;

/// A context switch waiting for its dissolve's coverage peak.
#[derive(Clone, PartialEq)]
enum PendingSwitch {
    Activate(String),
    QuickTasks,
}

/// A running workspace-switch dissolve. `pending` is applied by the
/// timer at the coverage peak, never at click time, so the rail and
/// the thread flip together under full cover.
struct Dissolve {
    started: Instant,
    /// Destination tint, 0xRRGGBB: the workspace's palette colour, or
    /// brand yellow for quick tasks.
    tint: u32,
    pending: PendingSwitch,
    swapped: bool,
}

/// Grid geometry for a region of `width`×`height` px: (columns, rows,
/// pitch). The pitch starts at the 12px minimum and grows until the
/// cell count fits the cap, so any panel size stays in budget.
fn dissolve_grid(width: f32, height: f32) -> (usize, usize, f32) {
    if width <= 0.0 || height <= 0.0 {
        return (0, 0, DISSOLVE_MIN_PITCH);
    }
    let mut pitch = DISSOLVE_MIN_PITCH.max((width * height / DISSOLVE_MAX_CELLS as f32).sqrt());
    loop {
        let cols = (width / pitch).ceil() as usize;
        let rows = (height / pitch).ceil() as usize;
        if cols * rows <= DISSOLVE_MAX_CELLS {
            return (cols, rows, pitch);
        }
        pitch *= 1.05;
    }
}

/// A cell's sweep coordinate: 0 at the leading (top-left) edge, 1 at
/// the trailing edge, with a diagonal tilt so the wave travels
/// down-right rather than in a straight vertical line.
fn dissolve_coord(nx: f32, ny: f32) -> f32 {
    (nx + 0.35 * ny) / 1.35
}

/// Where the wavefront sits at local time `t` (0..=1) of either leg.
/// It travels from just before the leading edge to just past the
/// trailing one, far enough that even the most-scattered cell at each
/// extreme fully flips.
fn dissolve_front(t: f32) -> f32 {
    let margin = DISSOLVE_FEATHER + DISSOLVE_JITTER;
    -margin + t.clamp(0.0, 1.0) * (1.0 + 2.0 * margin)
}

/// Deterministic per-cell scatter of the wavefront within
/// ±DISSOLVE_JITTER, so the front reads as scattered dots rather than
/// a ruler-straight line. A pure hash of the cell address: the same
/// cell jitters the same way on every frame.
fn dissolve_jitter(col: usize, row: usize) -> f32 {
    let mut hash = (col as u32).wrapping_mul(0x9E37_79B1) ^ (row as u32).wrapping_mul(0x85EB_CA6B);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xC2B2_AE35);
    hash ^= hash >> 16;
    ((hash % 1000) as f32 / 999.0 * 2.0 - 1.0) * DISSOLVE_JITTER
}

/// Alpha (0..=1, unquantized) of a cell at sweep coordinate `d` at
/// `phase` (elapsed / total, 0..=1), computed from wall-clock phase,
/// never frame counts. Zero before the front arrives, one while
/// covered, zero again once the receding front has passed.
fn dissolve_cell_alpha(d: f32, phase: f32) -> f32 {
    let cover_t = (phase / DISSOLVE_COVER_FRAC).min(1.0);
    let cover = ((dissolve_front(cover_t) - d) / DISSOLVE_FEATHER).clamp(0.0, 1.0);
    let reveal_t = ((phase - DISSOLVE_COVER_FRAC) / (1.0 - DISSOLVE_COVER_FRAC)).clamp(0.0, 1.0);
    let reveal = ((d - dissolve_front(reveal_t)) / DISSOLVE_FEATHER).clamp(0.0, 1.0);
    cover.min(reveal)
}

/// The painted alpha for a cell: the raw alpha snapped to
/// DISSOLVE_LEVELS discrete steps. Zero means "do not paint".
fn dissolve_level(alpha: f32) -> f32 {
    (alpha * DISSOLVE_LEVELS).round() / DISSOLVE_LEVELS
}

// Toggle chips already use brand as their "on" colour; focus stays neutral so
// a focused-but-off chip never reads as active.
fn focus_ring_neutral(style: StyleRefinement) -> StyleRefinement {
    style.shadow(vec![BoxShadow {
        color: if day() {
            rgba(0x241F1766)
        } else {
            rgba(0xF4F1E899)
        }
        .into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(2.0),
    }])
}

struct HintView {
    label: SharedString,
}

impl Render for HintView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(260.0))
            .px(px(9.0))
            .py(px(5.0))
            .rounded(px(7.0))
            .bg(raised())
            .border_1()
            .border_color(tint(0x24))
            .shadow(soft_shadow())
            .text_size(px(11.0))
            .line_height(px(15.0))
            .text_color(ink_soft())
            .child(self.label.clone())
    }
}

fn hint(label: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    move |_window, cx| {
        cx.new(|_| HintView {
            label: label.clone(),
        })
        .into()
    }
}

// ------------------------------------------------------------- preferences

// A bare launch opens Liquid Glass, so the day/night choice outlives the
// window. One small key=value file keeps it honest without new dependencies.
fn preferences_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("Vibe Assembly").join("preferences.conf"))
}

fn parse_theme(raw: &str) -> Option<bool> {
    raw.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key.trim() != "theme" {
            return None;
        }
        match value.trim() {
            "day" => Some(true),
            "night" => Some(false),
            _ => None,
        }
    })
}

fn stored_theme() -> Option<bool> {
    std::fs::read_to_string(preferences_path()?)
        .ok()
        .and_then(|raw| parse_theme(&raw))
}

/// Replace (or append) one key while preserving every other line, so the
/// theme and each per-model thinking choice coexist in one file.
fn upsert_preference(raw: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut replaced = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, _)) = trimmed.split_once('=') {
            if k.trim() == key {
                out.push_str(&format!("{key}={value}\n"));
                replaced = true;
                continue;
            }
        }
        out.push_str(trimmed);
        out.push('\n');
    }
    if !replaced {
        out.push_str(&format!("{key}={value}\n"));
    }
    out
}

fn write_preference(key: &str, value: &str) {
    let Some(path) = preferences_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(path, upsert_preference(&raw, key, value));
}

fn store_theme(day: bool) {
    write_preference("theme", if day { "day" } else { "night" });
}

fn thinking_key(model_id: &str) -> String {
    format!("thinking.{model_id}")
}

fn parse_thinking(raw: &str, model_id: &str) -> Option<ThinkingLevel> {
    let key = thinking_key(model_id);
    raw.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        v.trim()
            .parse::<ReasoningEffort>()
            .ok()
            .map(ThinkingLevel::from_effort)
    })
}

fn stored_thinking(model_id: &str) -> Option<ThinkingLevel> {
    std::fs::read_to_string(preferences_path()?)
        .ok()
        .and_then(|raw| parse_thinking(&raw, model_id))
}

fn store_thinking(model_id: &str, level: ThinkingLevel) {
    write_preference(&thinking_key(model_id), level.effort().as_str());
}

// ---------------------------------------------------------------- repository

/// One read of the local checkout. Every field is optional so the GitHub panel
/// can say what it does not know instead of inventing a clean tree.
#[derive(Clone, Default)]
struct RepoSnapshot {
    root: Option<PathBuf>,
    branch: Option<String>,
    origin: Option<String>,
    slug: Option<String>,
    web_url: Option<String>,
    upstream: Option<String>,
    dirty: Option<usize>,
    ahead: u32,
    behind: u32,
    commit: Option<String>,
    subject: Option<String>,
    when: Option<String>,
    loading: bool,
    pushing: bool,
    note: Option<String>,
    note_error: bool,
}

impl RepoSnapshot {
    fn github(&self) -> bool {
        self.web_url.is_some()
    }
}

/// The workspace folder name for the status bar: the checkout root's final
/// path component. `None` when no repository is linked (or the root is a
/// filesystem root with no name), so the bar stays quiet instead of
/// inventing a label.
fn workspace_name(root: Option<&Path>) -> Option<String> {
    root.and_then(|root| root.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
}

fn git_output(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    va_core::quiet_command(&mut command);
    let output = command
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Walks up from the workspace, the launch directory, and the executable so
/// both `cargo run` and the installed build find the checkout they live in.
fn repo_root() -> Option<PathBuf> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("VIBE_WORKSPACE") {
        starts.push(PathBuf::from(dir));
    }
    if let Ok(dir) = std::env::current_dir() {
        starts.push(dir);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    starts.into_iter().find_map(|start| {
        let mut dir = start.as_path();
        loop {
            if dir.join(".git").exists() {
                return Some(dir.to_path_buf());
            }
            dir = dir.parent()?;
        }
    })
}

fn snapshot_repo() -> RepoSnapshot {
    let Some(root) = repo_root() else {
        return RepoSnapshot::default();
    };
    snapshot_repo_at(root)
}

/// The snapshot the app should show: with a start folder (an active
/// workspace's first folder) the checkout containing it wins; without
/// one, the launch checkout — exactly what the app did before workspaces
/// existed.
fn snapshot_for(start: Option<&Path>) -> RepoSnapshot {
    match start {
        Some(folder) => snapshot_repo_for(folder),
        None => snapshot_repo(),
    }
}

/// Snapshot the checkout containing `folder`, walking up for `.git` the
/// way the launch probe does. A folder outside any checkout still names
/// itself as the root — the workspace is real even when git is not —
/// with every git field left unknown rather than invented.
fn snapshot_repo_for(folder: &Path) -> RepoSnapshot {
    let mut dir = folder;
    loop {
        if dir.join(".git").exists() {
            return snapshot_repo_at(dir.to_path_buf());
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => {
                return RepoSnapshot {
                    root: Some(folder.to_path_buf()),
                    ..RepoSnapshot::default()
                }
            }
        }
    }
}

fn snapshot_repo_at(root: PathBuf) -> RepoSnapshot {
    let branch = git_output(&root, &["branch", "--show-current"])
        .filter(|name| !name.is_empty())
        .or_else(|| {
            git_output(&root, &["rev-parse", "--short", "HEAD"])
                .map(|hash| format!("detached at {hash}"))
        });
    let origin = git_output(&root, &["remote", "get-url", "origin"]);
    let (slug, web_url) = origin.as_deref().map(github_parts).unwrap_or((None, None));
    let upstream = git_output(
        &root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    );
    let (ahead, behind) = upstream
        .as_ref()
        .and_then(|_| {
            git_output(
                &root,
                &["rev-list", "--left-right", "--count", "@{u}...HEAD"],
            )
        })
        .and_then(|text| {
            let mut parts = text.split_whitespace();
            let behind = parts.next()?.parse().ok()?;
            let ahead = parts.next()?.parse().ok()?;
            Some((ahead, behind))
        })
        .unwrap_or((0, 0));
    let dirty = git_output(&root, &["status", "--porcelain=v1"])
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count());
    let (commit, subject, when) = git_output(&root, &["log", "-1", "--format=%h%n%s%n%cr"])
        .map(|text| {
            let mut lines = text.lines();
            (
                lines.next().map(str::to_string),
                lines.next().map(str::to_string),
                lines.next().map(str::to_string),
            )
        })
        .unwrap_or((None, None, None));
    RepoSnapshot {
        root: Some(root),
        branch,
        origin,
        slug,
        web_url,
        upstream,
        dirty,
        ahead,
        behind,
        commit,
        subject,
        when,
        ..RepoSnapshot::default()
    }
}

fn github_parts(remote: &str) -> (Option<String>, Option<String>) {
    let trimmed = remote.trim().trim_end_matches('/');
    let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let path = [
        "https://github.com/",
        "http://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|prefix| trimmed.strip_prefix(prefix));
    let slug = path
        .map(str::to_string)
        .filter(|path| path.split('/').count() == 2 && !path.contains(' '));
    let web_url = slug
        .as_ref()
        .map(|slug| format!("https://github.com/{slug}"));
    (slug, web_url)
}

fn open_external(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    {
        let mut command = Command::new("rundll32");
        va_core::quiet_command(&mut command);
        let _ = command.args(["url.dll,FileProtocolHandler", url]).spawn();
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = Command::new(opener).arg(url).spawn();
    }
}

/// Runs the push off the UI thread. Returns whether a ref actually moved, so
/// an already-current branch is reported as such.
fn push_repo_blocking(root: &Path, has_upstream: bool) -> Result<bool, String> {
    let mut command = Command::new("git");
    va_core::quiet_command(&mut command);
    command.arg("-C").arg(root);
    if has_upstream {
        command.args(["push", "--porcelain"]);
    } else {
        command.args(["push", "--porcelain", "-u", "origin", "HEAD"]);
    }
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not run git: {error}"))?;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|error| format!("Could not read git output: {error}"))?;
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                if output.status.success() {
                    let quiet = stdout.contains("[up to date]") || stdout.trim().is_empty();
                    return Ok(!quiet);
                }
                let message = stderr
                    .lines()
                    .map(str::trim)
                    .rfind(|line| !line.is_empty())
                    .or_else(|| stdout.lines().map(str::trim).rfind(|line| !line.is_empty()))
                    .unwrap_or("git push failed");
                return Err(message.to_string());
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Push timed out after 60 seconds".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(120)),
            Err(error) => return Err(format!("git push failed: {error}")),
        }
    }
}

// ------------------------------------------------------------------- screen

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawerSection {
    Session,
    Changes,
    Editor,
    History,
    GitHub,
    Settings,
}

impl DrawerSection {
    fn title(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Changes => "Changes",
            Self::Editor => "Editor",
            Self::History => "History",
            Self::GitHub => "GitHub",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Session => "message-circle",
            Self::Changes => "files",
            Self::Editor => "code",
            Self::History => "history",
            Self::GitHub => "github",
            Self::Settings => "settings",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::Session => "Session - Pin keeps it open",
            Self::Changes => "Changes - Pin keeps it open",
            Self::Editor => "Editor - Pin keeps it open",
            Self::History => "History - Pin keeps it open",
            Self::GitHub => "GitHub - Branch, status and push",
            Self::Settings => "Settings - Panel, checks and integrations",
        }
    }

    fn body_id(self) -> &'static str {
        match self {
            Self::Session => "glass-body-session",
            Self::Changes => "glass-body-changes",
            Self::Editor => "glass-body-editor",
            Self::History => "glass-body-history",
            Self::GitHub => "glass-body-github",
            Self::Settings => "glass-body-settings",
        }
    }

    fn cycle(self, forward: bool) -> Self {
        let all = [
            Self::Session,
            Self::Changes,
            Self::Editor,
            Self::History,
            Self::GitHub,
            Self::Settings,
        ];
        let index = all.iter().position(|s| *s == self).unwrap_or(0);
        all[if forward {
            (index + 1) % all.len()
        } else {
            (index + all.len() - 1) % all.len()
        }]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorFile {
    Theme,
    Widgets,
}

impl EditorFile {
    fn title(self) -> &'static str {
        match self {
            Self::Theme => "theme.rs",
            Self::Widgets => "widgets.rs",
        }
    }

    fn outline(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Self::Theme => &[
                ("const", "CANVAS", "5"),
                ("const", "PANEL", "6"),
                ("const", "WELL", "7"),
                ("const", "INK", "8"),
                ("const", "BRAND", "9"),
                ("fn", "ui_font()", "11"),
                ("fn", "code_font()", "15"),
            ],
            Self::Widgets => &[
                ("const", "BUTTON_H", "5"),
                ("const", "BUTTON_R", "6"),
                ("fn", "primary_fill()", "8"),
                ("fn", "primary_ink()", "12"),
                ("fn", "quiet_fill()", "16"),
            ],
        }
    }
}

struct ChangeFile {
    name: &'static str,
    dir: &'static str,
    added: u32,
    removed: u32,
}

const CHANGE_FILES: &[ChangeFile] = &[
    ChangeFile {
        name: "theme.rs",
        dir: "va-desktop/src",
        added: 42,
        removed: 12,
    },
    ChangeFile {
        name: "widgets.rs",
        dir: "ui_kit/src",
        added: 12,
        removed: 3,
    },
    ChangeFile {
        name: "left_dock.rs",
        dir: "va-desktop/src",
        added: 4,
        removed: 2,
    },
    ChangeFile {
        name: "assistant_panel.rs",
        dir: "va-desktop/src",
        added: 4,
        removed: 1,
    },
    ChangeFile {
        name: "editor_pane.rs",
        dir: "va-desktop/src",
        added: 2,
        removed: 1,
    },
    ChangeFile {
        name: "icon.rs",
        dir: "va-desktop/src",
        added: 2,
        removed: 1,
    },
    ChangeFile {
        name: "composer.rs",
        dir: "va-desktop/src",
        added: 18,
        removed: 6,
    },
    ChangeFile {
        name: "search.rs",
        dir: "va-desktop/src",
        added: 9,
        removed: 4,
    },
    ChangeFile {
        name: "history.rs",
        dir: "va-desktop/src",
        added: 7,
        removed: 2,
    },
    ChangeFile {
        name: "nav.rs",
        dir: "va-desktop/src",
        added: 6,
        removed: 3,
    },
    ChangeFile {
        name: "tokens.rs",
        dir: "ui_kit/src",
        added: 11,
        removed: 5,
    },
    ChangeFile {
        name: "motion.rs",
        dir: "ui_kit/src",
        added: 5,
        removed: 2,
    },
];

/// Excerpt cap for a workspace file in the editor: the pane is a
/// read-only preview, and the card footer reports the true totals.
const EDITOR_EXCERPT_LINES: usize = 60;

/// Outline cap, matching the excerpt: deeper files keep their first
/// blocks, and the footer count stays honest about the total.
const EDITOR_OUTLINE_BLOCKS: usize = 60;

/// A real file opened from the active workspace's index: read from disk
/// once at open time and segmented with the harness's block hasher, so
/// the outline shows the same FNV-1a block hashes the workbench and the
/// repo map use. A file that vanished since the scan opens as an honest
/// error view instead of stale content or a panic.
#[derive(Clone)]
struct WorkspaceFileView {
    path: PathBuf,
    title: String,
    /// Excerpt lines for the editor body.
    lines: Vec<String>,
    total_lines: usize,
    /// (signature, short hash, line range) per block, for the outline.
    blocks: Vec<(String, String, String)>,
    total_blocks: usize,
    /// Why the file could not be read, when it could not.
    error: Option<String>,
}

fn load_workspace_file(path: &Path) -> WorkspaceFileView {
    let mut view = WorkspaceFileView {
        path: path.to_path_buf(),
        title: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        lines: Vec::new(),
        total_lines: 0,
        blocks: Vec::new(),
        total_blocks: 0,
        error: None,
    };
    let Ok(bytes) = std::fs::read(path) else {
        view.error = Some(
            "This file could not be read — it may have moved or been deleted since the workspace was indexed."
                .to_string(),
        );
        return view;
    };
    let content = String::from_utf8_lossy(&bytes).into_owned();
    let all_lines: Vec<String> = content.lines().map(str::to_string).collect();
    let blocks = va_harness::patcher::segment_blocks(&content);
    view.total_lines = all_lines.len();
    view.lines = all_lines.into_iter().take(EDITOR_EXCERPT_LINES).collect();
    view.total_blocks = blocks.len();
    view.blocks = blocks
        .into_iter()
        .take(EDITOR_OUTLINE_BLOCKS)
        .map(|block| {
            let signature = if block.signature.trim().is_empty() {
                "·".to_string()
            } else {
                block.signature.clone()
            };
            (
                signature,
                va_harness::patcher::short_hash(block.hash),
                format!("{}–{}", block.start_line, block.end_line),
            )
        })
        .collect();
    view
}

/// Whether every folder of a workspace is gone from disk: the index
/// then holds nothing because there is nothing to scan, and the rail
/// chip says so instead of reporting a bare zero.
fn index_folders_missing(folders: &[PathBuf]) -> bool {
    !folders.is_empty() && folders.iter().all(|folder| !folder.exists())
}

// Each chat owns the files it produced; the drawer shows that chat's slice
// instead of the workbench run's list.
fn changes_for(count: usize) -> &'static [ChangeFile] {
    &CHANGE_FILES[..count.min(CHANGE_FILES.len())]
}

fn change_totals(files: &[ChangeFile]) -> (u32, u32) {
    files.iter().fold((0, 0), |(added, removed), file| {
        (added + file.added, removed + file.removed)
    })
}

fn section_chip(section: DrawerSection, changes: &[ChangeFile], repo: &RepoSnapshot) -> String {
    match section {
        DrawerSection::Session => match changes.len() {
            0 => "No files".to_string(),
            1 => "1 file".to_string(),
            count => format!("{count} files"),
        },
        DrawerSection::Changes => {
            if changes.is_empty() {
                "No diff".to_string()
            } else {
                let (added, removed) = change_totals(changes);
                format!("+{added} −{removed}")
            }
        }
        DrawerSection::Editor => "Rust".to_string(),
        DrawerSection::History => "24 runs".to_string(),
        DrawerSection::GitHub => repo
            .branch
            .clone()
            .or_else(|| repo.loading.then(|| "Reading".to_string()))
            .unwrap_or_else(|| "No repo".to_string()),
        DrawerSection::Settings => format!("v{}", env!("CARGO_PKG_VERSION")),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchAction {
    Chat,
    File(EditorFile),
    Change(&'static str),
    Section(DrawerSection),
    Map,
    Theme,
    Tokens,
    Warnings,
    Pin,
}

impl SearchAction {
    fn rank(self) -> u8 {
        match self {
            Self::Chat => 0,
            Self::File(_) | Self::Change(_) => 1,
            Self::Section(_) => 2,
            Self::Map | Self::Theme | Self::Tokens | Self::Warnings | Self::Pin => 3,
        }
    }
}

struct SearchEntry {
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    meta: &'static str,
    action: SearchAction,
    recent: bool,
}

const SEARCH_ENTRIES: &[SearchEntry] = &[
    SearchEntry {
        id: "glass-search-chat",
        icon: "message-circle",
        title: "Restyle the workbench",
        meta: "Chat · this session",
        action: SearchAction::Chat,
        recent: true,
    },
    SearchEntry {
        id: "glass-search-theme-file",
        icon: "file-code",
        title: "theme.rs",
        meta: "File · va-desktop/src",
        action: SearchAction::File(EditorFile::Theme),
        recent: true,
    },
    SearchEntry {
        id: "glass-search-widgets-file",
        icon: "file-code",
        title: "widgets.rs",
        meta: "File · ui_kit/src",
        action: SearchAction::File(EditorFile::Widgets),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-dock-file",
        icon: "files",
        title: "left_dock.rs",
        meta: "Change · va-desktop/src",
        action: SearchAction::Change("left_dock.rs"),
        recent: true,
    },
    SearchEntry {
        id: "glass-search-assistant-file",
        icon: "files",
        title: "assistant_panel.rs",
        meta: "Change · va-desktop/src",
        action: SearchAction::Change("assistant_panel.rs"),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-editor-file",
        icon: "files",
        title: "editor_pane.rs",
        meta: "Change · va-desktop/src",
        action: SearchAction::Change("editor_pane.rs"),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-icon-file",
        icon: "files",
        title: "icon.rs",
        meta: "Change · va-desktop/src",
        action: SearchAction::Change("icon.rs"),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-session-panel",
        icon: "message-circle",
        title: "Open Session",
        meta: "Panel · chat, files and checks",
        action: SearchAction::Section(DrawerSection::Session),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-changes-panel",
        icon: "files",
        title: "Open Changes",
        meta: "Panel · diff and file list",
        action: SearchAction::Section(DrawerSection::Changes),
        recent: true,
    },
    SearchEntry {
        id: "glass-search-editor-panel",
        icon: "code",
        title: "Open Editor",
        meta: "Panel · read-only file preview",
        action: SearchAction::Section(DrawerSection::Editor),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-history-panel",
        icon: "history",
        title: "Open History",
        meta: "Panel · recent runs",
        action: SearchAction::Section(DrawerSection::History),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-github-panel",
        icon: "github",
        title: "Open GitHub",
        meta: "Panel · branch, status and push",
        action: SearchAction::Section(DrawerSection::GitHub),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-settings-panel",
        icon: "settings",
        title: "Open Settings",
        meta: "Panel · preferences, checks and about",
        action: SearchAction::Section(DrawerSection::Settings),
        recent: false,
    },
    SearchEntry {
        id: "glass-search-map",
        icon: "network",
        title: "Open session network",
        meta: "View · prompt, reads, edits and checks",
        action: SearchAction::Map,
        recent: false,
    },
    SearchEntry {
        id: "glass-search-tokens",
        icon: "sparkles",
        title: "Show or hide token counts",
        meta: "Command · Composer",
        action: SearchAction::Tokens,
        recent: true,
    },
    SearchEntry {
        id: "glass-search-warnings",
        icon: "triangle-alert",
        title: "Explain warnings",
        meta: "Command · Checks",
        action: SearchAction::Warnings,
        recent: false,
    },
    SearchEntry {
        id: "glass-search-pin",
        icon: "pin",
        title: "Pin or unpin the panel",
        meta: "Command · Layout",
        action: SearchAction::Pin,
        recent: false,
    },
    SearchEntry {
        id: "glass-search-theme",
        icon: "sun",
        title: "Switch day / night theme",
        meta: "Command · Appearance",
        action: SearchAction::Theme,
        recent: true,
    },
];

fn filter_entries(entries: &'static [SearchEntry], query: &str) -> Vec<&'static SearchEntry> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return entries.iter().filter(|entry| entry.recent).collect();
    }
    let mut hits: Vec<_> = entries
        .iter()
        .filter(|entry| {
            let haystack = format!("{} {}", entry.title, entry.meta).to_lowercase();
            // Words may be separated by punctuation in the label ("day / night"),
            // so every token must appear rather than one contiguous substring.
            tokens.iter().all(|token| haystack.contains(token))
        })
        .collect();
    // Grouped display: this session, then files, panels, commands.
    hits.sort_by_key(|entry| entry.action.rank());
    hits
}

/// Diff rows only exist for files the active chat produced; offering them
/// elsewhere would open an empty Changes panel.
fn search_results(
    entries: &'static [SearchEntry],
    query: &str,
    files: usize,
) -> Vec<&'static SearchEntry> {
    let changes = changes_for(files);
    filter_entries(entries, query)
        .into_iter()
        .filter(|entry| match entry.action {
            SearchAction::Change(name) => changes.iter().any(|file| file.name == name),
            _ => true,
        })
        .collect()
}

/// What activating a search hit does: a built-in entry's action, or
/// opening a real file from the active workspace's index.
#[derive(Clone)]
enum SearchHitAction {
    Static(SearchAction),
    WorkspaceFile(PathBuf),
}

/// One row of the command sheet, owned so workspace files — whose titles
/// and paths live in state, not in a static table — render through the
/// same row as the built-in entries.
struct SearchHit {
    id: String,
    icon: &'static str,
    title: String,
    meta: String,
    action: SearchHitAction,
}

impl SearchHit {
    fn rank(&self) -> u8 {
        match &self.action {
            SearchHitAction::Static(action) => action.rank(),
            SearchHitAction::WorkspaceFile(_) => 1,
        }
    }

    fn from_entry(entry: &SearchEntry) -> Self {
        Self {
            id: entry.id.to_string(),
            icon: entry.icon,
            title: entry.title.to_string(),
            meta: entry.meta.to_string(),
            action: SearchHitAction::Static(entry.action),
        }
    }
}

/// The command sheet's rows. Without an active workspace this is exactly
/// the built-in table's results. With one, the table's fixture files are
/// replaced by the workspace index's real files: the sheet searches the
/// project the user is actually in, not the launch checkout.
fn search_hits(
    query: &str,
    chat_files: usize,
    workspace_files: Option<&[PathBuf]>,
) -> Vec<SearchHit> {
    let mut hits: Vec<SearchHit> = search_results(SEARCH_ENTRIES, query, chat_files)
        .into_iter()
        .filter(|entry| {
            !(workspace_files.is_some() && matches!(entry.action, SearchAction::File(_)))
        })
        .map(SearchHit::from_entry)
        .collect();
    if let Some(files) = workspace_files {
        hits.extend(workspace_file_hits(files, query));
        // Stable sort: built-in rows keep their relative order and the
        // workspace files slot into the file group (rank 1).
        hits.sort_by_key(SearchHit::rank);
    }
    hits
}

/// File hits from the workspace index, matched with the same
/// every-token rule the built-in entries use.
fn workspace_file_hits(files: &[PathBuf], query: &str) -> Vec<SearchHit> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .collect();
    files
        .iter()
        .filter_map(|path| {
            let title = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let meta = workspace_file_meta(path);
            if !tokens.is_empty() {
                let haystack = format!("{title} {meta}").to_lowercase();
                if !tokens.iter().all(|token| haystack.contains(token)) {
                    return None;
                }
            }
            Some(SearchHit {
                id: format!("glass-search-ws-{}", path.display()),
                icon: "file-code",
                title,
                meta,
                action: SearchHitAction::WorkspaceFile(path.clone()),
            })
        })
        .collect()
}

/// "File · <folder>" for a workspace file row: the last two components
/// of the parent path, so same-named files in sibling folders stay
/// distinguishable without printing a whole absolute path.
fn workspace_file_meta(path: &Path) -> String {
    let folder = path
        .parent()
        .map(|parent| {
            let mut parts: Vec<String> = parent
                .components()
                .rev()
                .take(2)
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect();
            parts.reverse();
            parts.join("/")
        })
        .unwrap_or_default();
    if folder.is_empty() {
        "File · workspace".to_string()
    } else {
        format!("File · {folder}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChatGroup {
    Today,
    Yesterday,
}

#[derive(Clone)]
enum ChatKind {
    /// A recorded session: the user prompt and the reply that closed it.
    Archive { prompt: String, reply: String },
    /// A fresh chat, empty until the first message is sent.
    New,
}

#[derive(Clone)]
struct ChatThread {
    id: u64,
    title: String,
    meta: String,
    files: usize,
    group: ChatGroup,
    kind: ChatKind,
    /// The workspace this chat belongs to; `None` is a quick task — a
    /// chat started with no project and no setup.
    workspace_id: Option<String>,
}

/// Load the real workspace backend when the launch directory is a Vibe
/// Assembly workspace; otherwise the surface stays honestly empty.
fn load_live(mode: ExecutionMode) -> Option<WorkbenchState> {
    let root = repo_root()?;
    if !root.join(".ai").exists() {
        return None;
    }
    Some(WorkbenchState::new(
        va_core::state::Workspace::load(&root),
        None,
        mode,
        LanguageLens::Auto,
        "auto-combo".to_string(),
    ))
}

/// Real chat threads derived from the session DAG's recorded user prompts and
/// their replies. With no workspace (or no history) there is a single fresh
/// chat, not a demo.
fn initial_chats(live: &Option<WorkbenchState>) -> Vec<ChatThread> {
    let mut chats = Vec::new();
    if let Some(state) = live {
        let nodes: Vec<_> = state.session.nodes().collect();
        for (i, node) in nodes.iter().enumerate() {
            if let va_harness::session::NodeKind::Prompt { role, text } = &node.kind {
                if role != "user" {
                    continue;
                }
                let reply = nodes[i + 1..]
                    .iter()
                    .find_map(|n| match &n.kind {
                        va_harness::session::NodeKind::Thought { text } => Some(text.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                chats.push(ChatThread {
                    id: node.id,
                    title: draft_title(text),
                    meta: format!("node {}", node.id),
                    files: 0,
                    group: ChatGroup::Today,
                    kind: ChatKind::Archive {
                        prompt: text.clone(),
                        reply,
                    },
                    workspace_id: None,
                });
            }
        }
    }
    if chats.is_empty() {
        chats.push(ChatThread {
            id: 0,
            title: "New chat".to_string(),
            meta: "now · just started".to_string(),
            files: 0,
            group: ChatGroup::Today,
            kind: ChatKind::New,
            workspace_id: None,
        });
    }
    chats
}

#[derive(Clone)]
struct Attachment {
    name: String,
    meta: String,
    icon: &'static str,
}

#[derive(Clone)]
struct SentMessage {
    chat: u64,
    text: String,
    attachments: Vec<Attachment>,
}

#[derive(Default)]
struct ComposerDraft {
    text: String,
    selection: InputSelection,
    attachments: Vec<Attachment>,
}

fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let bytes_f = bytes as f64;
    if bytes_f >= MB {
        format!("{:.1} MB", bytes_f / MB)
    } else if bytes_f >= KB {
        format!("{:.1} KB", bytes_f / KB)
    } else {
        format!("{bytes} B")
    }
}

fn attachment_for_path(path: &std::path::Path) -> Attachment {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let (icon, kind) = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => ("image", "Image"),
        "rs" => ("file-code", "Rust source"),
        "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "toml" | "json" => ("file-code", "Source"),
        "md" => ("file-text", "Markdown"),
        "pdf" => ("file-text", "PDF"),
        _ => ("file-text", "File"),
    };
    let size = std::fs::metadata(path)
        .map(|meta| human_size(meta.len()))
        .unwrap_or_else(|_| "attached".to_string());
    Attachment {
        name,
        meta: format!("{kind} · {size}"),
        icon,
    }
}

#[derive(Clone)]
struct ModelChoice {
    id: String,
    label: String,
    blurb: String,
    combo: bool,
    /// Zero-cost local inference (Vibe Local or a LAN Pocket Worker).
    local: bool,
    /// Display badge: `Vulkan`, `CUDA`, `CPU`, or `LAN`.
    backend: Option<String>,
    /// Direct chat endpoint for local models; `None` uses the router.
    endpoint: Option<String>,
    /// Added by the user through the model menu's Add Provider form.
    custom: bool,
    /// The user-declared thinking ladder of a custom model. Wins over every
    /// inferred source in `ladder_for_choice`; `Some` with no entries means
    /// the model takes no explicit effort at all.
    declared_levels: Option<Vec<ThinkingLevel>>,
    /// Preset a custom model was created from; drives its list icon.
    preset: Option<String>,
    /// Effort levels the Router reported for this model, parsed fail-closed
    /// (`parse_router_levels`). `Some` wins over the built-in table in
    /// `ladder_for_choice`; `Some` with no entries means the Router states
    /// the model takes no explicit effort.
    router_levels: Option<Vec<ThinkingLevel>>,
    /// For a combo with known members: the intersection of the members'
    /// ladders, resolved when the catalogue was built (a member need not be
    /// a catalogue row itself, so this cannot be recomputed at render).
    combo_ladder: Option<Vec<ThinkingLevel>>,
    /// The custom provider that contributed this row, identified by its
    /// own model id: set on the provider's manually typed row and on every
    /// model discovery found on its endpoint. Drives the key/wire lookup
    /// at send time and provider removal; `None` for catalogue rows.
    provider_id: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelCatalog {
    Loading,
    Live,
    Builtin,
}

/// A Codex-style depth ladder: Auto keeps the model default, the rest trade
/// latency and cost for more reasoning depth. Not every model offers every
/// rung — `ladder_for_choice` decides which of these a slider may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThinkingLevel {
    Auto,
    Minimal,
    Fast,
    Balanced,
    Deep,
    Max,
}

impl ThinkingLevel {
    const ALL: [Self; 6] = [
        Self::Auto,
        Self::Minimal,
        Self::Fast,
        Self::Balanced,
        Self::Deep,
        Self::Max,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Minimal => "Minimal",
            Self::Fast => "Fast",
            Self::Balanced => "Balanced",
            Self::Deep => "Deep",
            Self::Max => "Max",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Auto => "Model default",
            Self::Minimal => "Almost no reasoning, instant replies",
            Self::Fast => "Minimal reasoning, quickest replies",
            Self::Balanced => "Everyday coding",
            Self::Deep => "Hard reasoning and debugging",
            Self::Max => "Long agent runs, highest cost",
        }
    }

    fn effort(self) -> ReasoningEffort {
        match self {
            Self::Auto => ReasoningEffort::Auto,
            Self::Minimal => ReasoningEffort::Minimal,
            Self::Fast => ReasoningEffort::Low,
            Self::Balanced => ReasoningEffort::Medium,
            Self::Deep => ReasoningEffort::High,
            Self::Max => ReasoningEffort::XHigh,
        }
    }

    fn from_effort(effort: ReasoningEffort) -> Self {
        match effort {
            ReasoningEffort::Auto => Self::Auto,
            ReasoningEffort::Minimal => Self::Minimal,
            ReasoningEffort::Low => Self::Fast,
            ReasoningEffort::Medium => Self::Balanced,
            ReasoningEffort::High => Self::Deep,
            ReasoningEffort::XHigh => Self::Max,
        }
    }
}

/// What the model pill may honestly claim: the effective level after
/// per-model coercion, and whether it differs from the user's selection.
fn effective_thinking(model_id: &str, level: ThinkingLevel) -> (ThinkingLevel, bool) {
    let requested = level.effort();
    let (_, effective) = requested.resolve_for_model(model_id, false);
    match effective {
        Some(e) if e != requested => (ThinkingLevel::from_effort(e), true),
        None if requested != ReasoningEffort::Auto => (ThinkingLevel::Auto, true),
        _ => (level, false),
    }
}

/// The thinking levels the slider offers for one catalogue row, in ladder
/// order. Auto is never a step — it lives on the orb beside the slider.
///
/// This is the one place the menu asks what a model supports. Precedence,
/// highest first: (1) a custom provider's user-declared levels (the owner
/// stated what their model takes); (2) the Router's own `effort_levels`
/// for the model; (3) for a combo whose members the Router listed, the
/// intersection of the members' ladders (each member resolved Router-data
/// first, built-in table second); (4) a combo with unknown members gets
/// the conservative trio every reasoning model honours; (5) single models
/// defer to the per-model ladder in va-core. Whatever the ladder claims,
/// `ReasoningEffort::resolve_for_model` stays the wire-time fail-closed
/// net at request time.
fn ladder_for_choice(choice: &ModelChoice) -> Vec<ThinkingLevel> {
    if let Some(declared) = &choice.declared_levels {
        return declared.clone();
    }
    if let Some(levels) = &choice.router_levels {
        return levels.clone();
    }
    if choice.combo {
        if let Some(ladder) = &choice.combo_ladder {
            return ladder.clone();
        }
        return vec![
            ThinkingLevel::Fast,
            ThinkingLevel::Balanced,
            ThinkingLevel::Deep,
        ];
    }
    ReasoningEffort::supported_ladder(&choice.id)
        .into_iter()
        .map(ThinkingLevel::from_effort)
        .collect()
}

/// The level the menu may honestly show for one catalogue row: the stored
/// level after coercion. Single models defer to `effective_thinking`;
/// combos clamp the stored level to the nearest offered step, because each
/// routed member applies its own coercion at request time.
fn shown_thinking(
    choice: &ModelChoice,
    ladder: &[ThinkingLevel],
    stored: ThinkingLevel,
) -> ThinkingLevel {
    if !choice.combo {
        return effective_thinking(&choice.id, stored).0;
    }
    if stored == ThinkingLevel::Auto || ladder.contains(&stored) {
        return stored;
    }
    let rank = |level: ThinkingLevel| {
        ThinkingLevel::ALL
            .iter()
            .position(|&rung| rung == level)
            .unwrap_or(0)
    };
    let target = rank(stored);
    ladder
        .iter()
        .copied()
        .min_by_key(|step| rank(*step).abs_diff(target))
        .unwrap_or(ThinkingLevel::Auto)
}

// ------------------------------------------------------- thinking slider

/// Slider geometry. The track width is exact, not flexed: the menu panel is
/// 272 wide with 6px padding (260 of content), the Auto orb takes 26 and
/// the gap 8, leaving 226 for the track — knob math can rely on it.
const THINKING_ORB: f32 = 26.0;
const THINKING_TRACK_W: f32 = 226.0;
const THINKING_TRACK_H: f32 = 26.0;
const THINKING_KNOB: f32 = 22.0;

/// Index of `level` within a model's ladder, or `None` when the level is
/// not a slider step (Auto lives on the orb, never on the track).
fn slider_index(ladder: &[ThinkingLevel], level: ThinkingLevel) -> Option<usize> {
    if level == ThinkingLevel::Auto {
        return None;
    }
    ladder.iter().position(|&step| step == level)
}

/// Level at a slider index, clamped into the ladder's range. The track's
/// click zones each carry their step's level, so production never converts
/// an index back — this clamped mapping is the specification the slider
/// tests pin, and is compiled for them only.
#[cfg(test)]
fn level_for_index(ladder: &[ThinkingLevel], index: usize) -> Option<ThinkingLevel> {
    if ladder.is_empty() {
        return None;
    }
    Some(ladder[index.min(ladder.len() - 1)])
}

/// Nearest step for a click at `fraction` of the knob's travel: steps are
/// evenly spaced, so the fraction scales onto the step range and rounds.
/// The track's invisible click zones are laid out on the same boundaries
/// (midpoints between step centres), so zone clicks and this helper agree.
/// The zones carry their level directly, so nothing in production calls
/// this; it is the executable specification the tests pin, compiled for
/// them only.
#[cfg(test)]
fn snap_step(fraction: f32, steps: usize) -> usize {
    if steps <= 1 {
        return 0;
    }
    let scaled = fraction.clamp(0.0, 1.0) * (steps - 1) as f32;
    (scaled.round() as usize).min(steps - 1)
}

/// Knob centre x for a step within the track: centres are evenly spaced
/// across the travel range, inset by the knob radius from each end.
fn slider_step_x(steps: usize, index: usize) -> f32 {
    if steps <= 1 {
        return THINKING_KNOB / 2.0;
    }
    let index = index.min(steps - 1);
    let travel = THINKING_TRACK_W - THINKING_KNOB;
    THINKING_KNOB / 2.0 + travel * index as f32 / (steps - 1) as f32
}

/// Interpolated knob centre between two steps at animation time `t`.
/// Epoch 0 means no change has been animated yet: rest at the target.
fn slider_knob_x(steps: usize, from: usize, to: usize, epoch: usize, t: f32) -> f32 {
    let target = slider_step_x(steps, to);
    if epoch == 0 {
        return target;
    }
    let start = slider_step_x(steps, from);
    start + (target - start) * t.clamp(0.0, 1.0)
}

/// Knob diameter during a step change: a gentle swell peaking mid-glide.
/// A plain size change — the knob's shadow is static and never animated.
fn slider_knob_size(epoch: usize, t: f32) -> f32 {
    if epoch == 0 {
        return THINKING_KNOB;
    }
    THINKING_KNOB * (1.0 + 0.12 * (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin())
}

/// Caption opacity ramp on a level change: the new hint fades in. Epoch 0
/// is the menu's first paint, which must not fade.
fn thinking_caption_opacity(epoch: usize, t: f32) -> f32 {
    if epoch == 0 {
        1.0
    } else {
        0.35 + 0.65 * t.clamp(0.0, 1.0)
    }
}

/// Offline catalogue, replaced by the gateway list when one answers.
fn fallback_models() -> Vec<ModelChoice> {
    [
        ("claude-opus-4.6", "Opus 4.6", "Deepest reasoning"),
        (
            "claude-sonnet-4.6",
            "Sonnet 4.6",
            "Balanced everyday coding",
        ),
        ("claude-haiku-4.5", "Haiku 4.5", "Fastest answers"),
    ]
    .into_iter()
    .map(|(id, label, blurb)| ModelChoice {
        id: id.to_string(),
        label: label.to_string(),
        blurb: blurb.to_string(),
        combo: false,
        local: false,
        backend: None,
        endpoint: None,
        custom: false,
        declared_levels: None,
        preset: None,
        router_levels: None,
        combo_ladder: None,
        provider_id: None,
    })
    .collect()
}

fn model_blurb(id: &str) -> &'static str {
    let id = id.to_ascii_lowercase();
    if id.contains("opus") {
        "Deepest reasoning"
    } else if id.contains("sonnet") {
        "Balanced everyday coding"
    } else if id.contains("haiku") {
        "Fastest answers"
    } else if id.contains("codex") {
        "OpenAI coding model"
    } else if id.contains("gpt") {
        "OpenAI general model"
    } else if id.contains("gemini") {
        "Google model"
    } else if id.contains("qwen") {
        "Qwen model"
    } else if id.contains("deepseek") {
        "DeepSeek model"
    } else if id.contains("llama") {
        "Meta model"
    } else {
        "Direct model"
    }
}

/// Parse the Router's effort strings fail-closed: unknown names are
/// dropped, duplicates collapse, Auto is not a rung, and the result is in
/// ladder order whatever order the Router used.
fn parse_router_levels(raw: &[String]) -> Vec<ThinkingLevel> {
    let mut levels: Vec<ThinkingLevel> = raw
        .iter()
        .filter_map(|name| name.parse::<ReasoningEffort>().ok())
        .filter(|effort| *effort != ReasoningEffort::Auto)
        .map(ThinkingLevel::from_effort)
        .collect();
    levels.sort_by_key(|level| {
        ThinkingLevel::ALL
            .iter()
            .position(|rung| rung == level)
            .unwrap_or(usize::MAX)
    });
    levels.dedup();
    levels
}

/// The rungs EVERY member ladder offers, in ladder order: a combo may only
/// promise a level all of its routed members honour, so one member with an
/// empty ladder empties the intersection.
fn intersect_ladders(ladders: &[Vec<ThinkingLevel>]) -> Vec<ThinkingLevel> {
    ThinkingLevel::ALL
        .into_iter()
        .filter(|level| *level != ThinkingLevel::Auto)
        .filter(|level| ladders.iter().all(|ladder| ladder.contains(level)))
        .collect()
}

fn gateway_combo(
    model: GatewayModel,
    label: &str,
    blurb: &str,
    member_ladder: &dyn Fn(&str) -> Vec<ThinkingLevel>,
) -> ModelChoice {
    // The member intersection is resolved here, while the whole gateway
    // catalogue is in hand; members need not be catalogue rows themselves.
    let combo_ladder = model
        .members
        .as_ref()
        .filter(|members| !members.is_empty())
        .map(|members| {
            intersect_ladders(
                &members
                    .iter()
                    .map(|id| member_ladder(id))
                    .collect::<Vec<_>>(),
            )
        });
    ModelChoice {
        id: model.id.clone(),
        label: label.to_string(),
        blurb: blurb.to_string(),
        combo: true,
        local: false,
        backend: None,
        endpoint: None,
        custom: false,
        declared_levels: None,
        preset: None,
        router_levels: model
            .effort_levels
            .as_ref()
            .map(|levels| parse_router_levels(levels)),
        combo_ladder,
        provider_id: None,
    }
}

/// Combos sit first, with the router's `va_` routing prefix stripped; direct
/// models follow, sorted by id. Duplicate ids keep the first catalogue entry.
fn catalog_from_gateway(models: Vec<GatewayModel>) -> Vec<ModelChoice> {
    let mut seen = HashSet::new();
    let models: Vec<GatewayModel> = models
        .into_iter()
        .filter(|model| seen.insert(model.id.clone()))
        .collect();
    // The ladder one member id resolves to when a combo's intersection is
    // computed: the Router's statement about that member first, the
    // built-in per-model table when the Router states nothing (including
    // for members that are not catalogue rows themselves).
    let member_ladders: HashMap<String, Vec<ThinkingLevel>> = models
        .iter()
        .map(|model| {
            let ladder = match model.effort_levels.as_ref() {
                Some(levels) => parse_router_levels(levels),
                None => ReasoningEffort::supported_ladder(&model.id)
                    .into_iter()
                    .map(ThinkingLevel::from_effort)
                    .collect(),
            };
            (model.id.clone(), ladder)
        })
        .collect();
    let member_ladder = |id: &str| -> Vec<ThinkingLevel> {
        member_ladders.get(id).cloned().unwrap_or_else(|| {
            ReasoningEffort::supported_ladder(id)
                .into_iter()
                .map(ThinkingLevel::from_effort)
                .collect()
        })
    };
    let mut combos = Vec::new();
    let mut direct = Vec::new();
    for model in models {
        match model.id.as_str() {
            "daily-free" => combos.push(gateway_combo(
                model,
                "Daily Free",
                "$0 · router daily-free chain",
                &member_ladder,
            )),
            "free" => combos.push(gateway_combo(
                model,
                "Daily Free",
                "$0 · router free alias",
                &member_ladder,
            )),
            _ if model.id.starts_with("va_") => {
                let label = model.id.trim_start_matches("va_").to_string();
                combos.push(gateway_combo(model, &label, "Router combo", &member_ladder));
            }
            _ => direct.push(ModelChoice {
                label: model.id.clone(),
                blurb: model_blurb(&model.id).to_string(),
                router_levels: model
                    .effort_levels
                    .as_ref()
                    .map(|levels| parse_router_levels(levels)),
                id: model.id,
                combo: false,
                local: false,
                backend: None,
                endpoint: None,
                custom: false,
                declared_levels: None,
                preset: None,
                combo_ladder: None,
                provider_id: None,
            }),
        }
    }
    combos.sort_by_key(|choice| (choice.id != "daily-free", choice.label.clone()));
    direct.sort_by(|a, b| a.label.cmp(&b.label));
    combos.extend(direct);
    combos
}

/// Test-fixture shortcut: the catalogue for bare model ids (no Router
/// capability data), every entry capability-unknown. Production builds
/// its catalogue from the detailed gateway fetch instead, so this is
/// compiled for the tests only.
#[cfg(test)]
fn catalog_from_ids(ids: Vec<String>) -> Vec<ModelChoice> {
    catalog_from_gateway(
        ids.into_iter()
            .map(|id| GatewayModel {
                id,
                effort_levels: None,
                members: None,
            })
            .collect(),
    )
}

/// Display badge for a local node's backend; LAN workers badge as `LAN`.
fn backend_badge(backend: Option<&str>, lan: bool) -> Option<String> {
    if lan {
        return Some("LAN".to_string());
    }
    match backend {
        Some("vulkan") => Some("Vulkan".to_string()),
        Some("cuda") => Some("CUDA".to_string()),
        Some("cpu") => Some("CPU".to_string()),
        _ => None,
    }
}

/// Merge the router catalogue, the local Vibe Local node, and discovered LAN
/// Pocket Workers into one deduplicated menu. Router entries win on id
/// collisions; local models keep their direct endpoint and $0 blurb.
fn merge_model_catalog(
    router: Result<Vec<GatewayModel>, String>,
    local: Option<LocalNodeStatus>,
    workers: Vec<LocalNodeStatus>,
) -> Vec<ModelChoice> {
    let mut models = match router {
        Ok(gateway) => catalog_from_gateway(gateway),
        Err(_) => Vec::new(),
    };
    let push_local = |node: &LocalNodeStatus, models: &mut Vec<ModelChoice>| {
        let badge = backend_badge(node.backend.as_deref(), node.lan);
        let blurb = if node.lan {
            "$0 / local · LAN worker"
        } else {
            "$0 / local"
        };
        for id in &node.models {
            if models.iter().any(|choice| &choice.id == id) {
                continue;
            }
            models.push(ModelChoice {
                id: id.clone(),
                label: id.clone(),
                blurb: blurb.to_string(),
                combo: false,
                local: true,
                backend: badge.clone(),
                endpoint: Some(node.endpoint.clone()),
                custom: false,
                declared_levels: None,
                preset: None,
                router_levels: None,
                combo_ladder: None,
                provider_id: None,
            });
        }
    };
    if let Some(node) = &local {
        push_local(node, &mut models);
    }
    for worker in &workers {
        push_local(worker, &mut models);
    }
    models
}

// ---------------------------------------------------------- custom providers

/// One user-added provider from the model menu's Add Provider form.
#[derive(Clone, PartialEq)]
struct CustomProvider {
    name: String,
    base_url: String,
    /// Held only in memory and the local preferences file (see
    /// `store_custom_providers`); masked in the form, never logged.
    key: String,
    model_id: String,
    /// The user-declared thinking ladder for this model; empty means the
    /// model takes no explicit effort (empty slider ladder).
    levels: Vec<ThinkingLevel>,
    /// Preset the provider was created from, kept only while the base URL
    /// still matches the preset's; drives the icon beside the model.
    preset: Option<String>,
    /// Wire protocol the endpoint speaks (OpenAI chat completions or
    /// Anthropic Messages), chosen in the form by toggle or detection.
    api_kind: WireFormat,
}

/// Debug prints everything except the key, which stays masked even here.
impl std::fmt::Debug for CustomProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomProvider")
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field("key", &"***")
            .field("model_id", &self.model_id)
            .field("levels", &self.levels)
            .field("preset", &self.preset)
            .field("api_kind", &self.api_kind)
            .finish()
    }
}

fn custom_choice(provider: &CustomProvider) -> ModelChoice {
    ModelChoice {
        id: provider.model_id.clone(),
        label: format!("{} · {}", provider.name, provider.model_id),
        blurb: provider.base_url.clone(),
        combo: false,
        local: false,
        backend: None,
        endpoint: Some(provider.base_url.clone()),
        custom: true,
        declared_levels: Some(provider.levels.clone()),
        preset: provider.preset.clone(),
        router_levels: None,
        combo_ladder: None,
        provider_id: Some(provider.model_id.clone()),
    }
}

/// Append saved custom providers to a catalogue. Model ids are identity
/// everywhere in the menu, so a custom whose id is already listed (gateway,
/// local, or an earlier custom) is skipped rather than duplicated.
fn merge_custom_providers(models: &mut Vec<ModelChoice>, providers: &[CustomProvider]) {
    for provider in providers {
        if models.iter().any(|choice| choice.id == provider.model_id) {
            continue;
        }
        models.push(custom_choice(provider));
    }
}

/// One custom provider's discovered model list: the answer of its
/// endpoint's `GET /models`, held for the session only. Discovered models
/// are live data — they are never written to the preferences file; the
/// provider definition is all that persists.
struct ProviderDiscovery {
    /// The owning provider's model id (its menu identity).
    provider_id: String,
    models: Vec<GatewayModel>,
}

/// Menu rows one provider may contribute from discovery before the rest
/// are dropped — a local server can host hundreds of files, and the menu
/// is not a file browser.
const PROVIDER_DISCOVERY_CAP: usize = 100;

/// The menu row for one model discovered on a provider's endpoint: a
/// direct choice on the provider's base URL, under the provider's
/// declared ladder, honouring any effort annotation the endpoint itself
/// returned.
fn discovered_choice(provider: &CustomProvider, model: &GatewayModel) -> ModelChoice {
    ModelChoice {
        id: model.id.clone(),
        label: format!("{} · {}", provider.name, model.id),
        blurb: provider.base_url.clone(),
        combo: false,
        local: false,
        backend: None,
        endpoint: Some(provider.base_url.clone()),
        custom: true,
        declared_levels: Some(provider.levels.clone()),
        preset: provider.preset.clone(),
        router_levels: model
            .effort_levels
            .as_ref()
            .map(|levels| parse_router_levels(levels)),
        combo_ladder: None,
        provider_id: Some(provider.model_id.clone()),
    }
}

/// Append each provider's discovered models to a catalogue, after the
/// providers' own rows: ids already listed (gateway, local, the manually
/// typed row, or an earlier provider's discovery) win and are skipped,
/// and each provider contributes at most `PROVIDER_DISCOVERY_CAP` rows.
fn merge_discovered_models(
    models: &mut Vec<ModelChoice>,
    providers: &[CustomProvider],
    discovery: &[ProviderDiscovery],
) {
    for provider in providers {
        let Some(entry) = discovery
            .iter()
            .find(|entry| entry.provider_id == provider.model_id)
        else {
            continue;
        };
        let mut added = 0;
        for model in &entry.models {
            if added >= PROVIDER_DISCOVERY_CAP {
                break;
            }
            if models.iter().any(|choice| choice.id == model.id) {
                continue;
            }
            models.push(discovered_choice(provider, model));
            added += 1;
        }
    }
}

/// How a preset's tile shows its mark: a real brand glyph from the icon
/// set, a full-colour app icon with its own ground baked in, or a
/// monogram tile (the local sources' family tiles, by design).
#[derive(Debug, Clone, Copy, PartialEq)]
enum PresetIcon {
    Brand(&'static str),
    /// A brand glyph letterboxed on a coloured tile: (asset, tile colour,
    /// glyph colour, canvas aspect width/height). For artwork that ships
    /// without its own ground — the tile supplies it.
    TiledBrand(&'static str, u32, u32, f32),
    /// A full-colour app icon whose artwork bakes its own ground
    /// (gradient + rounded square), rendered as an image filling the
    /// tile edge-to-edge; the tile's corner radius clips it.
    AppIcon(&'static str),
    /// (letters, tile colour, letter colour)
    Monogram(&'static str, u32, u32),
}

struct ProviderPreset {
    id: &'static str,
    name: &'static str,
    base_url: &'static str,
    /// Local servers that never ask for a key; the form says so.
    keyless: bool,
    icon: PresetIcon,
}

const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "openai",
        name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-openai", 0x111111, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "anthropic",
        name: "Anthropic",
        base_url: "https://api.anthropic.com/v1",
        keyless: false,
        icon: PresetIcon::Brand("brand-anthropic"),
    },
    ProviderPreset {
        id: "deepseek",
        name: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-deepseek", 0x4D6BFE, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "openrouter",
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-openrouter", 0x7C5CFC, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "gemini",
        name: "Google Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai/",
        keyless: false,
        icon: PresetIcon::Brand("brand-gemini"),
    },
    ProviderPreset {
        id: "xai",
        name: "xAI Grok",
        base_url: "https://api.x.ai/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-xai", 0x111111, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "mistral",
        name: "Mistral",
        base_url: "https://api.mistral.ai/v1",
        keyless: false,
        icon: PresetIcon::Brand("brand-mistral"),
    },
    ProviderPreset {
        id: "groq",
        name: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-groq", 0xF55036, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "ollama",
        name: "Ollama",
        base_url: "http://localhost:11434/v1",
        keyless: true,
        icon: PresetIcon::TiledBrand("brand-ollama", 0x374151, 0xFFFFFF, 1.0),
    },
    ProviderPreset {
        id: "lmstudio",
        name: "LM Studio",
        base_url: "http://localhost:1234/v1",
        keyless: true,
        icon: PresetIcon::TiledBrand("brand-lmstudio", 0x2E6BE6, 0xFFFFFF, 1.0),
    },
];

const ROUTER_PRESETS: &[ProviderPreset] = &[
    // The owner's official logo: a near-black VR + sparkle mark with no
    // baked background (see `brand-vibe-router.svg`), so the tile supplies
    // the brand-yellow ground and the wide mark letterboxes into it.
    ProviderPreset {
        id: "vibe-router",
        name: "Vibe Router",
        base_url: "http://127.0.0.1:20128/v1",
        keyless: false,
        icon: PresetIcon::TiledBrand("brand-vibe-router", 0xFDCC02, 0x101010, 2.0),
    },
    // The owner's supplied app icons: full-bleed artwork with the ground
    // baked in (9Router: orange gradient rounded square + white nodes
    // glyph; OmniRoute: red gradient rounded square + white nodes
    // glyph), so they fill the tile as images instead of mask glyphs.
    ProviderPreset {
        id: "9router",
        name: "9Router",
        base_url: "http://localhost:20128/v1",
        keyless: false,
        icon: PresetIcon::AppIcon("brand-9router"),
    },
    ProviderPreset {
        id: "omniroute",
        name: "OmniRoute",
        base_url: "http://localhost:20128/v1",
        keyless: false,
        icon: PresetIcon::AppIcon("brand-omniroute"),
    },
];

/// Local inference servers: first-class sources whose whole point is the
/// models they serve on this machine, listed by discovery after a save.
const LOCAL_PRESETS: &[ProviderPreset] = &[
    // Vibe Local's fixed default endpoint (va-core `local_node`: HTTP
    // probe on 127.0.0.1:20129, OpenAI-shaped `/v1` surface). The
    // VIBE_LOCAL_HOST / VIBE_LOCAL_PORT environment overrides apply to
    // the built-in node rows, not to a provider saved from this preset.
    ProviderPreset {
        id: "vibe-local",
        name: "Vibe Local",
        base_url: "http://127.0.0.1:20129/v1",
        keyless: true,
        icon: PresetIcon::Monogram("VL", 0xFDCC02, 0x101010),
    },
    // Unsloth Studio's official local API (OpenAI/Anthropic-compatible,
    // `GET /v1/models` included) on its default port 8888. Access is
    // secured by a key the user generates in Studio's Settings > API
    // (`sk-unsloth-…`), so the key field stays — Studio's opt-in keyless
    // inference for localhost simply leaves it empty.
    ProviderPreset {
        id: "unsloth",
        name: "Unsloth Studio",
        base_url: "http://localhost:8888/v1",
        keyless: false,
        icon: PresetIcon::Monogram("U", 0x4D7C0F, 0xFFFFFF),
    },
];

fn preset_by_id(id: &str) -> Option<&'static ProviderPreset> {
    PROVIDER_PRESETS
        .iter()
        .chain(ROUTER_PRESETS)
        .chain(LOCAL_PRESETS)
        .find(|preset| preset.id == id)
}

/// The Add Provider form's text fields, in tab order.
const PROVIDER_FIELD_NAME: usize = 0;
const PROVIDER_FIELD_URL: usize = 1;
const PROVIDER_FIELD_KEY: usize = 2;
const PROVIDER_FIELD_MODEL: usize = 3;
const PROVIDER_FIELDS: usize = 4;

/// Efforts the form's toggle chips offer, in ladder order.
const PROVIDER_LEVEL_EFFORTS: [ReasoningEffort; 5] = [
    ReasoningEffort::Minimal,
    ReasoningEffort::Low,
    ReasoningEffort::Medium,
    ReasoningEffort::High,
    ReasoningEffort::XHigh,
];

#[derive(Clone, Default)]
struct ProviderForm {
    open: bool,
    preset: Option<String>,
    name: String,
    base_url: String,
    key: String,
    model_id: String,
    selections: [InputSelection; PROVIDER_FIELDS],
    /// Toggle state parallel to `PROVIDER_LEVEL_EFFORTS`.
    levels: [bool; 5],
    /// Protocol toggle: smart detection keeps this current while the URL
    /// and key fields change, until the user picks a side explicitly.
    api_kind: WireFormat,
    /// True once the user clicked the protocol toggle this form session;
    /// detection never overrides a manual choice afterwards.
    api_kind_touched: bool,
    error: Option<String>,
}

impl ProviderForm {
    fn new() -> Self {
        Self {
            // The conservative trio every reasoning model honours.
            levels: [false, true, true, true, false],
            ..Self::default()
        }
    }

    fn field(&self, index: usize) -> &str {
        match index {
            PROVIDER_FIELD_NAME => &self.name,
            PROVIDER_FIELD_URL => &self.base_url,
            PROVIDER_FIELD_KEY => &self.key,
            _ => &self.model_id,
        }
    }

    /// A field's text and selection together, for the shared input editor:
    /// two disjoint field borrows the borrow checker accepts as one call.
    fn field_parts(&mut self, index: usize) -> (&mut String, &mut InputSelection) {
        let selection = &mut self.selections[index];
        let text = match index {
            PROVIDER_FIELD_NAME => &mut self.name,
            PROVIDER_FIELD_URL => &mut self.base_url,
            PROVIDER_FIELD_KEY => &mut self.key,
            _ => &mut self.model_id,
        };
        (text, selection)
    }

    fn declared_levels(&self) -> Vec<ThinkingLevel> {
        PROVIDER_LEVEL_EFFORTS
            .iter()
            .zip(self.levels)
            .filter(|(_, on)| *on)
            .map(|(effort, _)| ThinkingLevel::from_effort(*effort))
            .collect()
    }

    /// The preset this form still represents: the chosen preset counts only
    /// while its base URL is untouched, so editing the URL away reverts the
    /// form to fully manual (and a later save stores no preset).
    fn effective_preset(&self) -> Option<&'static ProviderPreset> {
        let preset = preset_by_id(self.preset.as_deref()?)?;
        (preset.base_url == self.base_url).then_some(preset)
    }
}

/// Smart protocol detection for the Add Provider form, from the two
/// signals a user naturally provides: the base URL and the key shape.
/// Anthropic signals win first (an `sk-ant-` key also starts with `sk-`);
/// `None` means neither side is indicated and the current kind stands.
fn detect_api_kind(base_url: &str, key: &str) -> Option<WireFormat> {
    if base_url.contains("anthropic.com") || key.starts_with("sk-ant-") {
        return Some(WireFormat::Anthropic);
    }
    if base_url.contains("api.openai.com")
        || (key.starts_with("sk-") && !key.starts_with("sk-ant-"))
    {
        return Some(WireFormat::OpenAi);
    }
    None
}

/// The kind the form should show now: detection re-evaluates on every
/// field change, but never overrides a toggle the user set manually.
fn resolve_api_kind(current: WireFormat, touched: bool, base_url: &str, key: &str) -> WireFormat {
    if touched {
        return current;
    }
    detect_api_kind(base_url, key).unwrap_or(current)
}

/// Fail-closed form validation: a name, an http(s) base URL with a host,
/// and a model id are all required; the API key stays optional.
fn validate_provider_form(form: &ProviderForm) -> Result<CustomProvider, String> {
    let name = form.name.trim().to_string();
    if name.is_empty() {
        return Err("Provider name is required.".to_string());
    }
    let base_url = form.base_url.trim().to_string();
    let host = base_url.split("://").nth(1).unwrap_or("");
    if !(base_url.starts_with("http://") || base_url.starts_with("https://")) || host.is_empty() {
        return Err("Base URL must start with http:// or https://.".to_string());
    }
    let model_id = form.model_id.trim().to_string();
    if model_id.is_empty() {
        return Err("Model ID is required.".to_string());
    }
    Ok(CustomProvider {
        name,
        base_url,
        key: form.field(PROVIDER_FIELD_KEY).trim().to_string(),
        model_id,
        levels: form.declared_levels(),
        preset: form.effective_preset().map(|preset| preset.id.to_string()),
        api_kind: form.api_kind,
    })
}

fn provider_form_valid(form: &ProviderForm) -> bool {
    validate_provider_form(form).is_ok()
}

/// The New Workspace panel's state: one text field (the name), the
/// folder list, the colour choice, and the index toggle. A fresh form
/// opens on the first palette colour with indexing on — the project
/// defaults; quick tasks remain the no-setup path.
#[derive(Clone, Default)]
struct WorkspaceForm {
    open: bool,
    name: String,
    selection: InputSelection,
    folders: Vec<PathBuf>,
    color: usize,
    index_enabled: bool,
    error: Option<String>,
}

impl WorkspaceForm {
    fn new() -> Self {
        Self {
            index_enabled: true,
            ..Self::default()
        }
    }
}

fn workspace_form_valid(form: &WorkspaceForm) -> bool {
    build_workspace(
        String::new(),
        &form.name,
        form.folders.clone(),
        form.color,
        form.index_enabled,
    )
    .is_ok()
}

/// Render-ready masked view of the API key field: one bullet per real
/// character, with the selection re-based onto bullet byte offsets so the
/// shared input renderer places its caret and highlight correctly. The real
/// value never reaches the renderer.
fn masked_field(value: &str, selection: &InputSelection) -> (String, InputSelection) {
    let bullets = "•".repeat(value.chars().count());
    let rebase = |byte: usize| value[..byte.min(value.len())].chars().count() * "•".len();
    let mut display = selection.clone();
    display.anchor = rebase(selection.anchor);
    display.head = rebase(selection.head);
    (bullets, display)
}

// ------------------------------------------- custom provider persistence
//
// Custom providers persist as ONE JSON blob under a single preferences key.
// The crate has no JSON dependency, so the codec below is hand-rolled for
// exactly this shape — and the preferences file is hand-editable, so the
// parser fails closed: anything malformed drops the whole blob instead of
// half-trusting it.
//
// NOTE: the API key lives in the local preferences file alongside the other
// settings. That is the local-first trade-off of this app; the key is
// masked in the form, never logged, and only ever sent as the provider's
// own Authorization header.

const CUSTOM_PROVIDERS_KEY: &str = "providers.custom";

fn stored_custom_providers() -> Vec<CustomProvider> {
    let Some(path) = preferences_path() else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == CUSTOM_PROVIDERS_KEY).then(|| parse_custom_providers(value))
        })
        .unwrap_or_default()
}

fn store_custom_providers(providers: &[CustomProvider]) {
    write_preference(CUSTOM_PROVIDERS_KEY, &providers_to_json(providers));
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn providers_to_json(providers: &[CustomProvider]) -> String {
    let mut out = String::from("[");
    for (index, provider) in providers.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let levels = provider
            .levels
            .iter()
            .map(|level| format!("\"{}\"", level.effort().as_str()))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&format!(
            "{{\"name\":\"{}\",\"base_url\":\"{}\",\"api_key\":\"{}\",\"model_id\":\"{}\",\"levels\":[{levels}]",
            json_escape(&provider.name),
            json_escape(&provider.base_url),
            json_escape(&provider.key),
            json_escape(&provider.model_id),
        ));
        if let Some(preset) = &provider.preset {
            out.push_str(&format!(",\"preset\":\"{}\"", json_escape(preset)));
        }
        // Only the non-default kind is written, so blobs saved by older
        // builds (and OpenAI providers saved now) stay byte-identical.
        if provider.api_kind == WireFormat::Anthropic {
            out.push_str(",\"api_kind\":\"anthropic\"");
        }
        out.push('}');
    }
    out.push(']');
    out
}

/// Minimal JSON cursor for exactly the shape `providers_to_json` writes:
/// an array of flat objects with string values and one string array.
struct JsonCursor<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, pos: 0 }
    }

    fn skip_ws(&mut self) {
        while let Some(byte) = self.text.as_bytes().get(self.pos) {
            if byte.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip_ws();
        if self.text.as_bytes().get(self.pos) == Some(&byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.text.as_bytes().get(self.pos).copied()
    }

    fn literal(&mut self, word: &str) -> Option<()> {
        self.skip_ws();
        if self.text[self.pos..].starts_with(word) {
            self.pos += word.len();
            Some(())
        } else {
            None
        }
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.text[self.pos..].chars().next()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn number(&mut self) -> Option<i64> {
        self.skip_ws();
        let start = self.pos;
        if self.text.as_bytes().get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let digits = self.pos;
        while let Some(byte) = self.text.as_bytes().get(self.pos) {
            if byte.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digits {
            self.pos = start;
            return None;
        }
        self.text[start..self.pos].parse().ok()
    }

    fn boolean(&mut self) -> Option<bool> {
        if self.literal("true").is_some() {
            Some(true)
        } else if self.literal("false").is_some() {
            Some(false)
        } else {
            None
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out = String::new();
        loop {
            match self.next_char()? {
                '"' => return Some(out),
                '\\' => match self.next_char()? {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' => {
                        let hex = self.text.get(self.pos..self.pos + 4)?;
                        let code = u32::from_str_radix(hex, 16).ok()?;
                        self.pos += 4;
                        out.push(char::from_u32(code)?);
                    }
                    _ => return None,
                },
                ch => out.push(ch),
            }
        }
    }
}

fn parse_custom_providers(raw: &str) -> Vec<CustomProvider> {
    let mut cursor = JsonCursor::new(raw.trim());
    let mut providers = Vec::new();
    if !cursor.eat(b'[') {
        return Vec::new();
    }
    if cursor.eat(b']') {
        return providers;
    }
    loop {
        let Some(provider) = parse_custom_provider(&mut cursor) else {
            return Vec::new();
        };
        providers.push(provider);
        if cursor.eat(b',') {
            continue;
        }
        if cursor.eat(b']') {
            return providers;
        }
        return Vec::new();
    }
}

fn parse_custom_provider(cursor: &mut JsonCursor) -> Option<CustomProvider> {
    if !cursor.eat(b'{') {
        return None;
    }
    let mut name = None;
    let mut base_url = None;
    let mut saved_key = None;
    let mut model_id = None;
    let mut levels: Vec<ThinkingLevel> = Vec::new();
    let mut preset = None;
    // Blobs written before the protocol toggle have no api_kind field;
    // they were all OpenAI-shaped, so that is the default.
    let mut api_kind = WireFormat::OpenAi;
    if !cursor.eat(b'}') {
        loop {
            let key = cursor.string()?;
            if !cursor.eat(b':') {
                return None;
            }
            match key.as_str() {
                "name" => name = Some(cursor.string()?),
                "base_url" => base_url = Some(cursor.string()?),
                "api_key" => saved_key = Some(cursor.string()?),
                "model_id" => model_id = Some(cursor.string()?),
                "api_kind" => {
                    // Unknown values fall back to OpenAI rather than
                    // dropping the provider.
                    if cursor.string()?.as_str() == "anthropic" {
                        api_kind = WireFormat::Anthropic;
                    }
                }
                "preset" => {
                    if cursor.peek() == Some(b'n') {
                        cursor.literal("null")?;
                    } else {
                        preset = Some(cursor.string()?);
                    }
                }
                "levels" => {
                    if !cursor.eat(b'[') {
                        return None;
                    }
                    if !cursor.eat(b']') {
                        loop {
                            let raw = cursor.string()?;
                            // Unknown effort strings are dropped, never
                            // guessed; Auto is not a ladder rung.
                            if let Ok(effort) = raw.parse::<ReasoningEffort>() {
                                let level = ThinkingLevel::from_effort(effort);
                                if effort != ReasoningEffort::Auto && !levels.contains(&level) {
                                    levels.push(level);
                                }
                            }
                            if cursor.eat(b',') {
                                continue;
                            }
                            if cursor.eat(b']') {
                                break;
                            }
                            return None;
                        }
                    }
                }
                // Unknown fields are skipped only when they hold a string;
                // any other shape fails closed.
                _ => {
                    cursor.string()?;
                }
            }
            if cursor.eat(b',') {
                continue;
            }
            if cursor.eat(b'}') {
                break;
            }
            return None;
        }
    }
    // Levels are kept in ladder order regardless of file order.
    levels.sort_by_key(|level| {
        ThinkingLevel::ALL
            .iter()
            .position(|rung| rung == level)
            .unwrap_or(usize::MAX)
    });
    Some(CustomProvider {
        name: name.filter(|value| !value.trim().is_empty())?,
        base_url: base_url.filter(|value| !value.trim().is_empty())?,
        key: saved_key.unwrap_or_default(),
        model_id: model_id.filter(|value| !value.trim().is_empty())?,
        levels,
        // A preset id that no longer exists keeps the provider but loses
        // the (meaningless) icon link.
        preset: preset.filter(|id| preset_by_id(id).is_some()),
        api_kind,
    })
}

// ---------------------------------------------------------------- workspaces
//
// A workspace is a named project container — what you create to start a
// real project. It binds one or more source folders and carries a colour
// identity and an index preference. Chats created while a workspace is
// active belong to it; chats with no workspace are quick tasks, the
// no-setup path. Workspaces persist as ONE JSON blob under a single
// preferences key with the same hand-rolled, fail-closed codec as custom
// providers: a malformed blob reads as "no workspaces" rather than
// half-trusting hand-edited JSON.

const WORKSPACES_KEY: &str = "workspaces.v1";

/// The fixed identity palette. A workspace stores an index into it, so
/// the preferences file never carries raw colour values, and a
/// hand-edited index can only ever clamp — never break rendering.
const WORKSPACE_COLORS: [u32; 8] = [
    0xFDCC02, 0x4ADE80, 0x60A5FA, 0xFB923C, 0xF472B6, 0xA78BFA, 0x2DD4BF, 0xFB7185,
];

/// The palette entry for a stored colour index, resolved the same way on
/// every surface; the modulo is what makes a hand-edited index clamp
/// instead of breaking rendering.
fn workspace_hex(index: usize) -> u32 {
    WORKSPACE_COLORS[index % WORKSPACE_COLORS.len()]
}

#[derive(Clone, Debug, PartialEq)]
struct Workspace {
    id: String,
    name: String,
    folders: Vec<PathBuf>,
    /// Index into `WORKSPACE_COLORS`; clamped by `build_workspace`.
    color: usize,
    index_enabled: bool,
}

/// Ids only need to be unique within one preferences file: wall-clock
/// millis plus a process counter is plenty, and stays dependency-free.
fn new_workspace_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0);
    format!("ws-{millis:x}-{seq}")
}

/// Fail-closed workspace validation, shared by the create form and the
/// preferences parser: a trimmed non-empty name, at least one source
/// folder, and a colour index clamped into the palette.
fn build_workspace(
    id: String,
    name: &str,
    folders: Vec<PathBuf>,
    color: usize,
    index_enabled: bool,
) -> Result<Workspace, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Workspace name is required.".to_string());
    }
    if folders.is_empty() {
        return Err("Add at least one source folder.".to_string());
    }
    Ok(Workspace {
        id,
        name,
        folders,
        color: color.min(WORKSPACE_COLORS.len() - 1),
        index_enabled,
    })
}

fn stored_workspaces() -> (Vec<Workspace>, Option<String>) {
    let Some(path) = preferences_path() else {
        return (Vec::new(), None);
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (Vec::new(), None);
    };
    raw.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == WORKSPACES_KEY).then(|| parse_workspaces(value))
        })
        .unwrap_or_default()
}

fn store_workspaces(workspaces: &[Workspace], active: Option<&str>) {
    write_preference(WORKSPACES_KEY, &workspaces_to_json(workspaces, active));
}

fn workspaces_to_json(workspaces: &[Workspace], active: Option<&str>) -> String {
    let mut out = String::from("{");
    if let Some(active) = active {
        out.push_str(&format!("\"active\":\"{}\",", json_escape(active)));
    }
    out.push_str("\"workspaces\":[");
    for (index, workspace) in workspaces.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let folders = workspace
            .folders
            .iter()
            .map(|folder| format!("\"{}\"", json_escape(&folder.to_string_lossy())))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"folders\":[{folders}],\"color\":{},\"index\":{}}}",
            json_escape(&workspace.id),
            json_escape(&workspace.name),
            workspace.color,
            workspace.index_enabled,
        ));
    }
    out.push_str("]}");
    out
}

fn parse_workspaces(raw: &str) -> (Vec<Workspace>, Option<String>) {
    parse_workspaces_inner(raw).unwrap_or_default()
}

fn parse_workspaces_inner(raw: &str) -> Option<(Vec<Workspace>, Option<String>)> {
    let mut cursor = JsonCursor::new(raw.trim());
    let mut workspaces = Vec::new();
    let mut active = None;
    if !cursor.eat(b'{') {
        return None;
    }
    if !cursor.eat(b'}') {
        loop {
            let key = cursor.string()?;
            if !cursor.eat(b':') {
                return None;
            }
            match key.as_str() {
                "active" => {
                    if cursor.peek() == Some(b'n') {
                        cursor.literal("null")?;
                    } else {
                        active = Some(cursor.string()?);
                    }
                }
                "workspaces" => {
                    if !cursor.eat(b'[') {
                        return None;
                    }
                    if !cursor.eat(b']') {
                        loop {
                            workspaces.push(parse_workspace(&mut cursor)?);
                            if cursor.eat(b',') {
                                continue;
                            }
                            if cursor.eat(b']') {
                                break;
                            }
                            return None;
                        }
                    }
                }
                // Unknown fields are skipped only when they hold a string;
                // any other shape fails closed, like the provider codec.
                _ => {
                    cursor.string()?;
                }
            }
            if cursor.eat(b',') {
                continue;
            }
            if cursor.eat(b'}') {
                break;
            }
            return None;
        }
    }
    // An active id that names no stored workspace resolves to none.
    let active = active.filter(|id| workspaces.iter().any(|workspace| &workspace.id == id));
    Some((workspaces, active))
}

fn parse_workspace(cursor: &mut JsonCursor) -> Option<Workspace> {
    if !cursor.eat(b'{') {
        return None;
    }
    let mut id = None;
    let mut name = None;
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut color = 0usize;
    let mut index_enabled = false;
    if !cursor.eat(b'}') {
        loop {
            let key = cursor.string()?;
            if !cursor.eat(b':') {
                return None;
            }
            match key.as_str() {
                "id" => id = Some(cursor.string()?),
                "name" => name = Some(cursor.string()?),
                "folders" => {
                    if !cursor.eat(b'[') {
                        return None;
                    }
                    if !cursor.eat(b']') {
                        loop {
                            folders.push(PathBuf::from(cursor.string()?));
                            if cursor.eat(b',') {
                                continue;
                            }
                            if cursor.eat(b']') {
                                break;
                            }
                            return None;
                        }
                    }
                }
                "color" => color = cursor.number()?.max(0) as usize,
                "index" => index_enabled = cursor.boolean()?,
                _ => {
                    cursor.string()?;
                }
            }
            if cursor.eat(b',') {
                continue;
            }
            if cursor.eat(b'}') {
                break;
            }
            return None;
        }
    }
    let id = id.filter(|value| !value.trim().is_empty())?;
    build_workspace(id, &name?, folders, color, index_enabled).ok()
}

/// Whether a chat belongs to the given context: `Some(id)` is that
/// workspace's chat list, `None` is quick tasks.
fn chat_in_context(chat: &ChatThread, workspace: Option<&str>) -> bool {
    chat.workspace_id.as_deref() == workspace
}

fn chats_in_context(chats: &[ChatThread], workspace: Option<&str>) -> Vec<ChatThread> {
    chats
        .iter()
        .filter(|chat| chat_in_context(chat, workspace))
        .cloned()
        .collect()
}

/// Directories the workspace index never descends into: VCS internals
/// and build output would drown the file list in noise.
const INDEX_SKIP_DIRS: [&str; 3] = [".git", "target", "node_modules"];

/// The index scan cap: enough to describe a real project, small enough
/// that activation stays instant.
const INDEX_FILE_CAP: usize = 2000;

/// Bounded, std-only scan of a workspace's source folders collecting the
/// file paths the file/search surfaces consume. Unreadable directories
/// are skipped, never fatal; symlinks are not followed, so a link cycle
/// cannot loop the scan.
fn scan_workspace_files(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack: Vec<PathBuf> = folders.to_vec();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if files.len() >= INDEX_FILE_CAP {
                files.sort();
                return files;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let name = entry.file_name();
                if !INDEX_SKIP_DIRS.iter().any(|skip| name == *skip) {
                    stack.push(entry.path());
                }
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    files
}

/// Which text field platform input belongs to (see `input_target`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InputTarget {
    Composer,
    Search,
    Provider(usize),
    Workspace,
}

pub struct GlassPreview {
    mode: ExecutionMode,
    day: bool,
    nav_open: bool,
    nav_epoch: usize,
    nav_pinned: bool,
    nav_hovered: bool,
    section: DrawerSection,
    section_epoch: usize,
    search_open: bool,
    search_epoch: usize,
    search_query: String,
    search_selection: InputSelection,
    search_index: usize,
    show_tokens: bool,
    show_warnings: bool,
    context_hovered: bool,
    context_epoch: usize,
    compacted: HashSet<u64>,
    editor_file: EditorFile,
    selected_change: &'static str,
    all_runs: bool,
    applied_chats: Vec<u64>,
    chats: Vec<ChatThread>,
    active_chat: u64,
    next_chat: u64,
    chat_epoch: usize,
    model: usize,
    models: Vec<ModelChoice>,
    model_catalog: ModelCatalog,
    thinking: ThinkingLevel,
    thinking_epoch: usize,
    thinking_from: Option<usize>,
    model_menu: bool,
    custom_providers: Vec<CustomProvider>,
    /// Session-level model lists discovered from custom providers'
    /// endpoints; never persisted (see `ProviderDiscovery`).
    provider_discovery: Vec<ProviderDiscovery>,
    /// Providers a discovery fetch was already attempted for this session,
    /// so selecting a row doesn't refetch on every click. Saving a
    /// provider always forces a fresh attempt.
    discovery_attempted: HashSet<String>,
    provider_form: ProviderForm,
    provider_editing: bool,
    provider_active: usize,
    provider_focus: [FocusHandle; PROVIDER_FIELDS],
    workspace_form: WorkspaceForm,
    workspace_editing: bool,
    workspace_focus: FocusHandle,
    session_map: bool,
    workspaces: Vec<Workspace>,
    active_workspace: Option<String>,
    /// The running workspace-switch dissolve, if any. While it lives,
    /// the pending switch is unapplied: the visible context is still
    /// the one the wave is covering.
    dissolve: Option<Dissolve>,
    /// Bumped per dissolve so a superseded timer loop stops instead of
    /// stepping its successor.
    dissolve_gen: usize,
    /// The active workspace's first folder: where the repo snapshot
    /// points while a workspace is active. `None` restores the launch
    /// checkout — the pre-workspace behaviour.
    repo_start: Option<PathBuf>,
    /// File paths from the active workspace's index scan; empty while
    /// indexing is off or no workspace is active.
    workspace_files: Vec<PathBuf>,
    /// The workspace file open in the editor drawer, if any. Cleared on
    /// every context switch, so the editor never shows a file from a
    /// workspace the user has left.
    editor_workspace: Option<WorkspaceFileView>,
    /// True when the active workspace's folders are all gone from disk:
    /// the index is empty because there is nothing left to scan, and
    /// the rail chip says so instead of reporting zero files.
    workspace_index_missing: bool,
    repo: RepoSnapshot,
    live: Option<WorkbenchState>,
    web_search: bool,
    attachments: Vec<Attachment>,
    draft: String,
    draft_selection: InputSelection,
    parked_drafts: HashMap<u64, ComposerDraft>,
    typo_notice: Option<usize>,
    typo_notice_epoch: usize,
    sent: Vec<SentMessage>,
    replies: HashMap<u64, Vec<String>>,
    nav_focus: FocusHandle,
    search_focus: FocusHandle,
    composer_focus: FocusHandle,
    composer_scroll: ScrollHandle,
    thread_scroll: ScrollHandle,
    drawer_scroll: ScrollHandle,
    thread_settled: bool,
    focus_settled: bool,
}

const SEARCH_LIMIT: usize = 6;

fn single_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn normalize_input(text: &str, search: bool) -> String {
    if search {
        single_line(text)
    } else {
        text.replace("\r\n", "\n").replace('\r', "\n")
    }
}

/// GPUI clips text without painting an ellipsis, so trim long labels ourselves.
fn ellipsize(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn draft_title(text: &str) -> String {
    ellipsize(text.lines().next().unwrap_or(text).trim(), 32)
}

impl GlassPreview {
    pub fn new(mode: ExecutionMode, cx: &mut Context<Self>) -> Self {
        REDUCE_MOTION.store(prefers_reduced_motion(), Ordering::Relaxed);
        // The day/night choice survives a relaunch; night is the first-run look.
        let day = stored_theme().unwrap_or(false);
        DAY_MODE.store(day, Ordering::Relaxed);
        // Chats open on the latest turn, not the oldest.
        let thread_scroll = ScrollHandle::new();
        let live = load_live(mode);
        let chats = initial_chats(&live);
        let next_chat = chats.len() as u64;
        let (workspaces, active_workspace) = stored_workspaces();
        let repo_start = active_workspace.as_ref().and_then(|id| {
            workspaces
                .iter()
                .find(|workspace| &workspace.id == id)
                .and_then(|workspace| workspace.folders.first().cloned())
        });
        let custom_providers = stored_custom_providers();
        let mut models = fallback_models();
        merge_custom_providers(&mut models, &custom_providers);
        // Each model remembers its own thinking level across launches.
        let thinking = models
            .first()
            .and_then(|choice| stored_thinking(&choice.id))
            .unwrap_or(ThinkingLevel::Auto);
        let mut preview = Self {
            mode,
            day,
            nav_open: false,
            nav_epoch: 0,
            nav_pinned: false,
            nav_hovered: false,
            section: DrawerSection::Session,
            section_epoch: 0,
            search_open: false,
            search_epoch: 0,
            search_query: String::new(),
            search_selection: InputSelection::default(),
            search_index: 0,
            show_tokens: false,
            show_warnings: false,
            context_hovered: false,
            context_epoch: 0,
            compacted: HashSet::new(),
            editor_file: EditorFile::Theme,
            selected_change: "theme.rs",
            all_runs: false,
            applied_chats: Vec::new(),
            chats,
            active_chat: 0,
            next_chat,
            chat_epoch: 0,
            model: 0,
            models,
            model_catalog: ModelCatalog::Builtin,
            thinking,
            thinking_epoch: 0,
            thinking_from: None,
            model_menu: false,
            custom_providers,
            provider_discovery: Vec::new(),
            discovery_attempted: HashSet::new(),
            provider_form: ProviderForm::new(),
            provider_editing: false,
            provider_active: 0,
            provider_focus: [
                cx.focus_handle(),
                cx.focus_handle(),
                cx.focus_handle(),
                cx.focus_handle(),
            ],
            workspace_form: WorkspaceForm::default(),
            workspace_editing: false,
            workspace_focus: cx.focus_handle(),
            session_map: false,
            workspaces,
            active_workspace,
            dissolve: None,
            dissolve_gen: 0,
            repo_start,
            workspace_files: Vec::new(),
            editor_workspace: None,
            workspace_index_missing: false,
            repo: RepoSnapshot::default(),
            live,
            web_search: false,
            attachments: Vec::new(),
            draft: String::new(),
            draft_selection: InputSelection::default(),
            parked_drafts: HashMap::new(),
            typo_notice: None,
            typo_notice_epoch: 0,
            sent: Vec::new(),
            replies: HashMap::new(),
            nav_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            composer_focus: cx.focus_handle(),
            composer_scroll: ScrollHandle::new(),
            thread_scroll,
            drawer_scroll: ScrollHandle::new(),
            thread_settled: false,
            focus_settled: false,
        };
        preview.refresh_models(cx);
        preview.refresh_repo(cx);
        // A restored active workspace owns the visible context from the
        // first frame: settle the open chat into it and run its index.
        preview.settle_context_chat();
        preview.refresh_workspace_index(cx);
        preview
    }

    fn refresh_models(&mut self, cx: &mut Context<Self>) {
        if self.model_catalog == ModelCatalog::Loading {
            return;
        }
        self.model_catalog = ModelCatalog::Loading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_executor()
                .spawn(async {
                    let router = va_core::router_client::fetch_v1_models_detailed_default(900);
                    let (host, port) = va_core::local_node::local_endpoint();
                    let local = va_core::local_node::probe_vibe_local(&host, port, 400);
                    let workers = va_core::local_node::discover_lan_workers(
                        va_core::local_node::discovery_port(),
                        200,
                    );
                    (router, local, workers)
                })
                .await;
            this.update(cx, |this, cx| this.apply_discovered_models(fetched, cx))
                .ok();
        })
        .detach();
    }

    fn apply_discovered_models(
        &mut self,
        fetched: (
            Result<Vec<GatewayModel>, String>,
            Option<LocalNodeStatus>,
            Vec<LocalNodeStatus>,
        ),
        cx: &mut Context<Self>,
    ) {
        let (router, local, workers) = fetched;
        let mut models = merge_model_catalog(router, local, workers);
        if models.is_empty() {
            self.model_catalog = ModelCatalog::Builtin;
            cx.notify();
            return;
        }
        merge_custom_providers(&mut models, &self.custom_providers);
        merge_discovered_models(
            &mut models,
            &self.custom_providers,
            &self.provider_discovery,
        );
        self.thinking_from = self.thinking_shown_index();
        self.thinking_epoch = self.thinking_epoch.wrapping_add(1);
        let active_id = self.models.get(self.model).map(|choice| choice.id.clone());
        self.model = active_id
            .and_then(|id| models.iter().position(|choice| choice.id == id))
            .unwrap_or(0);
        self.models = models;
        self.model_catalog = ModelCatalog::Live;
        self.thinking = self
            .models
            .get(self.model)
            .and_then(|choice| stored_thinking(&choice.id))
            .unwrap_or(ThinkingLevel::Auto);
        cx.notify();
    }

    /// Fetch one custom provider's model list from its endpoint
    /// (`GET {base}/models`) on the background executor. OpenAI-wire
    /// providers only: the Anthropic native wire has no model-listing
    /// route. `force` (a save) always refetches; otherwise each provider
    /// is attempted at most once per session. Failure is silent — the
    /// manually typed model row simply stays the provider's only row.
    fn discover_provider_models(&mut self, provider_id: &str, force: bool, cx: &mut Context<Self>) {
        let Some(provider) = self
            .custom_providers
            .iter()
            .find(|provider| provider.model_id == provider_id)
            .cloned()
        else {
            return;
        };
        if provider.api_kind != WireFormat::OpenAi {
            return;
        }
        if force {
            self.discovery_attempted.insert(provider_id.to_string());
            // A superseded definition's models must not outlive it: drop
            // the old list now; a failed refetch leaves the manual row.
            self.provider_discovery
                .retain(|entry| entry.provider_id != provider_id);
        } else if !self.discovery_attempted.insert(provider_id.to_string()) {
            return;
        }
        let auth = va_core::router_client::RouterAuth {
            bearer: Some(provider.key.clone()).filter(|key| !key.is_empty()),
            api_key: None,
        };
        let base_url = provider.base_url.clone();
        let provider_id = provider_id.to_string();
        cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_executor()
                .spawn(async move {
                    va_core::router_client::fetch_provider_models(&base_url, &auth, 1_500)
                })
                .await;
            this.update(cx, |this, cx| {
                this.apply_provider_discovery(&provider_id, fetched, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Land a discovery answer: replace the provider's discovered rows
    /// with the fresh list. An error keeps whatever the menu already
    /// shows (on a first attempt, just the manual row) — discovery never
    /// surfaces an error wall.
    fn apply_provider_discovery(
        &mut self,
        provider_id: &str,
        fetched: Result<Vec<GatewayModel>, String>,
        cx: &mut Context<Self>,
    ) {
        let Ok(models) = fetched else {
            return;
        };
        // The provider may have been removed while the fetch was out.
        if !self
            .custom_providers
            .iter()
            .any(|provider| provider.model_id == provider_id)
        {
            return;
        }
        self.provider_discovery
            .retain(|entry| entry.provider_id != provider_id);
        self.provider_discovery.push(ProviderDiscovery {
            provider_id: provider_id.to_string(),
            models,
        });
        let selected_id = self.models.get(self.model).map(|choice| choice.id.clone());
        self.models.retain(|choice| {
            !(choice.custom
                && choice.provider_id.as_deref() == Some(provider_id)
                && choice.id != provider_id)
        });
        merge_discovered_models(
            &mut self.models,
            &self.custom_providers,
            &self.provider_discovery,
        );
        if let Some(id) = selected_id {
            self.model = self
                .models
                .iter()
                .position(|choice| choice.id == id)
                .unwrap_or(0);
        }
        cx.notify();
    }

    fn set_nav_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.nav_open == open {
            return;
        }
        self.nav_open = open;
        self.nav_epoch += 1;
        // The drawer pushes the thread, so re-anchor it to the latest turn -
        // once now, and once when the 320ms reveal finishes reflowing.
        self.thread_settled = false;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(380))
                .await;
            this.update(cx, |this, cx| {
                this.thread_settled = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_section(&mut self, section: DrawerSection, cx: &mut Context<Self>) {
        if self.section != section {
            self.section = section;
            self.section_epoch += 1;
            // Each panel starts at its own top, not at the offset the previous
            // panel was scrolled to.
            self.drawer_scroll.set_offset(point(px(0.0), px(0.0)));
            if section == DrawerSection::GitHub {
                self.refresh_repo(cx);
            }
        }
        self.model_menu = false;
        self.set_nav_open(true, cx);
    }

    fn reveal_section(&mut self, section: DrawerSection, pin: bool, cx: &mut Context<Self>) {
        // A command asked for a panel by name; land on the content it names.
        self.drawer_scroll.set_offset(point(px(0.0), px(0.0)));
        self.open_section(section, cx);
        if pin && !self.nav_pinned {
            // A command asked for this panel by name, so keep it on screen.
            self.nav_pinned = true;
            self.set_nav_open(true, cx);
        }
    }

    fn open_search(&mut self, window: &mut Window) {
        self.search_open = true;
        self.search_epoch += 1;
        self.search_index = 0;
        self.model_menu = false;
        window.focus(&self.search_focus);
    }

    fn close_search(&mut self, window: &mut Window) {
        if !self.search_open {
            return;
        }
        self.search_open = false;
        self.search_epoch += 1;
        // Reopening starts from the recent list, not the last run's query.
        self.clear_search();
        window.focus(&self.composer_focus);
    }

    fn clear_search(&mut self) {
        self.search_query.clear();
        self.search_selection = InputSelection::default();
        self.search_index = 0;
    }

    /// Which text field platform input currently belongs to. The provider
    /// form only captures input while the model menu is open and one of its
    /// fields was clicked; every other state falls back to the composer, so
    /// a stale editing flag can never swallow composer keystrokes.
    fn input_target(&self) -> InputTarget {
        if self.search_open {
            InputTarget::Search
        } else if self.workspace_form.open && self.workspace_editing {
            InputTarget::Workspace
        } else if self.model_menu && self.provider_form.open && self.provider_editing {
            InputTarget::Provider(self.provider_active)
        } else {
            InputTarget::Composer
        }
    }

    fn input_ref(&self) -> (&str, &InputSelection) {
        match self.input_target() {
            InputTarget::Search => (&self.search_query, &self.search_selection),
            InputTarget::Provider(field) => (
                self.provider_form.field(field),
                &self.provider_form.selections[field],
            ),
            InputTarget::Workspace => (&self.workspace_form.name, &self.workspace_form.selection),
            InputTarget::Composer => (&self.draft, &self.draft_selection),
        }
    }

    fn edit_input(&mut self, edit: impl FnOnce(&mut String, &mut InputSelection)) {
        match self.input_target() {
            InputTarget::Search => {
                let previous = self.search_query.clone();
                edit(&mut self.search_query, &mut self.search_selection);
                // IME bookkeeping also routes through here on Enter; only a real
                // query change should throw away the highlighted row.
                if previous != self.search_query {
                    self.search_index = 0;
                }
            }
            InputTarget::Provider(field) => {
                let previous = self.provider_form.field(field).to_string();
                let (text, selection) = self.provider_form.field_parts(field);
                edit(text, selection);
                // Typing supersedes the last validation error.
                if self.provider_form.field(field) != previous {
                    self.provider_form.error = None;
                    // URL/key edits re-run protocol detection (a manual
                    // toggle choice is never overridden — see
                    // `resolve_api_kind`).
                    self.sync_provider_kind();
                }
            }
            InputTarget::Workspace => {
                let previous = self.workspace_form.name.clone();
                edit(
                    &mut self.workspace_form.name,
                    &mut self.workspace_form.selection,
                );
                if self.workspace_form.name != previous {
                    self.workspace_form.error = None;
                }
            }
            InputTarget::Composer => {
                let before = self.draft.len();
                edit(&mut self.draft, &mut self.draft_selection);
                self.typo_notice = None;
                self.thread_settled = false;
                // The composer caps its height; typing past the last visible line
                // must keep the caret in view.
                if self.draft.len() > before && self.draft_selection.head == self.draft.len() {
                    self.composer_scroll.scroll_to_bottom();
                }
            }
        }
    }

    fn text_shortcut(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        if key.modifiers.control {
            match key.key.as_str() {
                "a" => self.edit_input(|text, selection| {
                    selection.anchor = 0;
                    selection.head = text.len();
                }),
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let text =
                            normalize_input(&text, self.input_target() != InputTarget::Composer);
                        self.edit_input(|value, selection| {
                            selection.replace(value, None, &text);
                        });
                    }
                }
                "c" | "x" => {
                    let selected = {
                        let (text, selection) = self.input_ref();
                        text[selection.range(text)].to_string()
                    };
                    if !selected.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(selected));
                    }
                    if key.key == "x" {
                        self.edit_input(|text, selection| {
                            selection.replace(text, None, "");
                        });
                    }
                }
                _ => return false,
            }
            true
        } else if !key.modifiers.alt && !key.modifiers.platform {
            let mut handled = false;
            self.edit_input(|text, selection| {
                handled = selection.key(text, &key.key, key.modifiers.shift);
            });
            handled
        } else {
            false
        }
    }

    fn on_search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.is_held {
            return;
        }
        if self.text_shortcut(&event.keystroke, cx) {
            cx.notify();
            return;
        }
        let results = search_hits(
            &self.search_query,
            self.active_thread().files,
            self.search_workspace_files(),
        );
        let shown = results.len().min(SEARCH_LIMIT);
        match event.keystroke.key.as_str() {
            "escape" => {
                if self.search_query.is_empty() {
                    self.close_search(window);
                } else {
                    self.clear_search();
                }
            }
            "up" => {
                if shown > 0 {
                    self.search_index = (self.search_index + shown - 1) % shown;
                }
            }
            "down" => {
                if shown > 0 {
                    self.search_index = (self.search_index + 1) % shown;
                }
            }
            "enter" => {
                if let Some(hit) = results.get(self.search_index.min(shown.saturating_sub(1))) {
                    self.run_search_hit(hit.action.clone(), window, cx);
                    return;
                }
            }
            _ => return,
        }
        cx.notify();
    }

    fn on_composer_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }
        if self.text_shortcut(&event.keystroke, cx) {
            cx.notify();
            return;
        }
        let plain_tab = event.keystroke.key == "tab"
            && !event.keystroke.modifiers.shift
            && !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.alt
            && !event.keystroke.modifiers.platform;
        if plain_tab && self.fix_typo(cx) {
            return;
        }
        if event.keystroke.key == "enter" {
            if event.keystroke.modifiers.shift {
                self.edit_input(|text, selection| {
                    selection.replace(text, None, "\n");
                });
                cx.notify();
                return;
            }
            self.send_draft(window, cx);
        }
    }

    fn run_search_hit(
        &mut self,
        action: SearchHitAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            SearchHitAction::Static(action) => self.run_search(action, window, cx),
            SearchHitAction::WorkspaceFile(path) => {
                self.close_search(window);
                self.open_workspace_file(&path);
                self.reveal_section(DrawerSection::Editor, true, cx);
                cx.notify();
            }
        }
    }

    fn run_search(&mut self, action: SearchAction, window: &mut Window, cx: &mut Context<Self>) {
        self.close_search(window);
        match action {
            SearchAction::Chat => {
                self.select_chat(0, window, cx);
                self.reveal_section(DrawerSection::Session, true, cx);
            }
            SearchAction::File(file) => {
                self.editor_file = file;
                self.reveal_section(DrawerSection::Editor, true, cx);
            }
            SearchAction::Change(name) => {
                self.selected_change = name;
                self.reveal_section(DrawerSection::Changes, true, cx);
            }
            SearchAction::Section(section) => self.reveal_section(section, true, cx),
            SearchAction::Map => {
                self.session_map = true;
                self.model_menu = false;
            }
            SearchAction::Theme => self.toggle_theme(cx),
            SearchAction::Tokens => {
                self.toggle_tokens();
                self.reveal_section(DrawerSection::Session, true, cx);
            }
            SearchAction::Warnings => {
                self.show_warnings = true;
                self.reveal_section(DrawerSection::Session, true, cx);
                self.scroll_to_warnings(cx);
            }
            SearchAction::Pin => {
                let next = !self.nav_pinned;
                self.set_pinned(next, cx);
                if next {
                    self.reveal_section(self.section, true, cx);
                }
            }
        }
        cx.notify();
    }

    fn send_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, fixed) = spell::correct(self.draft.trim());
        if text.is_empty() {
            return;
        }
        if let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == self.active_chat)
        {
            if matches!(chat.kind, ChatKind::New) && chat.title == "New chat" {
                chat.title = draft_title(&text);
                chat.meta = "now · just started".to_string();
            }
        }
        // Real engine execution against the workspace (read-only in Chat).
        if let Some(live) = self.live.as_mut() {
            live.set_mode(self.mode);
            if let Some(choice) = self.models.get(self.model) {
                live.set_model(choice.id.clone());
                // Local models carry their direct endpoint; the workbench
                // decides at submit time whether the router is actually
                // offline before using it.
                live.local_endpoint = if choice.local {
                    choice.endpoint.clone()
                } else {
                    None
                };
                // Custom providers bypass the router: their base URL,
                // per-model key and wire protocol go straight to the
                // workbench.
                if choice.custom {
                    live.direct_endpoint = choice.endpoint.clone();
                    // Discovered rows carry their provider's identity;
                    // the provider's own row is found by its model id.
                    let provider = choice
                        .provider_id
                        .as_deref()
                        .and_then(|provider_id| {
                            self.custom_providers
                                .iter()
                                .find(|provider| provider.model_id == provider_id)
                        })
                        .or_else(|| {
                            self.custom_providers
                                .iter()
                                .find(|provider| provider.model_id == choice.id)
                        });
                    live.direct_api_key = provider
                        .map(|provider| provider.key.clone())
                        .filter(|value| !value.is_empty());
                    live.direct_wire = provider.map(|provider| provider.api_kind);
                } else {
                    live.direct_endpoint = None;
                    live.direct_api_key = None;
                    live.direct_wire = None;
                }
            }
            live.reasoning_effort = self.thinking.effort();
            live.prompt_input = text.clone();
            let _ = live.submit_prompt();
            if let Some(reply) = live.thread.iter().rev().find_map(|item| match item {
                crate::state::ThreadItem::Assistant { text, .. } => Some(text.clone()),
                _ => None,
            }) {
                self.replies
                    .entry(self.active_chat)
                    .or_default()
                    .push(reply);
            }
        }
        // Files travel with the message they were attached to.
        let files = std::mem::take(&mut self.attachments);
        self.sent.push(SentMessage {
            chat: self.active_chat,
            text,
            attachments: files,
        });
        self.draft.clear();
        self.draft_selection = InputSelection::default();
        self.thread_settled = false;
        if fixed > 0 {
            self.typo_notice = Some(fixed);
            self.typo_notice_epoch += 1;
            let epoch = self.typo_notice_epoch;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(4200))
                    .await;
                this.update(cx, |this, cx| {
                    if this.typo_notice_epoch == epoch {
                        this.typo_notice = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        window.focus(&self.composer_focus);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(80))
                .await;
            this.update(cx, |this, cx| {
                this.thread_settled = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn set_pinned(&mut self, pinned: bool, cx: &mut Context<Self>) {
        if self.nav_pinned == pinned {
            return;
        }
        self.nav_pinned = pinned;
        let open = pinned || self.nav_hovered;
        self.set_nav_open(open, cx);
    }

    fn close_nav(&mut self, cx: &mut Context<Self>) {
        self.nav_pinned = false;
        self.set_nav_open(false, cx);
    }

    fn toggle_tokens(&mut self) {
        self.show_tokens = !self.show_tokens;
    }

    fn toggle_session_map(&mut self, cx: &mut Context<Self>) {
        self.session_map = !self.session_map;
        self.model_menu = false;
        cx.notify();
    }

    fn close_session_map(&mut self, cx: &mut Context<Self>) {
        if !self.session_map {
            return;
        }
        self.session_map = false;
        cx.notify();
    }

    fn compact_context(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.compact_context();
        }
        if self.compacted.insert(self.active_chat) {
            cx.notify();
        }
    }

    fn context_used(&self, files: usize) -> f32 {
        if let Some(live) = &self.live {
            return (live.context_pct as f32 / 100.0).min(1.0);
        }
        let base = context_usage(files);
        if self.compacted.contains(&self.active_chat) {
            (base * 0.55 * 100.0).round() / 100.0
        } else {
            base
        }
    }

    fn toggle_warnings(&mut self) {
        self.show_warnings = !self.show_warnings;
    }

    fn explain_warnings(&mut self, cx: &mut Context<Self>) {
        // The explanation lives in the Session panel, so reveal it instead of
        // flipping a flag the user cannot see. This is the show action; the
        // panel's own Review/Hide link handles collapsing.
        self.show_warnings = true;
        self.reveal_section(DrawerSection::Session, true, cx);
        self.scroll_to_warnings(cx);
        cx.notify();
    }

    fn scroll_to_warnings(&mut self, cx: &mut Context<Self>) {
        // The detail renders a frame after the section switches, and the
        // drawer is taller than its viewport once the warnings expand.
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(80))
                .await;
            this.update(cx, |this, cx| {
                this.drawer_scroll.scroll_to_bottom();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.day = !self.day;
        self.model_menu = false;
        DAY_MODE.store(self.day, Ordering::Relaxed);
        store_theme(self.day);
        cx.notify();
    }

    fn active_thread(&self) -> &ChatThread {
        self.chats
            .iter()
            .find(|chat| chat.id == self.active_chat)
            .unwrap_or(&self.chats[0])
    }

    fn park_draft(&mut self) {
        let text = std::mem::take(&mut self.draft);
        let selection = std::mem::take(&mut self.draft_selection);
        let attachments = std::mem::take(&mut self.attachments);
        if text.is_empty() && attachments.is_empty() {
            self.parked_drafts.remove(&self.active_chat);
        } else {
            self.parked_drafts.insert(
                self.active_chat,
                ComposerDraft {
                    text,
                    selection,
                    attachments,
                },
            );
        }
    }

    fn restore_draft(&mut self, id: u64) {
        let parked = self.parked_drafts.remove(&id).unwrap_or_default();
        self.draft = parked.text;
        self.draft_selection = parked.selection;
        self.attachments = parked.attachments;
        self.typo_notice = None;
    }

    fn select_chat(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.chats.iter().any(|chat| chat.id == id) {
            return;
        }
        window.focus(&self.composer_focus);
        self.model_menu = false;
        if self.active_chat == id {
            cx.notify();
            return;
        }
        // Every chat keeps its own unfinished prompt; switching must not carry
        // a draft, selection, or attachment into an unrelated conversation.
        self.park_draft();
        self.active_chat = id;
        self.restore_draft(id);
        self.ensure_selected_change();
        self.chat_epoch += 1;
        self.thread_settled = false;
        cx.notify();
    }

    fn ensure_selected_change(&mut self) {
        let count = self
            .chats
            .iter()
            .find(|chat| chat.id == self.active_chat)
            .map(|chat| chat.files)
            .unwrap_or(0);
        let files = changes_for(count);
        if !files.iter().any(|file| file.name == self.selected_change) {
            self.selected_change = files.first().map(|file| file.name).unwrap_or("");
        }
    }

    fn start_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The blank-draft reuse and the new chat both belong to the
        // visible context: a quick task's empty draft must not swallow a
        // chat started inside a workspace, or the other way round.
        let context = self.active_workspace.clone();
        let blank = self
            .chats
            .iter()
            .find(|chat| {
                matches!(chat.kind, ChatKind::New)
                    && chat.title == "New chat"
                    && chat_in_context(chat, context.as_deref())
            })
            .map(|chat| chat.id);
        let id = match blank {
            // An untouched draft is already waiting; typing belongs there.
            Some(id) => id,
            None => {
                let id = self.next_chat;
                self.next_chat += 1;
                self.chats.insert(
                    0,
                    ChatThread {
                        id,
                        title: "New chat".to_string(),
                        meta: "draft · no files".to_string(),
                        files: 0,
                        group: ChatGroup::Today,
                        kind: ChatKind::New,
                        workspace_id: context.clone(),
                    },
                );
                id
            }
        };
        if self.active_chat != id {
            self.park_draft();
            self.active_chat = id;
            self.restore_draft(id);
            self.ensure_selected_change();
            self.chat_epoch += 1;
        }
        self.model_menu = false;
        self.thread_settled = false;
        window.focus(&self.composer_focus);
        cx.notify();
    }

    fn toggle_model_menu(&mut self, cx: &mut Context<Self>) {
        self.model_menu = !self.model_menu;
        if self.model_menu {
            // A freshly opened menu paints the knob at rest; the glide only
            // runs for changes made while the menu is open.
            self.thinking_epoch = 0;
            self.thinking_from = None;
            // Input belongs to the composer until a form field is clicked.
            self.provider_editing = false;
        }
        cx.notify();
    }

    /// The slider index the knob currently rests at for the selected model,
    /// after coercion — the starting point for the next change's glide.
    fn thinking_shown_index(&self) -> Option<usize> {
        let choice = self.models.get(self.model)?;
        let ladder = ladder_for_choice(choice);
        let shown = shown_thinking(choice, &ladder, self.thinking);
        slider_index(&ladder, shown)
    }

    fn set_model(&mut self, model: usize, cx: &mut Context<Self>) {
        self.thinking_from = self.thinking_shown_index();
        self.thinking_epoch = self.thinking_epoch.wrapping_add(1);
        self.model = model.min(self.models.len().saturating_sub(1));
        self.model_menu = false;
        self.thinking = self
            .models
            .get(self.model)
            .and_then(|choice| stored_thinking(&choice.id))
            .unwrap_or(ThinkingLevel::Auto);
        // Selecting any of a custom provider's rows is the cheap moment
        // to learn what its endpoint actually serves (once per session).
        if let Some(provider_id) = self
            .models
            .get(self.model)
            .and_then(|choice| choice.provider_id.clone())
        {
            self.discover_provider_models(&provider_id, false, cx);
        }
        cx.notify();
    }

    fn set_thinking(&mut self, level: ThinkingLevel, cx: &mut Context<Self>) {
        self.thinking_from = self.thinking_shown_index();
        self.thinking_epoch = self.thinking_epoch.wrapping_add(1);
        self.thinking = level;
        if let Some(choice) = self.models.get(self.model) {
            store_thinking(&choice.id, level);
        }
        cx.notify();
    }

    fn toggle_provider_form(&mut self, cx: &mut Context<Self>) {
        self.provider_form.open = !self.provider_form.open;
        self.provider_editing = false;
        if !self.provider_form.open {
            self.provider_form.error = None;
        }
        cx.notify();
    }

    fn focus_provider_field(&mut self, field: usize, window: &mut Window) {
        self.provider_active = field.min(PROVIDER_FIELDS - 1);
        self.provider_editing = true;
        let handle = self.provider_focus[self.provider_active].clone();
        window.focus(&handle);
    }

    fn on_provider_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }
        if self.text_shortcut(&event.keystroke, cx) {
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "tab" => {
                let step = if event.keystroke.modifiers.shift {
                    PROVIDER_FIELDS - 1
                } else {
                    1
                };
                let next = (self.provider_active + step) % PROVIDER_FIELDS;
                self.focus_provider_field(next, window);
            }
            "enter" => self.save_provider(cx),
            "escape" => {
                self.provider_form.open = false;
                self.provider_editing = false;
                window.focus(&self.composer_focus);
            }
            _ => return,
        }
        cx.notify();
    }

    fn apply_preset(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(preset) = preset_by_id(id) else {
            return;
        };
        let form = &mut self.provider_form;
        form.preset = Some(preset.id.to_string());
        form.name = preset.name.to_string();
        form.base_url = preset.base_url.to_string();
        // A preset implies its protocol: Anthropic speaks Messages,
        // every other preset speaks OpenAI chat completions. This is a
        // detection input, not a manual toggle — later URL/key edits may
        // still re-detect until the user picks a side explicitly.
        form.api_kind = if preset.id == "anthropic" {
            WireFormat::Anthropic
        } else {
            WireFormat::OpenAi
        };
        form.error = None;
        // Prefilled fields park their carets at the end of the text.
        for field in [PROVIDER_FIELD_NAME, PROVIDER_FIELD_URL] {
            let len = form.field(field).len();
            form.selections[field].anchor = len;
            form.selections[field].head = len;
        }
        cx.notify();
    }

    fn clear_preset(&mut self, cx: &mut Context<Self>) {
        self.provider_form.preset = None;
        cx.notify();
    }

    fn toggle_provider_level(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(on) = self.provider_form.levels.get_mut(index) {
            *on = !*on;
        }
        cx.notify();
    }

    /// Re-run smart protocol detection after a URL/key edit.
    fn sync_provider_kind(&mut self) {
        let form = &mut self.provider_form;
        form.api_kind = resolve_api_kind(
            form.api_kind,
            form.api_kind_touched,
            &form.base_url,
            &form.key,
        );
    }

    /// The protocol toggle: an explicit user choice that detection will
    /// not override for the rest of this form session.
    fn set_provider_kind(&mut self, kind: WireFormat, cx: &mut Context<Self>) {
        self.provider_form.api_kind = kind;
        self.provider_form.api_kind_touched = true;
        cx.notify();
    }

    fn save_provider(&mut self, cx: &mut Context<Self>) {
        let provider = match validate_provider_form(&self.provider_form) {
            Ok(provider) => provider,
            Err(error) => {
                self.provider_form.error = Some(error);
                cx.notify();
                return;
            }
        };
        let selected_id = self.models.get(self.model).map(|choice| choice.id.clone());
        let model_id = provider.model_id.clone();
        // Re-adding an existing model id replaces the old custom row.
        self.custom_providers
            .retain(|existing| existing.model_id != model_id);
        self.custom_providers.push(provider);
        store_custom_providers(&self.custom_providers);
        // The saved definition supersedes the provider's old rows,
        // discovered ones included; discovery below refetches them.
        self.models.retain(|choice| {
            !(choice.custom
                && (choice.id == model_id
                    || choice.provider_id.as_deref() == Some(model_id.as_str())))
        });
        self.provider_discovery
            .retain(|entry| entry.provider_id != model_id);
        merge_custom_providers(&mut self.models, &self.custom_providers);
        merge_discovered_models(
            &mut self.models,
            &self.custom_providers,
            &self.provider_discovery,
        );
        if let Some(id) = selected_id {
            self.model = self
                .models
                .iter()
                .position(|choice| choice.id == id)
                .unwrap_or(0);
        }
        self.provider_form = ProviderForm::new();
        self.provider_editing = false;
        self.discover_provider_models(&model_id, true, cx);
        cx.notify();
    }

    fn remove_custom_provider(&mut self, model_id: &str, cx: &mut Context<Self>) {
        if !self
            .custom_providers
            .iter()
            .any(|provider| provider.model_id == model_id)
        {
            return;
        }
        let selected_id = self.models.get(self.model).map(|choice| choice.id.clone());
        // The selection counts as removed when it is the provider's own
        // row or any model discovery contributed.
        let removed_selected = self.models.get(self.model).is_some_and(|choice| {
            choice.id == model_id || choice.provider_id.as_deref() == Some(model_id)
        });
        if removed_selected {
            self.thinking_from = self.thinking_shown_index();
            self.thinking_epoch = self.thinking_epoch.wrapping_add(1);
        }
        self.custom_providers
            .retain(|provider| provider.model_id != model_id);
        store_custom_providers(&self.custom_providers);
        self.provider_discovery
            .retain(|entry| entry.provider_id != model_id);
        self.discovery_attempted.remove(model_id);
        self.models.retain(|choice| {
            !(choice.custom
                && (choice.id == model_id || choice.provider_id.as_deref() == Some(model_id)))
        });
        self.model = selected_id
            .as_deref()
            .filter(|id| *id != model_id)
            .and_then(|id| self.models.iter().position(|choice| choice.id == id))
            .unwrap_or(0);
        if removed_selected {
            // A removed selection falls back to the first model and the
            // thinking level stored for it.
            self.thinking = self
                .models
                .get(self.model)
                .and_then(|choice| stored_thinking(&choice.id))
                .unwrap_or(ThinkingLevel::Auto);
        }
        cx.notify();
    }

    fn open_workspace_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace_form = WorkspaceForm {
            open: true,
            ..WorkspaceForm::new()
        };
        self.workspace_editing = true;
        self.model_menu = false;
        window.focus(&self.workspace_focus);
        cx.notify();
    }

    fn close_workspace_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace_form.open = false;
        self.workspace_editing = false;
        window.focus(&self.composer_focus);
        cx.notify();
    }

    fn on_workspace_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }
        if self.text_shortcut(&event.keystroke, cx) {
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" => self.create_workspace(window, cx),
            "escape" => self.close_workspace_form(window, cx),
            _ => return,
        }
        cx.notify();
    }

    fn create_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &self.workspace_form;
        let workspace = match build_workspace(
            new_workspace_id(),
            &form.name,
            form.folders.clone(),
            form.color,
            form.index_enabled,
        ) {
            Ok(workspace) => workspace,
            Err(error) => {
                self.workspace_form.error = Some(error);
                cx.notify();
                return;
            }
        };
        let id = workspace.id.clone();
        self.workspaces.push(workspace);
        self.workspace_form.open = false;
        self.workspace_editing = false;
        // A created workspace becomes the active one: activation stores
        // the list with the active id, retargets the repo, settles the
        // chat context, and focuses the composer.
        self.activate_workspace(&id, window, cx);
    }

    fn add_workspace_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Add source folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            this.update(cx, |this, cx| {
                for path in paths {
                    if !this.workspace_form.folders.contains(&path) {
                        this.workspace_form.folders.push(path);
                    }
                }
                this.workspace_form.error = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_workspace_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.workspace_form.folders.len() {
            self.workspace_form.folders.remove(index);
            cx.notify();
        }
    }

    fn set_workspace_color(&mut self, color: usize, cx: &mut Context<Self>) {
        self.workspace_form.color = color.min(WORKSPACE_COLORS.len() - 1);
        cx.notify();
    }

    fn toggle_workspace_index(&mut self, cx: &mut Context<Self>) {
        self.workspace_form.index_enabled = !self.workspace_form.index_enabled;
        cx.notify();
    }

    fn refresh_repo(&mut self, cx: &mut Context<Self>) {
        if self.repo.loading {
            return;
        }
        self.repo.loading = true;
        cx.notify();
        let start = self.repo_start.clone();
        cx.spawn(async move |this, cx| {
            let mut snapshot = cx
                .background_executor()
                .spawn(async move { snapshot_for(start.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                snapshot.pushing = this.repo.pushing;
                snapshot.note = this.repo.note.clone();
                snapshot.note_error = this.repo.note_error;
                this.repo = snapshot;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn active_workspace_ref(&self) -> Option<&Workspace> {
        let id = self.active_workspace.as_deref()?;
        self.workspaces.iter().find(|workspace| workspace.id == id)
    }

    fn persist_workspaces(&self) {
        store_workspaces(&self.workspaces, self.active_workspace.as_deref());
    }

    /// Point the repo snapshot at the active workspace's first folder —
    /// or back at the launch checkout when none is active — and re-read
    /// it, so branch, status, and the GitHub panel follow the switch.
    fn retarget_repo(&mut self, cx: &mut Context<Self>) {
        self.repo_start = self
            .active_workspace_ref()
            .and_then(|workspace| workspace.folders.first().cloned());
        self.refresh_repo(cx);
    }

    fn activate_workspace(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_workspace.as_deref() == Some(id)
            || !self.workspaces.iter().any(|workspace| workspace.id == id)
        {
            return;
        }
        window.focus(&self.composer_focus);
        let tint = self
            .workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .map(|workspace| workspace_hex(workspace.color))
            .unwrap_or(0xFDCC02);
        self.begin_switch(PendingSwitch::Activate(id.to_string()), tint, cx);
    }

    /// Back to quick tasks: no workspace active, the launch checkout in
    /// the snapshot, and no index held.
    fn deactivate_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_workspace.is_none() {
            return;
        }
        window.focus(&self.composer_focus);
        // Quick tasks wear the brand yellow, the palette's first colour.
        self.begin_switch(PendingSwitch::QuickTasks, 0xFDCC02, cx);
    }

    /// Start the dissolve toward `pending`, tinted with the
    /// destination's colour. A dissolve already running is finished
    /// instantly first, so the visible context never lags two switches
    /// behind the rail. Under reduced motion there is no wave at all:
    /// the switch applies immediately, as it did before the effect.
    fn begin_switch(&mut self, pending: PendingSwitch, tint: u32, cx: &mut Context<Self>) {
        self.finish_dissolve_now(cx);
        if calm() {
            self.apply_switch(pending, cx);
            cx.notify();
            return;
        }
        self.dissolve_gen += 1;
        let gen = self.dissolve_gen;
        self.dissolve = Some(Dissolve {
            started: Instant::now(),
            tint,
            pending,
            swapped: false,
        });
        cx.notify();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(DISSOLVE_STEP).await;
            match this.update(cx, |this, cx| this.step_dissolve(gen, cx)) {
                Ok(true) => {}
                _ => break,
            }
        })
        .detach();
    }

    /// One timer step of the running dissolve: apply the pending switch
    /// at the coverage peak, clear the overlay at the end. Returns
    /// false when the timer loop should stop — finished, superseded by
    /// a newer switch, or no dissolve running.
    fn step_dissolve(&mut self, gen: usize, cx: &mut Context<Self>) -> bool {
        if gen != self.dissolve_gen {
            return false;
        }
        let Some(dissolve) = &self.dissolve else {
            return false;
        };
        let elapsed = dissolve.started.elapsed();
        if !dissolve.swapped && elapsed >= DISSOLVE_COVER {
            let pending = dissolve.pending.clone();
            self.apply_switch(pending, cx);
            if let Some(dissolve) = &mut self.dissolve {
                dissolve.swapped = true;
            }
            cx.notify();
            return true;
        }
        if elapsed >= DISSOLVE_TOTAL {
            self.dissolve = None;
            cx.notify();
            return false;
        }
        cx.notify();
        true
    }

    /// Complete a running dissolve synchronously: apply its pending
    /// switch if the peak has not reached it yet, and drop the overlay.
    fn finish_dissolve_now(&mut self, cx: &mut Context<Self>) {
        if let Some(dissolve) = self.dissolve.take() {
            if !dissolve.swapped {
                self.apply_switch(dissolve.pending, cx);
            }
        }
    }

    /// The state mutation of a context switch, with no timing: set the
    /// active workspace, persist, retarget the repo snapshot, refresh
    /// the index, and settle the open chat into the new context. The
    /// guards keep a stale pending switch (its workspace deleted
    /// mid-dissolve) a no-op.
    fn apply_switch(&mut self, pending: PendingSwitch, cx: &mut Context<Self>) {
        match pending {
            PendingSwitch::Activate(id) => {
                if self.active_workspace.as_deref() == Some(id.as_str())
                    || !self.workspaces.iter().any(|workspace| workspace.id == id)
                {
                    return;
                }
                self.active_workspace = Some(id);
            }
            PendingSwitch::QuickTasks => {
                if self.active_workspace.is_none() {
                    return;
                }
                self.active_workspace = None;
            }
        }
        self.persist_workspaces();
        self.retarget_repo(cx);
        self.refresh_workspace_index(cx);
        // The editor belongs to the context: a file opened under the
        // previous workspace (or quick tasks) never leaks into the new
        // one's drawer.
        self.editor_workspace = None;
        self.settle_context_chat();
    }

    fn delete_workspace(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.workspaces.iter().any(|workspace| workspace.id == id) {
            return;
        }
        self.workspaces.retain(|workspace| workspace.id != id);
        // Deleting a workspace never deletes its chats: they fall back
        // to quick tasks with their history intact.
        for chat in &mut self.chats {
            if chat.workspace_id.as_deref() == Some(id) {
                chat.workspace_id = None;
            }
        }
        if self.active_workspace.as_deref() == Some(id) {
            self.active_workspace = None;
            self.retarget_repo(cx);
            self.refresh_workspace_index(cx);
            self.editor_workspace = None;
        }
        self.persist_workspaces();
        self.settle_context_chat();
        cx.notify();
    }

    /// Keep the open chat inside the visible context after a switch:
    /// select the context's first chat, or start a fresh one when the
    /// context is empty — a new workspace opens on a new chat, the way
    /// a new project does.
    fn settle_context_chat(&mut self) {
        let context = self.active_workspace.clone();
        if self
            .chats
            .iter()
            .any(|chat| chat.id == self.active_chat && chat_in_context(chat, context.as_deref()))
        {
            return;
        }
        self.park_draft();
        let existing = self
            .chats
            .iter()
            .find(|chat| chat_in_context(chat, context.as_deref()))
            .map(|chat| chat.id);
        if let Some(id) = existing {
            self.active_chat = id;
        } else {
            let id = self.next_chat;
            self.next_chat += 1;
            self.chats.insert(
                0,
                ChatThread {
                    id,
                    title: "New chat".to_string(),
                    meta: "draft · no files".to_string(),
                    files: 0,
                    group: ChatGroup::Today,
                    kind: ChatKind::New,
                    workspace_id: context.clone(),
                },
            );
            self.active_chat = id;
        }
        self.restore_draft(self.active_chat);
        self.ensure_selected_change();
        self.chat_epoch += 1;
        self.thread_settled = false;
    }

    /// Run the active workspace's index scan off the UI thread. With
    /// indexing off (or no workspace active) no file list is held.
    fn refresh_workspace_index(&mut self, cx: &mut Context<Self>) {
        // The missing-folder verdict covers the workspace's folders as
        // configured, whether or not indexing is on: a workspace whose
        // folders were deleted from disk gets an honest rail note.
        self.workspace_index_missing = self
            .active_workspace_ref()
            .map(|workspace| index_folders_missing(&workspace.folders))
            .unwrap_or(false);
        let folders = match self.active_workspace_ref() {
            Some(workspace) if workspace.index_enabled => workspace.folders.clone(),
            _ => {
                self.workspace_files = Vec::new();
                return;
            }
        };
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_executor()
                .spawn(async move { scan_workspace_files(&folders) })
                .await;
            this.update(cx, |this, cx| {
                this.workspace_files = files;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Open a workspace-index file in the editor drawer. The real file
    /// is read from disk now, so what renders is what is on disk —
    /// including the honest error view when it has vanished.
    fn open_workspace_file(&mut self, path: &Path) {
        self.editor_workspace = Some(load_workspace_file(path));
    }

    /// The file list the command sheet searches: the active workspace's
    /// index, or `None` in quick tasks, where the sheet keeps its
    /// built-in results.
    fn search_workspace_files(&self) -> Option<&[PathBuf]> {
        self.active_workspace
            .as_ref()
            .map(|_| self.workspace_files.as_slice())
    }

    fn push_repo(&mut self, cx: &mut Context<Self>) {
        if self.repo.pushing {
            return;
        }
        let Some(root) = self.repo.root.clone() else {
            self.refresh_repo(cx);
            return;
        };
        self.repo.pushing = true;
        self.repo.note = None;
        self.repo.note_error = false;
        cx.notify();
        let has_upstream = self.repo.upstream.is_some();
        let start = self.repo_start.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { push_repo_blocking(&root, has_upstream) })
                .await;
            let mut snapshot = cx
                .background_executor()
                .spawn(async move { snapshot_for(start.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                snapshot.pushing = false;
                snapshot.note_error = result.is_err();
                snapshot.note = Some(match result {
                    Ok(false) => {
                        let where_to = snapshot
                            .upstream
                            .clone()
                            .unwrap_or_else(|| "origin".to_string());
                        format!("Already up to date on {where_to}")
                    }
                    Ok(true) => {
                        let branch = snapshot
                            .branch
                            .clone()
                            .unwrap_or_else(|| "HEAD".to_string());
                        let where_to = snapshot
                            .upstream
                            .clone()
                            .unwrap_or_else(|| "origin".to_string());
                        format!("Pushed {branch} to {where_to}")
                    }
                    Err(error) => error,
                });
                this.repo = snapshot;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn fix_typo(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.draft_selection.range(&self.draft).is_empty() {
            return false;
        }
        let Some(fix) = spell::nearest(&self.draft, self.draft_selection.head) else {
            return false;
        };
        let caret = self.draft_selection.head;
        let start = fix.range.start;
        let end = fix.range.end;
        let new_len = fix.replacement.len();
        self.draft.replace_range(fix.range, &fix.replacement);
        // Distant fixes must not yank the caret away from where the user is
        // typing; only the word under the caret takes the caret with it.
        let head = if caret >= end {
            caret - (end - start) + new_len
        } else if caret <= start {
            caret
        } else {
            start + new_len
        };
        self.draft_selection.anchor = head;
        self.draft_selection.head = head;
        self.draft_selection.set_marked(None);
        self.typo_notice = None;
        self.thread_settled = false;
        cx.notify();
        true
    }

    fn toggle_web_search(&mut self, cx: &mut Context<Self>) {
        self.web_search = !self.web_search;
        cx.notify();
    }

    fn attach_files(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach files".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            this.update(cx, |this, cx| {
                this.attachments
                    .extend(paths.iter().map(|path| attachment_for_path(path)));
                this.thread_settled = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_attachment(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.attachments.len() {
            self.attachments.remove(index);
            cx.notify();
        }
    }
}

impl EntityInputHandler for GlassPreview {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (text, _) = self.input_ref();
        let range = crate::ui_kit::from_utf16(text, range.start)
            ..crate::ui_kit::from_utf16(text, range.end);
        actual.replace(crate::ui_kit::to_utf16(text, range.clone()));
        Some(text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (text, selection) = self.input_ref();
        Some(UTF16Selection {
            range: crate::ui_kit::to_utf16(text, selection.range(text)),
            reversed: selection.head < selection.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let (text, selection) = self.input_ref();
        selection
            .marked()
            .map(|range| crate::ui_kit::to_utf16(text, range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.edit_input(|_, selection| selection.set_marked(None));
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = normalize_input(text, self.input_target() != InputTarget::Composer);
        self.edit_input(|value, selection| {
            selection.replace(value, range, &text);
        });
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = normalize_input(text, self.input_target() != InputTarget::Composer);
        self.edit_input(|value, selection| {
            let start = range
                .as_ref()
                .map(|range| crate::ui_kit::from_utf16(value, range.start))
                .or_else(|| selection.marked().map(|range| range.start))
                .unwrap_or_else(|| selection.range(value).start);
            if selection.replace(value, range, &text) {
                selection.set_marked((!text.is_empty()).then_some(start..start + text.len()));
                if let Some(selected) = selected {
                    selection.anchor = start + crate::ui_kit::from_utf16(&text, selected.start);
                    selection.head = start + crate::ui_kit::from_utf16(&text, selected.end);
                }
            }
        });
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<gpui::Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for GlassPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let day = self.day;
        let nav_open = self.nav_open;
        let nav_epoch = self.nav_epoch;
        let nav_pinned = self.nav_pinned;
        let section = self.section;
        let section_epoch = self.section_epoch;
        let search_open = self.search_open;
        let search_epoch = self.search_epoch;
        let search_query = self.search_query.clone();
        let search_selection = self.search_selection.clone();
        let search_index = self.search_index;
        let show_tokens = self.show_tokens;
        let show_warnings = self.show_warnings;
        let context_hovered = self.context_hovered;
        let context_epoch = self.context_epoch;
        let editor_file = self.editor_file;
        let selected_change = self.selected_change;
        let all_runs = self.all_runs;
        let applied = self.applied_chats.contains(&self.active_chat);
        let chats = self.chats.clone();
        // The rail lists only the visible context's chats: the active
        // workspace's, or quick tasks when none is active.
        let visible_chats = chats_in_context(&chats, self.active_workspace.as_deref());
        let active_chat = self.active_chat;
        let chat_epoch = self.chat_epoch;
        let model = self.model;
        let models = self.models.clone();
        let model_catalog = self.model_catalog;
        let thinking = self.thinking;
        let thinking_epoch = self.thinking_epoch;
        let thinking_from = self.thinking_from;
        let model_menu = self.model_menu;
        let provider_form = self.provider_form.clone();
        let provider_editing = self.provider_editing;
        let provider_active = self.provider_active;
        let provider_focus = self.provider_focus.clone();
        let workspace_form = self.workspace_form.clone();
        let workspace_editing = self.workspace_editing;
        let workspace_focus = self.workspace_focus.clone();
        let workspaces = self.workspaces.clone();
        let active_workspace = self.active_workspace.clone();
        let indexed_files = self.workspace_files.len();
        let editor_workspace = self.editor_workspace.clone();
        let workspace_tabs = if active_workspace.is_some() {
            self.workspace_files.clone()
        } else {
            Vec::new()
        };
        let workspace_index_missing = self.workspace_index_missing;
        let quick_count = chats
            .iter()
            .filter(|chat| chat.workspace_id.is_none())
            .count();
        let session_map = self.session_map;
        let web_search = self.web_search;
        let dissolve = self
            .dissolve
            .as_ref()
            .map(|dissolve| (dissolve.started, dissolve.tint));
        // The status bar names the active workspace; with none active it
        // falls back to the checkout folder name, as before.
        let workspace = self
            .active_workspace_ref()
            .map(|workspace| workspace.name.clone())
            .or_else(|| workspace_name(self.repo.root.as_deref()));
        let attachments = self.attachments.clone();
        let chat = self.active_thread().clone();
        let context_used = self.context_used(chat.files);
        let compacted = self.compacted.contains(&self.active_chat);
        let changes = changes_for(chat.files);
        let live_run = self
            .live
            .as_ref()
            .map(|live| !live.session.is_empty())
            .unwrap_or(false);
        let draft = self.draft.clone();
        let draft_selection = self.draft_selection.clone();
        let typo_notice = self.typo_notice;
        let sent: Vec<SentMessage> = self
            .sent
            .iter()
            .filter(|message| message.chat == active_chat)
            .cloned()
            .collect();
        let replies = self.replies.get(&active_chat).cloned().unwrap_or_default();
        let nav_focus = self.nav_focus.clone();
        let search_focus = self.search_focus.clone();
        let composer_focus = self.composer_focus.clone();
        let thread_scroll = self.thread_scroll.clone();
        if !self.focus_settled && !search_open {
            // Nothing holds focus on a cold launch, so window-level shortcuts
            // never reach the root. A chat starts ready to type.
            window.focus(&composer_focus);
            self.focus_settled = true;
        }
        let composer_focused = composer_focus.is_focused(window);
        let search_focused = search_focus.is_focused(window);
        let entity = cx.entity();
        let workspace_entity = entity.clone();
        if !self.thread_settled {
            // The composer's attachment row reserves height in the same layout
            // that first measures the thread, so pin the latest turn from here
            // rather than from `new`, where the thread has not been sized yet.
            self.thread_scroll.scroll_to_bottom();
            self.thread_settled = true;
        }
        // The nav floats over the thread now, so a closed drawer reserves
        // nothing; below ~600 the header drops the redundant file chip and Auto.
        let reserve = if nav_open { DRAWER_W + EDGE_INSET } else { 0.0 };
        let thread_w = window.viewport_size().width - px(304.0 + reserve);
        let compact = thread_w < px(600.0);
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .font_family(theme::ui_font())
            .text_color(ink())
            // The drawer's hover listener cannot be trusted for the leave
            // edge (its transition state resets when sibling counts shift),
            // so the window tracks the pointer itself and hides the panel
            // once it moves left of the drawer's swept edge.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                let edge = if this.nav_open {
                    DRAWER_W
                } else {
                    NAV_INSET + NAV_W
                };
                let inside =
                    event.position.x >= window.viewport_size().width - px(edge + EDGE_INSET);
                this.nav_hovered = inside;
                if !inside && this.nav_open && !this.nav_pinned {
                    this.set_nav_open(false, cx);
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.is_held {
                    return;
                }
                if event.keystroke.modifiers.control && event.keystroke.key == "k" {
                    if this.search_open {
                        window.focus(&this.search_focus);
                    } else {
                        this.open_search(window);
                    }
                    cx.notify();
                } else if event.keystroke.key == "escape" && this.model_menu {
                    this.model_menu = false;
                    cx.notify();
                } else if event.keystroke.key == "escape" && this.session_map {
                    this.close_session_map(cx);
                }
            }))
            .child(backdrop())
            // `is_maximized` reads live platform state; a zoom change always
            // resizes the window, and the resize-driven repaint re-reads it,
            // so the max glyph flips without any explicit observation.
            .child(titlebar(day, search_open, window.is_maximized(), cx))
            .child({
                let content = div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .gap(px(12.0))
                            .px(px(14.0))
                            .pb(px(8.0))
                            .child(rail(
                                &visible_chats,
                                active_chat,
                                &workspaces,
                                active_workspace.as_deref(),
                                quick_count,
                                indexed_files,
                                workspace_index_missing,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .child(conversation(
                                        &thread_scroll,
                                        ConversationState {
                                            compact,
                                            show_tokens,
                                            context_used,
                                            chat: chat.clone(),
                                            chat_epoch,
                                            sent,
                                            replies,
                                            draft,
                                            draft_selection,
                                            typo_notice,
                                            focused: composer_focused,
                                            composer_focus,
                                            composer_scroll: self.composer_scroll.clone(),
                                            entity: entity.clone(),
                                            model,
                                            models: models.clone(),
                                            model_catalog,
                                            thinking,
                                            thinking_epoch,
                                            thinking_from,
                                            model_menu,
                                            provider_form: provider_form.clone(),
                                            provider_editing,
                                            provider_active,
                                            provider_focus: provider_focus.clone(),
                                            session_map,
                                            map_scale: ((f32::from(thread_w) - 64.0) / MAP_W)
                                                .clamp(0.82, 1.0),
                                            web_search,
                                            attachments: attachments.clone(),
                                            dissolve,
                                        },
                                        cx,
                                    ))
                                    .with_animation(
                                        ("glass-conv", nav_epoch),
                                        Animation::new(motion(320)).with_easing(ease_out_quint()),
                                        move |el, t| {
                                            let k = edge_reveal(nav_open, nav_epoch, t);
                                            // Only an open panel pushes the thread;
                                            // the floating nav never claims a gutter.
                                            el.pr(px((DRAWER_W + EDGE_INSET) * k))
                                        },
                                    ),
                            ),
                    )
                    .child(edge_overlay(
                        EdgeState {
                            open: nav_open,
                            epoch: nav_epoch,
                            pinned: nav_pinned,
                            section,
                            section_epoch,
                            day,
                            show_tokens,
                            show_warnings,
                            context_hovered,
                            context_epoch,
                            context_used,
                            compacted,
                            editor_file,
                            editor_workspace,
                            workspace_tabs,
                            selected_change,
                            all_runs,
                            active_chat,
                            changes,
                            applied,
                            live: live_run,
                            nodes: self.live.as_ref().map(|l| l.session.len()).unwrap_or(0),
                            cost_micros: self.live.as_ref().map(|l| l.spend_micros).unwrap_or(0),
                            latency_ms: self.live.as_ref().map(|l| l.latency_ms).unwrap_or(0),
                            tok_per_sec: self.live.as_ref().and_then(|l| l.last_tok_per_sec),
                            backend: self.live.as_ref().and_then(|l| l.last_backend.clone()),
                            chats: self.chats.clone(),
                        },
                        &self.repo,
                        &nav_focus,
                        &self.drawer_scroll,
                        cx,
                    ));
                let content = if search_open {
                    content.child(search_overlay(
                        SearchState {
                            epoch: search_epoch,
                            query: search_query,
                            selection: search_selection,
                            index: search_index,
                            focused: search_focused,
                            focus: search_focus,
                            entity,
                            files: chat.files,
                            workspace_files: self.search_workspace_files().map(<[PathBuf]>::to_vec),
                        },
                        cx,
                    ))
                } else {
                    content
                };
                if workspace_form.open {
                    content.child(workspace_overlay(
                        WorkspaceOverlayState {
                            form: workspace_form,
                            editing: workspace_editing,
                            focus: workspace_focus,
                            entity: workspace_entity,
                        },
                        cx,
                    ))
                } else {
                    content
                }
            })
            .child(status_bar(
                mode,
                nav_pinned,
                chat.files,
                workspace.as_deref(),
                self.repo.branch.as_deref(),
                self.repo.loading,
                self.live.as_ref().and_then(|l| l.last_tok_per_sec),
                self.live.as_ref().and_then(|l| l.last_backend.clone()),
                cx,
            ))
    }
}

// ----------------------------------------------------------------- backdrop

fn backdrop() -> Div {
    div().size_full().absolute().top_0().left_0().bg(if day() {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xEFE8DB), 0.0),
            linear_color_stop(rgb(0xE5DDCD), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x0A0A0A), 0.0),
            linear_color_stop(rgb(0x050505), 1.0),
        )
    })
}

// ----------------------------------------------------------------- titlebar

fn titlebar(day: bool, search_open: bool, maximized: bool, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .h(px(TITLEBAR))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(16.0))
        .child(
            div()
                .window_control_area(WindowControlArea::Drag)
                .child(brand_tile()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Vibe Assembly"),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(ink_muted())
                        .child("Local-first workspace"),
                ),
        )
        .child(div().flex_1())
        .child(search(search_open, cx))
        .child(div().flex_1())
        .child(theme_toggle(day, cx))
        .child(account_avatar())
        .child(separator())
        .child(window_control(
            "win-min",
            "minus",
            WindowControlArea::Min,
            false,
        ))
        .child(window_control(
            "win-max",
            max_icon(maximized),
            WindowControlArea::Max,
            false,
        ))
        .child(window_control(
            "win-close",
            "x",
            WindowControlArea::Close,
            true,
        ))
}

fn theme_toggle(day: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-theme")
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.0))
        .rounded(px(R_SM))
        .cursor_pointer()
        // The label stays theme-neutral: flipping the theme under an open
        // tooltip would otherwise leave the old wording on screen.
        .tooltip(hint("Toggle day / night theme"))
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(cx.listener(|this, _event, _window, cx| this.toggle_theme(cx)))
        .child(icon(if day { "moon" } else { "sun" }, 14.0, ink_muted()))
}

fn brand_tile() -> Div {
    div()
        .size(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(branding::logo(22.0))
}

fn search(open: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-search")
        .flex()
        .items_center()
        .gap(px(8.0))
        .w(px(420.0))
        .h(px(34.0))
        .px(px(12.0))
        .rounded_full()
        .bg(glass_fill())
        .border_1()
        .border_color(tint(0x24))
        .shadow(soft_shadow())
        .cursor_pointer()
        .when(!open, |this| {
            this.hover(|style| style.bg(glass_fill_strong()).border_color(glass_border()))
                .active(|style| style.bg(tint(0x12)))
                .tooltip(hint("Search files, panels, commands · Ctrl K"))
        })
        .on_click(cx.listener(|this, _event, window, cx| {
            if this.search_open {
                window.focus(&this.search_focus);
            } else {
                this.open_search(window);
            }
            cx.notify();
        }))
        .child(icon("search", 14.0, ink_muted()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .text_color(ink_muted())
                .child("Search files, panels, commands…"),
        )
        .child(keycap("Ctrl K"))
}

struct SearchState {
    epoch: usize,
    query: String,
    selection: InputSelection,
    index: usize,
    focused: bool,
    focus: FocusHandle,
    entity: Entity<GlassPreview>,
    files: usize,
    /// The active workspace's index, when a workspace is active: the
    /// sheet's file results come from it instead of the built-in table.
    workspace_files: Option<Vec<PathBuf>>,
}

fn input_bridge(entity: Entity<GlassPreview>, focus: FocusHandle) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn input_text(
    value: &str,
    selection: &InputSelection,
    focused: bool,
    placeholder: &str,
    size: f32,
    single_line: bool,
    typos: &[Range<usize>],
) -> Div {
    let range = selection.range(value);
    let empty = value.is_empty();
    let marker = focused && !empty && range.is_empty();
    let shown = if empty {
        if focused {
            format!("{placeholder}▏")
        } else {
            placeholder.to_string()
        }
    } else if marker {
        format!("{}▏{}", &value[..range.start], &value[range.end..])
    } else {
        value.to_string()
    };
    // The caret glyph is inserted before highlighting, so ranges at or past
    // it shift by its byte length.
    const MARKER: usize = "▏".len();
    let mut highlights = Vec::new();
    for typo in typos {
        if !range.is_empty() && typo.start < range.end && range.start < typo.end {
            continue;
        }
        let start = if marker && typo.start >= range.start {
            typo.start + MARKER
        } else {
            typo.start
        };
        let end = if marker && typo.end > range.start {
            typo.end + MARKER
        } else {
            typo.end
        };
        highlights.push((
            start..end,
            HighlightStyle {
                underline: Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(danger().into()),
                    wavy: true,
                }),
                ..Default::default()
            },
        ));
    }
    if !empty && focused && !range.is_empty() {
        highlights.push((
            range,
            HighlightStyle {
                background_color: Some(rgba(0xFDCC0240).into()),
                ..Default::default()
            },
        ));
    }
    div()
        .w_full()
        .min_w_0()
        .when(single_line, |this| {
            this.overflow_hidden().whitespace_nowrap()
        })
        .text_size(px(size))
        .line_height(px(size + 7.0))
        .text_color(if empty { ink_muted() } else { ink() })
        .child(StyledText::new(shown).with_highlights(highlights))
}

fn search_overlay(state: SearchState, cx: &mut Context<GlassPreview>) -> impl IntoElement {
    let SearchState {
        epoch,
        query,
        selection,
        index,
        focused,
        focus,
        entity,
        files,
        workspace_files,
    } = state;
    let results = search_hits(&query, files, workspace_files.as_deref());
    let total = results.len();
    let shown = total.min(SEARCH_LIMIT);
    let selected = if shown == 0 { 0 } else { index.min(shown - 1) };
    let label = if query.trim().is_empty() {
        "RECENT"
    } else {
        "RESULTS"
    };
    let count = if total > shown && total > 0 {
        format!("{shown} of {total} results")
    } else if total == 1 {
        "1 result".to_string()
    } else {
        format!("{total} results")
    };
    let rows: Vec<AnyElement> = results
        .iter()
        .take(SEARCH_LIMIT)
        .enumerate()
        .map(|(row, entry)| {
            search_result(entry, &query, row == selected, row, cx).into_any_element()
        })
        .collect();
    div()
        .id("glass-search-overlay")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .justify_center()
        .items_start()
        .pt(px(16.0))
        .bg(sheet_scrim())
        .occlude()
        .on_click(cx.listener(|this, _event, window, cx| {
            this.close_search(window);
            cx.notify();
        }))
        .child(
            div()
                .id("glass-search-panel")
                .w(px(560.0))
                .max_h(px(430.0))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(18.0))
                .bg(sheet_fill())
                .border_1()
                .border_color(glass_border())
                .shadow(glass_shadow())
                .track_focus(&focus)
                .on_key_down(cx.listener(GlassPreview::on_search_key))
                .on_click(cx.listener(|_, _event, _window, cx| cx.stop_propagation()))
                .child(
                    div()
                        .h(px(52.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .px(px(16.0))
                        .border_b_1()
                        .border_color(tint(0x14))
                        .child(icon("search", 15.0, brand()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .relative()
                                .child(input_text(
                                    &query,
                                    &selection,
                                    focused,
                                    "Search files, panels, commands…",
                                    13.0,
                                    true,
                                    &[],
                                ))
                                .child(input_bridge(entity.clone(), focus.clone())),
                        )
                        .when(!query.is_empty(), |this| {
                            this.child(
                                div()
                                    .id("glass-search-clear")
                                    .size(px(22.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(hover_wash()))
                                    .active(|style| style.bg(press_wash()))
                                    .tooltip(hint("Clear search"))
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        cx.stop_propagation();
                                        this.clear_search();
                                        window.focus(&this.search_focus);
                                        cx.notify();
                                    }))
                                    .child(icon("x", 12.0, ink_muted())),
                            )
                        })
                        .child(keycap("Esc")),
                )
                .when(shown > 0, |this| this.child(search_group_label(label)))
                .when(shown > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            // Result rows use the chat rows' tinted,
                            // bordered recipe; as direct children of the
                            // panel they stacked flush, so the active row's
                            // fill touched its neighbours.
                            .gap(px(2.0))
                            .children(rows),
                    )
                })
                .when(shown == 0, |this| this.child(search_empty(&query)))
                .child(div().h(px(6.0)))
                .child(
                    div()
                        .h(px(34.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(16.0))
                        .border_t_1()
                        .border_color(tint(0x14))
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .when(shown > 0, |this| {
                            this.child("↑↓ navigate")
                                .child(div().size(px(2.0)).rounded_full().bg(ink_muted()))
                                .child("↵ open")
                                .child(div().size(px(2.0)).rounded_full().bg(ink_muted()))
                        })
                        .child(if query.is_empty() {
                            "Esc close"
                        } else {
                            "Esc clear"
                        })
                        .child(div().flex_1())
                        .child(count),
                )
                .with_animation(
                    ("glass-search-panel", epoch),
                    Animation::new(motion(200)).with_easing(ease_out_quint()),
                    move |el, t| el.opacity(t).mt(px(8.0 * (1.0 - t))),
                ),
        )
}

fn search_group_label(label: &'static str) -> Div {
    div()
        .h(px(26.0))
        .flex()
        .items_end()
        .px(px(16.0))
        .pb(px(4.0))
        .text_size(px(9.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink_muted())
        .child(label)
}

fn search_empty(query: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .py(px(22.0))
        .px(px(16.0))
        .child(
            div()
                .size(px(36.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(tint(0x0E))
                .child(icon("search", 16.0, ink_muted())),
        )
        .child(
            div()
                .mt(px(2.0))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink_soft())
                .child(format!("No matches for “{}”", query.trim())),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(ink_muted())
                .child("Try a file name, a panel, or a command."),
        )
}

fn search_result(
    entry: &SearchHit,
    query: &str,
    active: bool,
    index: usize,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let action = entry.action.clone();
    div()
        .id(SharedString::from(entry.id.clone()))
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(42.0))
        .mx(px(8.0))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
            if *hovered && this.search_index != index {
                this.search_index = index;
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _event, window, cx| {
            cx.stop_propagation();
            this.run_search_hit(action.clone(), window, cx);
        }))
        .child(
            div()
                .size(px(26.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(if active { rgba(0xFDCC0226) } else { well() })
                .child(icon(
                    entry.icon,
                    13.0,
                    if active { brand() } else { ink_muted() },
                )),
        )
        .child(search_title(&entry.title, query, active))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(10.5))
                .text_color(ink_muted())
                .child(entry.meta.clone()),
        )
        .when(active, |this| this.child(keycap("↵")))
}

fn search_title(title: &str, query: &str, active: bool) -> Div {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    if title.is_ascii() {
        let lowered = title.to_lowercase();
        for token in query.split_whitespace() {
            let needle = token.to_lowercase();
            let mut from = 0;
            while let Some(found) = lowered[from..].find(&needle) {
                let start = from + found;
                ranges.push(start..start + needle.len());
                from = start + needle.len();
            }
        }
    }
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    let highlights: Vec<_> = merged
        .into_iter()
        .map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(rgba(0xFDCC0240).into()),
                    ..Default::default()
                },
            )
        })
        .collect();
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(12.5))
        .text_color(if active { ink() } else { ink_soft() })
        .child(StyledText::new(title.to_string()).with_highlights(highlights))
}

fn account_avatar() -> Div {
    div()
        .size(px(30.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(brand_tint())
        .border_1()
        .border_color(brand_line())
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(brand_text())
        .child("VA")
}

// --------------------------------------------------------------------- rail

#[allow(clippy::too_many_arguments)]
fn rail(
    chats: &[ChatThread],
    active_chat: u64,
    workspaces: &[Workspace],
    active_workspace: Option<&str>,
    quick_count: usize,
    indexed_files: usize,
    index_missing: bool,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let active_ref = workspaces
        .iter()
        .find(|workspace| Some(workspace.id.as_str()) == active_workspace);
    div()
        .w(px(262.0))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .px(px(10.0))
        .pt(px(12.0))
        .pb(px(10.0))
        .rounded(px(R_LG))
        .bg(panel_fill())
        .border_1()
        .border_color(panel_border())
        .shadow(panel_shadow())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(28.0))
                .px(px(6.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Workspaces"),
                )
                .child(div().flex_1())
                .child(bare_icon(
                    "glass-workspace-new",
                    "plus",
                    "New workspace",
                    |this, window, cx| this.open_workspace_form(window, cx),
                    cx,
                )),
        )
        .child(div().h(px(4.0)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .when(workspaces.is_empty(), |this| {
                    this.child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .text_size(px(10.5))
                            .text_color(ink_muted())
                            .child("No workspaces yet — projects live here."),
                    )
                })
                .children(workspaces.iter().enumerate().map(|(index, workspace)| {
                    workspace_row(
                        workspace,
                        index,
                        active_workspace == Some(workspace.id.as_str()),
                        cx,
                    )
                }))
                .child(quick_tasks_row(active_workspace.is_none(), quick_count, cx)),
        )
        .child(div().h(px(12.0)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(28.0))
                .px(px(6.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Chats"),
                )
                .child(div().flex_1())
                .child(bare_icon(
                    "glass-chat-new",
                    "plus",
                    "New chat",
                    |this, window, cx| this.start_chat(window, cx),
                    cx,
                )),
        )
        .child(div().h(px(8.0)))
        .child(chat_section_label("TODAY"))
        .child(
            div()
                .flex()
                .flex_col()
                // The active row paints a tinted, bordered fill, so rows
                // need air between them — the same 6px the History card
                // puts between its identical rows. As direct children of
                // the rail they stacked flush and the fill touched the
                // next row.
                .gap(px(6.0))
                .children(
                    chats
                        .iter()
                        .filter(|chat| chat.group == ChatGroup::Today)
                        .map(|chat| chat_row(chat, chat.id == active_chat, cx)),
                ),
        )
        .child(div().h(px(12.0)))
        .child(chat_section_label("YESTERDAY"))
        .child(
            div().flex().flex_col().gap(px(6.0)).children(
                chats
                    .iter()
                    .filter(|chat| chat.group == ChatGroup::Yesterday)
                    .map(|chat| chat_row(chat, chat.id == active_chat, cx)),
            ),
        )
        .child(div().flex_1())
        .child(project_chip(active_ref, indexed_files, index_missing))
}

/// One workspace in the rail: a folder tile tinted with the workspace's
/// colour, its name, and where it lives. The row recipe matches the chat
/// rows — the active one takes the same tinted, bordered fill — with a
/// small × that deletes the workspace (its chats become quick tasks).
fn workspace_row(
    workspace: &Workspace,
    index: usize,
    active: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let id = workspace.id.clone();
    let remove_id = workspace.id.clone();
    let hex = workspace_hex(workspace.color);
    let meta = match workspace.folders.len() {
        0 => "No folders".to_string(),
        1 => workspace
            .folders
            .first()
            .and_then(|folder| folder.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| workspace.folders[0].to_string_lossy().into_owned()),
        count => format!("{count} folders"),
    };
    div()
        .id(("glass-workspace-row", index))
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(CHAT_ROW))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_click(cx.listener(move |this, _event, window, cx| {
            this.activate_workspace(&id, window, cx);
        }))
        .child(
            div()
                .size(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(veil(hex, 0x24))
                .child(icon("folder", 12.0, rgb(hex))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.0))
                        .when(active, |this| {
                            this.font_weight(FontWeight::SEMIBOLD).text_color(ink())
                        })
                        .when(!active, |this| this.text_color(ink_soft()))
                        .child(ellipsize(&workspace.name, 24)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(meta),
                ),
        )
        .child(
            div()
                .id(("glass-workspace-remove", index))
                .size(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .tooltip(hint("Delete workspace"))
                .hover(|style| style.bg(hover_wash()))
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    cx.stop_propagation();
                    this.delete_workspace(&remove_id, cx);
                }))
                .child(icon("x", 11.0, ink_muted())),
        )
}

/// The quick-tasks context: every chat with no workspace. It is a row in
/// the same list because it behaves like one — clicking it leaves
/// whatever workspace is active and lands on the no-setup chats.
fn quick_tasks_row(active: bool, count: usize, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    let meta = if count == 1 {
        "1 chat · no setup".to_string()
    } else {
        format!("{count} chats · no setup")
    };
    div()
        .id("glass-quick-tasks")
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(CHAT_ROW))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_click(cx.listener(move |this, _event, window, cx| {
            this.deactivate_workspace(window, cx);
        }))
        .child(
            div()
                .size(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(if active { rgba(0xFDCC0226) } else { well() })
                .child(icon(
                    "sparkles",
                    12.0,
                    if active { brand() } else { ink_muted() },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.0))
                        .when(active, |this| {
                            this.font_weight(FontWeight::SEMIBOLD).text_color(ink())
                        })
                        .when(!active, |this| this.text_color(ink_soft()))
                        .child("Quick tasks"),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(meta),
                ),
        )
        .when(active, |this| {
            this.child(div().size(px(5.0)).rounded_full().bg(brand()))
        })
}

fn chat_section_label(label: &'static str) -> Div {
    div()
        .h(px(24.0))
        .flex()
        .items_center()
        .px(px(8.0))
        .text_size(px(10.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink_muted())
        .child(label)
}

fn chat_row(chat: &ChatThread, active: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    let id = chat.id;
    // GPUI clips this row's text without painting an ellipsis, so trim the
    // rail label ourselves; the header still carries the longer title.
    let title = ellipsize(&chat.title, 24);
    let meta = chat.meta.clone();
    div()
        .id(ElementId::named_usize("glass-chat-row", id as usize))
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(CHAT_ROW))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_click(cx.listener(move |this, _event, window, cx| {
            this.select_chat(id, window, cx);
        }))
        .child(
            div()
                .size(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(if active { rgba(0xFDCC0226) } else { well() })
                .child(icon(
                    "message-circle",
                    12.0,
                    if active { brand() } else { ink_muted() },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.0))
                        .when(active, |this| {
                            this.font_weight(FontWeight::SEMIBOLD).text_color(ink())
                        })
                        .when(!active, |this| this.text_color(ink_soft()))
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(meta),
                ),
        )
        .when(active, |this| {
            this.child(div().size(px(5.0)).rounded_full().bg(brand()))
        })
}

/// The rail's footer chip: with a workspace active it names the
/// workspace and reports its index; with none it keeps the launch
/// checkout's standing label.
fn project_chip(
    workspace: Option<&Workspace>,
    indexed_files: usize,
    index_missing: bool,
) -> Stateful<Div> {
    let (title, meta, tile_bg, tile_color) = match workspace {
        Some(workspace) => {
            let hex = workspace_hex(workspace.color);
            let folder = workspace
                .folders
                .first()
                .and_then(|folder| folder.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let meta = if index_missing {
                format!("{folder} · folder missing on disk")
            } else if workspace.index_enabled {
                format!("{folder} · {indexed_files} files indexed")
            } else {
                format!("{folder} · index off")
            };
            (workspace.name.clone(), meta, veil(hex, 0x24), rgb(hex))
        }
        None => (
            "vibe-assembly".to_string(),
            "src · 24 files · local".to_string(),
            well(),
            ink_muted(),
        ),
    };
    div()
        .id("glass-project")
        .flex()
        .items_center()
        .gap(px(8.0))
        .p(px(9.0))
        .rounded(px(12.0))
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .tooltip(hint("Current workspace"))
        .child(
            div()
                .size(px(26.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(tile_bg)
                .child(icon("folder", 13.0, tile_color)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink_soft())
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.0))
                        .text_color(ink_muted())
                        .child(meta),
                ),
        )
}

// -------------------------------------------------------------- conversation

struct ConversationState {
    compact: bool,
    show_tokens: bool,
    context_used: f32,
    chat: ChatThread,
    chat_epoch: usize,
    sent: Vec<SentMessage>,
    replies: Vec<String>,
    draft: String,
    draft_selection: InputSelection,
    typo_notice: Option<usize>,
    focused: bool,
    composer_focus: FocusHandle,
    composer_scroll: ScrollHandle,
    entity: Entity<GlassPreview>,
    model: usize,
    models: Vec<ModelChoice>,
    model_catalog: ModelCatalog,
    thinking: ThinkingLevel,
    thinking_epoch: usize,
    thinking_from: Option<usize>,
    model_menu: bool,
    provider_form: ProviderForm,
    provider_editing: bool,
    provider_active: usize,
    provider_focus: [FocusHandle; PROVIDER_FIELDS],
    session_map: bool,
    map_scale: f32,
    web_search: bool,
    attachments: Vec<Attachment>,
    /// The running workspace-switch dissolve as (start, tint): the
    /// thread region wears the overlay while it is `Some`.
    dissolve: Option<(Instant, u32)>,
}

/// The pixel-dissolve overlay for a workspace switch: ONE canvas over
/// the thread region painting the wave's cells as quads — never a grid
/// of divs. It takes no input and exists only for the transition's
/// 700 ms; the timer that steps it lives in `begin_switch`.
fn dissolve_overlay(started: Instant, tint: u32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _prepaint, window, _cx| {
            let phase = (started.elapsed().as_secs_f32() / DISSOLVE_TOTAL.as_secs_f32()).min(1.0);
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let (cols, rows, pitch) = dissolve_grid(width, height);
            if cols == 0 || rows == 0 {
                return;
            }
            for row in 0..rows {
                for col in 0..cols {
                    let d = dissolve_coord(col as f32 / cols as f32, row as f32 / rows as f32)
                        + dissolve_jitter(col, row);
                    let level = dissolve_level(dissolve_cell_alpha(d, phase));
                    if level <= 0.0 {
                        continue;
                    }
                    // Near-opaque at full cover so the swap underneath
                    // stays hidden; the stepped levels keep the
                    // dot-matrix character.
                    let alpha = (level * 235.0) as u8;
                    let cell = Bounds::new(
                        point(
                            bounds.origin.x + px(col as f32 * pitch),
                            bounds.origin.y + px(row as f32 * pitch),
                        ),
                        gpui::Size {
                            width: px(pitch + 0.5),
                            height: px(pitch + 0.5),
                        },
                    );
                    window.paint_quad(fill(cell, veil(tint, alpha)));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn conversation(
    scroll: &ScrollHandle,
    state: ConversationState,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let ConversationState {
        compact,
        show_tokens,
        context_used,
        chat,
        chat_epoch,
        sent,
        replies,
        draft,
        draft_selection,
        typo_notice,
        focused,
        composer_focus,
        composer_scroll,
        entity,
        model,
        models,
        model_catalog,
        thinking,
        thinking_epoch,
        thinking_from,
        model_menu,
        provider_form,
        provider_editing,
        provider_active,
        provider_focus,
        session_map,
        map_scale,
        web_search,
        attachments,
        dissolve,
    } = state;
    let blank = matches!(chat.kind, ChatKind::New) && sent.is_empty();
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .relative()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(R_LG))
        .bg(panel_fill())
        .border_1()
        .border_color(panel_border())
        .shadow(panel_shadow())
        .child(conversation_header(
            compact,
            &chat,
            model,
            &models,
            model_catalog,
            thinking,
            thinking_epoch,
            thinking_from,
            model_menu,
            &provider_form,
            provider_editing,
            provider_active,
            &provider_focus,
            session_map,
            cx,
        ))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .overflow_hidden()
                .child(
                    div()
                        .id("glass-thread")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .justify_center()
                                .px(px(22.0))
                                .pt(px(14.0))
                                .pb(px(14.0))
                                .child(
                                    div()
                                        .w_full()
                                        .max_w(px(720.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(14.0))
                                        .when_some(
                                            archive_parts(&chat.kind),
                                            |this, (prompt, reply)| {
                                                this.child(sent_turn(&prompt, &[]))
                                                    .child(reply_turn(&reply))
                                            },
                                        )
                                        .when(blank, |this| this.child(empty_thread()))
                                        .children(sent.iter().map(|message| {
                                            sent_turn(&message.text, &message.attachments)
                                        }))
                                        .children(replies.iter().map(|reply| reply_turn(reply)))
                                        .with_animation(
                                            ("glass-chat", chat_epoch),
                                            Animation::new(motion(180))
                                                .with_easing(ease_out_quint()),
                                            |el, t| el.opacity(0.55 + 0.45 * t),
                                        ),
                                ),
                        ),
                )
                // Content slides under this fade, so a scrolled thread never
                // shows a bubble sliced by a hard edge.
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(16.0))
                        .bg(panel_top_fade(0xFF)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(16.0))
                        .left_0()
                        .right_0()
                        .h(px(28.0))
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(panel_top_fade(0xFF), 0.0),
                            linear_color_stop(panel_top_fade(0x00), 1.0),
                        )),
                )
                // Scrolled-up content also meets the composer; soften that cut
                // the same way as the header edge. This fade lands on the
                // panel's bottom colour, so it stays invisible against the
                // panel — the bright top colour here used to read as a
                // luminous band floating above the composer.
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(20.0))
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(panel_bottom_fade(0x00), 0.0),
                            linear_color_stop(panel_bottom_fade(0xFF), 1.0),
                        )),
                )
                // A workspace switch dissolves through this overlay: it
                // covers the thread while the wave is up and is gone the
                // moment the wave recedes, so it never outlives the
                // transition it decorates.
                .when_some(dissolve, |this, (started, tint)| {
                    this.child(dissolve_overlay(started, tint))
                }),
        )
        // The luminous halo lives at the panel's very bottom edge, behind
        // the composer card, instead of floating at the thread boundary.
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(20.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(panel_top_fade(0x00), 0.0),
                    linear_color_stop(panel_top_fade(0xFF), 1.0),
                )),
        )
        .child(composer(
            compact,
            draft,
            draft_selection,
            focused,
            composer_focus,
            composer_scroll,
            entity,
            &attachments,
            web_search,
            show_tokens,
            context_used,
            typo_notice,
            cx,
        ))
        .when(model_menu, |this| {
            this.child(
                div()
                    .id("glass-model-scrim")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.model_menu = false;
                        cx.notify();
                    })),
            )
        })
        .when(session_map, |this| {
            this.child(
                div()
                    .id("glass-session-map")
                    .absolute()
                    .top(px(56.0))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .occlude()
                    .child(session_map_view(&chat, sent.len(), map_scale, cx)),
            )
        })
}

/// The THINKING section of the model menu: an Auto orb beside a stepped
/// slider whose rungs are the selected model's own ladder (`ladder_for_choice`).
/// Models with no explicit levels get a note instead — Auto is all they have.
///
/// The animation stays light by construction: a single animated carrier
/// width drives both the fill and the knob position (the knob rides the
/// carrier's right edge), the knob's swell reuses the same epoch and `t`
/// through a pure size function, and the caption is a plain opacity fade.
/// No shadow, blur or glow is ever animated, the closures only recompute
/// `Copy` style values, and `motion()` collapses the duration to 1ms under
/// reduced motion.
fn thinking_section(
    choice: Option<&ModelChoice>,
    stored: ThinkingLevel,
    epoch: usize,
    from: Option<usize>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let ladder = choice.map(ladder_for_choice).unwrap_or_default();
    let shown = choice
        .map(|choice| shown_thinking(choice, &ladder, stored))
        .unwrap_or(ThinkingLevel::Auto);
    let section = div()
        .mt(px(6.0))
        .pt(px(6.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .border_t_1()
        .border_color(panel_border_soft())
        .child(model_group_label("THINKING", shown.label()));
    if ladder.is_empty() {
        return section.child(
            div().px(px(10.0)).pb(px(2.0)).child(
                div()
                    .text_size(px(10.5))
                    .line_height(px(15.0))
                    .text_color(ink_muted())
                    .child("No thinking levels — this model always uses its own default."),
            ),
        );
    }
    let combo = choice.map(|choice| choice.combo).unwrap_or(false);
    let steps = ladder.len();
    let active_index = slider_index(&ladder, shown);
    let parked = active_index.is_none();
    let knob_index = active_index.unwrap_or(0);
    let from_index = from.unwrap_or(knob_index);
    let auto_active = stored == ThinkingLevel::Auto;
    let caption_text = if combo && shown != ThinkingLevel::Auto {
        format!("{} · applies per routed model", shown.hint())
    } else {
        shown.hint().to_string()
    };

    let orb = div()
        .id("glass-thinking-auto")
        .size(px(THINKING_ORB))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .tooltip(hint(ThinkingLevel::Auto.hint()))
        .when(auto_active, |this| this.bg(brand()).shadow(brand_glow()))
        .when(!auto_active, |this| {
            this.bg(tint(0x0A))
                .border_1()
                .border_color(panel_border_soft())
                .hover(|style| style.bg(hover_wash()))
        })
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.set_thinking(ThinkingLevel::Auto, cx);
        }))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if auto_active {
                    brand_ink()
                } else {
                    ink_muted()
                })
                .child("A"),
        );

    // The knob rides the carrier's right edge, so one animated width moves
    // the fill and the knob together and they can never drift apart.
    let knob = div()
        .absolute()
        .right(px(-THINKING_KNOB / 2.0))
        .top(px((THINKING_TRACK_H - THINKING_KNOB) / 2.0))
        .size(px(THINKING_KNOB))
        .rounded_full()
        .when(parked, |this| {
            this.bg(tint(0x14))
                .border_1()
                .border_color(panel_border_soft())
        })
        .when(!parked, |this| this.bg(brand()).shadow(soft_shadow()))
        .with_animation(
            ("glass-thinking-knob", epoch),
            Animation::new(motion(280)).with_easing(ease_out_quint()),
            move |el, t| {
                let size = slider_knob_size(epoch, t);
                el.right(px(-size / 2.0))
                    .top(px((THINKING_TRACK_H - size) / 2.0))
                    .size(px(size))
            },
        );
    let carrier = div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(slider_step_x(steps, knob_index)))
        .child(div().w_full().h_full().rounded_full().bg(brand_tint()))
        .child(knob)
        .with_animation(
            ("glass-thinking-carrier", epoch),
            Animation::new(motion(280)).with_easing(ease_out_quint()),
            move |el, t| el.w(px(slider_knob_x(steps, from_index, knob_index, epoch, t))),
        );

    let dots = (0..steps).map(|index| {
        let centre = slider_step_x(steps, index);
        div()
            .absolute()
            .left(px(centre - 2.0))
            .top(px(THINKING_TRACK_H / 2.0 - 2.0))
            .size(px(4.0))
            .rounded_full()
            .bg(tint(0x2E))
    });
    // Invisible click zones on the snap boundaries (midpoints between step
    // centres — the same rounding `snap_step` pins), so a click anywhere on
    // the track lands on the nearest step.
    let zones = (0..steps).map(|index| {
        let centre = slider_step_x(steps, index);
        let left = if index == 0 {
            0.0
        } else {
            (slider_step_x(steps, index - 1) + centre) / 2.0
        };
        let right = if index + 1 == steps {
            THINKING_TRACK_W
        } else {
            (centre + slider_step_x(steps, index + 1)) / 2.0
        };
        let level = ladder[index];
        div()
            .id(("glass-thinking-step", index))
            .absolute()
            .left(px(left))
            .top_0()
            .w(px(right - left))
            .h_full()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.set_thinking(level, cx);
            }))
    });
    let track = div()
        .relative()
        .w(px(THINKING_TRACK_W))
        .h(px(THINKING_TRACK_H))
        .flex_shrink_0()
        .rounded_full()
        .bg(tint(0x0A))
        .border_1()
        .border_color(panel_border_soft())
        .when(parked, |this| this.opacity(0.45))
        .children(dots)
        .child(carrier)
        .children(zones);

    section
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(orb)
                .child(track),
        )
        .child(
            div()
                .px(px(10.0))
                .text_size(px(10.0))
                .line_height(px(14.0))
                .text_color(ink_muted())
                .child(caption_text)
                .with_animation(
                    ("glass-thinking-caption", epoch),
                    Animation::new(motion(280)).with_easing(ease_out_quint()),
                    move |el, t| el.opacity(thinking_caption_opacity(epoch, t)),
                ),
        )
}

/// A preset's mark at tile size: a brand glyph, a brand glyph letterboxed
/// on its own ground, a full-colour app icon filling the tile, or a
/// monogram tile.
fn preset_tile(mark: PresetIcon, size: f32) -> Div {
    match mark {
        PresetIcon::Brand(name) => div()
            .size(px(size))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(icon(name, size - 2.0, ink_soft())),
        PresetIcon::AppIcon(name) => div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(5.0))
            .overflow_hidden()
            .child(icon_img(name, size)),
        PresetIcon::TiledBrand(name, tile, glyph, aspect) => {
            let width = size + 6.0;
            div()
                .w(px(width))
                .h(px(size))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .bg(rgb(tile))
                .child(icon_wide(
                    name,
                    width - 6.0,
                    (width - 6.0) / aspect,
                    rgb(glyph),
                ))
        }
        PresetIcon::Monogram(letters, tile, ink) => div()
            .size(px(size))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.0))
            .bg(rgb(tile))
            .child(
                div()
                    .text_size(px(8.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(ink))
                    .child(letters),
            ),
    }
}

fn preset_chip(
    chip_id: usize,
    preset: &ProviderPreset,
    selected: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let id = preset.id;
    div()
        .id(("glass-provider-preset", chip_id))
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(24.0))
        .px(px(7.0))
        .rounded_full()
        .border_1()
        .border_color(if selected {
            brand_line()
        } else {
            panel_border_soft()
        })
        .bg(if selected { brand_tint() } else { tint(0x0A) })
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.apply_preset(id, cx);
        }))
        .child(preset_tile(preset.icon, 14.0))
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if selected { brand_text() } else { ink_soft() })
                .child(preset.name),
        )
}

fn preset_group(
    label: &'static str,
    first_chip_id: usize,
    presets: &[ProviderPreset],
    effective: Option<&'static ProviderPreset>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child(label),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .children(presets.iter().enumerate().map(|(index, preset)| {
                    preset_chip(
                        first_chip_id + index,
                        preset,
                        effective.is_some_and(|chosen| chosen.id == preset.id),
                        cx,
                    )
                })),
        )
}

/// Everything `provider_field` needs that is the same for all four fields
/// of the Add Provider form, bundled so each per-field call only names the
/// field itself.
struct ProviderFieldCx<'a> {
    form: &'a ProviderForm,
    editing: bool,
    active: usize,
    focus: &'a [FocusHandle; PROVIDER_FIELDS],
    entity: Entity<GlassPreview>,
}

/// One labelled single-line field of the Add Provider form, wired into the
/// shared platform-input machinery exactly like the composer and search
/// inputs. The API key field renders through `masked_field`, so the real
/// value never reaches the renderer.
fn provider_field(
    index: usize,
    label: &'static str,
    field_cx: &ProviderFieldCx<'_>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let form = field_cx.form;
    let focus = field_cx.focus[index].clone();
    let entity = field_cx.entity.clone();
    let focused = field_cx.editing && field_cx.active == index;
    let (value, selection) = if index == PROVIDER_FIELD_KEY {
        masked_field(&form.key, &form.selections[index])
    } else {
        (
            form.field(index).to_string(),
            form.selections[index].clone(),
        )
    };
    let placeholder = match index {
        PROVIDER_FIELD_NAME => "Provider name",
        PROVIDER_FIELD_URL => "https://api.example.com/v1",
        PROVIDER_FIELD_KEY => {
            if form.effective_preset().is_some_and(|preset| preset.keyless) {
                "Not needed — keyless"
            } else {
                "API key (optional)"
            }
        }
        _ => "Model ID",
    };
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child(label),
        )
        .child(
            div()
                .id(("glass-provider-field", index))
                .relative()
                .h(px(30.0))
                .px(px(9.0))
                .flex()
                .items_center()
                .rounded(px(9.0))
                .bg(tint(0x0A))
                .border_1()
                .border_color(if focused {
                    brand_line()
                } else {
                    panel_border_soft()
                })
                .track_focus(&focus)
                .on_key_down(cx.listener(GlassPreview::on_provider_key))
                .on_click(cx.listener(move |this, _event, window, cx| {
                    this.focus_provider_field(index, window);
                    cx.notify();
                }))
                .child(input_text(
                    &value,
                    &selection,
                    focused,
                    placeholder,
                    11.5,
                    true,
                    &[],
                ))
                .child(input_bridge(entity, focus)),
        )
}

/// Chip labels for the form's level toggles: the wire names a provider
/// documents (Low/Medium/High/XHigh), not the app's own ladder names
/// (Fast/Balanced/Deep/Max) that `ReasoningEffort::label` returns.
fn provider_level_label(effort: ReasoningEffort) -> &'static str {
    match effort {
        ReasoningEffort::Auto => "Auto",
        ReasoningEffort::Minimal => "Minimal",
        ReasoningEffort::Low => "Low",
        ReasoningEffort::Medium => "Medium",
        ReasoningEffort::High => "High",
        ReasoningEffort::XHigh => "XHigh",
    }
}

/// The protocol segmented toggle: one form, two wire formats. Detection
/// keeps the selection current while the URL/key fields change; clicking
/// a side is a manual choice detection no longer overrides.
fn provider_kind_toggle(form: &ProviderForm, cx: &mut Context<GlassPreview>) -> Div {
    let options = [
        (WireFormat::OpenAi, "OpenAI"),
        (WireFormat::Anthropic, "Anthropic"),
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child("PROTOCOL"),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .children(options.iter().enumerate().map(|(index, (kind, label))| {
                    let kind = *kind;
                    let on = form.api_kind == kind;
                    div()
                        .id(("glass-provider-kind", index))
                        .h(px(22.0))
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if on {
                            brand_line()
                        } else {
                            panel_border_soft()
                        })
                        .bg(if on { brand_tint() } else { tint(0x0A) })
                        .cursor_pointer()
                        .hover(|style| style.bg(hover_wash()))
                        .on_click(cx.listener(move |this, _event, _window, cx| {
                            this.set_provider_kind(kind, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if on { brand_text() } else { ink_muted() })
                                .child(*label),
                        )
                })),
        )
}

fn provider_level_chips(form: &ProviderForm, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child("THINKING LEVELS"),
        )
        .child(
            div().flex().flex_wrap().gap(px(4.0)).children(
                PROVIDER_LEVEL_EFFORTS
                    .iter()
                    .enumerate()
                    .map(|(index, effort)| {
                        let on = form.levels[index];
                        div()
                            .id(("glass-provider-level", index))
                            .h(px(22.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .border_1()
                            .border_color(if on {
                                brand_line()
                            } else {
                                panel_border_soft()
                            })
                            .bg(if on { brand_tint() } else { tint(0x0A) })
                            .cursor_pointer()
                            .hover(|style| style.bg(hover_wash()))
                            .on_click(cx.listener(move |this, _event, _window, cx| {
                                this.toggle_provider_level(index, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if on { brand_text() } else { ink_muted() })
                                    .child(provider_level_label(*effort)),
                            )
                    }),
            ),
        )
}

/// The Add Provider form, shown in the model list's place while open so
/// the panel never grows past its scroll region: preset tiles, the four
/// fields, the declared thinking levels, and the Add button.
fn provider_form_view(
    form: &ProviderForm,
    editing: bool,
    active: usize,
    focus: &[FocusHandle; PROVIDER_FIELDS],
    entity: Entity<GlassPreview>,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let effective = form.effective_preset();
    let valid = provider_form_valid(form);
    let field_cx = ProviderFieldCx {
        form,
        editing,
        active,
        focus,
        entity,
    };
    div()
        .id("glass-provider-form")
        .max_h(px(340.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .px(px(4.0))
        .py(px(4.0))
        .child(preset_group(
            "PROVIDERS",
            0,
            PROVIDER_PRESETS,
            effective,
            cx,
        ))
        .child(preset_group(
            "ROUTERS",
            PROVIDER_PRESETS.len(),
            ROUTER_PRESETS,
            effective,
            cx,
        ))
        .child(preset_group(
            "LOCAL",
            PROVIDER_PRESETS.len() + ROUTER_PRESETS.len(),
            LOCAL_PRESETS,
            effective,
            cx,
        ))
        .child(
            div().flex().child(
                div()
                    .id("glass-provider-preset-custom")
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded_full()
                    .border_1()
                    .border_color(if effective.is_none() {
                        brand_line()
                    } else {
                        panel_border_soft()
                    })
                    .bg(if effective.is_none() {
                        brand_tint()
                    } else {
                        tint(0x0A)
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(hover_wash()))
                    .on_click(cx.listener(|this, _event, _window, cx| this.clear_preset(cx)))
                    .child(icon("plus", 10.0, ink_soft()))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink_soft())
                            .child("Custom"),
                    ),
            ),
        )
        .child(provider_field(
            PROVIDER_FIELD_NAME,
            "PROVIDER NAME",
            &field_cx,
            cx,
        ))
        .child(provider_field(
            PROVIDER_FIELD_URL,
            "BASE URL",
            &field_cx,
            cx,
        ))
        .child(provider_field(PROVIDER_FIELD_KEY, "API KEY", &field_cx, cx))
        .child(provider_field(
            PROVIDER_FIELD_MODEL,
            "MODEL ID",
            &field_cx,
            cx,
        ))
        .child(provider_kind_toggle(form, cx))
        .child(provider_level_chips(form, cx))
        .when_some(form.error.clone(), |this, error| {
            this.child(
                div()
                    .px(px(2.0))
                    .text_size(px(10.0))
                    .line_height(px(14.0))
                    .text_color(danger())
                    .child(error),
            )
        })
        .child(
            div()
                .id("glass-provider-add")
                .h(px(30.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .cursor_pointer()
                .when(valid, |this| this.bg(brand()))
                .when(!valid, |this| this.bg(tint(0x0A)))
                .on_click(cx.listener(|this, _event, _window, cx| this.save_provider(cx)))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if valid { brand_ink() } else { ink_muted() })
                        .child("Add provider"),
                ),
        )
}

// ------------------------------------------------------- workspace overlay

struct WorkspaceOverlayState {
    form: WorkspaceForm,
    editing: bool,
    focus: FocusHandle,
    entity: Entity<GlassPreview>,
}

/// The New Workspace panel: a centred sheet over a scrim, built like the
/// search overlay from plain Liquid Glass parts — one name field, the
/// source-folder list, a colour row, and the index toggle. Deliberately
/// simple; the owner plans a dedicated design pass over it later.
fn workspace_overlay(
    state: WorkspaceOverlayState,
    cx: &mut Context<GlassPreview>,
) -> impl IntoElement {
    let WorkspaceOverlayState {
        form,
        editing,
        focus,
        entity,
    } = state;
    let valid = workspace_form_valid(&form);
    div()
        .id("glass-workspace-overlay")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .justify_center()
        .items_center()
        .bg(sheet_scrim())
        .occlude()
        .on_click(cx.listener(|this, _event, window, cx| {
            this.close_workspace_form(window, cx);
        }))
        .child(
            div()
                .id("glass-workspace-panel")
                .w(px(480.0))
                .max_h(px(620.0))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(18.0))
                .bg(sheet_fill())
                .border_1()
                .border_color(glass_border())
                .shadow(glass_shadow())
                .track_focus(&focus)
                .on_key_down(cx.listener(GlassPreview::on_workspace_key))
                .on_click(cx.listener(|_, _event, _window, cx| cx.stop_propagation()))
                .child(
                    div()
                        .h(px(52.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .px(px(16.0))
                        .border_b_1()
                        .border_color(tint(0x14))
                        .child(icon("folder", 15.0, brand()))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ink())
                                .child("New workspace"),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("glass-workspace-close")
                                .size(px(22.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .hover(|style| style.bg(hover_wash()))
                                .active(|style| style.bg(press_wash()))
                                .tooltip(hint("Cancel"))
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.close_workspace_form(window, cx);
                                }))
                                .child(icon("x", 12.0, ink_muted())),
                        ),
                )
                .child(
                    div()
                        .id("glass-workspace-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .px(px(16.0))
                        .py(px(14.0))
                        .child(workspace_name_field(
                            &form,
                            editing,
                            focus.clone(),
                            entity,
                            cx,
                        ))
                        .child(workspace_folders_block(&form, cx))
                        .child(workspace_color_block(&form, cx))
                        .child(workspace_index_row(&form, cx))
                        .when_some(form.error.clone(), |this, error| {
                            this.child(
                                div()
                                    .px(px(2.0))
                                    .text_size(px(10.0))
                                    .line_height(px(14.0))
                                    .text_color(danger())
                                    .child(error),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .px(px(16.0))
                        .py(px(12.0))
                        .border_t_1()
                        .border_color(tint(0x14))
                        .child(
                            div()
                                .id("glass-workspace-cancel")
                                .h(px(30.0))
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .rounded(px(9.0))
                                .border_1()
                                .border_color(panel_border_soft())
                                .cursor_pointer()
                                .hover(|style| style.bg(hover_wash()))
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.close_workspace_form(window, cx);
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ink_soft())
                                        .child("Cancel"),
                                ),
                        )
                        .child(
                            div()
                                .id("glass-workspace-create")
                                .h(px(30.0))
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .rounded(px(9.0))
                                .cursor_pointer()
                                .when(valid, |this| this.bg(brand()))
                                .when(!valid, |this| this.bg(tint(0x0A)))
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.create_workspace(window, cx);
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if valid { brand_ink() } else { ink_muted() })
                                        .child("Create workspace"),
                                ),
                        ),
                ),
        )
}

fn workspace_name_field(
    form: &WorkspaceForm,
    editing: bool,
    focus: FocusHandle,
    entity: Entity<GlassPreview>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child("WORKSPACE NAME"),
        )
        .child(
            div()
                .id("glass-workspace-name")
                .relative()
                .h(px(30.0))
                .px(px(9.0))
                .flex()
                .items_center()
                .rounded(px(9.0))
                .bg(tint(0x0A))
                .border_1()
                .border_color(if editing {
                    brand_line()
                } else {
                    panel_border_soft()
                })
                .on_click(cx.listener(|this, _event, window, cx| {
                    this.workspace_editing = true;
                    window.focus(&this.workspace_focus);
                    cx.notify();
                }))
                .child(input_text(
                    &form.name,
                    &form.selection,
                    editing,
                    "e.g. Vibe Assembly",
                    11.5,
                    true,
                    &[],
                ))
                .child(input_bridge(entity, focus)),
        )
}

fn workspace_folders_block(form: &WorkspaceForm, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child("SOURCE FOLDERS"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(form.folders.iter().enumerate().map(|(index, folder)| {
                    div()
                        .id(("glass-workspace-folder", index))
                        .h(px(30.0))
                        .px(px(9.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .rounded(px(9.0))
                        .bg(tint(0x0A))
                        .border_1()
                        .border_color(panel_border_soft())
                        .child(icon("folder", 12.0, ink_muted()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(ink_soft())
                                .child(ellipsize(&folder.to_string_lossy(), 56)),
                        )
                        .child(
                            div()
                                .id(("glass-workspace-folder-remove", index))
                                .size(px(20.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .tooltip(hint("Remove folder"))
                                .hover(|style| style.bg(hover_wash()))
                                .on_click(cx.listener(move |this, _event, _window, cx| {
                                    cx.stop_propagation();
                                    this.remove_workspace_folder(index, cx);
                                }))
                                .child(icon("x", 11.0, ink_muted())),
                        )
                }))
                .child(
                    div()
                        .id("glass-workspace-add-folder")
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .rounded(px(9.0))
                        .border_1()
                        .border_color(panel_border_soft())
                        .cursor_pointer()
                        .hover(|style| style.bg(hover_wash()))
                        .active(|style| style.bg(press_wash()))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.add_workspace_folder(cx);
                        }))
                        .child(icon("plus", 11.0, ink_soft()))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ink_soft())
                                .child("Add folder…"),
                        ),
                ),
        )
}

fn workspace_color_block(form: &WorkspaceForm, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .px(px(2.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child("WORKSPACE COLOR"),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .children(WORKSPACE_COLORS.iter().enumerate().map(|(index, hex)| {
                    let selected = form.color == index;
                    div()
                        .id(("glass-workspace-color", index))
                        .size(px(26.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if selected { ink() } else { rgba(0x00000000) })
                        .cursor_pointer()
                        .hover(|style| style.bg(hover_wash()))
                        .on_click(cx.listener(move |this, _event, _window, cx| {
                            this.set_workspace_color(index, cx);
                        }))
                        .child(div().size(px(18.0)).rounded_full().bg(rgb(*hex)))
                })),
        )
}

fn workspace_index_row(form: &WorkspaceForm, cx: &mut Context<GlassPreview>) -> Div {
    let on = form.index_enabled;
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink_soft())
                        .child("Workspace index"),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .line_height(px(14.0))
                        .text_color(ink_muted())
                        .child(
                            "Scan the source folders so the file surfaces see the project's files.",
                        ),
                ),
        )
        .child(
            div()
                .id("glass-workspace-index-toggle")
                .w(px(36.0))
                .h(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(3.0))
                .rounded_full()
                .cursor_pointer()
                .when(on, |this| this.bg(brand()).justify_end())
                .when(!on, |this| this.bg(tint(0x1A)).justify_start())
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.toggle_workspace_index(cx);
                }))
                .child(div().size(px(14.0)).rounded_full().bg(if on {
                    brand_ink()
                } else {
                    ink_muted()
                })),
        )
}

#[allow(clippy::too_many_arguments)]
fn model_menu_panel(
    models: &[ModelChoice],
    selected: usize,
    catalog: ModelCatalog,
    thinking: ThinkingLevel,
    thinking_epoch: usize,
    thinking_from: Option<usize>,
    form: &ProviderForm,
    provider_editing: bool,
    provider_active: usize,
    provider_focus: &[FocusHandle; PROVIDER_FIELDS],
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let combo_count = models.iter().take_while(|choice| choice.combo).count();
    let (host, port, _) = va_core::router_client::router_endpoint();
    let (status, status_color) = match catalog {
        ModelCatalog::Loading => ("Checking gateway".to_string(), ink_muted()),
        ModelCatalog::Live => (
            format!("{} models · {host}:{port}", models.len()),
            success(),
        ),
        ModelCatalog::Builtin => ("Gateway offline · built-in list".to_string(), ink_muted()),
    };
    div()
        .id("glass-model-menu")
        .absolute()
        .top(px(38.0))
        .right(px(-72.0))
        .w(px(272.0))
        .flex()
        .flex_col()
        .p(px(6.0))
        .rounded(px(14.0))
        .bg(sheet_fill())
        .border_1()
        .border_color(panel_border())
        .shadow(glass_shadow())
        .on_click(cx.listener(|_, _event, _window, cx| cx.stop_propagation()))
        .child(
            div()
                .h(px(26.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink_muted())
                        .child("MODEL"),
                )
                .child(
                    div()
                        .id("glass-model-add")
                        .size(px(20.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(panel_border_soft())
                        .bg(tint(0x0A))
                        .cursor_pointer()
                        .tooltip(hint(if form.open {
                            "Close the form"
                        } else {
                            "Add provider"
                        }))
                        .hover(|style| style.bg(hover_wash()))
                        .active(|style| style.bg(press_wash()))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.toggle_provider_form(cx);
                        }))
                        .child(icon(if form.open { "x" } else { "plus" }, 11.0, ink_soft())),
                ),
        )
        .when(form.open, |this| {
            this.child(provider_form_view(
                form,
                provider_editing,
                provider_active,
                provider_focus,
                cx.entity(),
                cx,
            ))
        })
        .when(!form.open, |this| {
            this.child(
                div()
                    .id("glass-model-list")
                    .max_h(px(340.0))
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .overflow_y_scroll()
                    .when(combo_count > 0, |this| {
                        this.child(model_group_label("ROUTER COMBOS", "priority"))
                    })
                    .children(
                        (0..combo_count)
                            .map(|index| model_option(index, &models[index], selected, cx)),
                    )
                    .when(combo_count < models.len(), |this| {
                        this.when(combo_count > 0, |this| {
                            this.child(model_group_label("MODELS", "direct"))
                        })
                    })
                    .children(
                        (combo_count..models.len())
                            .map(|index| model_option(index, &models[index], selected, cx)),
                    ),
            )
        })
        .child(thinking_section(
            models.get(selected),
            thinking,
            thinking_epoch,
            thinking_from,
            cx,
        ))
        .child(
            div()
                .mt(px(4.0))
                .h(px(30.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .border_t_1()
                .border_color(panel_border_soft())
                .child(
                    div()
                        .size(px(5.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(status_color),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(9.5))
                        .text_color(ink_muted())
                        .child(status),
                )
                .child(
                    div()
                        .id("glass-model-refresh")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(20.0))
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .tooltip(hint("Refresh models"))
                        .hover(|style| style.bg(hover_wash()))
                        .active(|style| style.bg(press_wash()))
                        .on_click(cx.listener(|this, _event, _window, cx| this.refresh_models(cx)))
                        .child(icon("refresh-cw", 11.0, ink_muted())),
                ),
        )
}

fn model_group_label(label: &'static str, hint_text: &'static str) -> Div {
    div()
        .h(px(24.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(9.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(9.0))
                .text_color(ink_muted())
                .child(hint_text),
        )
}

fn model_option(
    index: usize,
    choice: &ModelChoice,
    selected: usize,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let active = index == selected;
    div()
        .id(("glass-model-option", index))
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(40.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| this.hover(|style| style.bg(hover_wash())))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.set_model(index, cx);
        }))
        .child(match choice.preset.as_deref().and_then(preset_by_id) {
            Some(preset) => preset_tile(preset.icon, 16.0).into_any_element(),
            None => icon(
                if choice.combo {
                    "git-branch"
                } else if choice.local {
                    "monitor"
                } else {
                    "sparkles"
                },
                12.0,
                if choice.combo { brand() } else { ink_muted() },
            )
            .into_any_element(),
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if active { brand_text() } else { ink() })
                                .child(choice.label.clone()),
                        )
                        .when_some(choice.backend.clone(), |row, badge| {
                            row.child(soft_chip(badge))
                        }),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(choice.blurb.clone()),
                ),
        )
        .when(active, |this| this.child(icon("check", 13.0, brand_text())))
        .when(choice.custom, |this| {
            // Removal targets the owning provider: its own row and its
            // discovered models all leave together.
            let id = choice
                .provider_id
                .clone()
                .unwrap_or_else(|| choice.id.clone());
            this.child(
                div()
                    .id(("glass-model-remove", index))
                    .size(px(20.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .tooltip(hint("Remove provider"))
                    .hover(|style| style.bg(hover_wash()))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        cx.stop_propagation();
                        this.remove_custom_provider(&id, cx);
                    }))
                    .child(icon("x", 11.0, ink_muted())),
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn conversation_header(
    compact: bool,
    chat: &ChatThread,
    model: usize,
    models: &[ModelChoice],
    model_catalog: ModelCatalog,
    thinking: ThinkingLevel,
    thinking_epoch: usize,
    thinking_from: Option<usize>,
    model_menu: bool,
    provider_form: &ProviderForm,
    provider_editing: bool,
    provider_active: usize,
    provider_focus: &[FocusHandle; PROVIDER_FIELDS],
    session_map: bool,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let status = match chat.kind {
        ChatKind::Archive { .. } => "Vibe · Code mode · earlier",
        ChatKind::New if chat.title == "New chat" => "Vibe · Code mode · new session",
        ChatKind::New => "Vibe · Code mode · this session",
    };
    let chip = if chat.files > 0 {
        format!("{} files changed", chat.files)
    } else {
        "No files yet".to_string()
    };
    let model_label = models
        .get(model)
        .map(|choice| choice.label.as_str())
        .unwrap_or("Model");
    let model_id = models
        .get(model)
        .map(|choice| choice.id.as_str())
        .unwrap_or("");
    let (shown, coerced) = effective_thinking(model_id, thinking);
    let pill_label = if compact || (shown == ThinkingLevel::Auto && !coerced) {
        model_label.to_string()
    } else if coerced {
        format!("{model_label} · {} (coerced)", shown.label())
    } else {
        format!("{model_label} · {}", shown.label())
    };
    div()
        .h(px(56.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(if compact { 8.0 } else { 10.0 }))
        .px(px(if compact { 14.0 } else { 18.0 }))
        .border_b_1()
        .border_color(panel_border_soft())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .size(px(30.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(brand_tint())
                        .border_1()
                        .border_color(brand_line())
                        .child(icon("message-circle", 15.0, brand())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ink())
                                .child(chat.title.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .size(px(5.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(success()),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(11.5))
                                        .text_color(ink_muted())
                                        .child(if compact { "Vibe · Code mode" } else { status }),
                                ),
                        ),
                ),
        )
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .child(model_pill(compact, &pill_label, model_menu, cx))
                .when(model_menu, |this| {
                    this.child(deferred(model_menu_panel(
                        models,
                        model,
                        model_catalog,
                        thinking,
                        thinking_epoch,
                        thinking_from,
                        provider_form,
                        provider_editing,
                        provider_active,
                        provider_focus,
                        cx,
                    )))
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(4.0))
                // At full width both sides grow so the pill stays centred; in
                // compact the title needs the whole remainder instead.
                .when(!compact, |this| this.flex_1().child(soft_chip(chip)))
                .child(map_toggle(session_map, cx))
                // History already lives in the nav; drop the shortcut when the
                // header is tight so the session title keeps its room.
                .when(!compact, |this| {
                    this.child(bare_icon(
                        "glass-history",
                        "history",
                        "Run history",
                        |this, _window, cx| {
                            this.reveal_section(DrawerSection::History, true, cx);
                        },
                        cx,
                    ))
                })
                .child(bare_icon(
                    "glass-new",
                    "plus",
                    "New chat",
                    |this, window, cx| this.start_chat(window, cx),
                    cx,
                )),
        )
}

// -------------------------------------------------------------- session map

const MAP_W: f32 = 860.0;
const MAP_H: f32 = 420.0;
const MAP_NODE_W: f32 = 140.0;
const MAP_NODE_H: f32 = 46.0;

#[derive(Clone, Copy)]
enum MapTone {
    Brand,
    Neutral,
    Success,
    Warning,
}

#[derive(Clone, Copy)]
enum MapTarget {
    Chat,
    Section(DrawerSection),
    Warnings,
}

struct MapNode {
    x: f32,
    y: f32,
    icon: &'static str,
    tone: MapTone,
    title: &'static str,
    meta: String,
    target: MapTarget,
}

fn session_map_nodes(chat: &ChatThread, _turns: usize) -> (Vec<MapNode>, Vec<(usize, usize)>) {
    let files = chat.files;
    let live = !matches!(chat.kind, ChatKind::New);
    let node = |x: f32,
                y: f32,
                icon: &'static str,
                tone: MapTone,
                title: &'static str,
                meta: String,
                target: MapTarget| MapNode {
        x,
        y,
        icon,
        tone,
        title,
        meta,
        target,
    };
    if !live {
        if matches!(chat.kind, ChatKind::New) {
            return (
                vec![
                    node(
                        240.0,
                        187.0,
                        "message-circle",
                        MapTone::Brand,
                        "Prompt",
                        ellipsize(&chat.title, 18),
                        MapTarget::Chat,
                    ),
                    node(
                        480.0,
                        187.0,
                        "sparkles",
                        MapTone::Neutral,
                        "Waiting",
                        "no run yet".to_string(),
                        MapTarget::Chat,
                    ),
                ],
                vec![(0, 1)],
            );
        }
        return (
            vec![
                node(
                    16.0,
                    187.0,
                    "message-circle",
                    MapTone::Brand,
                    "Prompt",
                    ellipsize(&chat.title, 18),
                    MapTarget::Chat,
                ),
                node(
                    236.0,
                    187.0,
                    "folder-open",
                    MapTone::Neutral,
                    "Read",
                    format!("{files} files scanned"),
                    MapTarget::Section(DrawerSection::Session),
                ),
                node(
                    456.0,
                    187.0,
                    "code",
                    MapTone::Brand,
                    "Edit",
                    format!("{files} files touched"),
                    MapTarget::Section(DrawerSection::Changes),
                ),
                node(
                    676.0,
                    187.0,
                    "message-circle",
                    MapTone::Neutral,
                    "Reply",
                    "closed earlier".to_string(),
                    MapTarget::Chat,
                ),
            ],
            vec![(0, 1), (1, 2), (2, 3)],
        );
    }
    (
        vec![
            node(
                16.0,
                187.0,
                "message-circle",
                MapTone::Brand,
                "Prompt",
                ellipsize(&chat.title, 18),
                MapTarget::Chat,
            ),
            node(
                196.0,
                60.0,
                "folder-open",
                MapTone::Neutral,
                "Read",
                format!("{files} files scanned"),
                MapTarget::Section(DrawerSection::Session),
            ),
            node(
                196.0,
                314.0,
                "sparkles",
                MapTone::Neutral,
                "Plan",
                "4 steps".to_string(),
                MapTarget::Section(DrawerSection::Session),
            ),
            node(
                376.0,
                187.0,
                "code",
                MapTone::Brand,
                "Edit",
                format!("{files} files touched"),
                MapTarget::Section(DrawerSection::Changes),
            ),
            node(
                556.0,
                60.0,
                "check",
                MapTone::Success,
                "Checks",
                "cargo test passing".to_string(),
                MapTarget::Section(DrawerSection::History),
            ),
            node(
                556.0,
                314.0,
                "triangle-alert",
                MapTone::Warning,
                "Warnings",
                "3 minor warnings".to_string(),
                MapTarget::Warnings,
            ),
            node(
                704.0,
                187.0,
                "message-circle",
                MapTone::Neutral,
                "Reply",
                "run finished".to_string(),
                MapTarget::Chat,
            ),
        ],
        vec![
            (0, 1),
            (0, 2),
            (1, 3),
            (2, 3),
            (3, 4),
            (3, 5),
            (4, 6),
            (5, 6),
        ],
    )
}

fn map_tone(tone: MapTone) -> (Rgba, Rgba, Rgba) {
    match tone {
        MapTone::Brand => (brand(), brand_tint(), brand_line()),
        MapTone::Neutral => (ink_muted(), tint(0x0A), panel_border_soft()),
        MapTone::Success => (success(), success_tint(), success_line()),
        MapTone::Warning => (warning(), warning_tint(), rgba(0xF5B30159)),
    }
}

fn session_map_view(
    chat: &ChatThread,
    turns: usize,
    scale: f32,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let blank = matches!(chat.kind, ChatKind::New) && turns == 0;
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(panel_fill())
        .child(
            div()
                .h(px(48.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(9.0))
                .px(px(16.0))
                .border_b_1()
                .border_color(panel_border_soft())
                .child(
                    div()
                        .size(px(26.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.0))
                        .bg(brand_tint())
                        .border_1()
                        .border_color(brand_line())
                        .child(icon("network", 13.0, brand())),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ink())
                                .child("Session network"),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.0))
                                .text_color(ink_muted())
                                .child("Steps this session took and how they connect"),
                        ),
                )
                .child(div().flex_1())
                .when(!blank, |this| {
                    let (nodes, links) = session_map_nodes(chat, turns);
                    let node_word = if nodes.len() == 1 { "node" } else { "nodes" };
                    let link_word = if links.len() == 1 { "link" } else { "links" };
                    this.child(soft_chip(format!(
                        "{} {} · {} {}",
                        nodes.len(),
                        node_word,
                        links.len(),
                        link_word
                    )))
                })
                .child(
                    div()
                        .id("glass-map-back")
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(28.0))
                        .pl(px(7.0))
                        .pr(px(10.0))
                        .rounded_full()
                        .bg(glass_fill())
                        .border_1()
                        .border_color(tint(0x2E))
                        .cursor_pointer()
                        .hover(|style| style.bg(hover_wash()))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.close_session_map(cx);
                        }))
                        .child(icon("chevron-left", 13.0, ink_muted()))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(ink_soft())
                                .child("Back to chat"),
                        ),
                ),
        )
        .child(if blank {
            session_map_empty(cx).into_any_element()
        } else {
            let (nodes, links) = session_map_nodes(chat, turns);
            let node_w = MAP_NODE_W * scale;
            let node_h = MAP_NODE_H * scale;
            let map_w = MAP_W * scale;
            let map_h = MAP_H * scale;
            let links: Vec<(f32, f32, f32, f32)> = links
                .iter()
                .map(|&(from, to)| {
                    let a = &nodes[from];
                    let b = &nodes[to];
                    (
                        (a.x + MAP_NODE_W) * scale,
                        (a.y + MAP_NODE_H * 0.5) * scale,
                        b.x * scale,
                        (b.y + MAP_NODE_H * 0.5) * scale,
                    )
                })
                .collect();
            div()
                .id("glass-map-scroll")
                .flex_1()
                .min_h_0()
                .overflow_scroll()
                .child(
                    div()
                        .w_full()
                        .h_full()
                        .min_w(px(map_w + 48.0))
                        .min_h(px(map_h + 48.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(24.0))
                        .child(
                            div()
                                .relative()
                                .flex_shrink_0()
                                .w(px(map_w))
                                .h(px(map_h))
                                .rounded(px(18.0))
                                .bg(well())
                                .border_1()
                                .border_color(panel_border_soft())
                                .overflow_hidden()
                                .child(map_grid())
                                .child(map_links(links))
                                .children(nodes.iter().enumerate().map(|(index, node)| {
                                    map_node(index, node, scale, node_w, node_h, cx)
                                })),
                        ),
                )
                .into_any_element()
        })
}

fn session_map_empty(cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .child(
            div()
                .size(px(46.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(brand_tint())
                .border_1()
                .border_color(brand_line())
                .child(icon("network", 20.0, brand())),
        )
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink())
                .child("No session network yet"),
        )
        .child(
            div()
                .max_w(px(360.0))
                .text_center()
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(ink_muted())
                .child(
                    "Send a message and the prompt, reads, edits and checks will connect \
                     into a map here.",
                ),
        )
        .child(
            div()
                .id("glass-map-empty-back")
                .mt(px(2.0))
                .h(px(30.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .rounded_full()
                .bg(glass_fill())
                .border_1()
                .border_color(tint(0x2E))
                .cursor_pointer()
                .hover(|style| style.bg(hover_wash()))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.close_session_map(cx);
                }))
                .child(icon("chevron-left", 13.0, ink_muted()))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(ink_soft())
                        .child("Back to chat"),
                ),
        )
}

fn map_grid() -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        |bounds, _prepaint, window, _cx| {
            let step = 32.0;
            let cols = (bounds.size.width / px(step)).ceil() as usize;
            let rows = (bounds.size.height / px(step)).ceil() as usize;
            for i in 0..=cols {
                let x = bounds.origin.x + px(i as f32 * step);
                let mut path = PathBuilder::stroke(px(1.0));
                path.move_to(point(x, bounds.origin.y));
                path.line_to(point(x, bounds.origin.y + bounds.size.height));
                if let Ok(path) = path.build() {
                    window.paint_path(path, tint(0x07));
                }
            }
            for i in 0..=rows {
                let y = bounds.origin.y + px(i as f32 * step);
                let mut path = PathBuilder::stroke(px(1.0));
                path.move_to(point(bounds.origin.x, y));
                path.line_to(point(bounds.origin.x + bounds.size.width, y));
                if let Ok(path) = path.build() {
                    window.paint_path(path, tint(0x07));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn map_links(links: Vec<(f32, f32, f32, f32)>) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _prepaint, window, _cx| {
            for &(sx, sy, tx, ty) in &links {
                let start = point(bounds.origin.x + px(sx), bounds.origin.y + px(sy));
                let end = point(bounds.origin.x + px(tx), bounds.origin.y + px(ty));
                let mid = point(px((sx + tx) * 0.5) + bounds.origin.x, start.y);
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(start);
                path.curve_to(end, mid);
                if let Ok(path) = path.build() {
                    window.paint_path(path, tint(0x26));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn map_node(
    index: usize,
    node: &MapNode,
    scale: f32,
    node_w: f32,
    node_h: f32,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let (fg, bg, border) = map_tone(node.tone);
    let target = node.target;
    div()
        .id(("glass-map-node", index))
        .absolute()
        .left(px(node.x * scale))
        .top(px(node.y * scale))
        .w(px(node_w))
        .h(px(node_h))
        .flex()
        .items_center()
        .gap(px(8.0 * scale))
        .px(px(9.0 * scale))
        .rounded(px(12.0 * scale))
        .bg(card_fill())
        .border_1()
        .border_color(border)
        .shadow(soft_shadow())
        .cursor_pointer()
        .hover(|style| style.bg(raised()).border_color(brand_line()))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            match target {
                MapTarget::Chat => this.close_session_map(cx),
                MapTarget::Section(section) => {
                    this.close_session_map(cx);
                    this.reveal_section(section, true, cx);
                }
                MapTarget::Warnings => {
                    this.close_session_map(cx);
                    this.explain_warnings(cx);
                }
            }
            cx.notify();
        }))
        .child(
            div()
                .size(px(26.0 * scale))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0 * scale))
                .bg(bg)
                .child(icon(node.icon, 13.0 * scale, fg)),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5 * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child(node.title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(9.5 * scale))
                        .text_color(ink_muted())
                        .child(node.meta.clone()),
                ),
        )
}

/// The model pill's fixed outer width: a pure function of the layout mode
/// only, never of the label, so the header's centring and the menu panel's
/// anchor stay put across model and level changes.
fn pill_w(compact: bool) -> f32 {
    if compact {
        MODEL_PILL_W_COMPACT
    } else {
        MODEL_PILL_W
    }
}

fn model_pill(
    compact: bool,
    label: &str,
    open: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    div()
        .id("glass-model")
        .flex_shrink_0()
        .w(px(pill_w(compact)))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(30.0))
        .px(px(if compact { 9.0 } else { 11.0 }))
        .rounded_full()
        .bg(glass_fill())
        .border_1()
        .border_color(if open { brand_line() } else { tint(0x2E) })
        .shadow(soft_shadow())
        .cursor_pointer()
        .hover(|style| style.bg(glass_fill_strong()))
        .active(|style| style.bg(tint(0x12)))
        .on_click(cx.listener(|this, _event, _window, cx| this.toggle_model_menu(cx)))
        .child(icon("sparkles", 12.0, brand()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink())
                .child(label.to_string()),
        )
        .child(icon(
            if open { "chevron-up" } else { "chevron-down" },
            11.0,
            ink_muted(),
        ))
}

fn vibe_avatar(size: f32) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(brand_tint())
        .border_1()
        .border_color(brand_line())
        .child(icon("sparkles", size * 0.48, brand()))
}

fn vibe_turn(content: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(10.0))
        .child(vibe_avatar(26.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ink_soft())
                                .child("Vibe"),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(ink_muted())
                                .child("just now"),
                        ),
                )
                .child(content),
        )
}

fn archive_parts(kind: &ChatKind) -> Option<(String, String)> {
    match kind {
        ChatKind::Archive { prompt, reply } => Some((prompt.clone(), reply.clone())),
        ChatKind::New => None,
    }
}

fn reply_turn(text: &str) -> Div {
    vibe_turn(
        div()
            .w_full()
            .max_w(px(580.0))
            .p(px(11.0))
            .rounded(px(14.0))
            .bg(card_fill())
            .border_1()
            .border_color(panel_border_soft())
            .text_size(px(13.0))
            .line_height(px(20.0))
            .text_color(ink_soft())
            .child(text.to_string()),
    )
}

fn empty_thread() -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .pt(px(72.0))
        .pb(px(36.0))
        .child(
            div()
                .size(px(44.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(brand_tint())
                .border_1()
                .border_color(brand_line())
                .child(icon("sparkles", 20.0, brand())),
        )
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink())
                .child("Start a new chat"),
        )
        .child(
            div()
                .max_w(px(380.0))
                .text_center()
                .text_size(px(12.5))
                .line_height(px(19.0))
                .text_color(ink_muted())
                .child(
                    "Ask for a change, attach a file, or search the codebase. \
                     Nothing leaves this machine until you send.",
                ),
        )
}

fn sent_turn(text: &str, attachments: &[Attachment]) -> Div {
    div().w_full().flex().justify_end().child(
        div()
            .max_w(px(500.0))
            .min_w_0()
            .p(px(12.0))
            .rounded(px(14.0))
            .bg(raised())
            .border_1()
            .border_color(panel_border())
            .shadow(soft_shadow())
            .flex()
            .flex_col()
            .gap(px(6.0))
            .when(!attachments.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(attachments.iter().map(|attachment| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .h(px(24.0))
                                .pl(px(7.0))
                                .pr(px(9.0))
                                .rounded(px(7.0))
                                .bg(well())
                                .border_1()
                                .border_color(panel_border_soft())
                                .child(icon(attachment.icon, 11.0, ink_muted()))
                                .child(
                                    div()
                                        .max_w(px(220.0))
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(10.5))
                                        .text_color(ink_soft())
                                        .child(attachment.name.clone()),
                                )
                        })),
                )
            })
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(ink())
                    .child(text.to_string()),
            ),
    )
}

fn diff_preview(name: &'static str, dir: &'static str, added: u32, removed: u32) -> Div {
    div()
        .mt(px(2.0))
        .rounded(px(12.0))
        .bg(well())
        .border_1()
        .border_color(panel_border_soft())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(30.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(7.0))
                .px(px(10.0))
                .pr(px(DRAWER_CARD_RIGHT))
                .border_b_1()
                .border_color(panel_border_soft())
                .child(icon("file-code", 12.0, brand()))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink())
                        .child(name),
                )
                .child(div().text_size(px(11.0)).text_color(ink_muted()).child(dir))
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(11.0))
                        .text_color(success())
                        .child(format!("+{added}")),
                )
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(11.0))
                        .text_color(danger())
                        .child(format!("−{removed}")),
                ),
        )
        .child(diff_body(name))
}

// The preview follows the file selected in the Changed files card, so each
// file needs a hunk that could plausibly belong to it.
fn diff_body(name: &'static str) -> Div {
    let body = div().w_full().flex().flex_col().py(px(5.0));
    match name {
        "theme.rs" => body
            .child(diff_row(" ", None, &[cm("@@ warm canvas @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[
                    kw("pub const "),
                    ty("CANVAS"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0x050505"),
                    p(");"),
                ],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[
                    kw("pub const "),
                    ty("CANVAS"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0x0A0A0B"),
                    p(");"),
                ],
            ))
            .child(diff_row(" ", None, &[cm("@@ brand accent @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[
                    kw("pub const "),
                    ty("BRAND"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0xF5C400"),
                    p(");"),
                ],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[
                    kw("pub const "),
                    ty("BRAND"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0xFDCC02"),
                    p(");"),
                ],
            )),
        "widgets.rs" => body
            .child(diff_row(" ", None, &[cm("@@ quiet button @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[p("    .h("), fx("px"), p("("), nu("26.0"), p("))")],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[p("    .h("), fx("px"), p("("), nu("28.0"), p("))")],
            ))
            .child(diff_row(" ", None, &[cm("@@ primary fill @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[p("    .bg("), fx("rgb"), p("("), nu("0xF5C400"), p("))")],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[p("    .bg("), fx("rgb"), p("("), nu("0xFDCC02"), p("))")],
            )),
        "left_dock.rs" => body
            .child(diff_row(" ", None, &[cm("@@ chat rows @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[
                    p("    .px("),
                    fx("px"),
                    p("("),
                    nu("10.0"),
                    p(")).gap("),
                    fx("px"),
                    p("("),
                    nu("8.0"),
                    p("))"),
                ],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[
                    p("    .px("),
                    fx("px"),
                    p("("),
                    nu("12.0"),
                    p(")).gap("),
                    fx("px"),
                    p("("),
                    nu("10.0"),
                    p("))"),
                ],
            )),
        "assistant_panel.rs" => body
            .child(diff_row(" ", None, &[cm("@@ attachment chips @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[
                    p("    .h("),
                    fx("px"),
                    p("("),
                    nu("22.0"),
                    p(")).rounded("),
                    fx("px"),
                    p("("),
                    nu("6.0"),
                    p("))"),
                ],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[
                    p("    .h("),
                    fx("px"),
                    p("("),
                    nu("24.0"),
                    p(")).rounded("),
                    fx("px"),
                    p("("),
                    nu("7.0"),
                    p("))"),
                ],
            )),
        "editor_pane.rs" => body
            .child(diff_row(" ", None, &[cm("@@ preview footer @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[p("    .h("), fx("px"), p("("), nu("26.0"), p("))")],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[p("    .h("), fx("px"), p("("), nu("28.0"), p("))")],
            )),
        "icon.rs" => body
            .child(diff_row(" ", None, &[cm("@@ icon set @@")]))
            .child(diff_row(
                " ",
                None,
                &[
                    p("    "),
                    p("\"dock\" => "),
                    fx("svg"),
                    p("("),
                    p("\"dock\""),
                    p("),"),
                ],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[
                    p("    "),
                    p("\"edge\" => "),
                    fx("svg"),
                    p("("),
                    p("\"edge\""),
                    p("),"),
                ],
            )),
        _ => body
            .child(diff_row(" ", None, &[cm("@@ edge bar @@")]))
            .child(diff_row(
                " ",
                None,
                &[
                    kw("pub fn "),
                    fx("edge_bar"),
                    p("() -> "),
                    ty("Div"),
                    p(" {"),
                ],
            ))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[p("    "), fx("right_column"), p("()")],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[p("    "), fx("edge_drawer"), p("()")],
            ))
            .child(diff_row(" ", None, &[cm("@@ context ring @@")]))
            .child(diff_row(
                "-",
                Some(danger_tint()),
                &[p("    "), fx("context_ring"), p("("), p("epoch"), p(")")],
            ))
            .child(diff_row(
                "+",
                Some(success_tint()),
                &[p("    "), fx("context_ring"), p("()")],
            )),
    }
}

fn diff_row(sign: &'static str, wash: Option<Rgba>, spans: &[(&'static str, Rgba)]) -> Div {
    let sign_color = match sign {
        "+" => success(),
        "-" => danger(),
        _ => ink_muted(),
    };
    div()
        .flex()
        .items_center()
        .h(px(17.0))
        .px(px(8.0))
        .when_some(wash, |this, color| this.bg(color))
        .child(
            div()
                .w(px(12.0))
                .flex_shrink_0()
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(sign_color)
                .child(sign),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .children(spans.iter().map(|(text, color)| {
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(11.5))
                        .text_color(*color)
                        .child(*text)
                })),
        )
}

#[allow(clippy::too_many_arguments)]
fn composer(
    compact: bool,
    draft: String,
    selection: InputSelection,
    focused: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    entity: Entity<GlassPreview>,
    attachments: &[Attachment],
    web_search: bool,
    show_tokens: bool,
    context_used: f32,
    typo_notice: Option<usize>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let ready = !draft.trim().is_empty();
    // Keep the token figure and the context ring in agreement: both derive
    // from the active chat, so an empty chat reads zero.
    let token_label = if context_used == 0.0 {
        if compact {
            "0".to_string()
        } else {
            "0 / 120k".to_string()
        }
    } else {
        let tokens = (context_used * 120.0).round() as u32;
        if compact {
            format!("{tokens}k")
        } else {
            format!("{tokens}k / 120k")
        }
    };
    let token_tip = if context_used == 0.0 {
        "No context used yet"
    } else {
        "Context window used by this chat"
    };
    let typos: Vec<Range<usize>> = spell::suggestions(&draft)
        .into_iter()
        .map(|fix| fix.range)
        .collect();
    let active = if focused && selection.range(&draft).is_empty() {
        spell::nearest(&draft, selection.head)
    } else {
        None
    };
    let footer_status: Option<AnyElement> = if let Some(fix) = active {
        Some(typo_fix_chip(fix, cx).into_any_element())
    } else {
        typo_notice.map(|count| typo_fixed_chip(count).into_any_element())
    };
    div()
        .w_full()
        .flex()
        .justify_center()
        .px(px(20.0))
        .pb(px(14.0))
        .child(
            div()
                .relative()
                .overflow_hidden()
                .w_full()
                .max_w(px(720.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .p(px(16.0))
                .rounded(px(24.0))
                .bg(glass_fill_strong())
                .border_1()
                .border_color(if focused {
                    brand_line()
                } else {
                    glass_border()
                })
                .shadow(glass_shadow())
                // Clicking the card's padding or toolbar strip should place
                // the caret, not leave focus on whatever the pointer last
                // touched.
                .track_focus(&focus)
                .when(!attachments.is_empty(), |this| {
                    this.child(attachment_row(attachments, compact, cx))
                })
                .child(
                    div()
                        .id("glass-composer-input")
                        .relative()
                        .w_full()
                        .min_h(px(22.0))
                        .max_h(px(110.0))
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .flex()
                        .items_start()
                        .px(px(2.0))
                        .track_focus(&focus)
                        .on_key_down(cx.listener(GlassPreview::on_composer_key))
                        .on_click(cx.listener(|this, _event, window, cx| {
                            window.focus(&this.composer_focus);
                            cx.notify();
                        }))
                        .child(input_text(
                            &draft,
                            &selection,
                            focused,
                            "Ask me anything…",
                            15.0,
                            false,
                            &typos,
                        ))
                        .child(input_bridge(entity, focus)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(composer_icon(
                            "glass-attach",
                            "plus",
                            "Attach files",
                            false,
                            |this, cx| this.attach_files(cx),
                            cx,
                        ))
                        .child(composer_icon(
                            "glass-web",
                            "globe",
                            // Tooltips do not repaint while hovered, so this one
                            // stays state-neutral; the yellow tint reports on/off.
                            "Search the web",
                            web_search,
                            |this, cx| this.toggle_web_search(cx),
                            cx,
                        ))
                        .when_some(footer_status, |this, status| this.child(status))
                        .child(div().flex_1())
                        // Usage sits next to the composer controls, so the
                        // toggle gives feedback even when the drawer is shut.
                        .child(composer_icon(
                            "glass-tokens",
                            "gauge",
                            token_tip,
                            show_tokens,
                            |this, _cx| this.toggle_tokens(),
                            cx,
                        ))
                        .when(show_tokens, |this| {
                            this.child(
                                div()
                                    .id("glass-token-count")
                                    .pr(px(2.0))
                                    .font_family(theme::code_font())
                                    .text_size(px(10.5))
                                    .text_color(ink_muted())
                                    .child(token_label),
                            )
                        })
                        .child(send_button(ready, cx)),
                ),
        )
}

fn typo_fix_chip(fix: spell::Suggestion, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-typo-fix")
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.0))
        .h(px(26.0))
        .px(px(9.0))
        .max_w(px(280.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .rounded_full()
        .bg(tint(0x0C))
        .border_1()
        .border_color(panel_border())
        .cursor_pointer()
        .tooltip(hint("Fix this typo · Tab"))
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.fix_typo(cx);
        }))
        .child(icon("sparkles", 11.0, brand_text()))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(ink_muted())
                .child(fix.original),
        )
        .child(div().text_size(px(11.0)).text_color(ink_muted()).child("→"))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink())
                .child(fix.replacement),
        )
        .child(keycap("Tab"))
}

fn typo_fixed_chip(count: usize) -> Div {
    let label = if count == 1 {
        "1 typo fixed".to_string()
    } else {
        format!("{count} typos fixed")
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.0))
        .h(px(26.0))
        .px(px(9.0))
        .rounded_full()
        .bg(success_tint())
        .border_1()
        .border_color(success_line())
        .child(icon("check", 11.0, success()))
        .child(div().text_size(px(11.0)).text_color(success()).child(label))
}

fn attachment_row(
    attachments: &[Attachment],
    compact: bool,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let row = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(if compact { 6.0 } else { 8.0 }));
    if compact {
        // A narrow composer cannot afford three full-width cards; pills keep
        // the thread's viewport taller while the filename stays readable.
        row.children(
            attachments
                .iter()
                .enumerate()
                .map(|(index, attachment)| attachment_chip(attachment, index, cx)),
        )
    } else {
        row.children(
            attachments
                .iter()
                .enumerate()
                .map(|(index, attachment)| attachment_card(attachment, index, cx)),
        )
    }
}

fn attachment_chip(
    attachment: &Attachment,
    index: usize,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let name = ellipsize(&attachment.name, 14);
    div()
        .id(ElementId::named_usize("glass-attach", index))
        .w(px(140.0))
        .h(px(30.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pl(px(8.0))
        .pr(px(2.0))
        .rounded_full()
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .child(icon(attachment.icon, 12.0, ink_muted()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.0))
                .text_color(ink_soft())
                .child(name),
        )
        .child(
            div()
                .id(ElementId::named_usize("glass-attach-remove", index))
                .size(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .cursor_pointer()
                .hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
                .tooltip(hint("Remove attachment"))
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    this.remove_attachment(index, cx);
                }))
                .child(icon("x", 11.0, ink_muted())),
        )
}

fn attachment_card(
    attachment: &Attachment,
    index: usize,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let name = ellipsize(&attachment.name, 24);
    div()
        .id(ElementId::named_usize("glass-attach", index))
        .w(px(222.0))
        .h(px(46.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(6.0))
        .pr(px(4.0))
        .rounded(px(11.0))
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .shadow(soft_shadow())
        .child(
            div()
                .size(px(32.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(well())
                .border_1()
                .border_color(panel_border_soft())
                .child(icon(attachment.icon, 14.0, ink_muted())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink())
                        .child(name),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.0))
                        .text_color(ink_muted())
                        .child(attachment.meta.clone()),
                ),
        )
        .child(
            div()
                .id(ElementId::named_usize("glass-attach-remove", index))
                .size(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
                .tooltip(hint("Remove attachment"))
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    this.remove_attachment(index, cx);
                }))
                .child(icon("x", 12.0, ink_muted())),
        )
}

fn composer_icon(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    active: bool,
    action: impl Fn(&mut GlassPreview, &mut Context<GlassPreview>) + 'static,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(30.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .tooltip(hint(label))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            action(this, cx);
            cx.notify();
        }))
        .child(icon(
            name,
            15.0,
            if active { brand_text() } else { ink_soft() },
        ))
}

fn send_button(ready: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-send")
        .size(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if ready { brand() } else { tint(0x14) })
        .shadow(if ready { brand_glow() } else { soft_shadow() })
        .when(ready, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(brand_hover()))
                .active(|style| style.bg(brand_press()))
                .tooltip(hint("Send · Enter"))
        })
        .when(!ready, |this| this.tooltip(hint("Type a message first")))
        .on_click(cx.listener(|this, _event, window, cx| {
            if !this.draft.trim().is_empty() {
                this.send_draft(window, cx);
            }
        }))
        .child(icon(
            "arrow-up",
            14.0,
            if ready { brand_ink() } else { ink_muted() },
        ))
}

// ------------------------------------------------------------- session cards

fn drawer_header(
    section: DrawerSection,
    changes: &[ChangeFile],
    repo: &RepoSnapshot,
    pinned: bool,
    focus: &FocusHandle,
    cx: &mut Context<GlassPreview>,
) -> Div {
    div()
        .h(px(30.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(2.0))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink())
                .child(section.title()),
        )
        .child(soft_chip(section_chip(section, changes, repo)))
        .child(div().flex_1())
        .child(pin_toggle(pinned, focus, cx))
        .child(drawer_close(cx))
}

fn pin_toggle(pinned: bool, focus: &FocusHandle, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-drawer-pin")
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(8.0))
        .flex_shrink_0()
        .rounded(px(7.0))
        .border_1()
        .border_color(if pinned {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .bg(if pinned {
            brand_tint()
        } else {
            rgba(0x00000000)
        })
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if pinned { brand() } else { ink_muted() })
        .cursor_pointer()
        .track_focus(focus)
        .focus(focus_ring_neutral)
        .hover(move |style| {
            style.bg(if pinned {
                rgba(0xFDCC0238)
            } else {
                hover_wash()
            })
        })
        .active(|style| style.bg(press_wash()))
        // The label already reads Pin/Pinned; a stateful tooltip would keep
        // showing the old action after the click.
        .on_click(cx.listener(|this, _event, _window, cx| {
            let next = !this.nav_pinned;
            this.set_pinned(next, cx);
            cx.notify();
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
            if event.is_held {
                return;
            }
            match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    let next = !this.nav_pinned;
                    this.set_pinned(next, cx);
                    cx.notify();
                }
                // With the model menu open, Escape belongs to it: the root
                // handler closes the menu, and the drawer stays put.
                "escape" if !this.model_menu => {
                    this.close_nav(cx);
                    cx.notify();
                }
                _ => {}
            }
        }))
        .child(icon(
            "pin",
            12.0,
            if pinned { brand() } else { ink_muted() },
        ))
        .child(if pinned { "Pinned" } else { "Pin" })
}

fn drawer_close(cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-drawer-close")
        .size(px(26.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .tooltip(hint("Hide panel"))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.close_nav(cx);
            cx.notify();
        }))
        .child(icon("chevron-right", 13.0, ink_muted()))
}

fn panel_card() -> Div {
    div()
        .rounded(px(14.0))
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .overflow_hidden()
}

fn changed_files_card(
    files: &'static [ChangeFile],
    selected: &'static str,
    show_open_diff: bool,
    applied: bool,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let (added, removed) = change_totals(files);
    let rows: Vec<AnyElement> = files
        .iter()
        .map(|file| file_change_row(file, file.name == selected, cx).into_any_element())
        .collect();
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Changed files"),
                )
                .child(div().flex_1())
                .when(!files.is_empty(), |this| {
                    this.child(
                        div()
                            .font_family(theme::code_font())
                            .text_size(px(11.0))
                            .text_color(ink_muted())
                            .child(format!("+{added} −{removed}")),
                    )
                }),
        )
        .children(rows)
        .when(files.is_empty(), |this| {
            this.child(
                div()
                    .py(px(8.0))
                    .text_size(px(11.0))
                    .text_color(ink_muted())
                    .child("No files changed in this chat."),
            )
        })
        .when(!files.is_empty(), |this| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .pt(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(ink_muted())
                            .child(if applied {
                                "Applied to your worktree"
                            } else {
                                "Nothing applied yet"
                            }),
                    )
                    .child(div().flex_1())
                    .when(show_open_diff, |this| {
                        this.child(link_button("glass-open-diff", "Open full diff").on_click(
                            cx.listener(|this, _event, _window, cx| {
                                this.open_section(DrawerSection::Changes, cx);
                                cx.notify();
                            }),
                        ))
                    }),
            )
        })
}

fn file_change_row(
    file: &'static ChangeFile,
    active: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let name = file.name;
    div()
        .id(file.name)
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(36.0))
        // Rows share the card's spare height on tall windows.
        .flex_grow()
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .when(active, |this| this.bg(brand_tint()))
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.selected_change = name;
            // The matching hunk sits at the top of Changes; bring it into view
            // even when the file list itself is scrolled down.
            this.drawer_scroll.set_offset(point(px(0.0), px(0.0)));
            if this.section != DrawerSection::Changes {
                this.open_section(DrawerSection::Changes, cx);
            }
            cx.notify();
        }))
        .child(
            div()
                .size(px(26.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(well())
                .child(icon(
                    "file-code",
                    13.0,
                    if active { brand() } else { ink_muted() },
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink())
                        .child(file.name),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .truncate()
                        .child(file.dir),
                ),
        )
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(11.0))
                .text_color(success())
                .child(format!("+{}", file.added)),
        )
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(11.0))
                .text_color(danger())
                .child(format!("−{}", file.removed)),
        )
}

fn checks_card(has_run: bool, show_warnings: bool, cx: &mut Context<GlassPreview>) -> Div {
    let card = panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Checks"),
                )
                .child(div().flex_1())
                .child(soft_chip(if has_run { "just ran" } else { "not run" })),
        );
    if !has_run {
        return card.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(26.0))
                .child(
                    div()
                        .size(px(16.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(tint(0x14))
                        .child(icon("minus", 10.0, ink_muted())),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(ink_soft())
                        .child("No checks yet"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(ink_muted())
                        .child("Run a task first"),
                ),
        );
    }
    card.child(check_stat_row("Builds clean", "2.1s"))
        .child(check_stat_row("All tests pass", "0.8s"))
        .child(check_warning_row(show_warnings, cx))
        .when(show_warnings, |this| this.child(warning_detail()))
}

fn check_stat_row(label: &'static str, meta: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(26.0))
        .child(
            div()
                .size(px(16.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(success_tint())
                .child(icon("check", 10.0, success())),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(ink_soft())
                .child(label),
        )
        .child(div().flex_1())
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(11.0))
                .text_color(ink_muted())
                .child(meta),
        )
}

fn check_warning_row(show_warnings: bool, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(26.0))
        .child(
            div()
                .size(px(16.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(warning_tint())
                .child(icon("triangle-alert", 10.0, warning())),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(ink_soft())
                .child("3 minor warnings"),
        )
        .child(div().flex_1())
        .child(
            link_button(
                "glass-review-warnings",
                if show_warnings { "Hide" } else { "Review" },
            )
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.toggle_warnings();
                if this.show_warnings {
                    this.scroll_to_warnings(cx);
                }
                cx.notify();
            })),
        )
}

fn warning_detail() -> Div {
    div()
        .pl(px(24.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(warning_line("unused import - theme.rs"))
        .child(warning_line("dead_code allow - widgets.rs"))
        .child(warning_line("deprecated field - icon.rs"))
}

fn warning_line(label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(
            div()
                .size(px(3.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(warning()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(ink_soft())
                .child(label),
        )
}

// ---------------------------------------------------------------- sections

fn editor_card(file: EditorFile, cx: &mut Context<GlassPreview>) -> Div {
    div()
        .flex_shrink_0()
        .rounded(px(14.0))
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(34.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(2.0))
                .px(px(6.0))
                .pr(px(DRAWER_CARD_RIGHT))
                .border_b_1()
                .border_color(panel_border_soft())
                .child(editor_tab(EditorFile::Theme, file == EditorFile::Theme, cx))
                .child(editor_tab(
                    EditorFile::Widgets,
                    file == EditorFile::Widgets,
                    cx,
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .pr(px(6.0))
                        .font_family(theme::code_font())
                        .text_size(px(10.0))
                        .text_color(ink_muted())
                        .child("Rust"),
                ),
        )
        .child(editor_body(file))
        .child(
            div()
                .h(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .border_t_1()
                .border_color(panel_border_soft())
                .child(icon("file-code", 11.0, ink_muted()))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        // The pane shows a short excerpt, not the whole file,
                        // so it must not claim a total line count.
                        .child("Read-only excerpt"),
                ),
        )
}

/// How many workspace files get a tab in the editor card: the strip is
/// a quick switcher, not the index browser — search covers the rest.
const EDITOR_TAB_LIMIT: usize = 6;

/// The editor card for a real workspace file: same chrome as the
/// fixture card, but the tabs are the workspace's indexed files, the
/// body is the file's own text, and the footer reports true totals.
fn workspace_editor_card(
    view: &WorkspaceFileView,
    tabs: &[PathBuf],
    cx: &mut Context<GlassPreview>,
) -> Div {
    let tab_strip: Vec<AnyElement> = tabs
        .iter()
        .take(EDITOR_TAB_LIMIT)
        .enumerate()
        .map(|(index, path)| {
            workspace_editor_tab(path, index, path == &view.path, cx).into_any_element()
        })
        .collect();
    let footer = match &view.error {
        Some(_) => view.title.clone(),
        None => format!(
            "Read-only excerpt · {} lines · {} blocks",
            view.total_lines, view.total_blocks
        ),
    };
    div()
        .flex_shrink_0()
        .rounded(px(14.0))
        .bg(card_fill())
        .border_1()
        .border_color(panel_border_soft())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(34.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(2.0))
                .px(px(6.0))
                .pr(px(DRAWER_CARD_RIGHT))
                .border_b_1()
                .border_color(panel_border_soft())
                .children(tab_strip)
                .child(div().flex_1())
                .child(
                    div()
                        .pr(px(6.0))
                        .font_family(theme::code_font())
                        .text_size(px(10.0))
                        .text_color(ink_muted())
                        .child("Workspace file"),
                ),
        )
        .child(workspace_editor_body(view))
        .child(
            div()
                .h(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .border_t_1()
                .border_color(panel_border_soft())
                .child(icon("file-code", 11.0, ink_muted()))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(footer),
                ),
        )
}

fn workspace_editor_tab(
    path: &Path,
    index: usize,
    active: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let owned = path.to_path_buf();
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    div()
        .id(("glass-editor-ws-tab", index))
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .when(active, |this| this.bg(tint(0x10)))
        .when(!active, |this| this.hover(|style| style.bg(hover_wash())))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.open_workspace_file(&owned);
            cx.notify();
        }))
        .child(icon(
            "file-code",
            11.0,
            if active { brand() } else { ink_muted() },
        ))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(if active { ink() } else { ink_muted() })
                .child(name),
        )
}

fn workspace_editor_body(view: &WorkspaceFileView) -> Div {
    let body = div()
        .p(px(10.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col();
    match &view.error {
        Some(error) => body.child(
            div()
                .px(px(2.0))
                .py(px(6.0))
                .text_size(px(11.5))
                .text_color(ink_muted())
                .child(error.clone()),
        ),
        None => {
            let lines: Vec<AnyElement> = view
                .lines
                .iter()
                .enumerate()
                .map(|(index, line)| plain_code_line(index + 1, line).into_any_element())
                .collect();
            body.children(lines)
        }
    }
}

/// One unhighlighted code line for a real file, in the fixture lines'
/// layout. Plain text keeps the preview honest: no invented syntax
/// colours for a file the surface did not parse.
fn plain_code_line(no: usize, text: &str) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(17.0))
        .child(
            div()
                .w(px(14.0))
                .flex_shrink_0()
                .mr(px(8.0))
                .font_family(theme::code_font())
                .text_size(px(9.5))
                .text_color(ink_muted())
                .child(no.to_string()),
        )
        .child(
            div()
                .flex()
                .min_w_0()
                .overflow_hidden()
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ink_soft())
                .child(text.to_string()),
        )
}

/// The outline card for a workspace file: one row per block the
/// harness hasher segmented, with the same short hash the repo map
/// shows — the block identity the rest of the app addresses edits by.
fn workspace_outline_card(view: &WorkspaceFileView) -> Div {
    let rows: Vec<AnyElement> = view
        .blocks
        .iter()
        .map(|(signature, hash, range)| {
            outline_row_owned("block", signature, &format!("{hash} · {range}")).into_any_element()
        })
        .collect();
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .pb(px(4.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Outline"),
                )
                .child(div().flex_1())
                .child(soft_chip(view.title.clone())),
        )
        .when(view.blocks.is_empty() && view.error.is_none(), |this| {
            this.child(
                div()
                    .px(px(4.0))
                    .text_size(px(11.5))
                    .text_color(ink_muted())
                    .child("No blocks in this file."),
            )
        })
        .children(rows)
}

/// `outline_row` with owned text, for rows built from disk data.
fn outline_row_owned(kind: &str, name: &str, meta: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(24.0))
        .flex_grow()
        .px(px(4.0))
        .child(
            div()
                .w(px(30.0))
                .flex_shrink_0()
                .font_family(theme::code_font())
                .text_size(px(9.5))
                .text_color(ink_muted())
                .child(kind.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .text_color(ink_soft())
                .child(name.to_string()),
        )
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ink_muted())
                .child(meta.to_string()),
        )
}

fn editor_body(file: EditorFile) -> Div {
    // The nav capsule floats over the drawer, so code lines have to stop at
    // the same gutter the other cards use instead of sliding under it.
    let body = div()
        .p(px(10.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col();
    match file {
        EditorFile::Theme => body
            .child(code_line("1", &[cm("//! Warm-black theme tokens.")]))
            .child(code_line("2", &[]))
            .child(code_line(
                "3",
                &[
                    kw("use "),
                    ty("gpui"),
                    p("::{"),
                    fx("rgb"),
                    p(", "),
                    ty("Rgba"),
                    p("};"),
                ],
            ))
            .child(code_line("4", &[]))
            .child(code_line(
                "5",
                &[
                    kw("pub const "),
                    ty("CANVAS"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0x050505"),
                    p(");"),
                ],
            ))
            .child(code_line(
                "6",
                &[
                    kw("pub const "),
                    ty("PANEL"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0x141416"),
                    p(");"),
                ],
            ))
            .child(code_line(
                "7",
                &[
                    kw("pub const "),
                    ty("WELL"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0x1A1A1C"),
                    p(");"),
                ],
            ))
            .child(code_line(
                "8",
                &[
                    kw("pub const "),
                    ty("INK"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0xF2F0EA"),
                    p(");"),
                ],
            ))
            .child(code_line(
                "9",
                &[
                    kw("pub const "),
                    ty("BRAND"),
                    p(": "),
                    ty("Rgba"),
                    p(" = "),
                    fx("rgb"),
                    p("("),
                    nu("0xFDCC02"),
                    p(");"),
                ],
            ))
            .child(code_line("10", &[]))
            .child(code_line(
                "11",
                &[
                    kw("pub fn "),
                    fx("ui_font"),
                    p("() -> "),
                    ty("&'static str"),
                    p(" {"),
                ],
            ))
            .child(code_line("12", &[p("    "), p("\"Inter\"")]))
            .child(code_line("13", &[p("}")]))
            .child(code_line("14", &[]))
            .child(code_line(
                "15",
                &[
                    kw("pub fn "),
                    fx("code_font"),
                    p("() -> "),
                    ty("&'static str"),
                    p(" {"),
                ],
            ))
            .child(code_line("16", &[p("    "), p("\"JetBrains Mono\"")]))
            .child(code_line("17", &[p("}")])),
        EditorFile::Widgets => body
            .child(code_line("1", &[cm("//! Glass button tokens.")]))
            .child(code_line("2", &[]))
            .child(code_line(
                "3",
                &[
                    kw("use "),
                    ty("gpui"),
                    p("::{"),
                    fx("rgb"),
                    p(", "),
                    ty("Rgba"),
                    p("};"),
                ],
            ))
            .child(code_line("4", &[]))
            .child(code_line(
                "5",
                &[
                    kw("pub const "),
                    ty("BUTTON_H"),
                    p(": "),
                    ty("f32"),
                    p(" = "),
                    nu("32.0"),
                    p(";"),
                ],
            ))
            .child(code_line(
                "6",
                &[
                    kw("pub const "),
                    ty("BUTTON_R"),
                    p(": "),
                    ty("f32"),
                    p(" = "),
                    nu("999.0"),
                    p(";"),
                ],
            ))
            .child(code_line("7", &[]))
            .child(code_line(
                "8",
                &[
                    kw("pub fn "),
                    fx("primary_fill"),
                    p("() -> "),
                    ty("Rgba"),
                    p(" {"),
                ],
            ))
            .child(code_line(
                "9",
                &[p("    "), fx("rgb"), p("("), nu("0xFDCC02"), p(")")],
            ))
            .child(code_line("10", &[p("}")]))
            .child(code_line("11", &[]))
            .child(code_line(
                "12",
                &[
                    kw("pub fn "),
                    fx("primary_ink"),
                    p("() -> "),
                    ty("Rgba"),
                    p(" {"),
                ],
            ))
            .child(code_line(
                "13",
                &[p("    "), fx("rgb"), p("("), nu("0x1A1700"), p(")")],
            ))
            .child(code_line("14", &[p("}")]))
            .child(code_line("15", &[]))
            .child(code_line(
                "16",
                &[
                    kw("pub fn "),
                    fx("quiet_fill"),
                    p("() -> "),
                    ty("Rgba"),
                    p(" {"),
                ],
            ))
            .child(code_line(
                "17",
                &[p("    "), fx("rgba"), p("("), nu("0xFFFFFF14"), p(")")],
            ))
            .child(code_line("18", &[p("}")])),
    }
}

fn editor_tab(file: EditorFile, active: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id(file.title())
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .when(active, |this| this.bg(tint(0x10)))
        .when(!active, |this| this.hover(|style| style.bg(hover_wash())))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.editor_file = file;
            cx.notify();
        }))
        .child(icon(
            "file-code",
            11.0,
            if active { brand() } else { ink_muted() },
        ))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(if active { ink() } else { ink_muted() })
                .child(file.title()),
        )
}

fn outline_card(file: EditorFile) -> Div {
    let rows: Vec<AnyElement> = file
        .outline()
        .iter()
        .map(|(kind, name, line)| outline_row(kind, name, line).into_any_element())
        .collect();
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .pb(px(4.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Outline"),
                )
                .child(div().flex_1())
                .child(soft_chip(file.title())),
        )
        .children(rows)
}

fn outline_row(kind: &'static str, name: &'static str, line: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(24.0))
        // Rows share the outline card's spare height on tall windows.
        .flex_grow()
        .px(px(4.0))
        .child(
            div()
                .w(px(30.0))
                .flex_shrink_0()
                .font_family(theme::code_font())
                .text_size(px(9.5))
                .text_color(ink_muted())
                .child(kind),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .text_color(ink_soft())
                .child(name),
        )
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ink_muted())
                .child(line),
        )
}

fn code_line(no: &'static str, spans: &[(&'static str, Rgba)]) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(17.0))
        .child(
            div()
                .w(px(14.0))
                .flex_shrink_0()
                .mr(px(8.0))
                .font_family(theme::code_font())
                .text_size(px(9.5))
                .text_color(ink_muted())
                .child(no),
        )
        .child(
            div()
                .flex()
                .min_w_0()
                .overflow_hidden()
                .children(spans.iter().map(|(text, color)| {
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(10.5))
                        .text_color(*color)
                        .child(*text)
                })),
        )
}

fn history_card(
    chats: &[ChatThread],
    active_chat: u64,
    all_runs: bool,
    cx: &mut Context<GlassPreview>,
) -> Div {
    let shown = if all_runs {
        chats.len()
    } else {
        6.min(chats.len())
    };
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .pb(px(2.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Recent runs"),
                )
                .child(div().flex_1())
                .child(soft_chip(format!("{} runs", chats.len()))),
        )
        .children(chats.iter().take(shown).enumerate().map(|(i, c)| {
            history_row(
                i,
                c.title.clone(),
                c.meta.clone(),
                Some(c.id),
                active_chat,
                cx,
            )
        }))
        .child(
            div()
                .flex()
                .items_center()
                .pt(px(4.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(ink_muted())
                        .child(format!("{shown} of {} runs", chats.len())),
                )
                .child(div().flex_1())
                .child(
                    link_button(
                        "glass-open-history",
                        if all_runs {
                            "Show recent"
                        } else {
                            "View more runs"
                        },
                    )
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.all_runs = !this.all_runs;
                        cx.notify();
                    })),
                ),
        )
}

fn run_stats_card(
    nodes: usize,
    cost_micros: u64,
    latency_ms: u64,
    tok_per_sec: Option<f32>,
    backend: Option<String>,
) -> Div {
    let local_turn = backend.is_some();
    let spend = if local_turn && cost_micros == 0 {
        "$0.00".to_string()
    } else {
        format!("${:.4}", cost_micros as f64 / 1_000_000.0)
    };
    div().flex_shrink_0().child(
        panel_card()
            .p(px(12.0))
            .pr(px(DRAWER_CARD_RIGHT))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink())
                            .child("Session"),
                    )
                    .child(div().flex_1())
                    .child(soft_chip(format!("{nodes} nodes"))),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(stat_tile(format!("{nodes}"), "DAG nodes"))
                    .child(stat_tile(spend, "Spend"))
                    .child(stat_tile(format!("{latency_ms}ms"), "Latency")),
            )
            .when(local_turn, |card| {
                card.child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(stat_tile(
                            format!("{:.1}", tok_per_sec.unwrap_or(0.0)),
                            "tok/s",
                        ))
                        .child(stat_tile(
                            backend.unwrap_or_else(|| "cpu".to_string()),
                            "Backend",
                        )),
                )
            }),
    )
}

fn stat_tile(value: String, label: &'static str) -> Div {
    div()
        .flex_1()
        .p(px(8.0))
        .rounded(px(10.0))
        .bg(well())
        .border_1()
        .border_color(panel_border_soft())
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink())
                .child(value),
        )
        .child(
            div()
                .text_size(px(10.0))
                .text_color(ink_muted())
                .child(label),
        )
}

fn history_row(
    id: usize,
    title: String,
    meta: String,
    chat: Option<u64>,
    active_chat: u64,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let active = chat == Some(active_chat);
    let clickable = chat.is_some();
    div()
        .id(ElementId::named_usize("glass-hist", id))
        .flex()
        .items_center()
        .gap(px(9.0))
        .h(px(40.0))
        .px(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if active {
            brand_line()
        } else {
            rgba(0x00000000)
        })
        .when(active, |this| this.bg(brand_tint()))
        .when(clickable, |this| this.cursor_pointer())
        .when(clickable && !active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .when_some(chat, |this, chat| {
            this.on_click(cx.listener(move |this, _event, window, cx| {
                this.select_chat(chat, window, cx);
            }))
        })
        .child(
            div()
                .size(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .bg(if active { brand_tint() } else { well() })
                .child(icon(
                    if active { "history" } else { "check" },
                    12.0,
                    if active { brand() } else { success() },
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink())
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(meta),
                ),
        )
        .when(clickable, |this| {
            this.child(icon("chevron-right", 12.0, ink_muted()))
        })
}

// ---------------------------------------------------------------- live chat

fn live_chat_panel() -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(R_LG))
        .bg(panel_fill())
        .border_1()
        .border_color(rgba(0xFDCC0226))
        .shadow(panel_shadow())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .child(live_dot())
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("While it works"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child("0:42"),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(icon("refresh-cw", 11.0, brand()))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(ink_soft())
                        .child("Editing chrome.rs · 2 of 6 files"),
                ),
        )
        .child(
            div()
                .h(px(2.0))
                .w_full()
                .rounded_full()
                .bg(tint(0x12))
                .child(div().h(px(2.0)).w(px(112.0)).rounded_full().bg(brand())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div().w_full().flex().justify_end().child(
                        div()
                            .max_w(px(256.0))
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(bubble())
                            .border_1()
                            .border_color(panel_border())
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(ink())
                            .child("Keep this panel with the bar."),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(6.0))
                        .child(
                            div()
                                .size(px(18.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(brand_tint())
                                .child(icon("sparkles", 9.0, brand())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(ink_soft())
                                .child(
                                    "On it - hover the nav to switch panels; this chat rides \
                                     in Session. Use Pin to keep the panel open.",
                                ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(icon("message-circle", 11.0, ink_muted()))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child("Live chat rides along - open Session to follow the run."),
                ),
        )
}

fn live_dot() -> AnyElement {
    let dot = div().size(px(6.0)).rounded_full().bg(brand());
    let pulsing = if calm() {
        dot.into_any_element()
    } else {
        dot.with_animation(
            "glass-live-pulse",
            Animation::new(Duration::from_millis(1800))
                .repeat()
                .with_easing(pulsating_between(0.35, 1.0)),
            |el, t| el.opacity(t),
        )
        .into_any_element()
    };
    div()
        .size(px(16.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(brand_tint())
        .child(pulsing)
        .into_any_element()
}

// ------------------------------------------------------------------ overlay

#[allow(clippy::too_many_arguments)]
fn status_bar(
    mode: ExecutionMode,
    pinned: bool,
    files: usize,
    workspace: Option<&str>,
    branch: Option<&str>,
    repo_loading: bool,
    tok_per_sec: Option<f32>,
    backend: Option<String>,
    cx: &mut Context<GlassPreview>,
) -> Div {
    div()
        .h(px(STATUS))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(16.0))
        .bg(status_fill())
        .border_t_1()
        .border_color(panel_border_soft())
        .text_size(px(11.0))
        .text_color(ink_muted())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .h(px(18.0))
                .px(px(7.0))
                .rounded(px(6.0))
                .bg(tint(0x0C))
                .border_1()
                .border_color(panel_border_soft())
                .child(div().size(px(5.0)).rounded_full().bg(brand()))
                .child(div().text_color(ink_soft()).child(mode.label())),
        )
        .child(separator())
        .child(status_chip(
            "status-local",
            "monitor",
            "Local",
            "Running on this machine",
        ))
        .when_some(backend, |bar, backend| {
            bar.child(separator()).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(icon("monitor", 11.0, success()))
                    .child(div().text_color(ink_soft()).child(format!(
                        "{:.1} tok/s · {backend} · $0.00",
                        tok_per_sec.unwrap_or(0.0)
                    ))),
            )
        })
        .when_some(workspace, |bar, workspace| {
            bar.child(workspace_chip(workspace))
        })
        .child(branch_chip(branch, repo_loading, cx))
        .child(separator())
        .child(div().size(px(5.0)).rounded_full().bg(if files > 0 {
            success()
        } else {
            ink_muted()
        }))
        .child(
            div()
                .text_color(if files > 0 { ink_soft() } else { ink_muted() })
                .child(if files > 0 {
                    "Everything builds"
                } else {
                    "No checks yet"
                }),
        )
        .child(separator())
        .child(
            div()
                .id("status-warnings")
                .flex()
                .items_center()
                .gap(px(5.0))
                .h(px(20.0))
                .px(px(7.0))
                .rounded(px(6.0))
                .when(files > 0, |this| {
                    this.bg(tint(0x0A))
                        .border_1()
                        .border_color(panel_border_soft())
                        .cursor_pointer()
                        .tooltip(hint("Explain warnings"))
                        .hover(|style| style.bg(hover_wash()))
                        .active(|style| style.bg(press_wash()))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.explain_warnings(cx);
                        }))
                })
                .child(icon(
                    "triangle-alert",
                    11.0,
                    if files > 0 { warning() } else { ink_muted() },
                ))
                .child(
                    div()
                        .text_color(if files > 0 { ink_soft() } else { ink_muted() })
                        .child(if files > 0 {
                            "3 minor warnings"
                        } else {
                            "No warnings"
                        }),
                ),
        )
        .child(div().flex_1())
        .child(div().child(if files > 0 {
            format!("{files} files changed")
        } else {
            "No files yet".to_string()
        }))
        .child(separator())
        .child(icon(
            if pinned { "pin" } else { "panel-right" },
            11.0,
            ink_muted(),
        ))
        .child(div().child(if pinned {
            "Panel pinned"
        } else {
            "Panel auto-hides"
        }))
}

fn workspace_chip(name: &str) -> Stateful<Div> {
    div()
        .id("status-workspace")
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(20.0))
        .px(px(7.0))
        .rounded(px(6.0))
        .bg(tint(0x0A))
        .border_1()
        .border_color(panel_border_soft())
        .tooltip(hint("Workspace folder"))
        .child(icon("folder", 11.0, ink_muted()))
        .child(div().text_color(ink_soft()).child(ellipsize(name, 18)))
}

fn branch_chip(
    branch: Option<&str>,
    loading: bool,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    let label = branch.unwrap_or(if loading { "..." } else { "No repo" });
    div()
        .id("status-branch")
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(20.0))
        .px(px(7.0))
        .rounded(px(6.0))
        .bg(tint(0x0A))
        .border_1()
        .border_color(panel_border_soft())
        .cursor_pointer()
        .tooltip(hint("Repository - open the GitHub panel"))
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.reveal_section(DrawerSection::GitHub, false, cx);
            cx.notify();
        }))
        .child(icon("git-branch", 11.0, ink_muted()))
        .child(div().text_color(ink_soft()).child(ellipsize(label, 18)))
}

fn status_chip(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    tip: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(20.0))
        .px(px(7.0))
        .rounded(px(6.0))
        .bg(tint(0x0A))
        .border_1()
        .border_color(panel_border_soft())
        .tooltip(hint(tip))
        .child(icon(name, 11.0, ink_muted()))
        .child(div().text_color(ink_soft()).child(label))
}

#[derive(Clone)]
struct EdgeState {
    open: bool,
    epoch: usize,
    pinned: bool,
    section: DrawerSection,
    section_epoch: usize,
    day: bool,
    show_tokens: bool,
    show_warnings: bool,
    context_hovered: bool,
    context_epoch: usize,
    context_used: f32,
    compacted: bool,
    editor_file: EditorFile,
    /// The workspace file open in the editor, when one is: the Editor
    /// section renders it instead of the fixture files.
    editor_workspace: Option<WorkspaceFileView>,
    /// The active workspace's indexed files, for the editor tab strip;
    /// empty in quick tasks.
    workspace_tabs: Vec<PathBuf>,
    selected_change: &'static str,
    all_runs: bool,
    active_chat: u64,
    changes: &'static [ChangeFile],
    applied: bool,
    live: bool,
    nodes: usize,
    cost_micros: u64,
    latency_ms: u64,
    tok_per_sec: Option<f32>,
    backend: Option<String>,
    chats: Vec<ChatThread>,
}

fn edge_overlay(
    state: EdgeState,
    repo: &RepoSnapshot,
    focus: &FocusHandle,
    scroll: &ScrollHandle,
    cx: &mut Context<GlassPreview>,
) -> impl IntoElement {
    let EdgeState { open, epoch, .. } = state;
    div()
        .id("glass-edge-zone")
        // The zone itself sits flush with the window's right edge so the nav
        // blade can touch the frame; the drawer keeps its own EDGE_INSET
        // inside the zone (see edge_drawer), preserving its floating offset.
        .absolute()
        .top_0()
        .bottom(px(8.0))
        .right(px(0.0))
        .child(edge_drawer(state.clone(), repo, focus, scroll, cx))
        .child(nav_column(state, focus, cx))
        .with_animation(
            ("glass-edge", epoch),
            Animation::new(motion(320)).with_easing(ease_out_quint()),
            move |el, t| {
                let k = edge_reveal(open, epoch, t);
                el.w(px(NAV_INSET + NAV_W + (DRAWER_W - NAV_INSET - NAV_W) * k))
            },
        )
}

fn edge_reveal(open: bool, epoch: usize, t: f32) -> f32 {
    if epoch == 0 {
        0.0
    } else if open {
        t
    } else {
        1.0 - t
    }
}

fn edge_drawer(
    state: EdgeState,
    repo: &RepoSnapshot,
    focus: &FocusHandle,
    scroll: &ScrollHandle,
    cx: &mut Context<GlassPreview>,
) -> impl IntoElement {
    let EdgeState {
        open,
        epoch,
        pinned,
        section,
        section_epoch,
        ..
    } = state;
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(EDGE_INSET))
        .overflow_hidden()
        .rounded(px(R_LG))
        .bg(drawer_fill())
        .border_1()
        .border_color(if pinned { brand_line() } else { tint(0x2E) })
        .shadow(glass_shadow())
        .child(
            // Content keeps its width while the panel's left edge sweeps out,
            // so labels never reflow mid-animation. It runs full-bleed under
            // the nav - the nav is the top layer, not a reserved gutter.
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(DRAWER_W))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .p(px(12.0))
                .child(drawer_header(
                    section,
                    state.changes,
                    repo,
                    pinned,
                    focus,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .overflow_hidden()
                        .child(
                            // One scroll view per section, so switching tabs
                            // starts at the top instead of inheriting an offset.
                            div()
                                .id(section.body_id())
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(scroll)
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .pt(px(12.0))
                                        .flex_grow()
                                        .flex_shrink_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(10.0))
                                        .child(section_body(state.clone(), repo, cx))
                                        .with_animation(
                                            ("glass-section", section_epoch),
                                            Animation::new(motion(170))
                                                .with_easing(ease_out_quint()),
                                            move |el, t| {
                                                el.opacity(if section_epoch == 0 {
                                                    1.0
                                                } else {
                                                    0.35 + 0.65 * t
                                                })
                                            },
                                        ),
                                ),
                        )
                        // The inset scrolls away, so this fade only lands on
                        // cards once the list is scrolled upward.
                        .child(div().absolute().top_0().left_0().right_0().h(px(12.0)).bg(
                            linear_gradient(
                                180.0,
                                linear_color_stop(drawer_top_fade(0xEB), 0.0),
                                linear_color_stop(drawer_top_fade(0x00), 1.0),
                            ),
                        ))
                        // Cards fade out here instead of ending on a hard cut
                        // when the session list is taller than the drawer.
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(px(22.0))
                                .bg(linear_gradient(
                                    180.0,
                                    linear_color_stop(drawer_bottom_fade(0x00), 0.0),
                                    linear_color_stop(drawer_bottom_fade(0xF5), 1.0),
                                )),
                        ),
                )
                .when(section == DrawerSection::Session && state.live, |this| {
                    this.child(live_chat_panel())
                }),
        )
        .with_animation(
            ("glass-drawer", epoch),
            Animation::new(motion(320)).with_easing(ease_out_quint()),
            move |el, t| {
                let k = edge_reveal(open, epoch, t);
                el.w(px(DRAWER_W * k)).opacity(k)
            },
        )
}

fn section_body(state: EdgeState, repo: &RepoSnapshot, cx: &mut Context<GlassPreview>) -> Div {
    let file = state
        .changes
        .iter()
        .find(|file| file.name == state.selected_change)
        .or_else(|| state.changes.first());
    let body = match state.section {
        DrawerSection::Session => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(changed_files_card(
                state.changes,
                state.selected_change,
                true,
                state.applied,
                cx,
            ))
            .child(checks_card(
                !state.changes.is_empty(),
                state.show_warnings,
                cx,
            )),
        DrawerSection::Changes => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .when_some(file, |this, file| {
                this.child(diff_preview(file.name, file.dir, file.added, file.removed))
            })
            .when(file.is_none(), |this| this.child(no_changes_card()))
            // The file list closes the panel; its footer sits on the card's
            // bottom edge when the window leaves spare height.
            .when(!state.changes.is_empty(), |this| {
                this.child(
                    changed_files_card(
                        state.changes,
                        state.selected_change,
                        false,
                        state.applied,
                        cx,
                    )
                    .flex_grow(),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(apply_button(state.applied, cx))
                    .child(review_button(cx))
                    .child(undo_button(cx)),
            ),
        DrawerSection::Editor => match &state.editor_workspace {
            // A workspace file is open: the drawer shows the real file
            // from disk, not the fixture editor.
            Some(view) => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(workspace_editor_card(view, &state.workspace_tabs, cx))
                .child(workspace_outline_card(view).flex_grow()),
            None => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(editor_card(state.editor_file, cx))
                .child(outline_card(state.editor_file).flex_grow()),
        },
        DrawerSection::History => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(history_card(
                &state.chats,
                state.active_chat,
                state.all_runs,
                cx,
            ))
            .child(
                run_stats_card(
                    state.nodes,
                    state.cost_micros,
                    state.latency_ms,
                    state.tok_per_sec,
                    state.backend.clone(),
                )
                .flex_grow(),
            ),
        DrawerSection::GitHub => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(github_card(repo, cx))
            .child(github_commit_card(repo).flex_grow()),
        DrawerSection::Settings => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(settings_card(state, cx))
            .child(settings_about_card().flex_grow()),
    };
    // The scroll content fills the viewport when it is short, so the section
    // can absorb spare height instead of ending in a band of empty drawer.
    body.flex_grow().flex_shrink_0()
}

fn github_card(repo: &RepoSnapshot, cx: &mut Context<GlassPreview>) -> Div {
    let card = panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(github_header(repo, cx));
    if repo.root.is_none() {
        return card.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .py(px(14.0))
                .child(icon("github", 20.0, ink_muted()))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink_soft())
                        .child(if repo.loading {
                            "Looking for a repository"
                        } else {
                            "No git repository found"
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(ink_muted())
                        .child(if repo.loading {
                            "Reading the local checkout..."
                        } else {
                            "Launch from a checkout or set VIBE_WORKSPACE."
                        }),
                ),
        );
    }
    let branch = repo.branch.clone().unwrap_or_else(|| "unknown".to_string());
    let sync = match (&repo.upstream, repo.ahead, repo.behind) {
        (None, _, _) => "No upstream".to_string(),
        (Some(_), 0, 0) => "In sync".to_string(),
        (Some(_), ahead, 0) => format!("{ahead} ahead"),
        (Some(_), 0, behind) => format!("{behind} behind"),
        (Some(_), ahead, behind) => format!("{ahead} ahead, {behind} behind"),
    };
    let tree = match repo.dirty {
        Some(0) => "Clean".to_string(),
        Some(1) => "1 uncommitted file".to_string(),
        Some(count) => format!("{count} uncommitted files"),
        None => "Status unavailable".to_string(),
    };
    let name = repo
        .slug
        .clone()
        .or_else(|| {
            repo.root
                .as_ref()
                .and_then(|root| root.file_name())
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "Local checkout".to_string());
    let remote = repo
        .origin
        .as_deref()
        .map(|origin| {
            // The repository row already spells out owner/name.
            if repo.github() {
                "github.com".to_string()
            } else {
                display_origin(origin)
            }
        })
        .unwrap_or_else(|| "No origin".to_string());
    card.child(repo_row("Repository", name))
        .child(repo_row("Branch", branch))
        .child(repo_row("Sync", sync))
        .child(repo_row("Working tree", tree))
        .child(repo_row("Remote", remote))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .pt(px(4.0))
                .child(repo_push_button(repo, cx))
                .when(repo.github(), |this| this.child(repo_open_button(repo))),
        )
        .when_some(repo.note.as_deref(), |this, note| {
            this.child(
                div()
                    .pt(px(8.0))
                    .text_size(px(10.5))
                    .text_color(if repo.note_error {
                        warning()
                    } else {
                        success()
                    })
                    .child(ellipsize(note, 120)),
            )
        })
}

fn github_header(repo: &RepoSnapshot, cx: &mut Context<GlassPreview>) -> Div {
    let status = if repo.loading {
        "Reading git..."
    } else if repo.root.is_none() {
        "No repository linked"
    } else if repo.github() {
        "origin on GitHub"
    } else if repo.origin.is_some() {
        "origin remote"
    } else {
        "No origin remote"
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pb(px(2.0))
        .child(
            div()
                .size(px(26.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(tint(0x0C))
                .child(icon("github", 14.0, ink_soft())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Repository"),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(status),
                ),
        )
        .child(repo_refresh_button(repo.loading, cx))
}

fn repo_refresh_button(loading: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-github-refresh")
        .size(px(24.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .cursor_pointer()
        .tooltip(hint(if loading {
            "Reading git..."
        } else {
            "Refresh repository"
        }))
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.refresh_repo(cx);
        }))
        .child(icon(
            "refresh-cw",
            13.0,
            if loading { brand_text() } else { ink_muted() },
        ))
}

fn repo_row(label: &'static str, value: String) -> Stateful<Div> {
    let shown = ellipsize(&value, 30);
    let truncated = shown != value;
    div()
        .id(label)
        .flex()
        .items_center()
        .h(px(24.0))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(11.5))
                .text_color(ink_muted())
                .child(label),
        )
        .child(div().flex_1())
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ink_soft())
                .child(shown),
        )
        .when(truncated, |this| this.tooltip(hint(value)))
}

fn repo_push_button(repo: &RepoSnapshot, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    let ready = repo.origin.is_some() && !repo.pushing;
    let label = if repo.pushing {
        "Pushing..."
    } else if repo.github() {
        "Push to GitHub"
    } else {
        "Push to origin"
    };
    let tip = if repo.pushing {
        "A push is already running"
    } else if repo.origin.is_none() {
        "Add an origin remote before pushing"
    } else {
        "Run git push from the repository root"
    };
    div()
        .id("glass-github-push")
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(30.0))
        .px(px(12.0))
        .rounded_full()
        .bg(if ready { brand() } else { tint(0x10) })
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if ready { brand_ink() } else { ink_muted() })
        .tooltip(hint(tip))
        .when(ready, |this| {
            this.cursor_pointer()
                .shadow(brand_glow())
                .hover(|style| style.bg(brand_hover()))
                .active(|style| style.bg(brand_press()))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.push_repo(cx);
                }))
        })
        .child(icon(
            "upload",
            12.0,
            if ready { brand_ink() } else { ink_muted() },
        ))
        .child(label)
}

fn repo_open_button(repo: &RepoSnapshot) -> Stateful<Div> {
    let url = repo.web_url.clone().unwrap_or_default();
    div()
        .id("glass-github-open")
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .h(px(30.0))
        .px(px(10.0))
        .flex_shrink_0()
        .rounded_full()
        .bg(tint(0x0A))
        .border_1()
        .border_color(panel_border_soft())
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink_soft())
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(move |_event, _window, _cx| open_external(&url))
        .child(icon("external-link", 12.0, ink_soft()))
        .child("Open on GitHub")
}

fn github_commit_card(repo: &RepoSnapshot) -> Div {
    let card = panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .pb(px(2.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child("Latest commit"),
                )
                .child(div().flex_1())
                .when_some(repo.when.clone(), |this, when| {
                    this.child(
                        div()
                            .text_size(px(10.5))
                            .text_color(ink_muted())
                            .child(when),
                    )
                }),
        );
    if repo.root.is_none() {
        return card
            .child(about_row("Workspace", "VIBE_WORKSPACE if set"))
            .child(about_row("Fallback", "launch and app folders"))
            .child(about_row("Needs", "Git on PATH"));
    }
    let Some(subject) = repo.subject.clone() else {
        return card.child(
            div()
                .py(px(6.0))
                .text_size(px(11.5))
                .text_color(ink_muted())
                .child("This repository has no commits yet."),
        );
    };
    card.child(
        div()
            .text_size(px(11.5))
            .text_color(ink_soft())
            .child(subject),
    )
    .child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .pt(px(2.0))
            .when_some(repo.commit.clone(), |this, hash| {
                this.child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(10.0))
                        .text_color(ink_muted())
                        .child(hash),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(ink_muted())
                    .child("HEAD"),
            ),
    )
}

fn display_origin(origin: &str) -> String {
    let Some(sep) = origin.find("://") else {
        return origin.to_string();
    };
    let rest = &origin[sep + 3..];
    let host_end = rest.find('/').unwrap_or(rest.len());
    let Some(at) = rest[..host_end].rfind('@') else {
        return origin.to_string();
    };
    format!("{}{}", &origin[..sep + 3], &rest[at + 1..])
}

fn settings_card(state: EdgeState, cx: &mut Context<GlassPreview>) -> Div {
    let checks_ready = !state.changes.is_empty();
    let checks_detail = if checks_ready {
        "Three minor warnings in this chat"
    } else {
        "No checks run in this chat"
    };
    let checks_action: AnyElement = if checks_ready {
        link_button("settings-warnings", "Explain")
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.explain_warnings(cx);
            }))
            .into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .h(px(24.0))
            .px(px(6.0))
            .text_size(px(11.0))
            .text_color(ink_muted())
            .child("Run a task first")
            .into_any_element()
    };
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div().flex().items_center().pb(px(4.0)).child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink())
                    .child("Preferences"),
            ),
        )
        .child(setting_row(
            "sun",
            "Day theme",
            "Light surface for bright rooms",
            setting_switch(
                "settings-theme",
                state.day,
                |this, cx| {
                    this.toggle_theme(cx);
                },
                cx,
            ),
        ))
        .child(setting_row(
            "gauge",
            "Token counts",
            "Show context usage beside the composer",
            setting_switch(
                "settings-tokens",
                state.show_tokens,
                |this, _cx| {
                    this.toggle_tokens();
                },
                cx,
            ),
        ))
        .child(setting_row(
            "pin",
            "Keep panel open",
            "The panel stays put when the pointer leaves",
            setting_switch(
                "settings-pin",
                state.pinned,
                |this, cx| {
                    this.set_pinned(!this.nav_pinned, cx);
                },
                cx,
            ),
        ))
        .child(setting_row(
            "triangle-alert",
            "Checks",
            checks_detail,
            checks_action,
        ))
}

fn setting_row(
    icon_name: &'static str,
    label: &'static str,
    detail: &'static str,
    trailing: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(42.0))
        .px(px(2.0))
        .child(
            div()
                .size(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(tint(0x0C))
                .child(icon(icon_name, 14.0, ink_soft())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(ink_soft())
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(ink_muted())
                        .child(detail),
                ),
        )
        .child(trailing)
}

fn setting_switch(
    id: &'static str,
    on: bool,
    action: impl Fn(&mut GlassPreview, &mut Context<GlassPreview>) + 'static,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(34.0))
        .h(px(20.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .when(on, |this| this.justify_end())
        .when(!on, |this| this.justify_start())
        .p(px(2.0))
        .rounded_full()
        .bg(if on { brand() } else { tint(0x1C) })
        .border_1()
        .border_color(if on { brand_line() } else { panel_border() })
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.8))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            action(this, cx);
            cx.notify();
        }))
        .child(
            div()
                .size(px(16.0))
                .rounded_full()
                .bg(if on { rgb(0x111113) } else { ink_muted() }),
        )
}

fn settings_about_card() -> Div {
    panel_card()
        .flex_shrink_0()
        .p(px(12.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .pb(px(4.0))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink())
                .child("About"),
        )
        .child(about_row("Vibe Assembly", env!("CARGO_PKG_VERSION")))
        .child(about_row("License", "Apache-2.0"))
        .child(about_row("Renderer", "Native GPUI"))
}

fn about_row(label: &'static str, value: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(26.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(ink_soft())
                .child(label),
        )
        .child(div().flex_1())
        .child(
            div()
                .font_family(theme::code_font())
                .text_size(px(11.0))
                .text_color(ink_muted())
                .child(value),
        )
}

fn no_changes_card() -> Div {
    panel_card()
        .flex_shrink_0()
        .p(px(16.0))
        .pr(px(DRAWER_CARD_RIGHT))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .child(icon("files", 18.0, ink_muted()))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink_soft())
                .child("Nothing to diff yet"),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(ink_muted())
                .child("This chat has not produced any changes."),
        )
}

fn context_usage(files: usize) -> f32 {
    match files {
        0 => 0.0,
        // The workbench run is the one the intro cards describe.
        6 => 0.62,
        count => (0.06 + count as f32 * 0.065).min(0.9),
    }
}

fn nav_column(state: EdgeState, focus: &FocusHandle, cx: &mut Context<GlassPreview>) -> Div {
    let EdgeState { section, .. } = state;
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(NAV_INSET))
        .w(px(NAV_W))
        .flex()
        .flex_col()
        .items_end()
        .justify_center()
        .child(
            // The blade silhouette is painted first so the icons and the
            // context arc land on top of it.
            div()
                .relative()
                .w(px(BLADE_W))
                .h(px(NAV_STACK_H))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(px(BLADE_W))
                        .h(px(BLADE_H))
                        .child(nav_blade_paint()),
                )
                .child(nav_capsule(section, focus, cx))
                .child(context_arc(state, cx)),
        )
}

/// Builds the blade outline in the local box of the canvas it is painted on.
fn blade_path(builder: &mut PathBuilder, origin: Point<Pixels>) {
    let p = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
    builder.move_to(p(BLADE_W, 0.0));
    // The scooped top: one cubic that rises off the right edge, flattens
    // through the middle and lands back on the straight left edge.
    builder.cubic_bezier_to(
        p(0.0, BLADE_LEFT_TOP),
        p(BLADE_W, BLADE_SCOOP_C1_Y),
        p(0.0, BLADE_SCOOP_C2_Y),
    );
    builder.line_to(p(0.0, BLADE_LEFT_BOTTOM));
    // Rounded bottom-left corner.
    builder.arc_to(
        point(px(BLADE_CORNER_R), px(BLADE_CORNER_R)),
        px(0.0),
        false,
        false,
        p(BLADE_CORNER_R, BLADE_LEFT_BOTTOM + BLADE_CORNER_R),
    );
    // Taper down to the point at the lower right.
    builder.arc_to(
        point(px(BLADE_TAPER_R), px(BLADE_TAPER_R)),
        px(0.0),
        false,
        true,
        p(BLADE_TIP_X, BLADE_TIP_Y),
    );
    builder.close();
}

fn nav_blade_paint() -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        |bounds, _prepaint, window, _cx| {
            let origin = bounds.origin;
            let mut fill = PathBuilder::fill();
            blade_path(&mut fill, origin);
            if let Ok(path) = fill.build() {
                window.paint_path(path, nav_fill());
            }
        },
    )
}

/// Hover expansion of the context ring, with the same contract as
/// `edge_reveal`: no animation has run yet at epoch 0, `t` runs the morph
/// forward while hovered and backward once the pointer leaves.
fn context_expand(hovered: bool, epoch: usize, t: f32) -> f32 {
    let value = if epoch == 0 {
        0.0
    } else if hovered {
        t
    } else {
        1.0 - t
    };
    value.clamp(0.0, 1.0)
}

/// The arc's span grows from the collapsed curl to a full circle on hover.
fn context_span_degrees(expand: f32) -> f32 {
    CONTEXT_ARC_SPAN + (360.0 - CONTEXT_ARC_SPAN) * expand.clamp(0.0, 1.0)
}

/// The arc's start rotates to the top of the circle as it expands.
fn context_start_degrees(expand: f32) -> f32 {
    CONTEXT_ARC_START + (CONTEXT_RING_START - CONTEXT_ARC_START) * expand.clamp(0.0, 1.0)
}

fn context_radius(expand: f32) -> f32 {
    CONTEXT_ARC_R + (CONTEXT_RING_R - CONTEXT_ARC_R) * expand.clamp(0.0, 1.0)
}

/// The filled share is span-relative at every point of the morph: half full
/// collapsed (63.4 degrees of 126.8) is half full expanded (180 of 360).
fn context_filled_degrees(used: f32, expand: f32) -> f32 {
    context_span_degrees(expand) * used.clamp(0.0, 1.0)
}

fn context_percent(used: f32) -> i32 {
    (used.clamp(0.0, 1.0) * 100.0).round() as i32
}

fn context_arc(state: EdgeState, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    let used = state.context_used;
    let hovered = state.context_hovered;
    let epoch = state.context_epoch;
    let percent = context_percent(used);
    let tokens = (used * 120.0).round() as u32;
    let tooltip = if used == 0.0 {
        "Context window - nothing used yet - click to compact".to_string()
    } else if state.compacted {
        format!("Context compacted - {percent}% ({tokens}k/120k) - click to compact again")
    } else {
        format!("Context window - {percent}% ({tokens}k/120k) - click to compact")
    };
    div()
        .id("glass-context")
        // The hit box is sized for the expanded ring and centred on the blade
        // tip curl, so the centre never moves while the ring morphs.
        .absolute()
        .left(px(CONTEXT_ARC_CX - CONTEXT_RING_R))
        .top(px(CONTEXT_ARC_CY - CONTEXT_RING_R))
        .size(px(CONTEXT_RING_R * 2.0))
        .cursor_pointer()
        .tooltip(hint(tooltip))
        .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
            if this.context_hovered != *hovered {
                this.context_hovered = *hovered;
                this.context_epoch = this.context_epoch.wrapping_add(1);
                cx.notify();
            }
        }))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.compact_context(cx);
        }))
        .child(
            div()
                .absolute()
                .left(px(CONTEXT_RING_R - CONTEXT_ARC_R))
                .top(px(CONTEXT_RING_R - CONTEXT_ARC_R))
                .w(px(CONTEXT_ARC_R * 2.0))
                .h(px(CONTEXT_ARC_R * 2.0))
                .child(context_arc_paint(used))
                .with_animation(
                    ("glass-context-ring", epoch),
                    Animation::new(motion(420)).with_easing(ease_out_quint()),
                    move |el, t| {
                        let expand = context_expand(hovered, epoch, t);
                        let r = context_radius(expand);
                        el.left(px(CONTEXT_RING_R - r))
                            .top(px(CONTEXT_RING_R - r))
                            .w(px(r * 2.0))
                            .h(px(r * 2.0))
                    },
                ),
        )
        .child(
            // The percentage fades in over the last part of the expansion
            // (and out first on collapse). It carries no handlers, so clicks
            // still land on the parent and compact the context.
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(0xFFFFFFF2))
                .child(format!("{percent}%"))
                .with_animation(
                    ("glass-context-label", epoch),
                    Animation::new(motion(420)).with_easing(ease_out_quint()),
                    move |el, t| {
                        let e = context_expand(hovered, epoch, t);
                        el.opacity(((e - 0.55) / 0.45).clamp(0.0, 1.0))
                    },
                ),
        )
}

fn context_arc_paint(used: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _prepaint, window, _cx| {
            // The animated wrapper's width is the morph's ground truth:
            // CONTEXT_ARC_R * 2 collapsed, CONTEXT_RING_R * 2 expanded.
            let diameter = f32::from(bounds.size.width);
            let expand = ((diameter - CONTEXT_ARC_R * 2.0)
                / (CONTEXT_RING_R * 2.0 - CONTEXT_ARC_R * 2.0))
                .clamp(0.0, 1.0);
            let centre = point(
                bounds.origin.x + px(diameter / 2.0),
                bounds.origin.y + px(diameter / 2.0),
            );
            let radius = (diameter / 2.0 - CONTEXT_RING_STROKE / 2.0).max(0.0);
            let radius_px = px(radius);
            let arc_point = |angle: f32| {
                point(
                    centre.x + radius_px * angle.cos(),
                    centre.y + radius_px * angle.sin(),
                )
            };
            // A single arc_to with large-arc off draws the short way, so
            // spans over 180 degrees are split into semicircle segments.
            let stroke_arc = |builder: &mut PathBuilder, start_deg: f32, span_deg: f32| {
                let mut cursor = start_deg;
                let mut remaining = span_deg;
                let mut first = true;
                while remaining > 0.0 {
                    let step = remaining.min(180.0);
                    if first {
                        builder.move_to(arc_point(cursor.to_radians()));
                        first = false;
                    }
                    builder.arc_to(
                        point(radius_px, radius_px),
                        px(0.0),
                        false,
                        true,
                        arc_point((cursor + step).to_radians()),
                    );
                    cursor += step;
                    remaining -= step;
                }
            };
            // The expanded ring sits on a black disc in both themes (like the
            // blade itself), so the white track and label read on paper and
            // on the night canvas alike.
            if expand > 0.01 {
                let disc_r = px(diameter / 2.0);
                let mut disc = PathBuilder::fill();
                disc.move_to(point(centre.x + disc_r, centre.y));
                disc.arc_to(
                    point(disc_r, disc_r),
                    px(0.0),
                    false,
                    true,
                    point(centre.x - disc_r, centre.y),
                );
                disc.arc_to(
                    point(disc_r, disc_r),
                    px(0.0),
                    false,
                    true,
                    point(centre.x + disc_r, centre.y),
                );
                disc.close();
                if let Ok(path) = disc.build() {
                    window.paint_path(
                        path,
                        Rgba {
                            r: 0.05,
                            g: 0.05,
                            b: 0.06,
                            a: 0.94 * expand,
                        },
                    );
                }
            }
            let start = context_start_degrees(expand);
            // The track is the part of the ring that is still free. It is a
            // white-alpha stroke in both themes: collapsed it lies on the
            // black blade, expanded on the black disc.
            let mut track = PathBuilder::stroke(px(CONTEXT_RING_STROKE));
            stroke_arc(&mut track, start, context_span_degrees(expand));
            if let Ok(path) = track.build() {
                window.paint_path(path, rgba(0xFFFFFF59));
            }
            let filled_span = context_filled_degrees(used, expand);
            if filled_span > 0.0 {
                let mut filled = PathBuilder::stroke(px(CONTEXT_RING_STROKE));
                stroke_arc(&mut filled, start, filled_span);
                if let Ok(path) = filled.build() {
                    window.paint_path(path, brand());
                }
            }
        },
    )
    .size_full()
}

fn nav_capsule(
    section: DrawerSection,
    focus: &FocusHandle,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    div()
        .id("glass-nav")
        // The blade floats over the drawer; clicks on an icon must not also
        // hit rows underneath, while the wheel still scrolls the panel. The
        // full-height column stays transparent so header controls showing
        // through its margins remain clickable.
        .block_mouse_except_scroll()
        .absolute()
        .top_0()
        .left_0()
        .w(px(BLADE_W))
        .h(px(BLADE_H))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(BLADE_ICON_TOP))
        .cursor_pointer()
        .track_focus(focus)
        .focus(focus_ring_neutral)
        .on_click(cx.listener(|this, _event, window, cx| {
            window.focus(&this.nav_focus);
            let section = this.section;
            this.open_section(section, cx);
            cx.notify();
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.is_held {
                return;
            }
            match event.keystroke.key.as_str() {
                // With the model menu open, Escape belongs to it: the root
                // handler closes the menu, and the drawer stays put.
                "escape" if !this.model_menu => this.close_nav(cx),
                "enter" | "space" => {
                    let section = this.section;
                    this.open_section(section, cx);
                    window.focus(&this.nav_focus);
                }
                "up" | "left" => {
                    let next = this.section.cycle(false);
                    this.open_section(next, cx);
                }
                "down" | "right" => {
                    let next = this.section.cycle(true);
                    this.open_section(next, cx);
                }
                _ => return,
            }
            cx.notify();
        }))
        .child(nav_icon(
            DrawerSection::Session,
            section == DrawerSection::Session,
            cx,
        ))
        .child(nav_icon(
            DrawerSection::Changes,
            section == DrawerSection::Changes,
            cx,
        ))
        .child(nav_icon(
            DrawerSection::Editor,
            section == DrawerSection::Editor,
            cx,
        ))
        .child(nav_icon(
            DrawerSection::History,
            section == DrawerSection::History,
            cx,
        ))
        .child(nav_icon(
            DrawerSection::GitHub,
            section == DrawerSection::GitHub,
            cx,
        ))
        .child(nav_icon(
            DrawerSection::Settings,
            section == DrawerSection::Settings,
            cx,
        ))
}

fn nav_icon(section: DrawerSection, active: bool, cx: &mut Context<GlassPreview>) -> AnyElement {
    let id = match section {
        DrawerSection::Session => "edge-chat",
        DrawerSection::Changes => "edge-files",
        DrawerSection::Editor => "edge-code",
        DrawerSection::History => "edge-history",
        DrawerSection::GitHub => "edge-github",
        DrawerSection::Settings => "edge-settings",
    };
    div()
        .id(id)
        .size(px(NAV_ITEM))
        .flex_shrink_0()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .tooltip(hint(section.tooltip()))
        .when(active, |this| {
            this.child(active_halo())
                .bg(rgba(0xFDCC0226))
                .border_1()
                .border_color(rgba(0xFDCC0266))
        })
        .when(!active, |this| {
            this.hover(|style| style.bg(rgba(0xFFFFFF14)))
        })
        .active(|style| style.bg(rgba(0xFFFFFF1F)))
        .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
            if !*hovered {
                return;
            }
            this.open_section(section, cx);
            cx.notify();
        }))
        .on_click(cx.listener(move |this, _event, window, cx| {
            cx.stop_propagation();
            this.open_section(section, cx);
            window.focus(&this.nav_focus);
            cx.notify();
        }))
        .child(icon(
            section.icon(),
            18.0,
            if active { brand() } else { rgba(0xFFFFFFD9) },
        ))
        .into_any_element()
}

fn active_halo() -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded_full()
        .bg(rgba(0xFDCC022E))
        .opacity(0.5)
}

// ------------------------------------------------------------------- pieces

fn bare_icon(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    action: impl Fn(&mut GlassPreview, &mut Window, &mut Context<GlassPreview>) + 'static,
    cx: &mut Context<GlassPreview>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.0))
        .rounded(px(R_SM))
        .cursor_pointer()
        .tooltip(hint(label))
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .on_click(cx.listener(move |this, _event, window, cx| {
            action(this, window, cx);
            cx.notify();
        }))
        .child(icon(name, 14.0, ink_muted()))
}

fn map_toggle(active: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-map-toggle")
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.0))
        .rounded(px(R_SM))
        .cursor_pointer()
        .tooltip(hint(if active {
            "Back to chat"
        } else {
            "Session network"
        }))
        .when(active, |this| {
            this.bg(brand_tint()).border_1().border_color(brand_line())
        })
        .when(!active, |this| {
            this.hover(|style| style.bg(hover_wash()))
                .active(|style| style.bg(press_wash()))
        })
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.toggle_session_map(cx);
        }))
        .child(icon(
            "network",
            14.0,
            if active { brand() } else { ink_muted() },
        ))
}

/// Glyph for the maximize window control: a plain square to maximize, the
/// overlapping-squares restore glyph while the window is maximized — the
/// native Windows behaviour, where the same button restores down.
fn max_icon(maximized: bool) -> &'static str {
    if maximized {
        "copy"
    } else {
        "square"
    }
}

fn window_control(
    id: &'static str,
    name: &'static str,
    area: WindowControlArea,
    destructive: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .window_control_area(area)
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.0))
        .h(px(28.0))
        .rounded(px(R_SM))
        .cursor_pointer()
        .hover(move |style| {
            if destructive {
                style.bg(danger_tint())
            } else {
                style.bg(hover_wash())
            }
        })
        .child(icon(name, 12.0, ink_muted()))
}

fn keycap(label: &'static str) -> Div {
    div()
        .h(px(20.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(tint(0x12))
        .text_size(px(10.0))
        .text_color(ink_muted())
        .child(label)
}

fn soft_chip(label: impl Into<String>) -> Div {
    div()
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(6.0))
        .bg(tint(0x0E))
        .text_size(px(11.0))
        .text_color(ink_soft())
        .child(label.into())
}

fn link_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(2.0))
        .h(px(24.0))
        .px(px(6.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(brand_text())
                .child(label),
        )
        .child(icon("chevron-right", 11.0, brand_text()))
}

fn separator() -> Div {
    div().w(px(1.0)).h(px(12.0)).flex_shrink_0().bg(tint(0x1F))
}

fn apply_button(applied: bool, cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-apply")
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(14.0))
        .rounded_full()
        .bg(if applied { success_tint() } else { brand() })
        .border_1()
        .border_color(if applied {
            success_line()
        } else {
            rgba(0x00000000)
        })
        .shadow(if applied { soft_shadow() } else { brand_glow() })
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if applied { success() } else { brand_ink() })
        .when(applied, |this| this.tooltip(hint("Changes applied")))
        .when(!applied, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(brand_hover()))
                .active(|style| style.bg(brand_press()))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    if let Some(live) = this.live.as_mut() {
                        live.accept_patch();
                    }
                    if !this.applied_chats.contains(&this.active_chat) {
                        this.applied_chats.push(this.active_chat);
                        cx.notify();
                    }
                }))
        })
        .child(icon(
            "check",
            12.0,
            if applied { success() } else { brand_ink() },
        ))
        .child(if applied { "Applied" } else { "Apply changes" })
}

fn undo_button(cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-undo")
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .h(px(32.0))
        .px(px(12.0))
        .rounded_full()
        .bg(raised())
        .border_1()
        .border_color(panel_border())
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink_soft())
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .tooltip(hint("Undo the applied changes"))
        .on_click(cx.listener(|this, _event, _window, cx| {
            if let Some(live) = this.live.as_mut() {
                let _ = live.revert_to_verified();
            }
            let active = this.active_chat;
            this.applied_chats.retain(|chat| *chat != active);
            cx.notify();
        }))
        .child(icon("undo-2", 12.0, ink_soft()))
        .child("Undo")
}

fn review_button(cx: &mut Context<GlassPreview>) -> Stateful<Div> {
    div()
        .id("glass-review")
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px(px(14.0))
        .rounded_full()
        .bg(raised())
        .border_1()
        .border_color(panel_border())
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink_soft())
        .cursor_pointer()
        .hover(|style| style.bg(hover_wash()))
        .active(|style| style.bg(press_wash()))
        .tooltip(hint("Open the diff in Changes"))
        .on_click(cx.listener(|this, _event, _window, cx| {
            if let Some(live) = this.live.as_mut() {
                let _ = live.run_judge_on_diff();
            }
            this.reveal_section(DrawerSection::Changes, true, cx);
            cx.notify();
        }))
        .child("Review diff")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_prioritizes_combos_and_strips_prefix() {
        let catalog = catalog_from_ids(vec![
            "claude-sonnet-4.6".to_string(),
            "va_auto-combo".to_string(),
            "gpt-5.1-codex".to_string(),
            "va_fast-lane".to_string(),
        ]);
        assert_eq!(catalog.len(), 4);
        assert!(catalog[0].combo && catalog[1].combo);
        assert_eq!(catalog[0].label, "auto-combo");
        assert_eq!(catalog[1].label, "fast-lane");
        assert_eq!(catalog[0].id, "va_auto-combo");
        assert!(!catalog[2].combo);
        assert_eq!(catalog[2].label, "claude-sonnet-4.6");
        assert_eq!(catalog[3].label, "gpt-5.1-codex");
        assert_eq!(model_blurb("gpt-5.1-codex"), "OpenAI coding model");
        assert!(catalog_from_ids(Vec::new()).is_empty());
    }

    #[test]
    fn daily_free_combos_lead_and_duplicate_ids_are_removed() {
        let catalog = catalog_from_ids(vec![
            "qwen3-8b".to_string(),
            "free".to_string(),
            "va_auto-combo".to_string(),
            "daily-free".to_string(),
            "free".to_string(),
            "qwen3-8b".to_string(),
        ]);
        assert_eq!(catalog.len(), 4);
        assert_eq!(catalog[0].id, "daily-free");
        assert!(catalog[0].combo);
        assert_eq!(catalog[0].label, "Daily Free");
        assert_eq!(catalog[0].blurb, "$0 · router daily-free chain");
        assert_eq!(catalog[1].id, "free");
        assert!(catalog[1].combo);
        assert_eq!(catalog[1].label, "Daily Free");
        assert_eq!(catalog[1].blurb, "$0 · router free alias");
        assert_eq!(catalog[2].id, "va_auto-combo");
        assert_eq!(catalog[3].id, "qwen3-8b");
        assert!(!catalog[3].combo);
    }

    #[test]
    fn free_alias_leads_when_daily_free_is_not_listed() {
        let catalog = catalog_from_ids(vec![
            "claude-sonnet-4.6".to_string(),
            "va_auto-combo".to_string(),
            "free".to_string(),
        ]);
        assert_eq!(catalog[0].id, "free");
        assert!(catalog[0].combo);
        assert_eq!(catalog[0].blurb, "$0 · router free alias");
    }

    fn local_node(models: &[&str], backend: &str, lan: bool, host: &str) -> LocalNodeStatus {
        LocalNodeStatus {
            host: host.to_string(),
            port: 20129,
            endpoint: format!("http://{host}:20129"),
            reachable: true,
            models: models.iter().map(|m| m.to_string()).collect(),
            backend: Some(backend.to_string()),
            device: None,
            lan,
        }
    }

    #[test]
    fn local_and_lan_models_merge_without_duplicates() {
        let merged = merge_model_catalog(
            Ok(vec![
                gateway("va_auto-combo"),
                gateway("qwen3-8b"),
                gateway("claude-sonnet-4.6"),
            ]),
            Some(local_node(
                &["qwen3-8b", "phi-4"],
                "vulkan",
                false,
                "127.0.0.1",
            )),
            vec![local_node(
                &["phi-4", "llama-3.1-8b"],
                "cuda",
                true,
                "192.168.1.40",
            )],
        );
        assert_eq!(merged.len(), 5, "no duplicate ids across sources");
        let qwen = merged.iter().find(|m| m.id == "qwen3-8b").unwrap();
        assert!(!qwen.local, "router entries win id collisions");
        let phi = merged.iter().find(|m| m.id == "phi-4").unwrap();
        assert!(phi.local);
        assert_eq!(phi.endpoint.as_deref(), Some("http://127.0.0.1:20129"));
        assert_eq!(phi.backend.as_deref(), Some("Vulkan"));
        assert_eq!(phi.blurb, "$0 / local");
        let llama = merged.iter().find(|m| m.id == "llama-3.1-8b").unwrap();
        assert!(llama.local);
        assert_eq!(llama.backend.as_deref(), Some("LAN"));
        assert_eq!(llama.endpoint.as_deref(), Some("http://192.168.1.40:20129"));
        assert!(merged[0].combo, "combos still lead the menu");
    }

    #[test]
    fn router_offline_local_nodes_still_fill_the_catalog() {
        let merged = merge_model_catalog(
            Err("gateway unreachable".to_string()),
            Some(local_node(&["qwen3-8b"], "cuda", false, "127.0.0.1")),
            Vec::new(),
        );
        assert_eq!(merged.len(), 1);
        assert!(merged[0].local);
        assert_eq!(merged[0].backend.as_deref(), Some("CUDA"));
        assert_eq!(merged[0].blurb, "$0 / local");
        assert!(merge_model_catalog(Err("x".into()), None, Vec::new()).is_empty());
    }

    #[test]
    fn backend_badges_map_honestly() {
        assert_eq!(
            backend_badge(Some("vulkan"), false).as_deref(),
            Some("Vulkan")
        );
        assert_eq!(backend_badge(Some("cuda"), false).as_deref(), Some("CUDA"));
        assert_eq!(backend_badge(Some("cpu"), false).as_deref(), Some("CPU"));
        assert_eq!(backend_badge(Some("cuda"), true).as_deref(), Some("LAN"));
        assert_eq!(backend_badge(Some("metal"), false), None);
        assert_eq!(backend_badge(None, false), None);
    }

    #[test]
    fn github_remote_parsing_accepts_https_and_ssh() {
        for remote in [
            "https://github.com/WYSTAF/Vibe_Assembly.git",
            "git@github.com:WYSTAF/Vibe_Assembly.git",
            "ssh://git@github.com/WYSTAF/Vibe_Assembly",
            "https://github.com/WYSTAF/Vibe_Assembly/",
        ] {
            let (slug, web) = github_parts(remote);
            assert_eq!(slug.as_deref(), Some("WYSTAF/Vibe_Assembly"), "{remote}");
            assert_eq!(
                web.as_deref(),
                Some("https://github.com/WYSTAF/Vibe_Assembly"),
                "{remote}"
            );
        }
        assert_eq!(github_parts("https://gitlab.com/a/b.git"), (None, None));
        assert_eq!(github_parts("https://github.com/just-owner"), (None, None));
    }

    #[test]
    fn origin_display_strips_credentials() {
        assert_eq!(
            display_origin("https://ghp_secret@github.com/a/b.git"),
            "https://github.com/a/b.git"
        );
        assert_eq!(
            display_origin("git@github.com:a/b.git"),
            "git@github.com:a/b.git"
        );
    }

    #[test]
    fn theme_preferences_round_trip_and_tolerate_noise() {
        assert_eq!(parse_theme("theme=day\n"), Some(true));
        assert_eq!(parse_theme("theme=night\n"), Some(false));
        assert_eq!(parse_theme("theme=day\r\n"), Some(true));
        assert_eq!(parse_theme("  theme = night  "), Some(false));
        assert_eq!(parse_theme("sidebar=wide\ntheme=day\n"), Some(true));
        assert_eq!(parse_theme("theme=sepia"), None);
        assert_eq!(parse_theme(""), None);
        assert_eq!(parse_theme("theme"), None);
        // A malformed theme line must not mask an unambiguous one below it.
        assert_eq!(parse_theme("theme=nope\ntheme=night\n"), Some(false));
    }

    #[test]
    fn thinking_levels_map_onto_the_effort_ladder_both_ways() {
        for level in ThinkingLevel::ALL {
            assert_eq!(ThinkingLevel::from_effort(level.effort()), level);
        }
        assert_eq!(ThinkingLevel::Auto.effort(), ReasoningEffort::Auto);
        assert_eq!(ThinkingLevel::Minimal.effort(), ReasoningEffort::Minimal);
        assert_eq!(ThinkingLevel::Fast.effort(), ReasoningEffort::Low);
        assert_eq!(ThinkingLevel::Balanced.effort(), ReasoningEffort::Medium);
        assert_eq!(ThinkingLevel::Deep.effort(), ReasoningEffort::High);
        assert_eq!(ThinkingLevel::Max.effort(), ReasoningEffort::XHigh);
    }

    #[test]
    fn per_model_thinking_preferences_round_trip_and_keep_the_theme() {
        let raw = "theme=night\n";
        let raw = upsert_preference(raw, &thinking_key("claude-opus-4.6"), "xhigh");
        let raw = upsert_preference(&raw, &thinking_key("gpt-4o-mini"), "low");
        assert_eq!(parse_theme(&raw), Some(false));
        assert_eq!(
            parse_thinking(&raw, "claude-opus-4.6"),
            Some(ThinkingLevel::Max)
        );
        assert_eq!(
            parse_thinking(&raw, "gpt-4o-mini"),
            Some(ThinkingLevel::Fast)
        );
        assert_eq!(parse_thinking(&raw, "claude-sonnet-4.6"), None);

        // Updating one model must not disturb the theme or the other model.
        let raw = upsert_preference(&raw, &thinking_key("claude-opus-4.6"), "medium");
        assert_eq!(parse_theme(&raw), Some(false));
        assert_eq!(
            parse_thinking(&raw, "claude-opus-4.6"),
            Some(ThinkingLevel::Balanced)
        );
        assert_eq!(
            parse_thinking(&raw, "gpt-4o-mini"),
            Some(ThinkingLevel::Fast)
        );

        // A theme change preserves every thinking key.
        let raw = upsert_preference(&raw, "theme", "day");
        assert_eq!(parse_theme(&raw), Some(true));
        assert_eq!(
            parse_thinking(&raw, "claude-opus-4.6"),
            Some(ThinkingLevel::Balanced)
        );

        // Unknown keys survive, and malformed values fail closed.
        let raw = upsert_preference(&raw, "sidebar", "wide");
        assert!(raw.contains("sidebar=wide\n"));
        let noisy = upsert_preference(&raw, &thinking_key("claude-opus-4.6"), "ultra");
        assert_eq!(parse_thinking(&noisy, "claude-opus-4.6"), None);
        assert_eq!(parse_thinking("", "claude-opus-4.6"), None);
    }

    #[test]
    fn model_pill_shows_the_coerced_effective_level() {
        // Requested level survives on capable models.
        assert_eq!(
            effective_thinking("claude-opus-4.6", ThinkingLevel::Max),
            (ThinkingLevel::Max, false)
        );
        assert_eq!(
            effective_thinking("claude-sonnet-4.6", ThinkingLevel::Deep),
            (ThinkingLevel::Deep, false)
        );
        // XHigh coerces down to High where xhigh is unsupported.
        assert_eq!(
            effective_thinking("claude-sonnet-4.6", ThinkingLevel::Max),
            (ThinkingLevel::Deep, true)
        );
        // Fast-tier models omit the field entirely: Auto is in charge.
        assert_eq!(
            effective_thinking("gpt-4o-mini", ThinkingLevel::Deep),
            (ThinkingLevel::Auto, true)
        );
        assert_eq!(
            effective_thinking("gemini-2.5-flash", ThinkingLevel::Max),
            (ThinkingLevel::Auto, true)
        );
        // Auto is never marked coerced.
        assert_eq!(
            effective_thinking("gpt-4o-mini", ThinkingLevel::Auto),
            (ThinkingLevel::Auto, false)
        );
    }

    fn gateway(id: &str) -> GatewayModel {
        GatewayModel {
            id: id.to_string(),
            effort_levels: None,
            members: None,
        }
    }

    fn choice(id: &str, combo: bool) -> ModelChoice {
        ModelChoice {
            id: id.to_string(),
            label: id.to_string(),
            blurb: String::new(),
            combo,
            local: false,
            backend: None,
            endpoint: None,
            custom: false,
            declared_levels: None,
            preset: None,
            router_levels: None,
            combo_ladder: None,
            provider_id: None,
        }
    }

    #[test]
    fn thinking_ladder_is_per_model_not_fixed() {
        use ThinkingLevel::{Balanced, Deep, Fast, Max, Minimal};
        // Fast-tier models offer nothing: the menu shows the note, no slider.
        assert!(ladder_for_choice(&choice("claude-haiku-4.5", false)).is_empty());
        assert!(ladder_for_choice(&choice("llama-3.3-70b", false)).is_empty());
        // GPT-5 family: the full ladder, Minimal through Max.
        assert_eq!(
            ladder_for_choice(&choice("gpt-5.5", false)),
            vec![Minimal, Fast, Balanced, Deep, Max]
        );
        // Opus has Max but no Minimal.
        assert_eq!(
            ladder_for_choice(&choice("claude-opus-4.6", false)),
            vec![Fast, Balanced, Deep, Max]
        );
        // Unknown custom ids get the conservative trio.
        assert_eq!(
            ladder_for_choice(&choice("some-custom-model", false)),
            vec![Fast, Balanced, Deep]
        );
        // Combos always get the trio, whatever their name suggests.
        assert_eq!(
            ladder_for_choice(&choice("gpt-5.5-combo", true)),
            vec![Fast, Balanced, Deep]
        );
    }

    fn custom_provider(
        model_id: &str,
        levels: Vec<ThinkingLevel>,
        preset: Option<&str>,
    ) -> CustomProvider {
        CustomProvider {
            name: "Test Provider".to_string(),
            base_url: "http://localhost:9999/v1".to_string(),
            key: "sk-test".to_string(),
            model_id: model_id.to_string(),
            levels,
            preset: preset.map(str::to_string),
            api_kind: WireFormat::OpenAi,
        }
    }

    #[test]
    fn provider_form_validation_fails_closed() {
        let mut form = ProviderForm::new();
        assert_eq!(
            validate_provider_form(&form).unwrap_err(),
            "Provider name is required."
        );
        form.name = "DeepSeek".to_string();
        form.base_url = "api.deepseek.com/v1".to_string();
        form.model_id = "deepseek-chat".to_string();
        assert_eq!(
            validate_provider_form(&form).unwrap_err(),
            "Base URL must start with http:// or https://."
        );
        form.base_url = "https://".to_string();
        assert!(
            validate_provider_form(&form).is_err(),
            "a bare scheme has no host"
        );
        form.base_url = "https://api.deepseek.com/v1".to_string();
        form.model_id = "  ".to_string();
        assert_eq!(
            validate_provider_form(&form).unwrap_err(),
            "Model ID is required."
        );
        form.model_id = "deepseek-chat".to_string();
        let provider = validate_provider_form(&form).expect("a complete form validates");
        assert_eq!(provider.name, "DeepSeek");
        assert_eq!(provider.model_id, "deepseek-chat");
        assert!(provider.key.is_empty(), "the key is optional");
        // The default toggles are the conservative trio.
        assert_eq!(
            provider.levels,
            vec![
                ThinkingLevel::Fast,
                ThinkingLevel::Balanced,
                ThinkingLevel::Deep
            ]
        );
        assert_eq!(provider.preset, None);
    }

    #[test]
    fn provider_form_preset_sticks_only_while_the_url_matches() {
        let mut form = ProviderForm::new();
        let ollama = preset_by_id("ollama").expect("ollama preset exists");
        form.preset = Some(ollama.id.to_string());
        form.name = ollama.name.to_string();
        form.base_url = ollama.base_url.to_string();
        form.model_id = "llama3.3".to_string();
        assert_eq!(
            form.effective_preset().map(|preset| preset.id),
            Some("ollama")
        );
        let provider = validate_provider_form(&form).expect("preset form validates");
        assert_eq!(provider.preset.as_deref(), Some("ollama"));
        // Editing the URL away (a Docker port, say) reverts to manual.
        form.base_url = "http://localhost:11435/v1".to_string();
        assert!(form.effective_preset().is_none());
        let provider = validate_provider_form(&form).expect("edited form still validates");
        assert_eq!(provider.preset, None);
    }

    #[test]
    fn custom_providers_round_trip_through_the_prefs_json() {
        let providers = vec![
            CustomProvider {
                name: "A \"quoted\" \\ provider é".to_string(),
                base_url: "https://api.example.com/v1".to_string(),
                key: "sk-test".to_string(),
                model_id: "model-one".to_string(),
                levels: vec![ThinkingLevel::Minimal, ThinkingLevel::Max],
                preset: Some("gemini".to_string()),
                api_kind: WireFormat::Anthropic,
            },
            custom_provider("model-two", vec![], None),
        ];
        let json = providers_to_json(&providers);
        assert!(!json.contains('\n'), "the prefs value stays on one line");
        // The Anthropic kind is written explicitly; the OpenAI default
        // writes nothing, keeping older blobs byte-identical.
        assert!(json.contains("\"api_kind\":\"anthropic\""));
        assert_eq!(json.matches("api_kind").count(), 1);
        assert_eq!(parse_custom_providers(&json), providers);
        // A blob written before the protocol toggle has no api_kind and
        // parses as OpenAI.
        let legacy = parse_custom_providers(
            "[{\"name\":\"P\",\"base_url\":\"http://h/v1\",\"api_key\":\"\",\"model_id\":\"m\",\"levels\":[]}]",
        );
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].api_kind, WireFormat::OpenAi);
        // Malformed blobs fail closed to no providers at all.
        assert!(parse_custom_providers("").is_empty());
        assert!(parse_custom_providers("not json").is_empty());
        assert!(parse_custom_providers("[{\"name\":\"x\"").is_empty());
        assert!(parse_custom_providers("[]").is_empty());
        // Unknown effort strings and unknown presets are dropped, and an
        // out-of-order ladder is re-sorted into ladder order.
        let parsed = parse_custom_providers(
            "[{\"name\":\"P\",\"base_url\":\"http://h/v1\",\"api_key\":\"\",\"model_id\":\"m\",\"levels\":[\"xhigh\",\"ludicrous\",\"auto\",\"low\"],\"preset\":\"bogus\"}]",
        );
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].levels,
            vec![ThinkingLevel::Fast, ThinkingLevel::Max]
        );
        assert_eq!(parsed[0].preset, None);
    }

    #[test]
    fn api_kind_detection_reads_the_url_and_key_signals() {
        // Anthropic signals.
        assert_eq!(
            detect_api_kind("https://api.anthropic.com/v1", ""),
            Some(WireFormat::Anthropic)
        );
        assert_eq!(
            detect_api_kind("http://localhost:9999/v1", "sk-ant-api03-x"),
            Some(WireFormat::Anthropic)
        );
        // Anthropic wins when both sides show a signal (sk-ant- also
        // starts with sk-).
        assert_eq!(
            detect_api_kind("https://api.openai.com/v1", "sk-ant-api03-x"),
            Some(WireFormat::Anthropic)
        );
        // OpenAI signals.
        assert_eq!(
            detect_api_kind("https://api.openai.com/v1", ""),
            Some(WireFormat::OpenAi)
        );
        assert_eq!(
            detect_api_kind("http://localhost:9999/v1", "sk-proj-x"),
            Some(WireFormat::OpenAi)
        );
        // No signal: detection stays out of the way.
        assert_eq!(detect_api_kind("https://api.deepseek.com/v1", ""), None);
        assert_eq!(detect_api_kind("http://localhost:11434/v1", ""), None);
    }

    #[test]
    fn api_kind_manual_toggle_is_never_overridden_by_detection() {
        // Untouched: detection applies, and no signal keeps the current.
        assert_eq!(
            resolve_api_kind(
                WireFormat::OpenAi,
                false,
                "https://api.anthropic.com/v1",
                ""
            ),
            WireFormat::Anthropic
        );
        assert_eq!(
            resolve_api_kind(
                WireFormat::Anthropic,
                false,
                "http://localhost:11434/v1",
                ""
            ),
            WireFormat::Anthropic
        );
        // Touched: the user's pick stands against both signals.
        assert_eq!(
            resolve_api_kind(
                WireFormat::OpenAi,
                true,
                "https://api.anthropic.com/v1",
                "sk-ant-x"
            ),
            WireFormat::OpenAi
        );
        assert_eq!(
            resolve_api_kind(
                WireFormat::Anthropic,
                true,
                "https://api.openai.com/v1",
                "sk-x"
            ),
            WireFormat::Anthropic
        );
        // The saved provider carries the form's kind verbatim.
        let mut form = ProviderForm::new();
        form.name = "Anthropic".to_string();
        form.base_url = "https://api.anthropic.com/v1".to_string();
        form.model_id = "claude-sonnet-4-5".to_string();
        form.api_kind = WireFormat::Anthropic;
        form.api_kind_touched = true;
        let provider = validate_provider_form(&form).expect("form validates");
        assert_eq!(provider.api_kind, WireFormat::Anthropic);
    }

    #[test]
    fn workspaces_round_trip_through_the_prefs_json() {
        let workspaces = vec![
            build_workspace(
                "ws-1".to_string(),
                "Vibe \"Assembly\" \\ é",
                vec![
                    PathBuf::from("C:\\code\\vibe-assembly"),
                    PathBuf::from("D:\\assets"),
                ],
                3,
                true,
            )
            .expect("valid workspace"),
            build_workspace(
                "ws-2".to_string(),
                "Router",
                vec![PathBuf::from("/home/dev/router")],
                0,
                false,
            )
            .expect("valid workspace"),
        ];
        let json = workspaces_to_json(&workspaces, Some("ws-2"));
        assert!(!json.contains('\n'), "the prefs value stays on one line");
        let (parsed, active) = parse_workspaces(&json);
        assert_eq!(parsed, workspaces);
        assert_eq!(active.as_deref(), Some("ws-2"));
        // No active workspace serializes without the key and parses to none.
        let (_, active) = parse_workspaces(&workspaces_to_json(&workspaces, None));
        assert_eq!(active, None);
        // A dangling active id resolves to none, never to a guess.
        let (_, active) = parse_workspaces("{\"active\":\"ws-gone\",\"workspaces\":[]}");
        assert_eq!(active, None);
        // Malformed blobs fail closed to no workspaces at all.
        assert_eq!(parse_workspaces(""), (Vec::new(), None));
        assert_eq!(parse_workspaces("not json"), (Vec::new(), None));
        assert_eq!(
            parse_workspaces("{\"workspaces\":[{\"id\":\"ws-1\""),
            (Vec::new(), None)
        );
    }

    #[test]
    fn workspace_validation_fails_closed() {
        let folder = vec![PathBuf::from("/tmp/project")];
        assert!(build_workspace("ws".into(), "", folder.clone(), 0, false).is_err());
        assert!(build_workspace("ws".into(), "   ", folder.clone(), 0, false).is_err());
        assert!(build_workspace("ws".into(), "Named", Vec::new(), 0, false).is_err());
        // Names are trimmed and out-of-range colours clamp into the palette.
        let workspace = build_workspace("ws".into(), "  Named  ", folder, 99, true)
            .expect("valid after clamping");
        assert_eq!(workspace.name, "Named");
        assert_eq!(workspace.color, WORKSPACE_COLORS.len() - 1);
        assert_eq!(
            workspace_hex(workspace.color),
            WORKSPACE_COLORS[WORKSPACE_COLORS.len() - 1]
        );
        // A stored entry that fails validation drops the whole blob.
        let blob = "{\"workspaces\":[{\"id\":\"ws-1\",\"name\":\"\",\"folders\":[\"/x\"],\"color\":0,\"index\":false}]}";
        assert_eq!(parse_workspaces(blob), (Vec::new(), None));
        // A negative stored colour clamps to the first palette entry.
        let blob = "{\"workspaces\":[{\"id\":\"ws-1\",\"name\":\"A\",\"folders\":[\"/x\"],\"color\":-4,\"index\":true}]}";
        let (parsed, _) = parse_workspaces(blob);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].color, 0);
        assert!(parsed[0].index_enabled);
    }

    #[test]
    fn chats_filter_by_workspace_context() {
        let thread = |id: u64, workspace_id: Option<&str>| ChatThread {
            id,
            title: format!("chat {id}"),
            meta: String::new(),
            files: 0,
            group: ChatGroup::Today,
            kind: ChatKind::New,
            workspace_id: workspace_id.map(str::to_string),
        };
        let chats = vec![
            thread(1, None),
            thread(2, Some("ws-1")),
            thread(3, Some("ws-1")),
            thread(4, Some("ws-2")),
            thread(5, None),
        ];
        let ids = |list: Vec<ChatThread>| list.iter().map(|chat| chat.id).collect::<Vec<_>>();
        assert_eq!(ids(chats_in_context(&chats, None)), vec![1, 5]);
        assert_eq!(ids(chats_in_context(&chats, Some("ws-1"))), vec![2, 3]);
        assert_eq!(ids(chats_in_context(&chats, Some("ws-2"))), vec![4]);
        assert!(chats_in_context(&chats, Some("ws-gone")).is_empty());
        assert!(chat_in_context(&chats[0], None));
        assert!(!chat_in_context(&chats[0], Some("ws-1")));
    }

    #[test]
    fn workspace_form_validation_matches_the_model() {
        let mut form = WorkspaceForm::new();
        assert!(form.index_enabled, "new workspaces index by default");
        assert!(!workspace_form_valid(&form), "no name and no folders yet");
        form.name = "Project".to_string();
        assert!(!workspace_form_valid(&form), "a folder is still required");
        form.folders.push(PathBuf::from("/tmp/project"));
        assert!(workspace_form_valid(&form));
        form.name = "   ".to_string();
        assert!(!workspace_form_valid(&form), "a blank name fails closed");
    }

    #[test]
    fn workspace_index_scan_skips_noise_dirs() {
        let root = std::env::temp_dir().join(format!("va-workspace-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["src", "target/debug", "node_modules/pkg", ".git/objects"] {
            std::fs::create_dir_all(root.join(dir)).expect("mkdir");
        }
        for file in [
            "src/main.rs",
            "src/lib.rs",
            "README.md",
            "target/debug/build.rs",
            "node_modules/pkg/index.js",
            ".git/objects/pack",
        ] {
            std::fs::write(root.join(file), b"x").expect("write");
        }
        let files = scan_workspace_files(std::slice::from_ref(&root));
        let names: Vec<String> = files
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("under root")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(names, vec!["README.md", "src/lib.rs", "src/main.rs"]);
        // A missing folder scans as empty, never an error.
        assert!(scan_workspace_files(&[root.join("gone")]).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workspace_files_replace_fixture_files_in_search() {
        let files = vec![
            PathBuf::from("/proj/src/alpha.rs"),
            PathBuf::from("/proj/docs/beta.md"),
        ];
        let hits = search_hits("alpha", 0, Some(&files));
        assert!(
            hits.iter().any(|hit| {
                hit.title == "alpha.rs" && matches!(hit.action, SearchHitAction::WorkspaceFile(_))
            }),
            "the workspace's own file is a search result"
        );
        // While a workspace is active the fixture files are gone: the
        // sheet searches the workspace, not the launch checkout.
        assert!(
            !hits
                .iter()
                .any(|hit| matches!(hit.action, SearchHitAction::Static(SearchAction::File(_)))),
            "no fixture file survives into a workspace search"
        );
        let theme = search_hits("theme", 0, Some(&files));
        assert!(
            !theme.iter().any(|hit| hit.title == "theme.rs"),
            "the fixture theme.rs must not appear under a workspace"
        );
    }

    #[test]
    fn search_without_workspace_keeps_the_builtin_files() {
        let hits = search_hits("theme", 0, None);
        assert!(hits.iter().any(|hit| {
            hit.title == "theme.rs"
                && matches!(
                    hit.action,
                    SearchHitAction::Static(SearchAction::File(EditorFile::Theme))
                )
        }));
    }

    #[test]
    fn switching_workspace_swaps_the_search_file_set() {
        let a = vec![PathBuf::from("/proj-a/alpha.rs")];
        let b = vec![PathBuf::from("/proj-b/omega.rs")];
        let hits_a = search_hits("alpha", 0, Some(&a));
        assert!(hits_a.iter().any(|hit| hit.title == "alpha.rs"));
        assert!(!hits_a.iter().any(|hit| hit.title == "omega.rs"));
        let hits_b = search_hits("omega", 0, Some(&b));
        assert!(hits_b.iter().any(|hit| hit.title == "omega.rs"));
        assert!(!hits_b.iter().any(|hit| hit.title == "alpha.rs"));
        // Back to quick tasks, the built-in results return untouched.
        let quick = search_hits("widgets", 0, None);
        assert!(quick.iter().any(|hit| hit.title == "widgets.rs"));
    }

    #[test]
    fn missing_workspace_folder_degrades_without_panicking() {
        let gone = PathBuf::from("/definitely/not/here/va-gone");
        assert!(index_folders_missing(std::slice::from_ref(&gone)));
        assert!(!index_folders_missing(&[
            gone.clone(),
            std::env::temp_dir()
        ]));
        assert!(!index_folders_missing(&[]));
        // An index scanned from a missing folder is empty, and the
        // sheet built on it simply has no file rows.
        let files = scan_workspace_files(std::slice::from_ref(&gone));
        assert!(files.is_empty());
        assert!(workspace_file_hits(&files, "anything").is_empty());
        // A file deleted after indexing opens as an error view.
        let view = load_workspace_file(&gone.join("ghost.rs"));
        assert!(view.error.is_some());
        assert!(view.blocks.is_empty());
        assert_eq!(view.total_lines, 0);
    }

    #[test]
    fn opened_workspace_file_carries_real_block_hashes() {
        let root = std::env::temp_dir().join(format!("va-editor-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("mkdir");
        let path = root.join("sample.rs");
        let content = "pub fn alpha() {\n    1\n}\n\npub fn beta() {\n    2\n}\n";
        std::fs::write(&path, content).expect("write");

        let view = load_workspace_file(&path);
        assert!(view.error.is_none());
        assert_eq!(view.title, "sample.rs");
        assert_eq!(view.total_lines, 7);
        assert!(view.lines.iter().any(|line| line.contains("fn alpha")));

        // The outline's hashes are the harness hasher's own, formatted
        // the way the repo map formats them — not a second scheme.
        let expected = va_harness::patcher::segment_blocks(content);
        assert_eq!(view.total_blocks, expected.len());
        assert!(!expected.is_empty());
        assert_eq!(
            view.blocks[0].1,
            va_harness::patcher::short_hash(expected[0].hash)
        );
        assert_eq!(
            view.blocks[0].2,
            format!("{}–{}", expected[0].start_line, expected[0].end_line)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dissolve_grid_stays_inside_the_cell_budget() {
        // A typical thread region at the default window size, a small
        // panel, and two extreme aspect ratios all fit the cap, and
        // the pitch never drops below the 12px minimum.
        for (width, height) in [
            (1000.0, 760.0),
            (320.0, 200.0),
            (4000.0, 200.0),
            (200.0, 4000.0),
            (2560.0, 1440.0),
        ] {
            let (cols, rows, pitch) = dissolve_grid(width, height);
            assert!(
                cols * rows <= DISSOLVE_MAX_CELLS,
                "{width}x{height} made {} cells",
                cols * rows
            );
            assert!(pitch >= DISSOLVE_MIN_PITCH);
            assert!(cols > 0 && rows > 0);
        }
        // An empty region has no grid at all.
        assert_eq!(dissolve_grid(0.0, 100.0).0, 0);
        assert_eq!(dissolve_grid(100.0, 0.0).1, 0);
    }

    #[test]
    fn dissolve_wave_covers_then_recedes_in_sweep_order() {
        // Every cell — jitter included — is untouched at the start and
        // at the end, and fully covered at the swap peak.
        for col in [0usize, 7, 40, 83] {
            for row in [0usize, 5, 31, 62] {
                let d = dissolve_coord(col as f32 / 84.0, row as f32 / 63.0)
                    + dissolve_jitter(col, row);
                assert_eq!(
                    dissolve_cell_alpha(d, 0.0),
                    0.0,
                    "cell {col},{row} lit early"
                );
                assert_eq!(
                    dissolve_cell_alpha(d, DISSOLVE_COVER_FRAC),
                    1.0,
                    "cell {col},{row} not covered at the peak"
                );
                assert_eq!(
                    dissolve_cell_alpha(d, 1.0),
                    0.0,
                    "cell {col},{row} left lit"
                );
            }
        }
        // The wavefront travels: mid-cover, the leading edge is more
        // covered than the trailing edge; mid-reveal it has flipped.
        let mid_cover = DISSOLVE_COVER_FRAC / 2.0;
        assert!(dissolve_cell_alpha(0.1, mid_cover) > dissolve_cell_alpha(0.9, mid_cover));
        let mid_reveal = (1.0 + DISSOLVE_COVER_FRAC) / 2.0;
        assert!(dissolve_cell_alpha(0.1, mid_reveal) < dissolve_cell_alpha(0.9, mid_reveal));
        // The front itself moves monotonically through each leg.
        let mut last = f32::MIN;
        for step in 0..=10 {
            let front = dissolve_front(step as f32 / 10.0);
            assert!(front > last, "front stalled at step {step}");
            last = front;
        }
    }

    #[test]
    fn dissolve_paint_levels_are_quantized() {
        for step in 0..=20 {
            let level = dissolve_level(step as f32 / 20.0);
            let snapped = level * DISSOLVE_LEVELS;
            assert_eq!(snapped, snapped.round(), "{level} is not a whole step");
            assert!((0.0..=1.0).contains(&level));
        }
        assert_eq!(dissolve_level(0.0), 0.0);
        assert_eq!(dissolve_level(1.0), 1.0);
        // Jitter never escapes its band and is stable per cell.
        for col in 0..12 {
            for row in 0..12 {
                let jitter = dissolve_jitter(col, row);
                assert!(jitter.abs() <= DISSOLVE_JITTER);
                assert_eq!(jitter, dissolve_jitter(col, row));
            }
        }
    }

    #[test]
    fn declared_levels_win_over_the_builtin_table() {
        use ThinkingLevel::{Deep, Fast, Minimal};
        // Sonnet's built-in ladder is the trio; the declaration replaces it.
        let provider = custom_provider("claude-sonnet-4.6", vec![Minimal], None);
        assert_eq!(ladder_for_choice(&custom_choice(&provider)), vec![Minimal]);
        // No declared levels means no explicit effort support at all.
        let provider = custom_provider("claude-sonnet-4.6", vec![], None);
        assert!(ladder_for_choice(&custom_choice(&provider)).is_empty());
        // Declared subsets keep their declared rungs.
        let provider = custom_provider("anything", vec![Fast, Deep], None);
        assert_eq!(
            ladder_for_choice(&custom_choice(&provider)),
            vec![Fast, Deep]
        );
    }

    #[test]
    fn custom_merge_dedupes_against_existing_ids() {
        let mut models = catalog_from_ids(vec!["shared-id".to_string(), "other".to_string()]);
        let before = models.len();
        merge_custom_providers(
            &mut models,
            &[
                custom_provider("shared-id", vec![], None),
                custom_provider("unique-id", vec![], None),
            ],
        );
        assert_eq!(models.len(), before + 1, "only the unique custom is added");
        let shared = models
            .iter()
            .filter(|choice| choice.id == "shared-id")
            .collect::<Vec<_>>();
        assert_eq!(shared.len(), 1);
        assert!(!shared[0].custom, "the gateway entry wins the collision");
        let unique = models.last().expect("custom appended");
        assert_eq!(unique.id, "unique-id");
        assert!(unique.custom);
        assert_eq!(unique.endpoint.as_deref(), Some("http://localhost:9999/v1"));
    }

    fn gateway_model(id: &str, effort_levels: Option<Vec<&str>>) -> GatewayModel {
        GatewayModel {
            id: id.to_string(),
            effort_levels: effort_levels
                .map(|levels| levels.into_iter().map(str::to_string).collect()),
            members: None,
        }
    }

    #[test]
    fn discovery_merge_adds_served_models_under_the_provider() {
        use ThinkingLevel::{Deep, Fast};
        let provider = custom_provider("manual-model", vec![Fast, Deep], None);
        let providers = vec![provider];
        let discovery = vec![ProviderDiscovery {
            provider_id: "manual-model".to_string(),
            models: vec![
                // The manually typed id is served too: the manual row wins.
                gateway_model("manual-model", None),
                gateway_model("served-a", Some(vec!["low", "high"])),
                gateway_model("served-b", None),
            ],
        }];
        let mut models = Vec::new();
        merge_custom_providers(&mut models, &providers);
        merge_discovered_models(&mut models, &providers, &discovery);
        let ids: Vec<&str> = models.iter().map(|choice| choice.id.as_str()).collect();
        assert_eq!(ids, vec!["manual-model", "served-a", "served-b"]);
        let served = &models[1];
        assert_eq!(served.label, "Test Provider · served-a");
        assert_eq!(served.endpoint.as_deref(), Some("http://localhost:9999/v1"));
        assert!(served.custom);
        assert_eq!(served.provider_id.as_deref(), Some("manual-model"));
        // The provider's declared ladder applies to discovered rows…
        assert_eq!(ladder_for_choice(served), vec![Fast, Deep]);
        // …and the endpoint's own effort annotation is preserved (it
        // would win if the provider had declared nothing — declared is
        // Some here, so this only pins the parse survived the merge).
        assert_eq!(served.router_levels, Some(vec![Fast, Deep]));
    }

    #[test]
    fn discovery_merge_caps_rows_and_ignores_unknown_providers() {
        let provider = custom_provider("only-model", vec![], None);
        let providers = vec![provider];
        let many: Vec<GatewayModel> = (0..150)
            .map(|i| gateway_model(&format!("m-{i}"), None))
            .collect();
        let discovery = vec![
            ProviderDiscovery {
                provider_id: "only-model".to_string(),
                models: many,
            },
            // An entry for a provider that no longer exists is inert.
            ProviderDiscovery {
                provider_id: "gone-provider".to_string(),
                models: vec![gateway_model("ghost", None)],
            },
        ];
        let mut models = Vec::new();
        merge_custom_providers(&mut models, &providers);
        merge_discovered_models(&mut models, &providers, &discovery);
        // Manual row + exactly the cap of discovered rows, no ghost.
        assert_eq!(models.len(), 1 + PROVIDER_DISCOVERY_CAP);
        assert!(!models.iter().any(|choice| choice.id == "ghost"));
        // No discovery at all (the failure path) leaves the menu as-is.
        let mut models = Vec::new();
        merge_custom_providers(&mut models, &providers);
        merge_discovered_models(&mut models, &providers, &[]);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "only-model");
    }

    #[test]
    fn preset_table_is_internally_consistent() {
        let mut ids = HashSet::new();
        for preset in PROVIDER_PRESETS
            .iter()
            .chain(ROUTER_PRESETS)
            .chain(LOCAL_PRESETS)
        {
            assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
            assert!(!preset.name.is_empty());
            assert!(
                preset.base_url.starts_with("http://") || preset.base_url.starts_with("https://"),
                "preset {} has a non-http base URL",
                preset.id
            );
            // Every brand glyph the table names must exist in the icon set.
            let asset_name = match preset.icon {
                PresetIcon::Brand(name) => Some(name),
                PresetIcon::TiledBrand(name, ..) => Some(name),
                PresetIcon::AppIcon(name) => Some(name),
                PresetIcon::Monogram(..) => None,
            };
            if let Some(name) = asset_name {
                assert!(
                    crate::design::icon::asset(&format!("icon/{name}.svg")).is_some(),
                    "preset {} names missing icon {name}",
                    preset.id
                );
            }
        }
        // Only the keyless local servers: the two third-party locals and
        // the Vibe Local node. Unsloth Studio is NOT keyless — it gates
        // its API behind a locally generated key by default.
        let keyless: Vec<&str> = PROVIDER_PRESETS
            .iter()
            .chain(ROUTER_PRESETS)
            .chain(LOCAL_PRESETS)
            .filter(|preset| preset.keyless)
            .map(|preset| preset.id)
            .collect();
        assert_eq!(keyless, vec!["ollama", "lmstudio", "vibe-local"]);
        // The Vibe Router preset carries the owner's official mark on its
        // brand-yellow tile.
        assert_eq!(
            preset_by_id("vibe-router").map(|preset| preset.icon),
            Some(PresetIcon::TiledBrand(
                "brand-vibe-router",
                0xFDCC02,
                0x101010,
                2.0
            ))
        );
        // The seven presets sourced from Simple Icons / Lobe Icons carry
        // their real glyphs on the tile colours their monograms used.
        for (id, asset) in [
            ("openai", "brand-openai"),
            ("deepseek", "brand-deepseek"),
            ("openrouter", "brand-openrouter"),
            ("xai", "brand-xai"),
            ("groq", "brand-groq"),
            ("ollama", "brand-ollama"),
            ("lmstudio", "brand-lmstudio"),
        ] {
            match preset_by_id(id).map(|preset| preset.icon) {
                Some(PresetIcon::TiledBrand(name, ..)) => assert_eq!(name, asset),
                other => panic!("preset {id} should carry {asset}, got {other:?}"),
            }
        }
        // The two router presets carry the owner's supplied full-colour
        // app icons (ground baked in), rendered as images.
        for (id, asset) in [
            ("9router", "brand-9router"),
            ("omniroute", "brand-omniroute"),
        ] {
            match preset_by_id(id).map(|preset| preset.icon) {
                Some(PresetIcon::AppIcon(name)) => assert_eq!(name, asset),
                other => panic!("preset {id} should carry app icon {asset}, got {other:?}"),
            }
        }
        // Only the two local sources still stand in as monograms — their
        // family tiles are by design, not placeholders.
        let monograms: Vec<&str> = PROVIDER_PRESETS
            .iter()
            .chain(ROUTER_PRESETS)
            .chain(LOCAL_PRESETS)
            .filter(|preset| matches!(preset.icon, PresetIcon::Monogram(..)))
            .map(|preset| preset.id)
            .collect();
        assert_eq!(monograms, vec!["vibe-local", "unsloth"]);
        // The Vibe Local preset points at the fixed default endpoint
        // va-core's local-node code defines — the two must never drift.
        let vibe_local_url = format!(
            "http://{}:{}/v1",
            va_core::local_node::DEFAULT_LOCAL_HOST,
            va_core::local_node::DEFAULT_LOCAL_PORT
        );
        assert_eq!(
            preset_by_id("vibe-local").map(|preset| preset.base_url),
            Some(vibe_local_url.as_str())
        );
        // Unsloth Studio's official local API default (docs: `unsloth
        // studio -p 8888`, OpenAI-compatible `/v1` surface).
        assert_eq!(
            preset_by_id("unsloth").map(|preset| preset.base_url),
            Some("http://localhost:8888/v1")
        );
    }

    #[test]
    fn masked_field_rebases_the_selection_onto_bullets() {
        let mut selection = InputSelection::default();
        selection.anchor = 0;
        selection.head = 3;
        let (shown, display) = masked_field("sk-test", &selection);
        assert_eq!(shown, "•••••••");
        // One bullet is three bytes; the caret lands after the third one.
        assert_eq!(display.range(&shown), 0..9);
        assert!(!shown.contains("sk-test"), "the real key never renders");
    }

    #[test]
    fn router_levels_parse_fail_closed() {
        use ThinkingLevel::{Fast, Max};
        // Unknown names and Auto are dropped, duplicates collapse, and the
        // result is in ladder order whatever the Router sent.
        assert_eq!(
            parse_router_levels(&[
                "xhigh".to_string(),
                "bogus".to_string(),
                "low".to_string(),
                "auto".to_string(),
                "low".to_string(),
            ]),
            vec![Fast, Max]
        );
        assert!(parse_router_levels(&[]).is_empty());
    }

    #[test]
    fn router_capability_wins_over_the_builtin_table() {
        use ThinkingLevel::{Fast, Max, Minimal};
        // The Router's statement replaces the built-in ladder outright.
        let mut sonnet = choice("claude-sonnet-4.6", false);
        sonnet.router_levels = Some(vec![Max]);
        assert_eq!(ladder_for_choice(&sonnet), vec![Max]);
        // Some([]) is a statement too: no explicit effort, even for GPT-5.
        let mut gpt = choice("gpt-5.5", false);
        gpt.router_levels = Some(vec![]);
        assert!(ladder_for_choice(&gpt).is_empty());
        // A custom provider's declaration still outranks Router data.
        let mut custom = choice("gpt-5.5", false);
        custom.declared_levels = Some(vec![Minimal]);
        custom.router_levels = Some(vec![Fast]);
        assert_eq!(ladder_for_choice(&custom), vec![Minimal]);
    }

    #[test]
    fn combo_ladder_intersects_member_ladders() {
        use ThinkingLevel::{Balanced, Deep, Fast};
        let catalog = catalog_from_gateway(vec![
            GatewayModel {
                id: "va_mix".to_string(),
                effort_levels: None,
                members: Some(vec!["model-a".to_string(), "model-b".to_string()]),
            },
            GatewayModel {
                id: "model-a".to_string(),
                effort_levels: Some(vec![
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                ]),
                members: None,
            },
            GatewayModel {
                id: "model-b".to_string(),
                effort_levels: Some(vec!["low".to_string(), "high".to_string()]),
                members: None,
            },
        ]);
        let combo = catalog.iter().find(|c| c.id == "va_mix").unwrap();
        // Only the rungs both members honour survive.
        assert_eq!(ladder_for_choice(combo), vec![Fast, Deep]);

        // One no-effort member empties the whole combo ladder.
        let catalog = catalog_from_gateway(vec![
            GatewayModel {
                id: "va_mix".to_string(),
                effort_levels: None,
                members: Some(vec!["model-a".to_string(), "fast-one".to_string()]),
            },
            GatewayModel {
                id: "model-a".to_string(),
                effort_levels: Some(vec!["low".to_string()]),
                members: None,
            },
            GatewayModel {
                id: "fast-one".to_string(),
                effort_levels: Some(vec![]),
                members: None,
            },
        ]);
        let combo = catalog.iter().find(|c| c.id == "va_mix").unwrap();
        assert!(ladder_for_choice(combo).is_empty());

        // A member missing from the catalogue falls back to the built-in
        // table (haiku class: no levels), which also empties the combo.
        let catalog = catalog_from_gateway(vec![GatewayModel {
            id: "va_mix".to_string(),
            effort_levels: None,
            members: Some(vec!["claude-haiku-4.5".to_string()]),
        }]);
        let combo = catalog.iter().find(|c| c.id == "va_mix").unwrap();
        assert!(ladder_for_choice(combo).is_empty());

        // Unknown members keep the conservative trio; a combo with no
        // member data at all does the same.
        let catalog = catalog_from_gateway(vec![GatewayModel {
            id: "va_mix".to_string(),
            effort_levels: None,
            members: Some(vec!["some-unknown-model".to_string()]),
        }]);
        let combo = catalog.iter().find(|c| c.id == "va_mix").unwrap();
        assert_eq!(ladder_for_choice(combo), vec![Fast, Balanced, Deep]);
        assert_eq!(
            ladder_for_choice(&choice("va_mix", true)),
            vec![Fast, Balanced, Deep]
        );

        // The Router stating the combo's own levels beats the intersection.
        let catalog = catalog_from_gateway(vec![GatewayModel {
            id: "va_mix".to_string(),
            effort_levels: Some(vec!["medium".to_string()]),
            members: Some(vec!["claude-haiku-4.5".to_string()]),
        }]);
        let combo = catalog.iter().find(|c| c.id == "va_mix").unwrap();
        assert_eq!(ladder_for_choice(combo), vec![Balanced]);
    }

    #[test]
    fn shown_thinking_clamps_combos_and_coerces_singles() {
        use ThinkingLevel::{Auto, Deep, Max};
        let combo = choice("router-combo", true);
        let combo_ladder = ladder_for_choice(&combo);
        // A stored Max cannot be a combo step; it clamps to the top rung.
        assert_eq!(shown_thinking(&combo, &combo_ladder, Max), Deep);
        assert_eq!(shown_thinking(&combo, &combo_ladder, Deep), Deep);
        assert_eq!(shown_thinking(&combo, &combo_ladder, Auto), Auto);
        // Single models defer to per-model coercion.
        let sonnet = choice("claude-sonnet-4.6", false);
        let sonnet_ladder = ladder_for_choice(&sonnet);
        assert_eq!(shown_thinking(&sonnet, &sonnet_ladder, Max), Deep);
        let opus = choice("claude-opus-4.6", false);
        let opus_ladder = ladder_for_choice(&opus);
        assert_eq!(shown_thinking(&opus, &opus_ladder, Max), Max);
    }

    #[test]
    fn slider_index_and_level_lookup_stay_on_the_ladder() {
        use ThinkingLevel::{Auto, Balanced, Deep, Fast, Max, Minimal};
        let ladder = [Minimal, Fast, Balanced, Deep, Max];
        // Auto never has a slider index: it lives on the orb.
        assert_eq!(slider_index(&ladder, Auto), None);
        assert_eq!(slider_index(&ladder, Minimal), Some(0));
        assert_eq!(slider_index(&ladder, Max), Some(4));
        // A level the model does not offer has no index either.
        let trio = [Fast, Balanced, Deep];
        assert_eq!(slider_index(&trio, Max), None);
        assert_eq!(level_for_index(&trio, 0), Some(Fast));
        assert_eq!(level_for_index(&trio, 2), Some(Deep));
        // Out-of-range indices clamp to the top step; empty ladders have none.
        assert_eq!(level_for_index(&trio, 99), Some(Deep));
        assert_eq!(level_for_index(&[], 0), None);
    }

    #[test]
    fn snap_step_rounds_to_the_nearest_rung_and_clamps() {
        // Three steps: centres at 0, 0.5 and 1 of the travel.
        assert_eq!(snap_step(0.0, 3), 0);
        assert_eq!(snap_step(0.24, 3), 0);
        assert_eq!(snap_step(0.26, 3), 1);
        assert_eq!(snap_step(0.5, 3), 1);
        assert_eq!(snap_step(0.74, 3), 1);
        assert_eq!(snap_step(0.76, 3), 2);
        assert_eq!(snap_step(1.0, 3), 2);
        // Two and five steps follow the same rounding.
        assert_eq!(snap_step(0.49, 2), 0);
        assert_eq!(snap_step(0.51, 2), 1);
        assert_eq!(snap_step(0.13, 5), 1);
        assert_eq!(snap_step(0.99, 5), 4);
        // Out-of-range fractions clamp instead of escaping the ladder.
        assert_eq!(snap_step(-0.5, 4), 0);
        assert_eq!(snap_step(1.5, 4), 3);
        assert_eq!(snap_step(0.8, 1), 0);
        assert_eq!(snap_step(0.8, 0), 0);
    }

    #[test]
    fn slider_knob_glides_between_steps_and_rests_at_epoch_zero() {
        // Step centres for a 3-step ladder: knob radius, mid travel, end.
        assert!((slider_step_x(3, 0) - 11.0).abs() < f32::EPSILON);
        assert!((slider_step_x(3, 1) - 113.0).abs() < f32::EPSILON);
        assert!((slider_step_x(3, 2) - 215.0).abs() < f32::EPSILON);
        // Epoch 0 never animates: the knob rests on its step at any t.
        assert!((slider_knob_x(3, 0, 2, 0, 0.0) - 215.0).abs() < f32::EPSILON);
        assert!((slider_knob_x(3, 0, 2, 0, 0.5) - 215.0).abs() < f32::EPSILON);
        // Mid-glide the knob sits halfway between the two centres.
        assert!((slider_knob_x(3, 0, 2, 1, 0.5) - 113.0).abs() < f32::EPSILON);
        assert!((slider_knob_x(3, 2, 0, 1, 0.0) - 215.0).abs() < f32::EPSILON);
        assert!((slider_knob_x(3, 2, 0, 1, 1.0) - 11.0).abs() < f32::EPSILON);
        // The swell peaks mid-glide and is gone at both ends and at rest.
        assert!((slider_knob_size(0, 0.5) - THINKING_KNOB).abs() < f32::EPSILON);
        assert!((slider_knob_size(1, 0.0) - THINKING_KNOB).abs() < f32::EPSILON);
        assert!((slider_knob_size(1, 1.0) - THINKING_KNOB).abs() < 0.01);
        assert!((slider_knob_size(1, 0.5) - THINKING_KNOB * 1.12).abs() < 0.01);
        // The caption is fully opaque at rest and fades in after a change.
        assert_eq!(thinking_caption_opacity(0, 0.0), 1.0);
        assert!((thinking_caption_opacity(1, 0.0) - 0.35).abs() < f32::EPSILON);
        assert!((thinking_caption_opacity(1, 1.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn max_control_glyph_reflects_the_window_state() {
        // Native Windows behaviour: square to maximize, the overlapping
        // restore glyph while maximized.
        assert_eq!(max_icon(false), "square");
        assert_eq!(max_icon(true), "copy");
        // Both glyphs must actually be in the embedded icon set.
        assert!(crate::design::icon::asset("icon/square.svg").is_some());
        assert!(crate::design::icon::asset("icon/copy.svg").is_some());
    }

    #[test]
    fn model_pill_width_depends_on_layout_mode_only() {
        // The pill can never size to its label again: full and compact
        // widths are constants, so model/level changes cannot move the
        // centred header or the menu panel anchored to the pill.
        assert_eq!(pill_w(false), MODEL_PILL_W);
        assert_eq!(pill_w(true), MODEL_PILL_W_COMPACT);
        assert_eq!(MODEL_PILL_W, 248.0);
        assert_eq!(MODEL_PILL_W_COMPACT, 168.0);
        // The compact < full ordering is a compile-time assertion beside
        // the constants, so it is not repeated here.
    }

    #[test]
    fn workspace_name_is_the_checkout_folder() {
        // The status bar's workspace chip names the folder the checkout
        // lives in, matching the folder a file manager would show.
        assert_eq!(
            workspace_name(Some(Path::new("/home/dev/Vibe_Assembly"))),
            Some("Vibe_Assembly".to_string())
        );
        assert_eq!(
            workspace_name(Some(Path::new("projects/Only Shots/"))),
            Some("Only Shots".to_string())
        );
        // No linked repository (or a nameless filesystem root) shows no
        // chip at all rather than a placeholder label.
        assert_eq!(workspace_name(None), None);
        assert_eq!(workspace_name(Some(Path::new("/"))), None);
    }

    #[test]
    fn empty_search_lists_recent_entries_only() {
        let hits = filter_entries(SEARCH_ENTRIES, "");
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|entry| entry.recent));
        assert_eq!(
            hits.len(),
            SEARCH_ENTRIES.iter().filter(|e| e.recent).count()
        );
        assert_eq!(hits.len(), filter_entries(SEARCH_ENTRIES, "   ").len());
    }

    #[test]
    fn search_matches_title_or_meta_and_groups_by_rank() {
        // Two editor-file rows, then the three panels whose blurbs mention files.
        let files = filter_entries(SEARCH_ENTRIES, "FILE");
        assert_eq!(files.len(), 5);
        assert!(files[..2].iter().all(|entry| entry.action.rank() == 1));
        assert!(files[2..].iter().all(|entry| entry.action.rank() == 2));

        let appearance = filter_entries(SEARCH_ENTRIES, "appearance");
        assert_eq!(appearance.len(), 1);
        assert!(matches!(appearance[0].action, SearchAction::Theme));

        let tokens = filter_entries(SEARCH_ENTRIES, "token counts");
        assert_eq!(tokens.len(), 1);
        assert!(matches!(tokens[0].action, SearchAction::Tokens));

        let changes = filter_entries(SEARCH_ENTRIES, "  CHANGES  ");
        assert_eq!(changes.len(), 1);
        assert!(matches!(
            changes[0].action,
            SearchAction::Section(DrawerSection::Changes)
        ));

        let panels = filter_entries(SEARCH_ENTRIES, "panel");
        assert!(panels.len() >= 3);
        let mut ranks = panels.iter().map(|entry| entry.action.rank());
        let mut previous = ranks.next().unwrap();
        for rank in ranks {
            assert!(rank >= previous);
            previous = rank;
        }

        assert!(filter_entries(SEARCH_ENTRIES, "zzz-no-match").is_empty());
    }

    #[test]
    fn search_matches_every_word_across_punctuation() {
        let theme = filter_entries(SEARCH_ENTRIES, "day night");
        assert_eq!(theme.len(), 1);
        assert!(matches!(theme[0].action, SearchAction::Theme));

        let pin = filter_entries(SEARCH_ENTRIES, "pin panel");
        assert_eq!(pin.len(), 1);
        assert!(matches!(pin[0].action, SearchAction::Pin));

        assert!(filter_entries(SEARCH_ENTRIES, "day zzz").is_empty());
    }

    #[test]
    fn search_hides_diffs_the_chat_never_produced() {
        assert!(search_results(SEARCH_ENTRIES, "left_dock", 0).is_empty());
        let hits = search_results(SEARCH_ENTRIES, "left_dock", 6);
        assert_eq!(hits.len(), 1);
        assert!(matches!(
            hits[0].action,
            SearchAction::Change("left_dock.rs")
        ));

        // The recent list must not offer a diff row to a chat without diffs.
        assert!(search_results(SEARCH_ENTRIES, "", 0)
            .iter()
            .all(|entry| !matches!(entry.action, SearchAction::Change(_))));
    }

    #[test]
    fn drawer_reveal_tracks_animation_and_ignores_pre_animation_epoch() {
        assert_eq!(edge_reveal(false, 0, 0.0), 0.0);
        assert_eq!(edge_reveal(true, 0, 1.0), 0.0);
        assert_eq!(edge_reveal(true, 1, 0.0), 0.0);
        assert_eq!(edge_reveal(true, 1, 1.0), 1.0);
        assert_eq!(edge_reveal(false, 1, 1.0), 0.0);
        assert_eq!(edge_reveal(false, 1, 0.0), 1.0);
        assert!((edge_reveal(true, 2, 0.25) - 0.25).abs() < f32::EPSILON);
        assert!((edge_reveal(false, 2, 0.25) - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn context_expand_tracks_hover_and_ignores_pre_animation_epoch() {
        assert_eq!(context_expand(true, 0, 0.5), 0.0);
        assert_eq!(context_expand(false, 0, 0.5), 0.0);
        assert!((context_expand(true, 1, 0.5) - 0.5).abs() < f32::EPSILON);
        assert!((context_expand(false, 1, 0.25) - 0.75).abs() < f32::EPSILON);
        assert_eq!(context_expand(true, 1, 1.5), 1.0);
        assert_eq!(context_expand(false, 1, -0.5), 1.0);
    }

    #[test]
    fn context_span_morphs_from_curl_to_full_circle() {
        assert!((context_span_degrees(0.0) - 126.8).abs() < 0.01);
        assert!((context_span_degrees(1.0) - 360.0).abs() < f32::EPSILON);
        assert!((context_span_degrees(0.5) - 243.4).abs() < 0.01);
        assert!((context_start_degrees(0.0) - (-108.4)).abs() < f32::EPSILON);
        assert!((context_start_degrees(1.0) - (-90.0)).abs() < f32::EPSILON);
        assert!((context_radius(0.0) - 15.8).abs() < f32::EPSILON);
        assert!((context_radius(1.0) - 22.0).abs() < f32::EPSILON);
    }

    #[test]
    fn context_fill_fraction_is_preserved_through_the_morph() {
        // Half full collapsed is half full expanded.
        assert!((context_filled_degrees(0.5, 0.0) - 63.4).abs() < 0.01);
        assert!((context_filled_degrees(0.5, 1.0) - 180.0).abs() < f32::EPSILON);
        assert_eq!(context_filled_degrees(0.0, 1.0), 0.0);
        // Usage over 100% clamps to the full span at any expansion.
        assert!((context_filled_degrees(1.5, 1.0) - 360.0).abs() < f32::EPSILON);
        assert!((context_filled_degrees(1.5, 0.0) - 126.8).abs() < 0.01);
    }

    #[test]
    fn context_ring_kisses_the_blade_edge() {
        let outer_edge = CONTEXT_ARC_CX + CONTEXT_RING_R + CONTEXT_RING_STROKE / 2.0;
        assert!((outer_edge - BLADE_W).abs() < 0.25);
    }

    #[test]
    fn thread_bottom_fade_lands_on_the_panel_bottom_colour() {
        // The halo bug: the thread's bottom fade ended on the panel's bright
        // top colour, which read as a luminous band above the composer. It
        // must land on the panel's bottom stop in both themes, while the
        // relocated halo keeps the bright top colour at the panel's edge.
        assert_ne!(PANEL_DAY_BOTTOM, PANEL_DAY_TOP);
        assert_ne!(PANEL_NIGHT_BOTTOM, PANEL_NIGHT_TOP);
        assert_eq!(panel_bottom_fade(0xFF), veil(panel_bottom_base(), 0xFF));
        assert_ne!(panel_bottom_fade(0xFF), panel_top_fade(0xFF));
        assert_eq!(panel_top_fade(0xFF), veil(panel_top_base(), 0xFF));
    }

    #[test]
    fn context_percent_rounds_and_clamps() {
        assert_eq!(context_percent(0.0), 0);
        assert_eq!(context_percent(0.62), 62);
        assert_eq!(context_percent(1.0), 100);
    }

    #[test]
    fn ellipsize_marks_only_trimmed_labels() {
        assert_eq!(ellipsize("short.rs", 12), "short.rs");
        assert_eq!(ellipsize("exact-fit", 9), "exact-fit");
        assert_eq!(ellipsize("design-preview-glass.png", 14), "design-preview…");
        assert_eq!(ellipsize("éééé", 2), "éé…");
    }

    #[test]
    fn empty_workspace_yields_a_single_fresh_chat() {
        let chats = initial_chats(&None);
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].title, "New chat");
        assert!(matches!(chats[0].kind, ChatKind::New));
    }
}
