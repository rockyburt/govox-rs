//! Everything about the HUD that can be checked without a screen.
//!
//! The overlay is ~800 lines of rendering in `govox-py` of which almost none is
//! tested, and the reason is that it needs a display. So the parts that are
//! really *decisions* — how tall a bar is, which monitor the card belongs to,
//! where it sits under a caret, how far a glide moves in one frame — live here
//! as plain functions over plain numbers, and the drawing code is left with
//! nothing to decide.
//!
//! The ~40 tuning constants are ported verbatim. They are the accumulated
//! result of looking at the thing on a real screen, and none of them is
//! improvable from first principles.
// The renderer that consumes these is the remaining half of M12; until it
// lands most of them are referenced only by the tests below. `allow` rather
// than `expect` because which items count as dead shifts as the drawing code
// arrives, and an unfulfilled expectation would then be a build error that
// says nothing useful.
#![allow(dead_code)]

use std::time::Duration;

/// Toast-card geometry, in logical pixels.
///
/// The card is narrow at idle and widens only while a caption is showing, so it
/// stays unobtrusive the rest of the time.
pub const CARD_WIDTH_IDLE: i32 = 184;
pub const CARD_WIDTH_CAPTION: i32 = 340;
pub const CARD_HEIGHT: i32 = 52;
pub const CARD_RADIUS: f32 = 14.0;
pub const DOT_RADIUS: f32 = 7.0;
pub const MARGIN: i32 = 24;

/// Compact: a floating capsule with a microphone glyph and a live waveform, and
/// no text at all.
///
/// Used while the focused field is itself showing the dictation as preedit —
/// the words are already on screen, so repeating them in the HUD is noise. This
/// is the shape macOS Dictation uses: a small pill near the insertion point
/// that says "listening, and hearing you", nothing more.
pub const PILL_WIDTH: i32 = 171;
pub const PILL_HEIGHT: i32 = 96;

/// The card floats over applications govox knows nothing about, so it cannot
/// rely on contrast with any particular background. It carries both edges: a
/// soft dark halo, which separates it from light backgrounds, and a bright rim,
/// which separates it from dark ones. Either alone disappears against
/// something — a white border is invisible on white, a shadow invisible on
/// black.
///
/// The halo is drawn *inside* the window, so these pixels are reserved for it
/// and the visible card is inset by this much on every side.
pub const HALO_PAD: f32 = 4.0;
pub const HALO_STEPS: u32 = 5;

/// Microphone glyph, drawn rather than shipped as an asset.
///
/// The body must be clearly taller than it is wide: at anything near square, a
/// capsule with a half-width corner radius renders as a plain circle, and the
/// glyph reads as a face rather than a microphone.
pub const MIC_WIDTH: f32 = 16.5;
pub const MIC_BODY_HEIGHT: f32 = 26.0;
pub const MIC_CRADLE_RADIUS: f32 = 12.9;
pub const MIC_STEM: f32 = 6.9;

/// Waveform bars: how many, how wide, how far apart, and the height they span
/// between silence and a full-scale signal.
pub const BAR_COUNT: usize = 4;
pub const BAR_WIDTH: f32 = 6.0;
pub const BAR_GAP: f32 = 7.5;
pub const BAR_MIN_HEIGHT: f32 = 6.0;
pub const BAR_MAX_HEIGHT: f32 = 60.0;

/// Gap between the microphone and the waveform. Kept tight so the two read as
/// one control rather than as two things at opposite ends of a slab.
pub const PILL_GAP: f32 = 19.5;

/// Each bar reacts to a different fraction of the level, so the group moves
/// like a waveform instead of a single block rising and falling.
pub const BAR_RESPONSE: [f32; BAR_COUNT] = [0.55, 1.0, 0.80, 0.40];

/// Speech spends most of its time in the bottom third of the meter, so a linear
/// mapping leaves the bars almost still: rendered side by side, levels 0.0 and
/// 0.1 were indistinguishable and 0.2 barely moved. Raising the level to a
/// power below 1 expands that crowded low end — 0.1 becomes 0.29, 0.2 becomes
/// 0.42 — which is what makes ordinary speech visibly drive the waveform.
pub const LEVEL_GAMMA: f32 = 0.55;

/// Headroom so the loudest bars reach full height without two of them pegging
/// there together, which would flatten the waveform at exactly the moment it
/// should be most animated.
pub const LEVEL_HEADROOM: f32 = 1.15;

/// Animation: one shared tick drives the fade and the glide, so the pill floats
/// to a new caret position instead of teleporting to it.
pub const ANIM_INTERVAL_MS: u64 = 16;
pub const FADE_STEP: f32 = 0.14;
pub const GLIDE_FACTOR: f32 = 0.28;
pub const GLIDE_SNAP_PX: f32 = 1.0;

/// How long to stay invisible waiting for a caret rectangle before giving up
/// and showing in the corner.
///
/// The input method's client reports the caret a few milliseconds after the
/// engine activates, so this is generously long; it is a backstop for clients
/// that never report at all, and short enough that a user who is already
/// speaking does not notice the card is late.
pub const ANCHOR_WAIT_MS: u64 = 250;

/// How long a decode must have been running before the card says so.
///
/// Most streaming decodes on a GPU finish well inside this, and an indicator
/// that flashed on for every one of them would strobe at the decode rate —
/// noise that says nothing. Past it, the level feed has visibly stopped, and
/// that is the moment a held meter starts to read as a hung HUD.
pub const BUSY_SHOW_DELAY_MS: u64 = 120;

/// One pass of the busy sweep across the meter track, and the band's width.
pub const BUSY_SWEEP_PERIOD_MS: u64 = 900;
pub const BUSY_SWEEP_WIDTH: f32 = 16.0;

/// At most this many protocol lines are handled between two frames.
///
/// A decode holds the daemon's frame loop, and when it returns the frames it
/// queued are all sent at once. Handling the backlog to the end before drawing
/// again is what made the card stall *after* a decode as well as during it; a
/// bound keeps the animation running through the drain. Generous, because the
/// lines are cheap and a backlog longer than this is rare.
pub const MAX_COMMANDS_PER_FRAME: usize = 64;

/// Caret-marker geometry. The reported rectangle can be zero pixels wide, so
/// the drawn box has a floor, and the crosshair arms extend outside it.
pub const MARKER_MIN_W: i32 = 3;
pub const MARKER_MIN_H: i32 = 8;
pub const MARKER_ARM: i32 = 10;

/// Gap between the caret's baseline and the card when anchored beneath it.
pub const CARET_GAP: i32 = 6;

pub const LABEL: &str = "Recording";
pub const PULSE_INTERVAL_MS: u64 = 650;

/// Level-meter bar geometry, sitting just right of the record dot.
pub const METER_WIDTH: f32 = 50.0;
pub const METER_HEIGHT: f32 = 6.0;
pub const METER_GAP: f32 = 10.0;

/// A rectangle in screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Does this rectangle contain the point?
    ///
    /// Half-open on the far edges, matching the monitor-geometry test the
    /// reference does inline: a point on the right or bottom edge belongs to
    /// the next monitor along, not this one.
    #[must_use]
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// The overlap of two rectangles, or `None` if they do not meet.
    ///
    /// `None` rather than a zero-sized rectangle: a card placed inside an empty
    /// area is nonsense, and the caller has a sensible fallback for "these do
    /// not overlap" that it does not have for "this area is 0 px wide".
    #[must_use]
    pub const fn intersect(&self, other: Self) -> Option<Self> {
        let x = if self.x > other.x { self.x } else { other.x };
        let y = if self.y > other.y { self.y } else { other.y };
        let right = {
            let a = self.x + self.width;
            let b = other.x + other.width;
            if a < b { a } else { b }
        };
        let bottom = {
            let a = self.y + self.height;
            let b = other.y + other.height;
            if a < b { a } else { b }
        };
        if right <= x || bottom <= y {
            return None;
        }
        Some(Self::new(x, y, right - x, bottom - y))
    }
}

/// The X11 resource-manager DPI that means "no scaling".
///
/// X has always defined 96 as the unscaled default, and mutter derives the
/// value it publishes from that same base.
pub const BASE_DPI: i32 = 96;

/// The largest XWayland buffer scale worth believing.
///
/// XWayland scales are small integers. A larger number is a misread resource or
/// a hand-set font DPI, and acting on it would throw the card off screen.
const MAX_SCALE: i32 = 4;

/// How many X11 pixels there are per logical pixel.
///
/// The overlay lives in two coordinate spaces at once and, until this existed,
/// silently assumed they were one. It places its own window through X11, but
/// the caret rectangle it is given arrives from IBus in *logical* Wayland
/// coordinates. With `xwayland-native-scaling` enabled — mutter's default way
/// of keeping X11 clients sharp under fractional scaling — XWayland hands X
/// clients a coordinate space that is an integer multiple of the logical one.
///
/// Measured on a three-monitor 4K desk at fractional scale 1.25: the logical
/// desktop is 7872x3072 and `xdpyinfo` reports 15744x6144, exactly twice. A
/// caret on the middle monitor then hit-tests as being on the left one, so
/// `caret_position` either placed the card on the wrong display or, via its
/// `monitor.contains` guard, declined to place it at all.
///
/// `Xft.dpi` is the signal used because it needs nothing but the X connection
/// the overlay already holds. mutter publishes `96 * scale` there for exactly
/// this class of client, and on an unscaled session it is either absent or 96 —
/// both of which mean 1.
///
/// Only exact multiples of the base are accepted. `Xft.dpi` is nominally a
/// *font* hint, and a user may have set it by hand to something like 110 to
/// make text bigger; that says nothing about XWayland's buffer scale, and
/// scaling the caret by 1.15 would move the card for no reason. Demanding an
/// exact multiple keeps the hand-tuned case at 1, which is the safe answer.
#[must_use]
pub fn xwayland_scale(xft_dpi: Option<i32>) -> i32 {
    let Some(dpi) = xft_dpi else { return 1 };
    if dpi <= 0 || dpi % BASE_DPI != 0 {
        return 1;
    }
    (dpi / BASE_DPI).clamp(1, MAX_SCALE)
}

/// Which coordinate space an anchor arrived in.
///
/// GNOME Shell reports native Wayland clients' carets in logical pixels; an X11
/// client under XWayland reports in the X server's root coordinates, which are
/// already the space this window is placed in. Scaling the second kind sends a
/// caret off every monitor: measured 2026-12-16, work Claude Desktop under X11
/// reported `(9264, 2906)`, inside its own window, and doubled that is
/// `(18528, 5812)` — nowhere — so the card fell back to its corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    Logical,
    X11,
}

/// A caret rectangle and the space it was reported in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub rect: Rect,
    pub space: Space,
}

impl Anchor {
    #[must_use]
    pub const fn logical(rect: Rect) -> Self {
        Self {
            rect,
            space: Space::Logical,
        }
    }

    #[must_use]
    pub const fn x11(rect: Rect) -> Self {
        Self {
            rect,
            space: Space::X11,
        }
    }
}

/// The anchor in the X11 space the window is placed in.
///
/// Only a logical anchor is scaled; an X11 one is there already.
#[must_use]
pub fn anchor_to_x11(anchor: Anchor, scale: i32) -> Rect {
    match anchor.space {
        Space::Logical => logical_to_x11(anchor.rect, scale),
        Space::X11 => anchor.rect,
    }
}

/// Convert a logical rectangle into the X11 space the window is placed in.
///
/// A scale of 1 is the identity, which is the whole of an unscaled session and
/// every session before this function existed.
#[must_use]
pub fn logical_to_x11(rect: Rect, scale: i32) -> Rect {
    if scale <= 1 {
        return rect;
    }
    Rect::new(
        rect.x.saturating_mul(scale),
        rect.y.saturating_mul(scale),
        rect.width.saturating_mul(scale),
        rect.height.saturating_mul(scale),
    )
}

/// The part of `monitor` a card may actually occupy.
///
/// X11 reports monitors as their full physical rectangle, which takes no notice
/// of panels and docks. On GNOME the top bar is 45 px tall on the reference
/// machine, and the card is placed at `monitor.y + MARGIN` = 24 — so the top
/// 21 px of a 52 px card sat *underneath the panel*. Nothing in the geometry
/// knew the panel existed.
///
/// `_NET_WORKAREA` is the freedesktop answer to that, and intersecting with it
/// fixes the corner and the caret paths together, because both are placed
/// against this same rectangle.
///
/// Two deliberate fallbacks, both to the untrimmed monitor:
///
/// * **No property.** Not every environment sets one, and a card in a slightly
///   wrong place beats no card at all.
/// * **No overlap.** `_NET_WORKAREA` is a single screen-wide rectangle rather
///   than one per monitor, so on a multi-head setup it can miss a monitor
///   entirely — a portrait display below the primary, for instance. Trimming to
///   an empty area would put the card nowhere.
#[must_use]
pub fn usable_area(monitor: Rect, work_area: Option<Rect>) -> Rect {
    work_area
        .and_then(|area| monitor.intersect(area))
        .unwrap_or(monitor)
}

/// Which corner the card sits in when there is no caret to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corner {
    pub right: bool,
    pub bottom: bool,
}

impl Corner {
    /// Parse `top-left` / `top-right` / `bottom-left` / `bottom-right`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "top-left" => Some(Self {
                right: false,
                bottom: false,
            }),
            "top-right" => Some(Self {
                right: true,
                bottom: false,
            }),
            "bottom-left" => Some(Self {
                right: false,
                bottom: true,
            }),
            "bottom-right" => Some(Self {
                right: true,
                bottom: true,
            }),
            _ => None,
        }
    }
}

/// How tall one waveform bar should be, as a fraction of its travel.
///
/// Pulled out of the drawing code because it is the whole feel of the meter and
/// the only part of it that can be checked without a screen.
#[must_use]
pub fn bar_scale(level: f32, response: f32) -> f32 {
    let expanded = level.max(0.0).powf(LEVEL_GAMMA);
    (expanded * response * LEVEL_HEADROOM).clamp(0.0, 1.0)
}

/// The card's size for the current mode.
///
/// Compact wins over everything: it means "there is nothing to show".
#[must_use]
pub fn card_size(compact: bool, has_caption: bool) -> (i32, i32) {
    if compact {
        return (PILL_WIDTH, PILL_HEIGHT);
    }
    let width = if has_caption {
        CARD_WIDTH_CAPTION
    } else {
        CARD_WIDTH_IDLE
    };
    (width, CARD_HEIGHT)
}

/// Where the card goes when it sits in its configured corner.
#[must_use]
pub fn corner_position(monitor: Rect, card: (i32, i32), corner: Corner) -> (i32, i32) {
    let (width, height) = card;
    let x = monitor.x
        + if corner.right {
            monitor.width - width - MARGIN
        } else {
            MARGIN
        };
    let y = monitor.y
        + if corner.bottom {
            monitor.height - height - MARGIN
        } else {
            MARGIN
        };
    (x, y)
}

/// Where the card goes beneath a caret, or `None` if the rectangle is unusable.
///
/// Clients are inconsistent about this: some never report, some report zeroes,
/// and some report coordinates in a space that does not match the X11 geometry
/// the overlay is positioned in. Rather than trust it, the rectangle is checked
/// against the monitor it claims to be on and rejected if it does not land
/// there — **a HUD in the wrong place is worse than one in a predictable
/// corner**.
///
/// `monitor` decides whether the caret belongs here; `usable` decides where the
/// card may go. They are separate arguments because they answer different
/// questions and the trimmed rectangle is the wrong answer to the first: a
/// caret reported inside the panel's strip is still on that monitor, and
/// testing it against the work area would reject a perfectly good caret and
/// send the card to the corner. Pass the same rectangle twice where there is no
/// work area to speak of.
#[must_use]
pub fn caret_position(
    caret: Rect,
    monitor: Rect,
    usable: Rect,
    card: (i32, i32),
) -> Option<(i32, i32)> {
    if !monitor.contains(caret.x, caret.y) {
        return None;
    }
    let (card_w, card_h) = card;

    // Below the caret, unless that would run off the bottom, in which case flip
    // above it — the same rule a candidate window follows.
    let mut y = caret.y + caret.height.max(0) + CARET_GAP;
    if y + card_h > usable.y + usable.height {
        y = caret.y - card_h - CARET_GAP;
    }
    let x = caret.x.clamp(usable.x, usable.x + usable.width - card_w);
    let y = y.clamp(usable.y, usable.y + usable.height - card_h);
    Some((x, y))
}

/// The monitor a point falls on, if any.
#[must_use]
pub fn monitor_at(monitors: &[Rect], x: i32, y: i32) -> Option<Rect> {
    monitors.iter().copied().find(|m| m.contains(x, y))
}

/// One frame of the fade.
///
/// Returns the new opacity and whether it is still moving.
#[must_use]
pub fn fade_step(opacity: f32, target: f32) -> (f32, bool) {
    if (opacity - target).abs() > 0.01 {
        let step = if target > opacity {
            FADE_STEP
        } else {
            -FADE_STEP
        };
        ((opacity + step).clamp(0.0, 1.0), true)
    } else {
        (target, false)
    }
}

/// Whether the busy indicator should be showing, `running` into a decode.
///
/// `None` is no decode at all.
#[must_use]
pub fn busy_target(running: Option<Duration>) -> f32 {
    match running {
        Some(elapsed) if elapsed >= Duration::from_millis(BUSY_SHOW_DELAY_MS) => 1.0,
        _ => 0.0,
    }
}

/// Where the sweep is in its pass, 0..1, `elapsed` into the decode.
#[must_use]
pub fn sweep_phase(elapsed: Duration) -> f32 {
    let period = u128::from(BUSY_SWEEP_PERIOD_MS);
    (elapsed.as_millis() % period) as f32 / period as f32
}

/// The visible part of the sweep's band on a track `track` pixels wide, as an
/// offset from the track's start and a width, or `None` when it is off the
/// track entirely.
///
/// The band enters from the left and leaves at the right, so a pass reads as
/// motion through the meter rather than a block blinking at one end.
#[must_use]
pub fn sweep_span(phase: f32, track: f32) -> Option<(f32, f32)> {
    let travel = track + BUSY_SWEEP_WIDTH;
    let start = phase.clamp(0.0, 1.0) * travel - BUSY_SWEEP_WIDTH;
    let left = start.max(0.0);
    let right = (start + BUSY_SWEEP_WIDTH).min(track);
    (right - left > 0.5).then_some((left, right - left))
}

/// One bar's height, 0..1, in the pill's busy ripple.
///
/// A wave travels left to right across the bars, twice per sweep period, and
/// stays low — between a fifth and a half of full height — so it reads as
/// "working" rather than as loud speech.
#[must_use]
pub fn ripple_scale(phase: f32, index: usize) -> f32 {
    let offset = index as f32 / BAR_COUNT as f32;
    let wave = (std::f32::consts::TAU * (phase * 2.0 - offset)).sin();
    0.2 + 0.3 * (0.5 + 0.5 * wave)
}

/// One frame of the glide.
///
/// Returns the new position and whether it is still moving. Within
/// [`GLIDE_SNAP_PX`] it lands exactly, so the card does not creep for ever by
/// ever-smaller fractions of a pixel.
#[must_use]
pub fn glide_step(current: (f32, f32), target: (i32, i32)) -> ((f32, f32), bool) {
    let dx = target.0 as f32 - current.0;
    let dy = target.1 as f32 - current.1;
    if dx.abs() > GLIDE_SNAP_PX || dy.abs() > GLIDE_SNAP_PX {
        (
            (current.0 + dx * GLIDE_FACTOR, current.1 + dy * GLIDE_FACTOR),
            true,
        )
    } else {
        ((target.0 as f32, target.1 as f32), false)
    }
}

/// The marker window's outer size and origin for a reported caret rectangle.
///
/// A reported caret is often zero or one pixel wide — Chrome reports 0 where
/// GTK reports 11 — so the drawn box is widened to stay visible while keeping
/// its top-left exactly on the reported point.
#[must_use]
pub fn marker_geometry(caret: Rect) -> Rect {
    let width = caret.width.max(MARKER_MIN_W);
    let height = caret.height.max(MARKER_MIN_H);
    Rect::new(
        caret.x - MARKER_ARM,
        caret.y - MARKER_ARM,
        width + 2 * MARKER_ARM,
        height + 2 * MARKER_ARM,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- the meter's feel ---------------------------------------------------

    #[test]
    fn the_gamma_curve_expands_the_quiet_end_where_speech_lives() {
        // The numbers named in the constant's comment, which is the whole
        // justification for the curve existing. Ordinary speech sits in the
        // bottom third, and a linear mapping left the bars visibly still.
        let expand = |level: f32| bar_scale(level, 1.0) / LEVEL_HEADROOM;
        assert!((expand(0.1) - 0.29).abs() < 0.01, "{}", expand(0.1));
        assert!((expand(0.2) - 0.42).abs() < 0.01, "{}", expand(0.2));
    }

    #[test]
    fn silence_is_flat_and_a_full_signal_is_capped() {
        assert_eq!(bar_scale(0.0, 1.0), 0.0);
        assert_eq!(bar_scale(1.0, 1.0), 1.0, "headroom must not overflow");
        // Negative levels cannot arrive from the daemon, but a clamp here is
        // cheaper than a NaN from powf on a negative base.
        assert_eq!(bar_scale(-1.0, 1.0), 0.0);
    }

    #[test]
    fn an_absent_or_unscaled_dpi_means_one() {
        assert_eq!(xwayland_scale(None), 1, "no resource set");
        assert_eq!(xwayland_scale(Some(96)), 1, "the unscaled default");
    }

    #[test]
    fn the_measured_desk_reports_two() {
        // Three 4K monitors at fractional 1.25: mutter publishes 192, and the
        // X11 screen measured exactly twice the logical desktop.
        assert_eq!(xwayland_scale(Some(192)), 2);
    }

    #[test]
    fn a_hand_set_font_dpi_is_ignored() {
        // Xft.dpi is a font hint first. Someone enlarging text to 110 or 144
        // has said nothing about XWayland's buffer scale, and moving the card
        // on that basis would be acting on the wrong signal.
        assert_eq!(xwayland_scale(Some(110)), 1);
        assert_eq!(
            xwayland_scale(Some(144)),
            1,
            "1.5x is not an XWayland scale"
        );
    }

    #[test]
    fn nonsense_cannot_throw_the_card_off_screen() {
        assert_eq!(xwayland_scale(Some(0)), 1);
        assert_eq!(xwayland_scale(Some(-192)), 1);
        assert_eq!(xwayland_scale(Some(96 * 99)), 4, "clamped, not believed");
    }

    #[test]
    fn scaling_by_one_leaves_a_rectangle_alone() {
        let r = Rect::new(746, 1263, 10, 22);
        assert_eq!(logical_to_x11(r, 1), r);
        assert_eq!(logical_to_x11(r, 0), r, "a bad scale is not a shrink");
    }

    #[test]
    fn a_logged_caret_lands_where_x11_expects_it() {
        // The rectangle IBus actually reported on the reference desk. A 22px
        // caret is a logical-pixel text cursor; in the doubled space it is 44.
        let caret = Rect::new(746, 1263, 10, 22);
        assert_eq!(logical_to_x11(caret, 2), Rect::new(1492, 2526, 20, 44));
    }

    #[test]
    fn an_x11_caret_is_placed_where_it_was_reported() {
        // The caret IBus reported on 2026-12-16 from work Claude Desktop under
        // X11, on the two-monitor 4K desk at 1.25 (X11 root 12288x3456). It
        // lies inside that window on DP-1, the right-hand monitor.
        let dp2 = Rect::new(0, 0, 6144, 3456);
        let dp1 = Rect::new(6144, 0, 6144, 3456);
        let monitors = [dp2, dp1];
        let caret = Rect::new(9264, 2906, 0, 36);

        // The bug: treated as logical and doubled, it is on no monitor, so the
        // card had nowhere to go but its corner.
        let doubled = anchor_to_x11(Anchor::logical(caret), 2);
        assert_eq!(doubled, Rect::new(18528, 5812, 0, 72));
        assert_eq!(monitor_at(&monitors, doubled.x, doubled.y), None);

        // Known to be X11, it is left alone and lands on DP-1, and the card
        // has somewhere beneath it to go.
        let placed = anchor_to_x11(Anchor::x11(caret), 2);
        assert_eq!(placed, caret, "an X11 caret is not scaled");
        assert_eq!(monitor_at(&monitors, placed.x, placed.y), Some(dp1));
        assert!(caret_position(placed, dp1, dp1, card_size(true, false)).is_some());
    }

    #[test]
    fn a_logical_caret_is_still_scaled() {
        // The case the Nov 2 fix was for must not regress.
        let caret = Rect::new(4000, 800, 10, 22);
        assert_eq!(
            anchor_to_x11(Anchor::logical(caret), 2),
            Rect::new(8000, 1600, 20, 44)
        );
        assert_eq!(anchor_to_x11(Anchor::x11(caret), 2), caret);
    }

    #[test]
    fn scaling_moves_a_caret_onto_the_monitor_it_belongs_to() {
        // The bug, as a test. DP-1 is the middle monitor: logical x 3072..6144,
        // which X11 presents as 6144..12288. A caret logically on DP-1 falls
        // inside DP-2's X11 rectangle unless it is scaled first.
        let dp2 = Rect::new(0, 0, 6144, 3456);
        let dp1 = Rect::new(6144, 0, 6144, 3456);
        let caret = Rect::new(4000, 800, 10, 22);

        let monitors = [dp2, dp1];
        assert_eq!(
            monitor_at(&monitors, caret.x, caret.y),
            Some(dp2),
            "unscaled, the caret is read as being on the wrong monitor"
        );

        let scaled = logical_to_x11(caret, 2);
        assert_eq!(
            monitor_at(&monitors, scaled.x, scaled.y),
            Some(dp1),
            "scaled, it lands on the monitor it is really on"
        );
    }

    #[test]
    fn the_bars_do_not_move_together() {
        // Four bars moving by different amounts read as a voice; one meter
        // reads as a progress bar. If every response were equal the waveform
        // would be a single block rising and falling.
        let heights: Vec<f32> = BAR_RESPONSE.iter().map(|r| bar_scale(0.5, *r)).collect();
        let first = heights[0];
        assert!(
            heights.iter().any(|h| (h - first).abs() > 0.05),
            "{heights:?}"
        );
    }

    #[test]
    fn headroom_lets_the_loudest_bar_peg_before_the_quietest() {
        // The point of the headroom: at a loud-but-not-maximal level the
        // strongest bar is already at full height while the others are not,
        // so the waveform stays animated instead of flattening.
        assert_eq!(bar_scale(0.9, 1.0), 1.0);
        assert!(bar_scale(0.9, 0.40) < 1.0);
    }

    // --- sizing -------------------------------------------------------------

    #[test]
    fn compact_beats_a_caption() {
        // Compact means "the field is already showing the words", so a caption
        // that arrived first must not widen the pill back into a card.
        assert_eq!(card_size(true, true), (PILL_WIDTH, PILL_HEIGHT));
        assert_eq!(card_size(true, false), (PILL_WIDTH, PILL_HEIGHT));
        assert_eq!(card_size(false, true), (CARD_WIDTH_CAPTION, CARD_HEIGHT));
        assert_eq!(card_size(false, false), (CARD_WIDTH_IDLE, CARD_HEIGHT));
    }

    // --- placement ----------------------------------------------------------

    fn monitor() -> Rect {
        Rect::new(0, 0, 1920, 1080)
    }

    #[test]
    fn each_corner_insets_from_its_own_edges() {
        let card = (CARD_WIDTH_IDLE, CARD_HEIGHT);
        let at = |name: &str| corner_position(monitor(), card, Corner::parse(name).unwrap());
        assert_eq!(at("top-left"), (MARGIN, MARGIN));
        assert_eq!(at("top-right"), (1920 - CARD_WIDTH_IDLE - MARGIN, MARGIN));
        assert_eq!(at("bottom-left"), (MARGIN, 1080 - CARD_HEIGHT - MARGIN));
        assert_eq!(
            at("bottom-right"),
            (1920 - CARD_WIDTH_IDLE - MARGIN, 1080 - CARD_HEIGHT - MARGIN)
        );
    }

    // --- work area ----------------------------------------------------------

    /// The reported bug, with the reporter's real numbers.
    ///
    /// `_NET_WORKAREA` on that machine is `y = 45`, so the GNOME top bar is
    /// 45 px. Placing at `monitor.y + MARGIN` = 24 put the top 21 px of a
    /// 52 px card underneath the panel — about 40% of it.
    #[test]
    fn a_top_corner_clears_the_gnome_panel() {
        let card = (CARD_WIDTH_IDLE, CARD_HEIGHT);
        let screen = Rect::new(0, 0, 3840, 2160);
        let work = Rect::new(0, 45, 3840, 2115);
        let corner = Corner::parse("top-right").unwrap();

        let (_, before) = corner_position(screen, card, corner);
        assert_eq!(before, MARGIN, "the old behaviour, for contrast");
        assert!(before < 45, "the card started inside the 45px panel");

        let (_, after) = corner_position(usable_area(screen, Some(work)), card, corner);
        assert_eq!(after, 45 + MARGIN);
        assert!(after >= 45, "the whole card must clear the panel");
    }

    #[test]
    fn a_bottom_corner_is_unaffected_by_a_top_panel() {
        let card = (CARD_WIDTH_IDLE, CARD_HEIGHT);
        let screen = Rect::new(0, 0, 3840, 2160);
        let work = Rect::new(0, 45, 3840, 2115);
        let corner = Corner::parse("bottom-right").unwrap();
        // 45 + 2115 == 2160: the bottom edge did not move, so neither does the
        // card. This is why "bottom-right" was a usable workaround.
        assert_eq!(
            corner_position(usable_area(screen, Some(work)), card, corner),
            corner_position(screen, card, corner)
        );
    }

    /// `_NET_WORKAREA` is one screen-wide rectangle, not one per monitor, so on
    /// a multi-head layout it can miss a monitor entirely. Trimming to an empty
    /// area would place the card nowhere.
    #[test]
    fn a_monitor_outside_the_work_area_keeps_its_full_rectangle() {
        let below = Rect::new(0, 2160, 1920, 1080);
        let work = Rect::new(0, 45, 3840, 2115);
        assert_eq!(usable_area(below, Some(work)), below);
    }

    #[test]
    fn a_missing_work_area_changes_nothing() {
        assert_eq!(usable_area(monitor(), None), monitor());
    }

    #[test]
    fn intersect_is_none_when_the_rectangles_only_touch() {
        // Half-open, like `contains`: a shared edge is not an overlap.
        let left = Rect::new(0, 0, 100, 100);
        let right = Rect::new(100, 0, 100, 100);
        assert_eq!(left.intersect(right), None);
        assert_eq!(
            left.intersect(Rect::new(50, 50, 100, 100)),
            Some(Rect::new(50, 50, 50, 50))
        );
    }

    /// The caret path is placed against the same rectangle, so it clears the
    /// panel too — a caret near the top of the screen used to put the card
    /// under it.
    #[test]
    fn the_caret_path_also_clears_the_panel() {
        let card = (CARD_WIDTH_CAPTION, CARD_HEIGHT);
        let screen = Rect::new(0, 0, 3840, 2160);
        let work = Rect::new(0, 45, 3840, 2115);
        // A caret high enough that the card would flip above it and land in
        // the panel strip.
        let caret = Rect::new(600, 20, 2, 24);
        let (_, y) = caret_position(caret, screen, usable_area(screen, Some(work)), card)
            .expect("the caret is on this monitor");
        assert!(y >= 45, "card at y={y} is under the 45px panel");
    }

    #[test]
    fn a_corner_on_a_second_monitor_is_relative_to_that_monitor() {
        // The bug this guards: treating monitor-local geometry as global put
        // the card at a height that existed on neither screen.
        let right_hand = Rect::new(1920, 0, 1080, 1920);
        let card = (CARD_WIDTH_IDLE, CARD_HEIGHT);
        let corner = Corner::parse("top-left").unwrap();
        assert_eq!(
            corner_position(right_hand, card, corner),
            (1920 + MARGIN, MARGIN)
        );
    }

    #[test]
    fn the_card_sits_just_below_the_caret() {
        let caret = Rect::new(400, 300, 11, 26);
        let card = (PILL_WIDTH, PILL_HEIGHT);
        assert_eq!(
            caret_position(caret, monitor(), monitor(), card),
            Some((400, 300 + 26 + CARET_GAP))
        );
    }

    #[test]
    fn a_caret_near_the_bottom_flips_the_card_above_it() {
        // The same rule a candidate window follows. Without it the card is
        // clamped to the screen edge and covers the text being dictated.
        let caret = Rect::new(400, 1040, 11, 26);
        let card = (PILL_WIDTH, PILL_HEIGHT);
        let (_, y) = caret_position(caret, monitor(), monitor(), card).unwrap();
        assert!(y < 1040, "should be above the caret, got {y}");
        assert_eq!(y, 1040 - PILL_HEIGHT - CARET_GAP);
    }

    #[test]
    fn a_caret_near_the_right_edge_keeps_the_whole_card_on_screen() {
        let caret = Rect::new(1900, 300, 11, 26);
        let card = (PILL_WIDTH, PILL_HEIGHT);
        let (x, _) = caret_position(caret, monitor(), monitor(), card).unwrap();
        assert_eq!(x, 1920 - PILL_WIDTH);
    }

    #[test]
    fn a_caret_that_is_not_on_the_monitor_is_refused() {
        // The load-bearing check. Some clients report coordinates in a space
        // that has nothing to do with X11's, and a HUD in the wrong place is
        // worse than one in a predictable corner — so this returns None and
        // the caller falls back rather than clamping nonsense onto a screen.
        let caret = Rect::new(9000, 9000, 11, 26);
        assert_eq!(
            caret_position(caret, monitor(), monitor(), (PILL_WIDTH, PILL_HEIGHT)),
            None
        );
    }

    #[test]
    fn monitors_do_not_both_claim_a_shared_edge() {
        // Half-open bounds: the pixel column at x=1920 belongs to the right
        // monitor alone, or a caret there would resolve to whichever monitor
        // the X server happened to list first.
        let monitors = [Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1080, 1920)];
        assert_eq!(monitor_at(&monitors, 1919, 10), Some(monitors[0]));
        assert_eq!(monitor_at(&monitors, 1920, 10), Some(monitors[1]));
        assert_eq!(monitor_at(&monitors, -1, 10), None);
    }

    // --- animation ----------------------------------------------------------

    #[test]
    fn a_short_decode_never_shows_the_busy_indicator() {
        assert_eq!(busy_target(None), 0.0);
        assert_eq!(busy_target(Some(Duration::from_millis(0))), 0.0);
        assert_eq!(
            busy_target(Some(Duration::from_millis(BUSY_SHOW_DELAY_MS - 1))),
            0.0
        );
        assert_eq!(
            busy_target(Some(Duration::from_millis(BUSY_SHOW_DELAY_MS))),
            1.0
        );
        assert_eq!(busy_target(Some(Duration::from_secs(3))), 1.0);
    }

    #[test]
    fn the_sweep_phase_wraps_once_per_period() {
        assert_eq!(sweep_phase(Duration::ZERO), 0.0);
        let half = sweep_phase(Duration::from_millis(BUSY_SWEEP_PERIOD_MS / 2));
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert_eq!(
            sweep_phase(Duration::from_millis(BUSY_SWEEP_PERIOD_MS)),
            0.0
        );
    }

    #[test]
    fn the_sweep_enters_on_the_left_crosses_and_leaves_on_the_right() {
        // At the very start and end of a pass the band is off the track, so
        // the wrap from one pass to the next is not a visible jump.
        assert_eq!(sweep_span(0.0, METER_WIDTH), None);
        assert_eq!(sweep_span(1.0, METER_WIDTH), None);

        let mut last = -1.0;
        for step in 1..20 {
            let phase = step as f32 / 20.0;
            if let Some((left, width)) = sweep_span(phase, METER_WIDTH) {
                assert!(left >= 0.0 && left + width <= METER_WIDTH + 0.001);
                assert!(width <= BUSY_SWEEP_WIDTH + 0.001);
                assert!(left >= last, "the band moved backwards at {phase}");
                last = left;
            }
        }
        let (_, mid) = sweep_span(0.5, METER_WIDTH).expect("on the track mid-pass");
        assert!(
            (mid - BUSY_SWEEP_WIDTH).abs() < 0.001,
            "full width mid-pass"
        );
    }

    #[test]
    fn the_ripple_stays_low_and_differs_bar_to_bar() {
        for step in 0..40 {
            let phase = step as f32 / 40.0;
            for index in 0..BAR_COUNT {
                let scale = ripple_scale(phase, index);
                assert!((0.2..=0.5).contains(&scale), "{scale} at {phase}/{index}");
            }
        }
        // A wave, not a pulse: at any instant the bars are not all equal.
        let heights: Vec<f32> = (0..BAR_COUNT).map(|i| ripple_scale(0.1, i)).collect();
        assert!(heights.windows(2).any(|w| (w[0] - w[1]).abs() > 0.05));
    }

    #[test]
    fn a_fade_reaches_its_target_and_then_reports_settled() {
        let mut opacity = 0.0;
        let mut frames = 0;
        loop {
            let (next, busy) = fade_step(opacity, 1.0);
            opacity = next;
            frames += 1;
            if !busy {
                break;
            }
            assert!(frames < 100, "the fade never settled");
        }
        assert_eq!(opacity, 1.0);
        // ~8 frames at 16 ms is about an eighth of a second: quick enough not
        // to feel laggy, slow enough to read as floating in rather than
        // snapping into existence.
        assert!((6..=10).contains(&frames), "{frames} frames");
    }

    #[test]
    fn a_glide_lands_exactly_rather_than_creeping_for_ever() {
        // Geometric approach never *arrives*; without the snap the card would
        // keep moving by ever-smaller fractions and the animation timer would
        // never stop, which is a permanent 60 Hz wakeup for nothing.
        let mut position = (0.0_f32, 0.0_f32);
        let mut frames = 0;
        loop {
            let (next, busy) = glide_step(position, (500, 300));
            position = next;
            frames += 1;
            if !busy {
                break;
            }
            assert!(frames < 200, "the glide never settled");
        }
        assert_eq!(position, (500.0, 300.0));
    }

    #[test]
    fn a_glide_already_at_its_target_does_no_work() {
        let (position, busy) = glide_step((100.0, 100.0), (100, 100));
        assert!(!busy);
        assert_eq!(position, (100.0, 100.0));
    }

    // --- the caret marker ---------------------------------------------------

    #[test]
    fn a_zero_width_caret_still_draws_a_findable_marker() {
        // Chrome reports width 0 where GTK reports 11. The box is widened to
        // stay visible while its top-left stays exactly on the reported point.
        let marker = marker_geometry(Rect::new(400, 300, 0, 0));
        assert_eq!(marker.x, 400 - MARKER_ARM);
        assert_eq!(marker.y, 300 - MARKER_ARM);
        assert_eq!(marker.width, MARKER_MIN_W + 2 * MARKER_ARM);
        assert_eq!(marker.height, MARKER_MIN_H + 2 * MARKER_ARM);
    }
}
