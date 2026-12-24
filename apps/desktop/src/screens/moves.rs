//! The moves between screens: a port of `shell/RouteTransition.tsx`, `encore.css` (`.enc-screen-in`, `.enc-leaving`),
//! `song-stage.css` (Library ↔ Get Ready) and `ready-to-sing.css` / `useReadyToSingFlight.ts` (Get Ready → Sing).
//! The screen being left is drawn once more for the length of the move, inert. Reduce motion skips all of it.

use crate::app::EncoreApp;
use crate::design::stage::StageMetrics;
use crate::screens::results::bezier;
use crate::shell::ScreenRoute;

pub const CAMERA: [f32; 4] = [0.65, 0.0, 0.25, 1.0];
const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
const EASE_OUT: [f32; 4] = [0.2, 0.8, 0.2, 1.0];
const LEAVE: [f32; 4] = [0.55, 0.0, 0.8, 0.3];
const GLIDE_S: f32 = 0.62;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// The main menu plays out on top while the screen arrives beneath.
    FromMenu,
    /// The screen fades and shrinks away on top while the menu zooms back in beneath.
    ToMenu,
    /// Any other new screen fades in.
    Arrive,
    /// Library ↔ Get Ready: the card glides, the content drifts.
    Glide,
    /// Get Ready → Sing: the card flies to the title, the singers to their score pills.
    Flight,
}

#[derive(Debug, Clone)]
pub struct Move {
    pub kind: MoveKind,
    pub from: ScreenRoute,
    pub t0: f64,
    /// Seconds.
    pub len: f64,
}

/// The progress of a CSS animation of `dur` seconds after `delay`, eased.
pub fn at(t: f32, delay: f32, dur: f32, curve: [f32; 4]) -> f32 {
    let x = ((t - delay) / dur).clamp(0.0, 1.0);
    if x <= 0.0 || x >= 1.0 {
        x
    } else {
        bezier(x, curve)
    }
}

fn kind(from: &ScreenRoute, to: &ScreenRoute) -> Option<MoveKind> {
    let group = |r: &ScreenRoute| match r.screen_name() {
        "library" | "get-ready" | "sing" => "song",
        n => n,
    };
    let (a, b) = (from.screen_name(), to.screen_name());
    if a == b {
        return None;
    }
    Some(match (a, b) {
        ("main-menu", _) => MoveKind::FromMenu,
        (_, "main-menu") => MoveKind::ToMenu,
        ("library", "get-ready") | ("get-ready", "library") => MoveKind::Glide,
        ("get-ready", "sing") => MoveKind::Flight,
        _ if group(from) != group(to) => MoveKind::Arrive,
        _ => return None,
    })
}

/// Debug builds: `ENCORE_DEBUG_MOVE_AT=0.2` holds every move at that many seconds, to look at one.
fn held() -> Option<f64> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("ENCORE_DEBUG_MOVE_AT").ok()?.parse().ok()
}

/// Starts a move when the route changed and ends the one that is over. True while one plays.
pub fn poll(app: &mut EncoreApp, t: f64) -> bool {
    if app.shown_route != app.shell.route {
        let from = std::mem::replace(&mut app.shown_route, app.shell.route.clone());
        let still = app.backend.settings.reduce_motion
            || app.backend.app_state.is_none()
            || (crate::screens::main_menu::frozen_for_tests() && held().is_none());
        app.route_move = kind(&from, &app.shell.route)
            .filter(|_| !still)
            .map(|kind| {
                let len = match kind {
                    MoveKind::FromMenu | MoveKind::ToMenu => 0.44,
                    MoveKind::Arrive => 0.34,
                    MoveKind::Glide => GLIDE_S as f64,
                    MoveKind::Flight => {
                        let n = app.get_ready.data.slots.len().max(1) as f64;
                        (0.76 + 0.16f64).max(0.08 + (n - 1.0) * 0.045 + 0.72) + 0.12
                    }
                };
                Move {
                    kind,
                    from,
                    t0: t,
                    len,
                }
            });
        if app.route_move.is_none() {
            return false;
        }
    }
    match &app.route_move {
        Some(m) if held().is_none() && t - m.t0 >= m.len => {
            app.route_move = None;
            // One more frame, without the move
            true
        }
        m => m.is_some(),
    }
}

/// Seconds into the move.
pub fn time(app: &EncoreApp, m: &Move) -> f32 {
    held().unwrap_or(app.last_t - m.t0).clamp(0.0, m.len) as f32
}

/// Which pieces of the Library or Get Ready are drawn, how opaque, and how far they are moved (design px).
#[derive(Debug, Clone, Copy)]
pub struct Parts {
    pub ground: bool,
    /// The top line and the hints.
    pub bands: f32,
    pub body: f32,
    pub body_x: f32,
    pub card: f32,
    pub card_x: f32,
    /// The singers' rows are in the flight.
    pub rows_away: bool,
}

impl Parts {
    pub const REST: Parts = Parts {
        ground: true,
        bands: 1.0,
        body: 1.0,
        body_x: 0.0,
        card: 1.0,
        card_x: 0.0,
        rows_away: false,
    };
    const NONE: Parts = Parts {
        ground: false,
        bands: 0.0,
        body: 0.0,
        body_x: 0.0,
        card: 0.0,
        card_x: 0.0,
        rows_away: false,
    };
}

/// The card's travel: from the right (Library) to the left (Get Ready).
const CARD_TRAVEL: f32 = 1728.0 - 440.0;
/// `--encf-drift`: 55% of each body's width.
const LIB_DRIFT: f32 = -0.55 * (1728.0 - 496.0);
const GR_DRIFT: f32 = 0.55 * (1728.0 - 488.0);

/// The four layers of the glide, bottom to top: the leaving screen, the arriving one, the leaving card, the arriving card.
pub struct Glide {
    pub leaving: Parts,
    pub arriving: Parts,
    pub leaving_card: Parts,
    pub arriving_card: Parts,
}

pub fn glide(t: f32, to_library: bool) -> Glide {
    let cam = at(t, 0.0, GLIDE_S, CAMERA);
    let (out_drift, in_drift) = if to_library {
        (GR_DRIFT, LIB_DRIFT)
    } else {
        (LIB_DRIFT, GR_DRIFT)
    };
    // Where the card is, seen from the resting place of the leaving and of the arriving screen's card
    let (out_card, in_card) = if to_library {
        (CARD_TRAVEL, -CARD_TRAVEL)
    } else {
        (-CARD_TRAVEL, CARD_TRAVEL)
    };
    Glide {
        leaving: Parts {
            ground: true,
            bands: 1.0 - at(t, 0.0, 0.22, EASE),
            body: 1.0 - at(t, 0.08, 0.42, EASE),
            body_x: out_drift * cam,
            ..Parts::NONE
        },
        arriving: Parts {
            bands: at(t, 0.18, 0.32, EASE),
            body: at(t, 0.12, 0.4, EASE),
            body_x: in_drift * (1.0 - cam),
            ..Parts::NONE
        },
        leaving_card: Parts {
            card: 1.0,
            card_x: out_card * cam,
            ..Parts::NONE
        },
        arriving_card: Parts {
            card: at(t, 0.2, 0.22, EASE),
            card_x: in_card * (1.0 - cam),
            ..Parts::NONE
        },
    }
}

/// Get Ready under the flight: its ground stays, its content fades, the card and the rows are in the flight.
pub fn under_flight(t: f32) -> Parts {
    let o = 1.0 - at(t, 0.0, 0.26, EASE);
    Parts {
        ground: true,
        bands: o,
        body: o,
        rows_away: true,
        ..Parts::NONE
    }
}

/// Sing coming up during the flight: the stage's opacity, then the pieces that rise (opacity, px down).
pub struct Rise {
    pub stage: f32,
    pub piece: f32,
    pub down: f32,
}

pub fn rise(t: f32) -> Rise {
    let k = at(t, 0.25, 0.7, CAMERA);
    Rise {
        stage: at(t, 0.15, 0.6, EASE),
        piece: k,
        down: 28.0 * (1.0 - k),
    }
}

/// The main menu's own parts during a move.
#[derive(Debug, Clone, Copy)]
pub struct MenuParts {
    pub wall_scale: f32,
    pub wall: f32,
    pub logo: f32,
    pub row: f32,
    pub veil: f32,
    /// `.enm::after`: the dark over everything when quitting.
    pub dark: f32,
}

impl MenuParts {
    pub const REST: MenuParts = MenuParts {
        wall_scale: 1.45,
        wall: 1.0,
        logo: 1.0,
        row: 1.0,
        veil: 1.0,
        dark: 0.0,
    };

    fn wall(k: f32) -> (f32, f32) {
        (2.3 - (2.3 - 1.45) * k, 0.2 + 0.8 * k)
    }

    pub fn leaving(t: f32) -> Self {
        let (wall_scale, wall) = Self::wall(1.0 - at(t, 0.0, 0.44, LEAVE));
        Self {
            wall_scale,
            wall,
            logo: 1.0 - at(t, 0.0, 0.34, LEAVE),
            row: 1.0 - at(t, 0.0, 0.3, LEAVE),
            ..Self::REST
        }
    }

    pub fn arriving(t: f32) -> Self {
        let (wall_scale, wall) = Self::wall(at(t, 0.0, 0.44, EASE_OUT));
        Self {
            wall_scale,
            wall,
            logo: at(t, 0.08, 0.4, EASE_OUT),
            row: at(t, 0.14, 0.4, EASE_OUT),
            veil: at(t, 0.0, 0.3, [0.0, 0.0, 0.58, 1.0]),
            dark: 0.0,
        }
    }

    pub fn quitting(t: f32) -> Self {
        const IN: [f32; 4] = [0.42, 0.0, 1.0, 1.0];
        let (wall_scale, wall) = Self::wall(1.0 - at(t, 0.0, 0.32, LEAVE));
        let gone = 1.0 - at(t, 0.0, 0.26, IN);
        Self {
            wall_scale,
            wall,
            logo: gone,
            row: gone,
            veil: 1.0,
            dark: at(t, 0.0, 0.32, IN),
        }
    }
}

/// How long the menu takes to go dark before the app closes (`QUIT_MS`).
pub const QUIT_S: f64 = 0.32;

/// The whole arriving screen: opacity and scale.
pub fn arriving(kind: MoveKind, t: f32) -> (f32, f32) {
    match kind {
        MoveKind::FromMenu => {
            let k = at(t, 0.0, 0.44, EASE_OUT);
            (k, 0.94 + 0.06 * k)
        }
        MoveKind::Arrive => {
            let k = at(t, 0.0, 0.34, EASE_OUT);
            (k, 1.02 - 0.02 * k)
        }
        _ => (1.0, 1.0),
    }
}

/// The whole leaving screen, on top: opacity and scale.
pub fn leaving(kind: MoveKind, t: f32) -> (f32, f32) {
    match kind {
        MoveKind::FromMenu => (1.0 - at(t, 0.0, 0.44, [0.4, 0.0, 0.7, 1.0]), 1.0),
        MoveKind::ToMenu => {
            let k = at(t, 0.0, 0.44, LEAVE);
            (1.0 - k, 1.0 - 0.06 * k)
        }
        _ => (0.0, 1.0),
    }
}

/// A box in window points, `[x, y, w, h]`.
pub type Rect = [f32; 4];

/// A colour `k` of the way from `a` to `b`.
pub fn mix(a: rune::Color, b: rune::Color, k: f32) -> rune::Color {
    let f = |a: f32, b: f32| a + (b - a) * k;
    rune::Color {
        r: f(a.r, b.r),
        g: f(a.g, b.g),
        b: f(a.b, b.b),
        a: f(a.a, b.a),
    }
}

pub fn between(a: Rect, b: Rect, k: f32) -> Rect {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// One singer's row on its way to the score pill: `(how far, the row's face, the pill's face)`.
pub fn row_flight(t: f32, i: usize) -> (f32, f32, f32) {
    let delay = 0.08 + i as f32 * 0.045;
    // Keyframes are eased together over the whole flight, so the faces cross at eased 0.45 and 0.5
    let k = at(t, delay, 0.72, CAMERA);
    (k, (1.0 - k / 0.45).max(0.0), ((k - 0.5) / 0.5).max(0.0))
}

/// The song card on its way to the title's cover: `(how far, the coloured card's opacity)`.
pub fn card_flight(t: f32) -> (f32, f32) {
    let k = at(t, 0.0, 0.76, CAMERA);
    (k, 1.0 - ((k - 0.45) / 0.55).max(0.0))
}

/// Where the Get Ready card and its cover are, and the title's cover on Sing.
pub fn card_rects(m: StageMetrics) -> (Rect, Rect, Rect) {
    let r = |x: f32, y: f32, w: f32, h: f32| [m.px(x), m.px(y), m.px(w), m.px(h)];
    let h = crate::design::stage::stage_h() - 48.0 - 64.0 - 36.0 - 36.0 - 30.0 - 44.0;
    (
        r(96.0, 148.0, 440.0, h),
        r(96.0 + 24.0, 148.0 + 24.0, 392.0, 392.0),
        r(
            96.0,
            crate::design::stage::stage_h() - 56.0 - 112.0,
            112.0,
            112.0,
        ),
    )
}

/// The title's words slide in as the cover lands: opacity, px to the left.
pub fn title_words(t: f32) -> (f32, f32) {
    let k = at(t, 0.5, 0.42, EASE_OUT);
    (k, -16.0 * (1.0 - k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::GetReadyFrom;

    #[test]
    fn the_right_move_plays_between_two_screens() {
        let lib = ScreenRoute::Library { shelf: None };
        let set = ScreenRoute::Settings { section: None };
        let gr = ScreenRoute::GetReady {
            song_id: "a".into(),
            from: GetReadyFrom::Library,
        };
        let sing = ScreenRoute::Sing {
            song_id: "a".into(),
            key_shift: 0,
            duet: false,
        };
        let res = ScreenRoute::Results {
            result_id: "r".into(),
            song_id: "a".into(),
        };
        assert_eq!(kind(&ScreenRoute::MainMenu, &lib), Some(MoveKind::FromMenu));
        assert_eq!(kind(&set, &ScreenRoute::MainMenu), Some(MoveKind::ToMenu));
        assert_eq!(kind(&lib, &gr), Some(MoveKind::Glide));
        assert_eq!(kind(&gr, &sing), Some(MoveKind::Flight));
        assert_eq!(kind(&sing, &res), Some(MoveKind::Arrive));
        // The song stage moves among its screens itself; quitting a song simply shows the Library
        assert_eq!(kind(&sing, &lib), None);
        assert_eq!(
            kind(
                &set,
                &ScreenRoute::Settings {
                    section: Some("audio".into())
                }
            ),
            None
        );
    }

    #[test]
    fn a_glide_starts_and_ends_where_the_screens_rest() {
        let a = glide(0.0, false);
        assert_eq!(
            (a.leaving.body, a.leaving.body_x, a.leaving_card.card_x),
            (1.0, 0.0, 0.0)
        );
        assert_eq!((a.arriving.body, a.arriving_card.card), (0.0, 0.0));
        assert_eq!(a.arriving_card.card_x, CARD_TRAVEL);
        let b = glide(GLIDE_S, false);
        assert_eq!(
            (b.arriving.body, b.arriving.bands, b.arriving.body_x),
            (1.0, 1.0, 0.0)
        );
        assert_eq!((b.arriving_card.card, b.arriving_card.card_x), (1.0, 0.0));
        assert_eq!(b.leaving.body, 0.0);
    }

    #[test]
    fn a_flight_lands_in_the_score_pill() {
        assert_eq!(row_flight(0.0, 0), (0.0, 1.0, 0.0));
        assert_eq!(row_flight(2.0, 3), (1.0, 0.0, 1.0));
        assert_eq!(card_flight(2.0), (1.0, 0.0));
        assert_eq!(
            between([0.0; 4], [10.0, 20.0, 30.0, 40.0], 0.5),
            [5.0, 10.0, 15.0, 20.0]
        );
    }
}
