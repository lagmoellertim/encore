//! Sing: the note lanes, the lyrics, the score pills, the pause menu and the backdrop. Px at 1920×1080.
//! The video is FFmpeg NV12 frames on a `NativeSurface`, presented on the song clock.

use crate::app::EncoreApp;
use crate::backend::get_ready_data::{mic_color_name, GetReadyData};
use crate::backend::video::{FfmpegVideoStream, Shown};
use crate::backend::LibrarySongItem;
use crate::design::assets::AssetBank;
use crate::design::kit::{
    emoji, glyph_el, hint_el, next_value, slider_track, stage_shell, GlyphKind, STEP,
};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::motion;
use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{
    self, body, display_tracked, format_minutes, hex, hexa, lh, mic_color, R_L, R_PILL, R_XL,
};
use crate::input::{Direction, InputState, SemanticAction};
use crate::screens::finale;
use crate::screens::moves;
use crate::shell::{ShellAction, ShellTransition};
use encore_core::ultrastar::{Line, NoteType, Song};
use encore_core::{compute_timeline, GapKind, TimelineGap};
use rune::{canvas, col, el, row, text, Color, Cursor, El, LineCap, LiveText, Shape, SurfaceFit};
use std::collections::{HashMap, HashSet};

/* ---------------- Layout ---------------- */

const SAFE_X: f32 = 96.0;
const SAFE_TOP: f32 = 56.0;
const SAFE_BOTTOM_MARGIN: f32 = 44.0;
const SCORE_BAR_H: f32 = 88.0;
const GAP_SCORE_OVERVIEW: f32 = 8.0;
const OV_H: f32 = 14.0;
/// How far above and below the overview a click still counts.
const OV_REACH: f32 = 7.0;
const GAP_OVERVIEW_LANES: f32 = 10.0;
const GAP: f32 = 14.0;
const LANE_GAP: f32 = 8.0;
const OV_Y: f32 = SAFE_TOP + SCORE_BAR_H + GAP_SCORE_OVERVIEW;
const PART_LETTERS: [&str; 3] = ["A", "B", "C"];
const WINDOW_SEMITONES: f32 = 14.0;
const TRAIL_MS: f64 = 550.0;
const TRAIL_GAP_MS: f64 = 100.0;

fn part_label(i: usize) -> String {
    match PART_LETTERS.get(i) {
        Some(l) => format!("Part {l}"),
        None => format!("Part {}", i + 1),
    }
}

/// One singer on the stage: their mic, part, name, colour and emoji (`LayoutSinger`).
#[derive(Clone, Debug)]
pub struct SingSinger {
    pub mic: u32,
    pub part: usize,
    pub name: String,
    pub color: Color,
    pub emoji: Option<String>,
}

#[derive(Clone, Debug)]
struct LaneBox {
    part: usize,
    label: String,
    dim: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    now_x: f32,
    pps: f32,
    mics: Vec<usize>,
    first_in_part: bool,
}

#[derive(Clone, Debug)]
struct LyricBox {
    part: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    cur: f32,
    nxt: f32,
}

#[derive(Clone, Debug)]
struct CardBox {
    singer: usize,
    narrow: bool,
    gap_before: bool,
}

struct SingLayout {
    lanes: Vec<LaneBox>,
    lyrics: Vec<LyricBox>,
    cards: Vec<CardBox>,
}

fn compute_layout(n_parts: usize, singers: &[SingSinger], by_mic: bool) -> SingLayout {
    let n = n_parts.max(1);
    let x0 = SAFE_X;
    let w = stage_w() - 2.0 * SAFE_X;
    let bottom = stage_h() - SAFE_BOTTOM_MARGIN;
    let top = OV_Y + OV_H + GAP_OVERVIEW_LANES;
    let half = (w - GAP) / 2.0;
    let part_mics = |p: usize| -> Vec<usize> {
        singers
            .iter()
            .enumerate()
            .filter(|(_, s)| s.part.min(n - 1) == p)
            .map(|(i, _)| i)
            .collect()
    };
    let lane_count: usize = (0..n)
        .map(|p| {
            let pm = part_mics(p);
            if by_mic && !pm.is_empty() {
                pm.len()
            } else {
                1
            }
        })
        .sum();
    let mut lanes = Vec::new();
    let mut lyrics = Vec::new();

    if lane_count >= 3 && !by_mic {
        let (cur, nxt, lyr_h) = (46.0, 26.0, 112.0);
        let cell_h = (bottom - top - GAP) / 2.0;
        let lane_h = cell_h - lyr_h - GAP;
        for p in 0..n {
            let colm = (p % 2) as f32;
            let rw = (p / 2) as f32;
            let cell_top = top + rw * (cell_h + GAP);
            let gx = x0 + colm * (half + GAP);
            let pm = part_mics(p);
            lanes.push(LaneBox {
                part: p,
                label: part_label(p),
                dim: pm.is_empty(),
                x: gx,
                y: cell_top,
                w: half,
                h: lane_h,
                now_x: gx + 130.0,
                pps: 220.0,
                mics: pm,
                first_in_part: true,
            });
            lyrics.push(LyricBox {
                part: p,
                x: gx,
                y: cell_top + cell_h - lyr_h,
                w: half,
                h: lyr_h,
                cur,
                nxt,
            });
        }
    } else if lane_count >= 3 {
        let (cur, nxt, lyr_h) = match n {
            2 => (50.0, 28.0, 124.0),
            3 => (40.0, 24.0, 104.0),
            _ => (60.0, 32.0, 144.0),
        };
        let lane_rows: usize = (0..n).map(|p| part_mics(p).len().div_ceil(2).max(1)).sum();
        let nf = n as f32;
        let avail = bottom
            - top
            - GAP * (nf - 1.0)
            - nf * (lyr_h + GAP)
            - LANE_GAP * (lane_rows as f32 - nf);
        let lane_h = avail / lane_rows as f32;
        let mut y = top;
        for p in 0..n {
            let pm = part_mics(p);
            let groups: Vec<Vec<usize>> = if pm.is_empty() {
                vec![vec![]]
            } else {
                pm.iter().map(|&i| vec![i]).collect()
            };
            let rows_n = groups.len().div_ceil(2) as f32;
            for (i, g) in groups.iter().enumerate() {
                let colm = (i % 2) as f32;
                let rw = (i / 2) as f32;
                let gx = x0 + colm * (half + GAP);
                lanes.push(LaneBox {
                    part: p,
                    label: part_label(p),
                    dim: g.is_empty(),
                    x: gx,
                    y: y + rw * (lane_h + LANE_GAP),
                    w: half,
                    h: lane_h,
                    now_x: gx + 130.0,
                    pps: 220.0,
                    mics: g.clone(),
                    first_in_part: i == 0,
                });
            }
            y += rows_n * lane_h + (rows_n - 1.0) * LANE_GAP + GAP;
            lyrics.push(LyricBox {
                part: p,
                x: x0,
                y,
                w,
                h: lyr_h,
                cur,
                nxt,
            });
            y += lyr_h + GAP;
        }
    } else {
        let (cur, nxt, lyr_h) = if lane_count >= 2 {
            (60.0, 32.0, 144.0)
        } else {
            (72.0, 40.0, 268.0)
        };
        let nf = n as f32;
        let lc = lane_count.max(1) as f32;
        let avail = bottom - top - GAP * (nf - 1.0) - nf * (lyr_h + GAP) - LANE_GAP * (lc - nf);
        let lane_h = avail / lc;
        let mut y = top;
        for p in 0..n {
            let pm = part_mics(p);
            let groups: Vec<Vec<usize>> = if by_mic && !pm.is_empty() {
                pm.iter().map(|&i| vec![i]).collect()
            } else {
                vec![pm]
            };
            let gn = groups.len();
            for (i, g) in groups.into_iter().enumerate() {
                lanes.push(LaneBox {
                    part: p,
                    label: part_label(p),
                    dim: g.is_empty(),
                    x: x0,
                    y,
                    w,
                    h: lane_h,
                    now_x: x0 + 360.0,
                    pps: 300.0,
                    mics: g,
                    first_in_part: i == 0,
                });
                y += lane_h + if i < gn - 1 { LANE_GAP } else { GAP };
            }
            lyrics.push(LyricBox {
                part: p,
                x: x0,
                y,
                w,
                h: lyr_h,
                cur,
                nxt,
            });
            y += lyr_h + GAP;
        }
    }

    let mut order: Vec<usize> = (0..singers.len()).collect();
    order.sort_by_key(|&i| (singers[i].part, singers[i].mic));
    let mut last: Option<usize> = None;
    let cards = order
        .into_iter()
        .map(|i| {
            let gap_before = last.is_some_and(|l| l != singers[i].part);
            last = Some(singers[i].part);
            CardBox {
                singer: i,
                narrow: singers.len() >= 5,
                gap_before,
            }
        })
        .collect();
    SingLayout {
        lanes,
        lyrics,
        cards,
    }
}

/* ---------------- State ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PauseMode {
    Pause,
    ConfirmRestart,
    ConfirmQuit,
    /// The mic of a singer went missing.
    LostMic,
    /// The sound has no way out.
    NoOutput,
}

/// The mic the song waits for, by its colour's name, and whether it is back.
#[derive(Clone, PartialEq, Debug)]
pub struct LostMic {
    pub number: u32,
    pub color: String,
    pub back: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PauseItem {
    Resume,
    Restart,
    Key,
    Vocal,
    Singers,
    End,
    Quit,
    Keep,
    RestartNow,
    QuitNow,
    GoOn,
}

impl PauseItem {
    fn label(self) -> &'static str {
        match self {
            PauseItem::Resume => "Resume",
            PauseItem::Restart | PauseItem::RestartNow => "Restart song",
            PauseItem::Key => "Key",
            PauseItem::Vocal => "Guide vocal",
            PauseItem::Singers => "Singers",
            PauseItem::End => "End song",
            PauseItem::Quit | PauseItem::QuitNow => "Quit to library",
            PauseItem::Keep => "Keep singing",
            PauseItem::GoOn => "Continue",
        }
    }
    fn is_value(self) -> bool {
        matches!(self, PauseItem::Key | PauseItem::Vocal | PauseItem::Singers)
    }
}

/// Dropouts up to this long, in ms of song time, keep the marker as it was.
const MARKER_HOLD_MS: f64 = 80.0;

/// The latest pitch frame of a mic, as the highway draws its marker.
#[derive(Clone, Copy, Debug)]
struct MicFrame {
    pitch: f32,
    voicing: bool,
    lag_ms: f64,
}

/// The last line rating of a mic (`ratings` in useSingSession): shown next to the name for 1.6 s; `silent` dims the card
/// until the mic voices again; a Perfect line throws sparkles when its golden notes were all sung through.
#[derive(Clone, Copy)]
pub struct RatingShow {
    pub rating: Option<encore_core::scoring::LineRating>,
    pub at: f64,
    pub silent: bool,
    pub golden: bool,
}

pub struct SingRuntimeState {
    /// Whether the title was up in the last frame, and since when.
    pub title_seen: std::cell::Cell<Option<(bool, f64)>>,
    /// How far left of the now-line each marker stands (it steps aside from the others), and when it was moved.
    pub marker_x: std::cell::RefCell<HashMap<u32, (f32, f64)>>,
    /// Reduce motion: no sparkles.
    pub still: bool,
    /// When playback passed the song's last note, for the finale; and how many there were (each has its own seed).
    pub finale_at: Option<f64>,
    finale_n: u32,
    /// Each mic's last voiced reading (song ms), kept on the marker through a short dropout.
    voiced: HashMap<u32, (f64, MicFrame)>,
    /// A seek waits for the live vocal split: song and video hold.
    pub waiting_for_split: Option<f64>,
    /// When the mouse last did something: a still one is hidden after 3 s.
    pub mouse_at: f64,
    /// Where each score pill is (window points), for the flight out of Get Ready.
    pub card_rects: HashMap<u32, [f32; 4]>,
    /// The last clock tick (seconds), the time base for the rating words.
    pub now: f64,
    pub ratings: HashMap<u32, RatingShow>,
    /// Where the count-in after Resume ends, in song time (`countUntilMs`).
    pub count_until: Option<f64>,
    /// A seek just sent (target ms, until when in clock seconds): reports from before it are ignored.
    seek_guard: Option<(f64, f64)>,
    pub show_ratings: bool,
    /// The song clock, run on between the playback reports (every 40 ms) so the lanes move smoothly.
    pub song_ms: f64,
    pos_ms: f64,
    pos_at: f64,
    pub duration_ms: f64,
    pub playing: bool,
    pub paused_menu: bool,
    pub pause_mode: PauseMode,
    pub lost_mic: Option<LostMic>,
    /// The singers' mics that are missing: they are not scored.
    pub missing: HashSet<u32>,
    pub pause_idx: usize,
    pub pause_key: i32,
    pub pause_vocal: i32,
    pub pause_singers: i32,
    /// The pause row being adjusted and its value before.
    pub adjusting: Option<(PauseItem, i32)>,
    pub key_shift: i32,
    pub duet: bool,
    pub video_on: bool,
    pub has_vocals: bool,
    pub singers: Vec<SingSinger>,
    pub scores: HashMap<u32, u32>,
    pub score_p1: u32,
    pub score_p2: u32,
    pub combo_p1: u32,
    pub live_score_p1: LiveText,
    pub live_score_p2: LiveText,
    pub live_time: LiveText,
    pub progress_p1: Vec<(f64, u32)>,
    pub progress_p2: Vec<(f64, u32)>,
    /// Each mic's score over the song, for the Results chart.
    pub progress: HashMap<u32, Vec<(f64, u32)>>,
    trails: HashMap<u32, Vec<(f64, f32)>>,
    frames: HashMap<u32, MicFrame>,
    credits: HashMap<u32, HashMap<(usize, usize, usize), Vec<(f64, f64)>>>,
    gaps: Vec<TimelineGap>,
    first_line_ms: Option<f64>,
    last_note_end: Option<f64>,
    pub video_stream: Option<FfmpegVideoStream>,
    video_path: Option<String>,
    videogap_ms: f64,
}

impl Default for SingRuntimeState {
    fn default() -> Self {
        Self {
            title_seen: std::cell::Cell::new(None),
            marker_x: std::cell::RefCell::new(HashMap::new()),
            card_rects: HashMap::new(),
            still: false,
            finale_at: None,
            finale_n: 0,
            voiced: HashMap::new(),
            waiting_for_split: None,
            mouse_at: 0.0,
            now: 0.0,
            ratings: HashMap::new(),
            count_until: None,
            seek_guard: None,
            show_ratings: true,
            song_ms: 0.0,
            pos_ms: 0.0,
            pos_at: 0.0,
            duration_ms: 0.0,
            playing: true,
            paused_menu: false,
            pause_mode: PauseMode::Pause,
            lost_mic: None,
            missing: HashSet::new(),
            pause_idx: 0,
            pause_key: 0,
            pause_vocal: 100,
            pause_singers: 100,
            adjusting: None,
            key_shift: 0,
            duet: false,
            video_on: true,
            has_vocals: false,
            singers: Vec::new(),
            scores: HashMap::new(),
            score_p1: 0,
            score_p2: 0,
            combo_p1: 0,
            live_score_p1: LiveText::new("0"),
            live_score_p2: LiveText::new("0"),
            live_time: LiveText::new("0:00"),
            progress_p1: Vec::new(),
            progress_p2: Vec::new(),
            progress: HashMap::new(),
            trails: HashMap::new(),
            frames: HashMap::new(),
            credits: HashMap::new(),
            gaps: Vec::new(),
            first_line_ms: None,
            last_note_end: None,
            video_stream: None,
            video_path: None,
            videogap_ms: 0.0,
        }
    }
}

impl SingRuntimeState {
    pub fn reset_for_song(&mut self, key_shift: i32, duet: bool, video_path: Option<&str>) {
        self.song_ms = 0.0;
        self.pos_ms = 0.0;
        self.count_until = None;
        self.playing = true;
        self.paused_menu = false;
        self.pause_mode = PauseMode::Pause;
        self.lost_mic = None;
        self.pause_idx = 0;
        self.adjusting = None;
        self.key_shift = key_shift;
        self.duet = duet;
        self.scores.clear();
        self.ratings.clear();
        self.score_p1 = 0;
        self.score_p2 = 0;
        self.combo_p1 = 0;
        self.progress_p1.clear();
        self.progress_p2.clear();
        self.progress.clear();
        self.trails.clear();
        self.voiced.clear();
        self.finale_at = None;
        self.waiting_for_split = None;
        self.frames.clear();
        self.credits.clear();
        self.live_score_p1.set("0");
        self.live_score_p2.set("0");
        self.live_time.set("0:00");
        self.video_path = video_path.map(str::to_string);
        if let Some(mut old) = self.video_stream.take() {
            old.stop();
        }
        self.restart_video(0.0);
    }

    /// Who sings and where, from Get Ready's slots (SingScreen's layoutSingers), and the song's gaps.
    pub fn setup(&mut self, data: &GetReadyData, chart: &Song) {
        let n_parts = chart.parts.len().max(1);
        self.singers = data
            .slots
            .iter()
            .map(|s| {
                let color = data
                    .mics
                    .iter()
                    .find(|m| m.number == s.mic_number)
                    .map(|m| mic_color(&mic_color_name(m)))
                    .unwrap_or_else(|| mic_color("cyan"));
                SingSinger {
                    mic: s.mic_number,
                    part: s.part_index.min(n_parts - 1),
                    name: s.singer.clone().unwrap_or_else(|| "Guest".into()),
                    color,
                    emoji: s.singer.as_ref().and_then(|n| data.emojis.get(n)).cloned(),
                }
            })
            .collect();
        self.missing = data
            .mics
            .iter()
            .filter(|m| m.status == crate::backend::mics::MicStatus::Missing)
            .map(|m| m.number)
            .collect();
        self.duet = self.singers.len() > 1;
        self.has_vocals = data.has_vocal_track;
        self.gaps = compute_timeline(chart).gaps;
        self.first_line_ms = chart
            .parts
            .iter()
            .flat_map(|p| p.lines.iter())
            .filter(|l| !l.notes.is_empty())
            .map(|l| l.start_ms)
            .reduce(f64::min);
        self.last_note_end = chart
            .parts
            .iter()
            .flat_map(|p| p.lines.iter())
            .flat_map(|l| l.notes.iter())
            .map(|n| n.end_ms)
            .reduce(f64::max);
        self.duration_ms = chart.total_duration_ms;
        self.videogap_ms = chart.header.videogap.unwrap_or(0.0) * 1000.0;
    }

    fn restart_video(&mut self, at_ms: f64) {
        // The picture stays until the first one from the new place
        let mut shown = Shown::default();
        if let Some(mut old) = self.video_stream.take() {
            old.stop();
            shown = old.shown().clone();
        }
        if let (Some(path), true) = (&self.video_path, self.video_on) {
            self.video_stream = FfmpegVideoStream::start(path, self.videogap_ms, at_ms, shown).ok();
        }
    }

    /// A playback report (`PlaybackState`), at app time `t` (seconds).
    pub fn on_playback(&mut self, position_ms: f64, duration_ms: f64, playing: bool, t: f64) {
        if let Some((target, until)) = self.seek_guard {
            if t < until && (position_ms - target).abs() > 1500.0 {
                return;
            }
            self.seek_guard = None;
        }
        if (position_ms - self.song_ms).abs() > 1500.0 {
            // A seek: the trails start over and the video picks up where the song is.
            self.trails.clear();
            self.voiced.clear();
            self.restart_video(position_ms);
        }
        self.check_finale(position_ms, playing, t);
        self.pos_ms = position_ms;
        self.pos_at = t;
        if duration_ms > 0.0 {
            self.duration_ms = duration_ms;
        }
        self.playing = playing;
        self.song_ms = position_ms;
        // Only playing audio ends the count-in: a tick sent while paused still carries the pause point.
        if playing && !self.paused_menu && self.count_until.is_some_and(|c| position_ms >= c) {
            self.count_until = None;
        }
        self.live_time.set(format_minutes(position_ms));
    }

    /// A still mouse goes from view while singing.
    pub fn mouse_is_idle(&self) -> bool {
        !self.paused_menu && self.now - self.mouse_at > 3.0
    }

    /// Runs the clock on from the last report and shows the video frame for it.
    pub fn tick_clock(&mut self, t: f64) {
        self.now = t;
        if self.playing && !self.paused_menu {
            let ahead = ((t - self.pos_at).clamp(0.0, 0.25)) * 1000.0;
            let to = self.pos_ms + ahead;
            self.check_finale(to, true, t);
            self.song_ms = to;
        }
        if let Some(vs) = &self.video_stream {
            vs.present_for_song_ms(self.song_ms, (stage_w(), stage_h()), self.still);
        }
    }

    /// The finale goes off as playback passes the last note.
    fn check_finale(&mut self, to_ms: f64, playing: bool, t: f64) {
        if playing && !self.still && finale::crossed(self.song_ms, to_ms, self.last_note_end) {
            self.finale_at = Some(t);
            self.finale_n += 1;
        }
    }

    /// Whether the finale's confetti is in the air at app time `t`.
    fn confetti_falls(&self, t: f64) -> bool {
        self.finale_at.is_some_and(|t0| t - t0 < finale::FINALE_S)
    }

    /// Whether the confetti needs another frame. The last one is drawn without it, so nothing of it stays behind.
    pub fn poll_confetti(&mut self, t: f64) -> bool {
        let was = self.finale_at.is_some();
        if !self.confetti_falls(t) {
            self.finale_at = None;
        }
        was
    }

    /// The finale's confetti at app time `t`. It falls on over Results when the song ends before it has landed.
    pub fn confetti(&self, m: StageMetrics, t: f64) -> Option<El> {
        let t0 = self.finale_at.filter(|_| self.confetti_falls(t))?;
        let seed = self.finale_n.wrapping_mul(0x9E37_79B9);
        Some(finale::confetti(m, t - t0, seed).key("confetti"))
    }

    /// The clock without a backend (headless previews): the song runs on its own.
    pub fn tick(&mut self, dt_s: f64, song: &Song) {
        if !self.playing || self.paused_menu {
            return;
        }
        let max_ms = song_duration_ms(song);
        self.song_ms = (self.song_ms + dt_s * 1000.0).min(max_ms);
        self.pos_ms = self.song_ms;
        self.live_time.set(format_minutes(self.song_ms));
        if let Some(vs) = &self.video_stream {
            vs.present_for_song_ms(self.song_ms, (stage_w(), stage_h()), self.still);
        }
    }

    pub fn set_score(&mut self, mic: u32, score: u32, combo: u32) {
        self.scores.insert(mic, score);
        self.progress
            .entry(mic)
            .or_default()
            .push((self.song_ms, score));
        let first = self.card_mics();
        if first.first() == Some(&mic) || first.is_empty() {
            self.score_p1 = score;
            self.combo_p1 = combo;
            self.live_score_p1.set(format_thousands(score));
            self.progress_p1.push((self.song_ms, score));
        } else if first.get(1) == Some(&mic) {
            self.score_p2 = score;
            self.live_score_p2.set(format_thousands(score));
            self.progress_p2.push((self.song_ms, score));
        }
    }

    fn card_mics(&self) -> Vec<u32> {
        let mut v: Vec<(usize, u32)> = self.singers.iter().map(|s| (s.part, s.mic)).collect();
        v.sort();
        v.into_iter().map(|(_, m)| m).collect()
    }

    /// How well a mic sang the line that just ended.
    pub fn line_end(&mut self, ev: &crate::singing::SingLineEndEvent) {
        self.ratings.insert(
            ev.mic_number,
            RatingShow {
                rating: ev.rating,
                at: self.now,
                silent: ev.silent,
                golden: ev.golden,
            },
        );
    }

    /// What a mic sang just now: its marker, its trail, and what it earned on its note (spans under 20 ms apart are
    /// one).
    pub fn push_frame(&mut self, ev: &crate::singing::SingFrameEvent) {
        let f = &ev.frame;
        let mic = ev.mic_number;
        if f.is_voicing {
            if let Some(r) = self.ratings.get_mut(&mic) {
                r.silent = false;
            }
        }
        let mut shown = MicFrame {
            pitch: f.display_pitch,
            voicing: f.is_voicing,
            lag_ms: (f.song_ms - f.mic_local_ms).max(0.0),
        };
        // A pitch lost for up to 80 ms keeps the marker as it was, so it doesn't flicker
        if f.is_voicing {
            self.voiced.insert(mic, (f.song_ms, shown));
        } else if let Some((at, v)) = self.voiced.get(&mic) {
            if (0.0..=MARKER_HOLD_MS).contains(&(f.song_ms - at)) {
                shown = MicFrame {
                    lag_ms: shown.lag_ms,
                    ..*v
                };
            }
        }
        self.frames.insert(mic, shown);
        let trail = self.trails.entry(mic).or_default();
        if trail.last().is_some_and(|(t, _)| f.song_ms < *t - 150.0) {
            trail.clear();
        }
        if f.is_voicing && f.display_pitch > 0.0 {
            trail.push((f.song_ms, f.display_pitch));
        }
        let cutoff = f.song_ms - TRAIL_MS - 100.0;
        trail.retain(|(t, _)| *t >= cutoff);
        if let Some(credit) = &ev.credit {
            if credit.to_ms > credit.from_ms {
                let part = f.active_note.as_ref().map(|a| a.part_index).unwrap_or(0);
                let spans = self
                    .credits
                    .entry(mic)
                    .or_default()
                    .entry((part, credit.line_index, credit.note_index))
                    .or_default();
                if let Some(last) = spans.last_mut() {
                    if credit.from_ms - last.1 < 20.0 && credit.to_ms >= last.0 {
                        last.0 = last.0.min(credit.from_ms);
                        last.1 = last.1.max(credit.to_ms);
                        return;
                    }
                }
                spans.push((credit.from_ms, credit.to_ms));
            }
        }
    }

    /// The gap the song is in, as Skip offers it (SingView activeGap, with the song's end as an outro).
    fn active_gap(&self) -> Option<TimelineGap> {
        let pos = self.song_ms;
        let mut gaps = self.gaps.clone();
        if !gaps.iter().any(|g| g.kind == GapKind::Outro) {
            if let Some(end) = self.last_note_end {
                if self.duration_ms - end >= 5000.0 {
                    gaps.push(TimelineGap {
                        kind: GapKind::Outro,
                        start_ms: end,
                        end_ms: self.duration_ms,
                        landing_ms: None,
                    });
                }
            }
        }
        gaps.into_iter().find(|g| {
            pos >= g.start_ms
                && pos < g.end_ms
                && (g.kind == GapKind::Outro || g.end_ms - pos > 4000.0)
        })
    }

    fn gap_at(&self, pos: f64) -> Option<&TimelineGap> {
        self.gaps
            .iter()
            .find(|g| pos >= g.start_ms && pos < g.end_ms)
    }

    /// The pause menu's focus on End song.
    #[cfg(test)]
    pub fn focus_end_song(&mut self) {
        self.pause_idx = self
            .pause_items()
            .iter()
            .position(|i| *i == PauseItem::End)
            .unwrap_or(0);
    }

    fn pause_label(&self, item: PauseItem) -> String {
        match (&self.lost_mic, item) {
            (_, PauseItem::GoOn) if self.pause_mode == PauseMode::NoOutput => "Try again".into(),
            (Some(l), PauseItem::GoOn) if !l.back => {
                format!("Continue without the {} mic", l.color.to_lowercase())
            }
            _ => item.label().into(),
        }
    }

    fn pause_items(&self) -> Vec<PauseItem> {
        match self.pause_mode {
            PauseMode::ConfirmQuit => vec![PauseItem::Keep, PauseItem::QuitNow],
            PauseMode::ConfirmRestart => vec![PauseItem::Keep, PauseItem::RestartNow],
            PauseMode::LostMic | PauseMode::NoOutput => vec![PauseItem::GoOn, PauseItem::End],
            PauseMode::Pause => {
                let mut v = vec![PauseItem::Resume, PauseItem::Restart, PauseItem::Key];
                if self.has_vocals {
                    v.push(PauseItem::Vocal);
                }
                v.extend([PauseItem::Singers, PauseItem::End, PauseItem::Quit]);
                v
            }
        }
    }
}

pub fn format_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 2);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn song_duration_ms(song: &Song) -> f64 {
    song.parts
        .iter()
        .flat_map(|p| p.lines.iter())
        .flat_map(|l| l.notes.iter())
        .map(|n| n.end_ms)
        .fold(song.total_duration_ms.max(1.0), f64::max)
}

/* ---------------- Actions (SingView useAction, SingPause) ---------------- */

/// Sets the song up for singing after Get Ready's Start: who sings, the gaps, the video.
pub fn begin(app: &mut EncoreApp) {
    let song = app.active_song().clone();
    app.sing.video_on = app.backend.settings.video_default;
    app.sing.still = app.backend.settings.reduce_motion;
    app.sing.mouse_at = app.last_t;
    app.sing.show_ratings = app.backend.settings.line_ratings;
    app.sing.setup(&app.get_ready.data, &app.chart);
    let key = app.get_ready.key_shift;
    let duet = app.sing.duet;
    app.sing
        .reset_for_song(key, duet, song.video_path.as_deref());
    app.sing.pos_at = app.last_t;
}

fn open_pause(app: &mut EncoreApp) {
    let st = &mut app.sing;
    st.lost_mic = None;
    // Already paused: what was being changed there stays
    if st.paused_menu {
        st.pause_mode = PauseMode::Pause;
        st.pause_idx = 0;
        st.adjusting = None;
        return;
    }
    st.paused_menu = true;
    st.pause_mode = PauseMode::Pause;
    st.pause_idx = 0;
    st.adjusting = None;
    st.pause_key = st.key_shift;
    st.pause_vocal = (app.backend.settings.guide_vocal_volume * 100.0).round() as i32;
    st.pause_singers = (app.backend.settings.voice_volume * 100.0).round() as i32;
    app.backend.pause_sing_live();
}

/// A singer's mic went missing or came back (`useSingSession`): the song waits.
pub fn on_mic(app: &mut EncoreApp, number: u32, color: String, back: bool) {
    if !app.sing.singers.iter().any(|s| s.mic == number) {
        return;
    }
    if back {
        app.sing.missing.remove(&number);
        if let Some(l) = app.sing.lost_mic.as_mut().filter(|l| l.number == number) {
            l.back = true;
        }
        return;
    }
    app.sing.missing.insert(number);
    open_pause(app);
    app.sing.pause_mode = PauseMode::LostMic;
    app.sing.lost_mic = Some(LostMic {
        number,
        color,
        back,
    });
}

/// The speakers or the TV are gone: the song waits.
pub fn on_output_lost(app: &mut EncoreApp) {
    open_pause(app);
    app.sing.pause_mode = PauseMode::NoOutput;
}

fn resume(app: &mut EncoreApp) {
    let key = app.sing.pause_key;
    if key != app.sing.key_shift {
        app.sing.key_shift = key;
        app.get_ready.key_shift = key;
        app.backend.sing_set_key(key);
    }
    // Back to 3 s before the line being sung, and count 3-2-1 into it (useSingSession resume)
    let cur = app.sing.song_ms;
    let from = app
        .chart
        .parts
        .iter()
        .flat_map(|p| p.lines.iter())
        .filter(|l| cur >= l.start_ms && cur <= l.end_ms)
        .map(|l| l.start_ms)
        .reduce(f64::min)
        .unwrap_or(cur);
    let to = match app.sing.count_until {
        Some(c) if cur < c => c - 3000.0,
        _ => (from - 3000.0).max(0.0),
    };
    app.sing.count_until = Some(to + 3000.0);
    app.sing.paused_menu = false;
    app.sing.adjusting = None;
    seek_local(app, to);
    app.backend.sing_seek_and_resume(to);
}

fn seek(app: &mut EncoreApp, ms: f64) {
    let to = ms.clamp(0.0, app.sing.duration_ms.max(0.0));
    app.sing.count_until = None;
    app.backend.sing_seek(to);
    seek_local(app, to);
}

/// What a seek changes on screen: the clock, the trails, the video; ratings lose their pop and dim (useSingSession seek).
fn seek_local(app: &mut EncoreApp, to: f64) {
    for r in app.sing.ratings.values_mut() {
        r.rating = None;
        r.silent = false;
    }
    app.sing.trails.clear();
    app.sing.seek_guard = Some((to, app.last_t + 1.0));
    app.sing.pos_ms = to;
    app.sing.song_ms = to;
    app.sing.pos_at = app.last_t;
    app.sing.restart_video(to);
}

fn end_song(app: &mut EncoreApp) {
    let sid = app.active_song_id.clone();
    app.sing.paused_menu = false;
    if app.sing.singers.is_empty() {
        app.backend.stop_sing_live();
        if let Some(mut v) = app.sing.video_stream.take() {
            v.stop();
        }
        // Started without singers: nobody to score, so no Results; the song ends back in the library.
        app.dispatch(ShellAction::Navigate(ShellTransition::ExitSinging));
    } else {
        let _ = sid;
        crate::screens::results::open_from_sing(app);
    }
}

fn quit(app: &mut EncoreApp) {
    app.sing.paused_menu = false;
    app.backend.stop_sing_live();
    if let Some(mut v) = app.sing.video_stream.take() {
        v.stop();
    }
    app.dispatch(ShellAction::Navigate(ShellTransition::ExitSinging));
}

fn restart(app: &mut EncoreApp) {
    app.backend.sing_restart();
    let key = app.sing.key_shift;
    let duet = app.sing.duet;
    let vp = app.sing.video_path.clone();
    app.sing.reset_for_song(key, duet, vp.as_deref());
    app.sing.pos_at = app.last_t;
}

fn set_pause_value(app: &mut EncoreApp, item: PauseItem, v: i32) {
    match item {
        PauseItem::Key => app.sing.pause_key = v.clamp(-6, 6),
        PauseItem::Vocal => {
            let v = v.clamp(0, 100);
            app.sing.pause_vocal = v;
            app.backend.settings.guide_vocal_volume = v as f32 / 100.0;
            let s = app.backend.settings.clone();
            app.backend.save_settings(&s);
            app.backend.sing_set_vocal_volume(v as f32 / 100.0);
        }
        PauseItem::Singers => {
            let v = v.clamp(0, 100);
            app.sing.pause_singers = v;
            app.backend.settings.voice_volume = v as f32 / 100.0;
            let s = app.backend.settings.clone();
            app.backend.apply_settings(&s);
        }
        _ => {}
    }
}

/// The slider being adjusted in the pause menu: its value.
pub fn slider_now(app: &EncoreApp) -> Option<i32> {
    let item = app.sing.adjusting?.0;
    (item != PauseItem::Key).then(|| pause_value(&app.sing, item))
}

/// Takes it to `v`.
pub fn slide_to(app: &mut EncoreApp, v: i32) {
    if let Some((item, _)) = app.sing.adjusting {
        set_pause_value(app, item, v);
    }
}

fn pause_value(st: &SingRuntimeState, item: PauseItem) -> i32 {
    match item {
        PauseItem::Key => st.pause_key,
        PauseItem::Vocal => st.pause_vocal,
        _ => st.pause_singers,
    }
}

fn pick(app: &mut EncoreApp, item: PauseItem) {
    match item {
        PauseItem::Resume | PauseItem::GoOn => resume(app),
        PauseItem::Restart => {
            app.sing.pause_mode = PauseMode::ConfirmRestart;
            app.sing.pause_idx = 0;
        }
        PauseItem::Quit => {
            app.sing.pause_mode = PauseMode::ConfirmQuit;
            app.sing.pause_idx = 0;
        }
        PauseItem::Keep => {
            app.sing.pause_mode = PauseMode::Pause;
            app.sing.pause_idx = 0;
        }
        PauseItem::RestartNow => restart(app),
        PauseItem::QuitNow => quit(app),
        PauseItem::End => end_song(app),
        PauseItem::Key | PauseItem::Vocal | PauseItem::Singers => {
            if app.sing.adjusting.is_some() {
                app.sing.adjusting = None;
            } else {
                app.sing.adjusting = Some((item, pause_value(&app.sing, item)));
            }
        }
    }
}

pub fn handle(app: &mut EncoreApp, action: SemanticAction) {
    if !app.sing.paused_menu {
        match action {
            SemanticAction::Pause | SemanticAction::Menu | SemanticAction::Back => open_pause(app),
            SemanticAction::Move(Direction::Left) => {
                let to = app.sing.song_ms - 5000.0;
                seek(app, to);
            }
            SemanticAction::Move(Direction::Right) => {
                let to = app.sing.song_ms + 5000.0;
                seek(app, to);
            }
            SemanticAction::Confirm => {
                if let Some(g) = app.sing.active_gap() {
                    if g.kind == GapKind::Outro {
                        end_song(app);
                    } else {
                        seek(app, g.landing_ms.unwrap_or(g.end_ms - 3000.0));
                    }
                }
            }
            _ => {}
        }
        return;
    }
    let items = app.sing.pause_items();
    if let Some((item, was)) = app.sing.adjusting {
        match action {
            SemanticAction::Move(d @ (Direction::Left | Direction::Right)) => {
                let delta = if d == Direction::Left { -1 } else { 1 };
                let was = pause_value(&app.sing, item);
                let v = if item == PauseItem::Key {
                    was + delta
                } else {
                    next_value(was, delta, app.stride)
                };
                let ends = if item == PauseItem::Key {
                    -6..=6
                } else {
                    0..=100
                };
                if was
                    == if delta < 0 {
                        *ends.start()
                    } else {
                        *ends.end()
                    }
                {
                    motion::stop(delta, app.last_t);
                }
                set_pause_value(app, item, v);
            }
            SemanticAction::Confirm => app.sing.adjusting = None,
            SemanticAction::Back => {
                set_pause_value(app, item, was);
                app.sing.adjusting = None;
            }
            SemanticAction::Menu | SemanticAction::Pause => {
                app.sing.adjusting = None;
                resume(app);
            }
            _ => {}
        }
        return;
    }
    match action {
        SemanticAction::Move(Direction::Up) => {
            app.sing.pause_idx = app.sing.pause_idx.saturating_sub(1)
        }
        SemanticAction::Move(Direction::Down) => {
            app.sing.pause_idx = (app.sing.pause_idx + 1).min(items.len() - 1)
        }
        SemanticAction::Confirm => {
            if let Some(&it) = items.get(app.sing.pause_idx) {
                pick(app, it);
            }
        }
        SemanticAction::Back => {
            if matches!(
                app.sing.pause_mode,
                PauseMode::ConfirmRestart | PauseMode::ConfirmQuit
            ) {
                app.sing.pause_mode = PauseMode::Pause;
                app.sing.pause_idx = 0;
            } else {
                resume(app);
            }
        }
        SemanticAction::Menu | SemanticAction::Pause if app.sing.pause_mode == PauseMode::Pause => {
            resume(app)
        }
        _ => {}
    }
}

/* ---------------- Drawing ---------------- */

fn star_d(cx: f32, cy: f32, r: f32) -> String {
    let mut d = String::new();
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let rr = if i % 2 == 1 { r * 0.45 } else { r };
        let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
        d.push_str(&format!("{}{x:.2},{y:.2}", if i == 0 { "M" } else { "L" }));
    }
    d.push('Z');
    d
}

/// The UltraStar `~` is notation, never shown: a capital after held notes starts a word.
fn display_line(line: &Line) -> Vec<String> {
    let mut out = Vec::with_capacity(line.notes.len());
    let mut after_hold = false;
    let mut prev_char: Option<char> = None;
    for n in &line.notes {
        let mut t = n.lyric.replace('~', "");
        let held_only = n.lyric.contains('~') && t.trim().is_empty();
        if after_hold
            && !n.lyric.starts_with('~')
            && t.chars().next().is_some_and(|c| c.is_uppercase())
            && prev_char.is_some_and(|c| c.is_alphabetic())
        {
            t = format!(" {t}");
        }
        if held_only {
            after_hold = true;
        } else if !t.trim().is_empty() {
            after_hold = false;
        }
        if let Some(c) = t.chars().last() {
            prev_char = Some(c);
        }
        out.push(t);
    }
    out
}

/// The song's cover with the soft blur a video has, or a dark gradient.
fn cover_ground(m: StageMetrics, assets: &AssetBank, song: &LibrarySongItem) -> El {
    let (sw, sh) = (m.px(stage_w()), m.px(stage_h()));
    let ground = el().key("encs_cover_bg");
    let Some(path) = song.cover_path.as_deref() else {
        return ground.size(sw, sh).absolute(0.0, 0.0).linear_gradient(
            std::f32::consts::PI,
            [(0.0, hex("#1C1924")), (1.0, hex("#0A0814"))],
        );
    };
    let (cw, ch) = ((sw + m.px(80.0)) * 1.08, (sh + m.px(80.0)) * 1.08);
    let ground = ground
        .size(cw, ch)
        .absolute((sw - cw) / 2.0, (sh - ch) / 2.0);
    match assets.load_soft(path) {
        Some(px) => ground.pixels_fit(&px, SurfaceFit::Fill),
        None => ground,
    }
}

/// The backdrop: the video (or the blurred cover), an 8 % scrim and the warm veil.
fn backdrop(
    m: StageMetrics,
    assets: &AssetBank,
    song: &LibrarySongItem,
    st: &SingRuntimeState,
) -> El {
    let (sw, sh) = (m.px(stage_w()), m.px(stage_h()));
    let mut b = el()
        .key("encs_backdrop")
        .size(sw, sh)
        .absolute(0.0, 0.0)
        .fill(hex("#07051A"))
        .clip_rounded(0.0);
    let video = st.video_on.then_some(()).and(st.video_stream.as_ref());
    // The picture fades in over what was there, 0.3 s and slower towards the end (`FADE_MS`)
    let there = video.map_or(0.0, |v| match v.age() {
        Some(_) if st.still => 1.0,
        Some(age) => rune::Easing::EASE_OUT.eval((age / 0.3).min(1.0) as f32),
        None => 0.0,
    });
    // The cover shows without a video, or when the picture doesn't come for long
    let cover = match video {
        None => 1.0,
        Some(v) if v.gave_up_waiting() => 1.0,
        Some(v) if v.came_late() => 1.0 - there,
        Some(_) => 0.0,
    };
    if cover > 0.0 {
        b = b.child(cover_ground(m, assets, song).opacity(cover));
    }
    if let Some(vs) = video.filter(|_| there > 0.0) {
        // A picture of about the screen's shape fills it; any other is whole, with its own soft blur in the room left
        // free, and fades into it over 28 px
        let fit = vs.fitted((stage_w(), stage_h())).filter(|f| !f.fills());
        let mut picture = el().key("encs_video").size(sw, sh).absolute(0.0, 0.0);
        if let Some(f) = fit {
            let (cw, ch) = ((sw + m.px(80.0)) * 1.08, (sh + m.px(80.0)) * 1.08);
            b = b.child(
                el().key("encs_video_soft")
                    .size(cw, ch)
                    .absolute((sw - cw) / 2.0, (sh - ch) / 2.0)
                    .native_surface(vs.soft_surface(), SurfaceFit::Fill)
                    .opacity(there),
            );
            picture = el()
                .key("encs_video")
                .size(m.px(f.w), m.px(f.h))
                .absolute(m.px(f.x), m.px(f.y));
            picture = if f.x >= 0.5 {
                picture.mask_fade_x(28.0 / f.w, 28.0 / f.w)
            } else {
                picture.mask_fade_y(28.0 / f.h, 28.0 / f.h)
            };
        }
        b = b.child(
            picture
                .native_surface(vs.surface(), SurfaceFit::Fill)
                .opacity(there),
        );
    }
    b.child(
        el().size(sw, sh)
            .absolute(0.0, 0.0)
            .fill(hexa("#000000", 0.08)),
    )
    .child(el().size(sw, sh).absolute(0.0, 0.0).linear_gradient(
        std::f32::consts::PI,
        [
            (0.0, hexa("#14110F", 0.22)),
            (0.35, hexa("#14110F", 0.04)),
            (1.0, hexa("#14110F", 0.3)),
        ],
    ))
}

struct PitchWindow {
    center: f32,
    span: f32,
}

fn pitch_window(song: &Song, part: usize, key_shift: i32) -> PitchWindow {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    if let Some(p) = song.parts.get(part).or(song.parts.first()) {
        for l in &p.lines {
            for n in &l.notes {
                if n.note_type != NoteType::Freestyle {
                    lo = lo.min(n.pitch as f32);
                    hi = hi.max(n.pitch as f32);
                }
            }
        }
    }
    if !lo.is_finite() {
        lo = 58.0;
        hi = 58.0;
    }
    PitchWindow {
        center: (lo + hi) / 2.0 + key_shift as f32,
        span: (hi - lo + 2.0).max(WINDOW_SEMITONES),
    }
}

/// One lane of the highway (HighwayCanvas): its ground, the now-line, the notes with what each singer earned, the
/// trails and the markers. Coordinates are stage px, local to the lane.
fn lane_el(
    m: StageMetrics,
    assets: &AssetBank,
    song: &Song,
    st: &SingRuntimeState,
    lane: &LaneBox,
    multi_part: bool,
) -> El {
    let (w, h) = (lane.w, lane.h);
    let r = if h < 120.0 { 16.0 } else { 24.0 };
    let pos = st.song_ms;
    let pos_s = pos / 1000.0;
    let win = pitch_window(song, lane.part, st.key_shift);
    let y_of = |pitch: f32| -> f32 {
        let pad = h * 0.09 + 8.0;
        let y = h - pad - ((pitch - (win.center - win.span / 2.0)) / win.span) * (h - pad * 2.0);
        y.clamp(6.0, h - 6.0)
    };
    let now = lane.now_x - lane.x;
    // Disable inherited color motion on the whole lane so nothing on the highway ever fades or
    // flashes across sibling changes (e.g. the overlay canvas taking a marker dot's slot).
    let mut l = el()
        .size(m.px(w), m.px(h))
        .absolute(m.px(lane.x), m.px(lane.y))
        .radius(m.px(r))
        .fill(hexa("#1B1714", 0.3))
        .clip_rounded(m.px(r))
        .motion(rune::Spring::NONE)
        .child(
            el().size(m.px(now), m.px(h))
                .absolute(0.0, 0.0)
                .fill(hexa("#14110F", 0.14)),
        )
        .child(
            el().size(m.px(3.0), m.px(h))
                .absolute(m.px(now - 1.5), 0.0)
                .fill(hexa("#F4EFE6", 0.85)),
        );

    let lines = song
        .parts
        .get(lane.part)
        .or(song.parts.first())
        .map(|p| p.lines.as_slice())
        .unwrap_or(&[]);
    let nh = (h * 0.14).clamp(30.0, 38.0);
    let font_px = if nh >= 36.0 {
        24.0
    } else if nh >= 32.0 {
        22.0
    } else {
        20.0
    };
    let mut notes = el()
        .size(m.px(w), m.px(h))
        .absolute(0.0, 0.0)
        .motion(rune::Spring::NONE);
    let mut over = Shape::new().view_box(m.px(w), m.px(h));
    let mut has_over = false;
    for (li, line) in lines.iter().enumerate() {
        if line.end_ms < pos - 2000.0 || line.start_ms > pos + 6000.0 {
            continue;
        }
        for (ni, note) in line.notes.iter().enumerate() {
            let (s0, s1) = (note.start_ms / 1000.0, note.end_ms / 1000.0);
            let nx = now + ((s0 - pos_s) as f32) * lane.pps;
            let nw = ((s1 - s0) as f32) * lane.pps;
            let ew = nw.max(nh);
            if nx + ew < -20.0 || nx > w + 20.0 {
                continue;
            }
            let ny = y_of(note.pitch as f32 + st.key_shift as f32);
            let gold = matches!(note.note_type, NoteType::Golden | NoteType::RapGolden);
            let free = note.note_type == NoteType::Freestyle;
            let mut cap = el()
                .key(format!("n_{li}_{ni}"))
                .size(m.px(ew), m.px(nh))
                .absolute(m.px(nx), m.px(ny - nh / 2.0))
                .radius(R_PILL)
                .fill(if gold {
                    hexa("#5A400A", 0.7)
                } else {
                    hexa("#2E2925", 0.92)
                })
                .clip_rounded(m.px(nh / 2.0));
            let band = nh / lane.mics.len().max(1) as f32;
            for (row_i, &si) in lane.mics.iter().enumerate() {
                let s = &st.singers[si];
                if let Some(spans) = st
                    .credits
                    .get(&s.mic)
                    .and_then(|c| c.get(&(lane.part, li, ni)))
                {
                    for (span_i, &(a, b)) in spans.iter().enumerate() {
                        let fx =
                            |ms: f64| (((ms / 1000.0 - s0) / (s1 - s0).max(0.001)) as f32) * ew;
                        let (ax, bx) = (fx(a), fx(b.min(pos)));
                        if bx > ax {
                            cap = cap.child(
                                el().key(format!("c_{row_i}_{span_i}"))
                                    .size(m.px(bx - ax), m.px(band))
                                    .absolute(m.px(ax), m.px(row_i as f32 * band))
                                    .fill(s.color),
                            );
                        }
                    }
                }
            }
            if gold {
                cap = cap.border(m.px(2.5), tokens::gold());
            } else if free {
                cap = cap
                    .border(m.px(2.5), hex("#8C847A"))
                    .border_dash(m.px(8.0), m.px(8.0));
            }
            notes = notes.child(cap);
            // Regular notes dim continuously as they cross the now-line instead of popping at the end.
            if !gold && !free {
                let cut = (now - nx).clamp(0.0, ew);
                let pill = |key: String, x_off: f32, color: Color| {
                    el().key(key)
                        .size(m.px(ew), m.px(nh))
                        .absolute(m.px(x_off), 0.0)
                        .radius(R_PILL)
                        .border(m.px(2.5), color)
                };
                if cut > 0.0 {
                    notes = notes.child(
                        el().key(format!("bp_{li}_{ni}"))
                            .size(m.px(cut), m.px(nh))
                            .absolute(m.px(nx), m.px(ny - nh / 2.0))
                            .clip_x()
                            .child(pill(format!("bpi_{li}_{ni}"), 0.0, hex("#5E5750"))),
                    );
                }
                if cut < ew {
                    notes = notes.child(
                        el().key(format!("bn_{li}_{ni}"))
                            .size(m.px(ew - cut), m.px(nh))
                            .absolute(m.px(nx + cut), m.px(ny - nh / 2.0))
                            .clip_x()
                            .child(pill(format!("bni_{li}_{ni}"), -cut, hex("#CFC7BC"))),
                    );
                }
            }
            let word = note.lyric.replace('~', "");
            let word = word.trim();
            if !word.is_empty() {
                notes = notes.child(
                    el().key(format!("w_{li}_{ni}"))
                        .size(m.px(ew), m.px(nh))
                        .absolute(m.px(nx), m.px(ny - nh / 2.0))
                        .center()
                        .child(
                            text(word)
                                .font(lh(body(m.px(font_px), 700.0), 1.0))
                                .color(tokens::ivory())
                                .text_stroke(m.px(2.0), hexa("#14110F", 0.95))
                                .nowrap(),
                        ),
                );
            }
            if gold {
                let d = star_d(m.px(nx + ew - 2.0), m.px(ny - nh / 2.0 - 12.0), m.px(11.0));
                over = over.fill_svg(&d, tokens::gold()).stroke_svg(
                    &d,
                    m.px(2.0),
                    LineCap::Round,
                    tokens::ink(),
                );
                has_over = true;
            }
        }
    }
    if lane.dim {
        notes = notes.opacity(0.5);
    }
    l = l.child(notes);

    // Trails: the last 0.55 s of each mic's pitch, fading out behind the marker
    if !lane.dim {
        for &si in &lane.mics {
            let s = &st.singers[si];
            let Some(trail) = st.trails.get(&s.mic) else {
                continue;
            };
            let lag = st.frames.get(&s.mic).map(|f| f.lag_ms).unwrap_or(0.0);
            let head = now - (lag / 1000.0) as f32 * lane.pps;
            let width = if h < 200.0 { 5.0 } else { 7.0 };
            for pair in trail.windows(2) {
                let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
                if t1 - t0 > TRAIL_GAP_MS || t0 < pos - TRAIL_MS {
                    continue;
                }
                let x0 = head + ((t0 - pos) / 1000.0) as f32 * lane.pps;
                let x1 = head + ((t1 - pos) / 1000.0) as f32 * lane.pps;
                let a = (1.0 - ((pos - t1) / TRAIL_MS) as f32).clamp(0.0, 1.0) * 0.75;
                over = over.line(
                    [m.px(x0), m.px(y_of(p0))],
                    [m.px(x1), m.px(y_of(p1))],
                    m.px(width),
                    LineCap::Round,
                    tokens::with_alpha(s.color, a),
                );
                has_over = true;
            }
        }
    }
    if has_over {
        l = l.child(
            canvas(over)
                .key("over")
                .size(m.px(w), m.px(h))
                .absolute(0.0, 0.0),
        );
    }

    // Markers on the now-line, nudged left when two sit on the same pitch
    if !lane.dim {
        let rr = if h < 200.0 {
            13.0
        } else if h < 320.0 {
            15.0
        } else {
            18.0
        };
        // Markers at about the same height fan out to the left, highest first, gliding there (HighwayCanvas)
        let height = |mic: u32| y_of(st.frames.get(&mic).map_or(60.0, |f| f.pitch));
        let mut order: Vec<u32> = lane.mics.iter().map(|si| st.singers[*si].mic).collect();
        order.sort_by(|a, b| height(*a).total_cmp(&height(*b)));
        let (mut cluster, mut last) = (0.0f32, -999.0f32);
        for mic in order {
            let y = height(mic);
            cluster = if y - last < rr * 1.5 {
                cluster + 1.0
            } else {
                0.0
            };
            last = y;
            let want = (cluster * rr * 1.7).min(now - rr * 2.0);
            let mut all = st.marker_x.borrow_mut();
            let (x, at) = all.entry(mic).or_insert((0.0, st.now - 1.0 / 60.0));
            let dt = (st.now - *at).max(0.0) as f32;
            *x = if st.still {
                want
            } else {
                *x + (want - *x) * (dt * 10.0).min(1.0)
            };
            *at = st.now;
        }
        for &si in &lane.mics {
            let s = &st.singers[si];
            let f = st.frames.get(&s.mic).copied();
            let pitch = f.map(|f| f.pitch).unwrap_or(60.0);
            let y = y_of(pitch).clamp(rr + 5.0, h - rr - 5.0);
            let aside = st.marker_x.borrow().get(&s.mic).map_or(0.0, |x| x.0);
            let lag = f.map(|f| f.lag_ms).unwrap_or(0.0);
            let x = (now - aside - (lag / 1000.0) as f32 * lane.pps).max(rr * 2.0);
            let idle = !f.is_some_and(|f| f.voicing);
            let d = 2.0 * rr + 4.0;
            let mut dot = el()
                .key(format!("dot_{}", s.mic))
                .size(m.px(d), m.px(d))
                .absolute(m.px(x - d / 2.0), m.px(y - d / 2.0))
                .radius(R_PILL)
                .fill(s.color)
                .border(m.px(4.0), tokens::ink())
                .center();
            if let Some(px) = s.emoji.as_deref().and_then(|e| assets.emoji_pixels(e)) {
                dot = dot.child(emoji(&px, m.px(rr * 1.5)).key("emoji").opacity(if idle {
                    0.55
                } else {
                    1.0
                }));
            }
            if idle {
                dot = dot.child(
                    el().key("idle")
                        .size(m.px(d), m.px(d))
                        .absolute(0.0, 0.0)
                        .radius(R_PILL)
                        .fill(hexa("#14110F", 0.55)),
                );
            }
            l = l.child(dot);
        }
    }

    // The lane's badge: its part and singers when the song has several parts
    if multi_part {
        let badge_h = (h * 0.22).round().clamp(26.0, 36.0);
        let chip_r = ((badge_h - 10.0) / 2.0).round().max(9.0);
        let fs = (badge_h * 0.5).round().clamp(13.0, 18.0);
        let mut b = row()
            .key("badge")
            .h(m.px(badge_h))
            .px(m.px(14.0))
            .gap(m.px(8.0))
            .center_y()
            .radius(R_PILL)
            .fill(hexa("#211D1A", 0.92))
            .absolute(
                m.px(14.0),
                m.px(((h - badge_h) / 2.0).round().clamp(6.0, 10.0)),
            )
            .child(
                text(&lane.label)
                    .font(lh(body(m.px(fs), 700.0), 1.0))
                    .color(hex("#CFC7BC"))
                    .nowrap(),
            );
        if !lane.mics.is_empty() {
            let mut chips = row().gap(m.px(4.0));
            for &si in &lane.mics {
                let s = &st.singers[si];
                let mut c = el()
                    .size(m.px(chip_r * 2.0), m.px(chip_r * 2.0))
                    .radius(R_PILL)
                    .fill(s.color)
                    .center();
                c = match s.emoji.as_deref().and_then(|e| assets.emoji_pixels(e)) {
                    Some(px) => c.child(emoji(&px, m.px(chip_r * 1.3))),
                    None => c.child(
                        text(s.mic.to_string())
                            .font(lh(
                                display_tracked(
                                    m.px((chip_r * 1.15).round().clamp(11.0, 14.0)),
                                    800.0,
                                    0.0,
                                ),
                                1.0,
                            ))
                            .color(tokens::ink()),
                    ),
                };
                chips = chips.child(c);
            }
            b = b.child(chips);
        }
        l = l.child(if lane.dim { b.opacity(0.6) } else { b });
    }
    let _ = lane.first_in_part;
    l
}

/// What a lyric block shows now (SingLyrics): the line with its wipe, the line after it and the lead-in dots.
struct LyricNow {
    syllables: Vec<(String, f32)>,
    next: String,
    lead_in: u32,
    /// Seconds since the count came to `lead_in`.
    lead_in_since: f32,
    has_lead_in: bool,
}

/// The count of the lead-in dots `left` seconds before the line, and for how long it has been that.
fn count_in(left: f64) -> Option<(u32, f32)> {
    (left > 0.0 && left <= 3.0).then(|| (left.ceil() as u32, (left.ceil() - left) as f32))
}

fn lyric_now(song: &Song, st: &SingRuntimeState, part: usize, title_up: bool) -> LyricNow {
    let pos = st.song_ms;
    let lines = song
        .parts
        .get(part)
        .or(song.parts.first())
        .map(|p| p.lines.as_slice())
        .unwrap_or(&[]);
    let text_of = |l: &Line| display_line(l).concat();
    let act = lines
        .iter()
        .position(|l| pos >= l.start_ms && pos <= l.end_ms);
    let nx = lines.iter().position(|l| l.start_ms > pos);
    let prev = lines.iter().rposition(|l| l.end_ms <= pos);
    let gap = st.gap_at(pos);
    let mut out = LyricNow {
        syllables: Vec::new(),
        next: String::new(),
        lead_in: 0,
        lead_in_since: 0.0,
        has_lead_in: false,
    };
    let upcoming = |o: &mut LyricNow, i: usize| {
        o.syllables = display_line(&lines[i])
            .into_iter()
            .map(|t| (t, 0.0))
            .collect();
        o.next = lines.get(i + 1).map(text_of).unwrap_or_default();
    };
    if let Some(i) = act {
        let l = &lines[i];
        out.syllables = display_line(l)
            .into_iter()
            .zip(&l.notes)
            .map(|(t, n)| {
                (
                    t,
                    (((pos - n.start_ms) / n.duration_ms.max(1.0)) as f32).clamp(0.0, 1.0),
                )
            })
            .collect();
        out.next = nx.map(|j| text_of(&lines[j])).unwrap_or_default();
    } else if gap.is_some_and(|g| g.kind == GapKind::Outro) {
    } else if let Some((g, j)) = (gap, nx).into_both() {
        if g.end_ms - pos <= 5000.0 {
            upcoming(&mut out, j);
            out.has_lead_in = true;
            let left = (lines[j].start_ms - pos) / 1000.0;
            if let Some(count) = count_in(left) {
                (out.lead_in, out.lead_in_since) = count;
            }
        } else if !title_up {
            out.next = text_of(&lines[j]);
        }
    } else if gap.is_some() {
    } else if let Some(j) = nx {
        upcoming(&mut out, j);
        let rest = match prev {
            Some(p) => (lines[j].start_ms - lines[p].end_ms) / 1000.0,
            None => lines[j].start_ms / 1000.0,
        };
        let left = (lines[j].start_ms - pos) / 1000.0;
        out.has_lead_in = rest >= 3.0;
        if let Some(count) = count_in(left).filter(|_| out.has_lead_in) {
            (out.lead_in, out.lead_in_since) = count;
        }
    }
    if title_up && act.is_none() {
        out.next.clear();
    }
    out
}

trait IntoBoth<A, B> {
    fn into_both(self) -> Option<(A, B)>;
}
impl<A, B> IntoBoth<A, B> for (Option<A>, Option<B>) {
    fn into_both(self) -> Option<(A, B)> {
        match self {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    }
}

const LEAD_IN_EM: f32 = 3.0 * 0.22 + 2.0 * 0.18 + 0.4;

fn lyric_block(
    m: StageMetrics,
    song: &Song,
    st: &SingRuntimeState,
    b: &LyricBox,
    title_up: bool,
) -> El {
    let now = lyric_now(song, st, b.part, title_up);
    let pad_x = if b.w < 1728.0 { 24.0 } else { 56.0 };
    let room = b.w - 2.0 * pad_x;
    // FitLine: the line shrinks to fit its room (Bricolage 800 runs about 0.45 em a character)
    let chars: usize = now.syllables.iter().map(|(t, _)| t.chars().count()).sum();
    let natural = chars as f32 * 0.45 * b.cur;
    let need = natural
        + if now.has_lead_in {
            2.0 * LEAD_IN_EM * b.cur
        } else {
            0.0
        };
    let size = if need > room && need > 0.0 {
        (b.cur * room / need).max(b.cur * 0.4)
    } else {
        b.cur
    };
    let line_font = lh(display_tracked(m.px(size), 800.0, -0.02), 1.15);
    let stroke = hexa("#14110F", 0.5);
    let mut words = row().items_baseline();
    for (t, wipe) in &now.syllables {
        if t.is_empty() {
            continue;
        }
        let base = text(t.as_str())
            .font(line_font)
            .color(tokens::ivory())
            .text_stroke(m.px(size * 0.05), stroke)
            .text_shadow(
                0.0,
                m.px(size * 0.04),
                m.px(size * 0.4),
                hexa("#14110F", 0.4),
            )
            .nowrap();
        let mut syl = el().child(base);
        if *wipe > 0.0 {
            syl = syl.child(
                el().absolute(0.0, 0.0)
                    .w_frac(*wipe)
                    .h_full()
                    .clip_x()
                    .child(
                        text(t.as_str())
                            .font(line_font)
                            .color(tokens::lyric_sung())
                            .text_stroke(m.px(size * 0.05), stroke)
                            .nowrap(),
                    ),
            );
        }
        words = words.child(syl);
    }
    let mut line = row().min_h(m.px(b.cur * 1.15)).center_y().justify_center();
    if now.lead_in > 0 {
        let dot = m.px(size * 0.22);
        let mut dots = row().gap(m.px(size * 0.18)).mr(m.px(size * 0.4)).center_y();
        // Those still lit beat with every count, by the song's own clock
        let beat = motion::beat(now.lead_in_since, 0.4);
        for n in [3u32, 2, 1] {
            dots = dots.child(
                el().size(dot, dot)
                    .scale(if n <= now.lead_in { beat } else { 1.0 })
                    .radius(R_PILL)
                    .fill(if n <= now.lead_in {
                        tokens::lyric_sung()
                    } else {
                        tokens::raised_2()
                    }),
            );
        }
        // The dots hang off the line's left edge, so the line stays centred
        let dw = 3.0 * dot + 2.0 * m.px(size * 0.18) + m.px(size * 0.4);
        // Its own key: without it the first syllable takes a dot's place when the count ends, and the dot's colour
        // fades out behind it as a box
        line = line.child(
            row()
                .key("encs_count_in")
                .center_y()
                .ml(-dw)
                .child(dots)
                .child(words),
        );
    } else {
        line = line.child(words);
    }
    let next = text(now.next.as_str())
        .font(lh(body(m.px(b.nxt), 600.0), 1.25))
        .color(tokens::text_2())
        .text_stroke(m.px(b.nxt * 0.04), hexa("#14110F", 0.5))
        .text_shadow(
            0.0,
            m.px(b.nxt * 0.06),
            m.px(b.nxt * 0.45),
            hexa("#14110F", 0.6),
        )
        .nowrap()
        .truncate();
    col()
        .size(m.px(b.w), m.px(b.h))
        .absolute(m.px(b.x), m.px(b.y))
        .px(m.px(pad_x))
        .center()
        .gap(m.px(6.0))
        .child(line)
        .child(
            el().min_h(m.px(b.nxt * 1.25))
                .max_w_frac(1.0)
                .center()
                .child(next),
        )
}

/// The song overview under the score bar (SongOverview): every phrase on a thin track, sung ones ivory. While `live`, a
/// click jumps there.
fn overview(m: StageMetrics, song: &Song, st: &SingRuntimeState, live: bool) -> El {
    let w = stage_w() - 2.0 * SAFE_X;
    let total = if st.duration_ms > 0.0 {
        st.duration_ms
    } else {
        song.total_duration_ms.max(1.0)
    };
    let mut iv: Vec<(f64, f64)> = Vec::new();
    let mut gold: Vec<(f64, f64)> = Vec::new();
    for p in &song.parts {
        for l in &p.lines {
            if !l.notes.is_empty() {
                iv.push((l.start_ms, l.end_ms));
            }
            for n in &l.notes {
                if matches!(n.note_type, NoteType::Golden | NoteType::RapGolden) {
                    gold.push((n.start_ms, n.end_ms));
                }
            }
        }
    }
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (a, b) in iv {
        match merged.last_mut() {
            Some(last) if a - last.1 < 250.0 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    let at = (st.song_ms / total).clamp(0.0, 1.0);
    let at_ms = at * total;
    let mut track = el()
        .size(m.px(w), m.px(OV_H))
        .absolute(m.px(SAFE_X), m.px(OV_Y))
        .radius(R_PILL)
        .fill(hexa("#211D1A", 0.86))
        .clip_rounded(m.px(OV_H / 2.0));
    let mut bar = |a: f64, b: f64, min_pct: f64, is_gold: bool| {
        let x = (a / total) as f32 * w;
        let bw = (((b - a) / total).max(min_pct / 100.0)) as f32 * w;
        let r = if is_gold { m.px(2.0) } else { R_PILL };
        // The sung part, cut at the marker
        let cut = ((at_ms / total) as f32 * w).clamp(x, x + bw);
        let (sung, coming) = if is_gold {
            (tokens::gold(), hexa("#FFC23D", 0.5))
        } else {
            (tokens::ivory(), hex("#5E5750"))
        };
        let mut seg = el()
            .size(m.px(bw), m.px(OV_H - 8.0))
            .absolute(m.px(x), m.px(4.0))
            .radius(r)
            .fill(coming)
            .clip_rounded(if is_gold { m.px(2.0) } else { m.px(3.0) });
        if cut > x {
            seg = seg.child(
                el().size(m.px(cut - x), m.px(OV_H - 8.0))
                    .absolute(0.0, 0.0)
                    .fill(sung),
            );
        }
        track = std::mem::replace(&mut track, el()).child(seg);
    };
    for (a, b) in merged {
        bar(a, b, 0.2, false);
    }
    for (a, b) in gold {
        bar(a, b, 0.15, true);
    }
    let mx = SAFE_X + at as f32 * w;
    let strip = el()
        .size(m.px(stage_w()), m.px(OV_Y + 30.0))
        .absolute(0.0, 0.0)
        .child(track)
        .child(
            el().size(m.px(6.0), m.px(26.0))
                .absolute(m.px(mx - 3.0), m.px(OV_Y + OV_H / 2.0 - 13.0))
                .radius(m.px(3.0))
                .fill(tokens::ivory())
                .outline(m.px(3.0), 0.0, tokens::stage()),
        );
    if !live {
        return strip;
    }
    // Higher than the track, so it is easy to hit. It takes no focus: Space and Enter stay with Skip.
    strip.child(
        el().key("encs_overview")
            .size(m.px(w), m.px(OV_H + 2.0 * OV_REACH))
            .absolute(m.px(SAFE_X), m.px(OV_Y - OV_REACH))
            .cursor(Cursor::Pointer)
            .on_background_press(move |a: &mut EncoreApp, tx: &mut rune::Tx| {
                if let Some(p) = tx.press_point() {
                    seek(a, f64::from(p.x / p.w.max(1.0)).clamp(0.0, 1.0) * total);
                }
            }),
    )
}

/// The score bar (ScoreBar): one card per singer, and the time.
/// One singer's score pill.
fn score_card(m: StageMetrics, assets: &AssetBank, st: &SingRuntimeState, c: &CardBox) -> El {
    let s = &st.singers[c.singer];
    let (chip, gap, pl, pr, score_px) = if c.narrow {
        (40.0, 12.0, 12.0, 16.0, 26.0)
    } else {
        (52.0, 16.0, 14.0, 24.0, 32.0)
    };
    let mut ch = el()
        .size(m.px(chip), m.px(chip))
        .radius(R_PILL)
        .fill(s.color)
        .center();
    ch = match s.emoji.as_deref().and_then(|e| assets.emoji_pixels(e)) {
        Some(px) => ch.child(emoji(&px, m.px(chip * 0.58))),
        None => ch.child(
            text(s.mic.to_string())
                .font(lh(
                    display_tracked(m.px(if c.narrow { 19.0 } else { 24.0 }), 800.0, -0.02),
                    1.0,
                ))
                .color(tokens::ink()),
        ),
    };
    let score = st.scores.get(&s.mic).copied().unwrap_or(0);
    let rs = st.ratings.get(&s.mic).copied();
    let age = rs.map(|r| st.now - r.at).unwrap_or(f64::INFINITY);
    let missing = st.missing.contains(&s.mic);
    let dim = missing || rs.is_some_and(|r| r.silent);
    // The line rating after the name for 1.6 s (0.5 s, scale 0.7 → 1.12 → 1).
    let shown = rs
        .filter(|_| st.show_ratings && !missing && age < 1.6)
        .and_then(|r| r.rating);
    let mut line = row().min_w(0.0).gap(m.px(8.0)).items_baseline().child(
        text(&s.name)
            .font(body(m.px(16.0), 600.0))
            .color(tokens::text_3())
            .nowrap()
            .truncate()
            .shrink(),
    );
    if let Some(r) = shown {
        use encore_core::scoring::LineRating as L;
        let (label, color) = match r {
            L::Perfect => ("Perfect!", s.color),
            L::Great => ("Great!", s.color),
            L::Good => ("Good", tokens::text_2()),
        };
        let k = (age / 0.5).clamp(0.0, 1.0) as f32;
        let (sc, op) = if k < 0.6 {
            (0.7 + (1.12 - 0.7) * k / 0.6, k / 0.6)
        } else {
            (1.12 - 0.12 * (k - 0.6) / 0.4, 1.0)
        };
        line = line.child(
            text(label)
                .font(body(m.px(16.0), 800.0))
                .color(color)
                .nowrap()
                .origin(0.0, 0.5)
                .scale(sc)
                .opacity(op),
        );
    }
    let score_el = if dim {
        text(if missing {
            "Not scored".to_string()
        } else {
            format_thousands(score)
        })
        .font(tokens::tnum(lh(body(m.px(17.0), 600.0), 1.0)))
        .color(tokens::text_3())
        .nowrap()
    } else {
        text(format_thousands(score))
            .font(tokens::tnum(lh(
                display_tracked(m.px(score_px), 800.0, -0.02),
                1.0,
            )))
            .color(tokens::ivory())
            .nowrap()
    };
    // A Perfect line throws sparkles when its golden notes were all sung through.
    let perfect =
        rs.filter(|r| r.rating == Some(encore_core::scoring::LineRating::Perfect) && !r.silent);
    let mut card = row()
        .flex_basis(m.px(if c.narrow { 200.0 } else { 300.0 }))
        .shrink()
        .min_w(0.0)
        .h_full()
        .pl(m.px(pl))
        .pr(m.px(pr))
        .gap(m.px(gap))
        .center_y()
        .radius(m.px(R_XL))
        .fill(hexa("#211D1A", 0.86))
        .backdrop_blur(m.px(12.0))
        .child(ch)
        .child(col().min_w(0.0).gap(m.px(2.0)).child(line).child(score_el));
    if let Some(r) = perfect.filter(|r| r.golden && !st.still && age < finale::CARD_S) {
        if let Some(b) = st.card_rects.get(&s.mic) {
            card = card.child(finale::card_sparkles(
                m,
                b[2],
                b[3],
                age,
                (r.at * 1000.0) as u32 ^ s.mic.wrapping_mul(0x9E37),
            ));
        }
    }
    if dim {
        card = card.opacity(0.45);
    }
    card
}

/// The score pill of a mic, for the flight out of Get Ready.
pub fn pill(
    m: StageMetrics,
    assets: &AssetBank,
    chart: &Song,
    st: &SingRuntimeState,
    mic: u32,
) -> Option<El> {
    let layout = compute_layout(chart.parts.len(), &st.singers, false);
    layout
        .cards
        .iter()
        .find(|c| st.singers[c.singer].mic == mic)
        .map(|c| score_card(m, assets, st, c))
}

/// A ring with a gap that turns: once round in 0.9 s.
pub fn spinner(size: f32, stroke: f32, color: Color, now: f64, still: bool) -> El {
    let r = size / 2.0 - stroke / 2.0;
    let c = size / 2.0;
    // The transparent right border leaves the quarter from -45 to 45 degrees open
    let k = r * std::f32::consts::FRAC_1_SQRT_2;
    let d = format!("M{} {}A{r} {r} 0 1 1 {} {}", c + k, c + k, c + k, c - k);
    let turn = if still {
        std::f32::consts::FRAC_PI_2
    } else {
        ((now / 0.9) % 1.0) as f32 * std::f32::consts::TAU
    };
    canvas(
        Shape::new()
            .view_box(size, size)
            .stroke_svg(&d, stroke, LineCap::Butt, color),
    )
    .size(size, size)
    .rotate(turn)
}

/// Waiting for the live vocal split after a seek.
fn split_wait(m: StageMetrics, st: &SingRuntimeState, t0: f64) -> El {
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(hexa("#14110F", 0.35))
        .opacity(((st.now - t0) / 0.2).clamp(0.0, 1.0) as f32)
        .inert()
        .child(
            col()
                .items_center()
                .gap(m.px(28.0))
                .child(
                    spinner(m.px(84.0), m.px(8.0), tokens::ivory(), st.now, st.still).drop_shadow(
                        0.0,
                        m.px(6.0),
                        m.px(30.0),
                        hexa("#14110F", 0.7),
                    ),
                )
                .child(
                    text("Separating vocals…")
                        .font(display_tracked(m.px(34.0), 700.0, -0.01))
                        .color(tokens::ivory())
                        .nowrap()
                        .drop_shadow(0.0, m.px(4.0), m.px(24.0), hexa("#14110F", 0.8)),
                ),
        )
}

/// `fly`: seconds into the flight out of Get Ready; a pill shows once its singer has landed in it.
fn score_bar(
    m: StageMetrics,
    assets: &AssetBank,
    st: &SingRuntimeState,
    layout: &SingLayout,
    fly: Option<(f32, &[u32])>,
) -> El {
    let mut cards = row().grow(1.0).min_w(0.0).gap(m.px(10.0));
    for c in &layout.cards {
        let mic = st.singers[c.singer].mic;
        let mut card = score_card(m, assets, st, c).on_layout(move |a: &mut EncoreApp, r| {
            a.sing.card_rects.insert(mic, r);
        });
        if let Some((t, order)) = fly {
            if order
                .iter()
                .position(|x| *x == mic)
                .is_some_and(|i| moves::row_flight(t, i).0 < 1.0)
            {
                card = card.opacity(0.0);
            }
        }
        if c.gap_before {
            card = card.ml(m.px(26.0));
        }
        cards = cards.child(card);
    }
    let total = if st.duration_ms > 0.0 {
        st.duration_ms
    } else {
        0.0
    };
    let time = col()
        .w(m.px(158.0))
        .h_full()
        .radius(m.px(R_XL))
        .fill(hexa("#211D1A", 0.86))
        .backdrop_blur(m.px(12.0))
        .center()
        .gap(m.px(2.0))
        .child(
            text(format_minutes(st.song_ms))
                .font(tokens::tnum(lh(
                    display_tracked(m.px(30.0), 800.0, -0.02),
                    1.0,
                )))
                .color(tokens::ivory())
                .nowrap(),
        )
        .child(
            text(format!("/ {}", format_minutes(total)))
                .font(tokens::tnum(body(m.px(15.0), 600.0)))
                .color(tokens::text_3())
                .nowrap(),
        );
    row()
        .size(m.px(stage_w() - 2.0 * SAFE_X), m.px(SCORE_BAR_H))
        .absolute(m.px(SAFE_X), m.px(SAFE_TOP))
        .gap(m.px(16.0))
        .child(cards)
        .child(risen(m, time, fly.map(|f| f.0)))
}

/// `encrs-rise`: a piece coming up while the flight runs.
fn risen(m: StageMetrics, e: El, fly: Option<f32>) -> El {
    match fly.map(moves::rise) {
        Some(r) if r.piece < 1.0 => e.opacity(r.piece).offset(0.0, m.px(r.down)),
        _ => e,
    }
}

/// The title, lower left, for the first seconds (SongTitle).
fn song_title(m: StageMetrics, assets: &AssetBank, song: &LibrarySongItem, fly: Option<f32>) -> El {
    let mut r =
        row()
            .gap(m.px(24.0))
            .center_y()
            .pin(Some(m.px(96.0)), None, None, Some(m.px(56.0)));
    if let Some(px) = song
        .cover_path
        .as_deref()
        .and_then(|p| assets.load_cover(p))
    {
        // The flying cover lands here
        let here = fly.is_none_or(|t| moves::card_flight(t).0 >= 1.0);
        r = r.child(
            el().size(m.px(112.0), m.px(112.0))
                .radius(m.px(R_L))
                .clip_rounded(m.px(R_L))
                .pixels_fit(&px, SurfaceFit::Fill)
                .opacity(if here { 1.0 } else { 0.0 }),
        );
    }
    let (words, left) = fly.map_or((1.0, 0.0), moves::title_words);
    r.child(
        col()
            .opacity(words)
            .offset(m.px(left), 0.0)
            .drop_shadow(0.0, m.px(2.0), m.px(16.0), hexa("#14110F", 0.7))
            .child(
                text(&song.title)
                    .font(lh(display_tracked(m.px(64.0), 800.0, -0.035), 1.0))
                    .color(tokens::ivory())
                    .nowrap(),
            )
            .child(
                text(&song.artist)
                    .font(display_tracked(m.px(30.0), 500.0, 0.0))
                    .color(tokens::text_2())
                    .nowrap()
                    .mt(m.px(8.0)),
            ),
    )
}

/// Skip, lower right, while a long gap plays (SkipOffer).
fn skip_offer(m: StageMetrics, input: &InputState, gap: &TimelineGap) -> El {
    let label = match gap.kind {
        GapKind::Intro => "Skip intro",
        GapKind::Break => "Skip break",
        GapKind::Outro => "Skip end",
    };
    let offer = row()
        .key("encs_skip")
        .h(m.px(64.0))
        .pl(m.px(16.0))
        .pr(m.px(28.0))
        .gap(m.px(14.0))
        .center_y()
        .radius(R_PILL)
        .fill(hexa("#211D1A", 0.92))
        .backdrop_blur(m.px(12.0))
        .pin(None, None, Some(m.px(96.0)), Some(m.px(48.0)))
        .cursor(Cursor::Pointer)
        .on_press(|a: &mut EncoreApp| handle(a, SemanticAction::Confirm))
        .child(glyph_el(
            m,
            input,
            &["confirm"],
            GlyphKind::Filled,
            false,
            tokens::ivory(),
        ))
        .child(
            text(label)
                .font(body(m.px(22.0), 700.0))
                .color(tokens::ivory())
                .nowrap(),
        );
    let offer = motion::gives(offer, "encs_skip", true);
    motion::enter(m, offer, (0.0, 10.0), 0.4, motion::EASE_OUT)
}

fn step(
    m: StageMetrics,
    id: &str,
    label: &str,
    enabled: bool,
    adjusting: bool,
    on_press: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let on = adjusting && enabled;
    let b = el()
        .size(m.px(40.0), m.px(40.0))
        .radius(R_PILL)
        .border(m.px(2.0), if on { tokens::ivory() } else { tokens::line() })
        .center()
        .child(
            text(label)
                .font(lh(body(m.px(20.0), 600.0), 1.0))
                .color(if on { tokens::ink() } else { tokens::text_2() }),
        );
    let b = if on { b.fill(tokens::ivory()) } else { b };
    let b = if enabled { b } else { b.opacity(0.3) };
    let b = b
        .key(format!("{id}_{label}"))
        .cursor(Cursor::Pointer)
        .on_press(on_press);
    motion::stepping(b, id, if label == "+" { 1 } else { -1 })
}

/// The value `v` of the control `id`, as `words`.
fn value_el(m: StageMetrics, id: &str, v: i32, words: &str, min_w: f32, sub: Option<&str>) -> El {
    let draw = |s: &str| {
        text(s)
            .font(tokens::tnum(display_tracked(m.px(22.0), 800.0, -0.02)))
            .color(tokens::ivory())
            .nowrap()
    };
    let mut c = col()
        .min_w(m.px(min_w))
        .items_center()
        .instant_changes()
        .child(motion::turning_to(m, id, v as f32, None, words, 18.0, draw));
    if let Some(s) = sub {
        c = c.child(
            text(s)
                .font(lh(body(m.px(12.0), 600.0), 1.0))
                .color(tokens::text_3())
                .opacity(0.8)
                .mt(m.px(2.0))
                .nowrap(),
        );
    }
    c
}

/// A row of the pause menu, with a Stepper or Slider for a value.
fn pause_row(m: StageMetrics, st: &SingRuntimeState, item: PauseItem, idx: usize) -> El {
    let focused = st.pause_idx == idx;
    let adjusting = st.adjusting.is_some_and(|(it, _)| it == item);
    let mut r = row()
        .w_full()
        .min_h(m.px(80.0))
        .pl(m.px(24.0))
        .pr(m.px(20.0))
        .py(m.px(12.0))
        .gap(m.px(18.0))
        .center_y()
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .cursor(Cursor::Pointer)
        .on_mouse_enter(move |a| {
            if a.sing.adjusting.is_none() {
                a.sing.pause_idx = idx;
            }
        })
        .on_press(move |a: &mut EncoreApp| {
            a.sing.pause_idx = idx;
            // Values are changed at their own buttons and slider with the mouse
            a.sing.adjusting = None;
            if !item.is_value() {
                pick(a, item);
            }
        })
        .child(
            text(st.pause_label(item))
                .font(body(m.px(21.0), 600.0))
                .color(tokens::ivory())
                .nowrap()
                .grow(1.0),
        );
    if item.is_value() {
        let v = pause_value(st, item);
        let id = format!("sing_{item:?}");
        let by = |by: i32| {
            move |a: &mut EncoreApp| {
                a.sing.pause_idx = idx;
                let v = pause_value(&a.sing, item);
                let to = if item == PauseItem::Key {
                    v + by
                } else {
                    next_value(v, by, STEP)
                };
                set_pause_value(a, item, to);
            }
        };
        let control = match item {
            PauseItem::Key => {
                let shown = if v > 0 {
                    format!("+{v}")
                } else if v < 0 {
                    format!("−{}", v.abs())
                } else {
                    "0".into()
                };
                let sub = (v != st.key_shift).then_some("on resume");
                // The value comes first: the buttons go in as it moves
                let value = value_el(m, &id, v, &shown, 96.0, sub);
                row()
                    .gap(m.px(10.0))
                    .center_y()
                    .child(step(m, &id, "−", v > -6, adjusting, by(-1)))
                    .child(value)
                    .child(step(m, &id, "+", v < 6, adjusting, by(1)))
            }
            _ => {
                let shown = if item == PauseItem::Singers && v == 0 {
                    "Off".to_string()
                } else {
                    format!("{v}%")
                };
                let value = value_el(m, &id, v, &shown, 76.0, None);
                row()
                    .gap(m.px(10.0))
                    .center_y()
                    .child(step(m, &id, "−", v > 0, adjusting, by(-1)))
                    .child(
                        slider_track(
                            m,
                            220.0,
                            v as f32 / 100.0,
                            adjusting,
                            tokens::raised_2(),
                            tokens::ivory(),
                            move |a, at| {
                                a.sing.pause_idx = idx;
                                set_pause_value(a, item, (at * 100.0).round() as i32);
                            },
                        )
                        .key(format!("{id}_track")),
                    )
                    .child(step(m, &id, "+", v < 100, adjusting, by(1)))
                    .child(value)
            }
        };
        let control = if adjusting {
            control
                .radius(R_PILL)
                .outline(m.px(3.0), m.px(6.0), tokens::ivory())
        } else {
            control
        };
        let least = if item == PauseItem::Key { -6 } else { 0 };
        let most = if item == PauseItem::Key { 6 } else { 100 };
        let ends = [v <= least, v >= most];
        r = r.child(motion::bumping(m, control, adjusting, ends));
    }
    if adjusting {
        r.focus_outline(m.px(3.0), m.px(3.0), tokens::text_3())
    } else if focused {
        r.focus_outline(m.px(3.0), m.px(3.0), tokens::ivory())
    } else {
        r
    }
}

/// The pause menu (SingPause): the song dims under a warm veil, a column of rows, the hints.
fn pause_menu(
    m: StageMetrics,
    input: &InputState,
    song: &LibrarySongItem,
    st: &SingRuntimeState,
) -> El {
    let (title, sub) = match st.pause_mode {
        PauseMode::ConfirmQuit => ("Quit without saving scores?".to_string(), None),
        PauseMode::ConfirmRestart => (
            "Restart the song?".to_string(),
            Some("Scores so far are lost.".to_string()),
        ),
        PauseMode::Pause => (
            "Paused".to_string(),
            Some(format!("{} · {}", song.title, song.artist)),
        ),
        PauseMode::LostMic => {
            let (color, back) = match &st.lost_mic {
                Some(l) => (l.color.as_str(), l.back),
                None => ("A", false),
            };
            if back {
                (
                    format!("{color} mic is back"),
                    Some(format!(
                        "Scoring continues on the {} mic.",
                        color.to_lowercase()
                    )),
                )
            } else {
                (
                    format!("{color} mic disconnected"),
                    Some("Plug it back in or continue without it.".to_string()),
                )
            }
        }
        PauseMode::NoOutput => (
            "No sound output".to_string(),
            Some(
                "The speakers or TV stopped responding. Check the connection, then try again."
                    .to_string(),
            ),
        ),
    };
    let mut header = col().gap(m.px(8.0)).items_center().child(
        text(title)
            .font(lh(display_tracked(m.px(56.0), 800.0, -0.035), 1.05))
            .color(tokens::ivory())
            .nowrap(),
    );
    if let Some(s) = sub {
        header = header.child(
            text(s)
                .font(body(m.px(19.0), 500.0))
                .color(tokens::text_3())
                .nowrap(),
        );
    }
    let items = st.pause_items();
    let mut rows = col().w_full().gap(m.px(10.0));
    for (i, it) in items.iter().enumerate() {
        rows = rows.child(pause_row(m, st, *it, i));
    }
    let cur = items.get(st.pause_idx).copied();
    let confirming = matches!(
        st.pause_mode,
        PauseMode::ConfirmRestart | PauseMode::ConfirmQuit
    );
    let waiting = matches!(st.pause_mode, PauseMode::LostMic | PauseMode::NoOutput);
    let back_label = if confirming { "Cancel" } else { "Resume" };
    let hints: Vec<El> = if st.adjusting.is_some() {
        vec![
            hint_el(m, input, &["move"], "Adjust", false),
            hint_el(m, input, &["confirm"], "Done", false),
            hint_el(m, input, &["back"], "Cancel", false),
        ]
    } else if cur.is_some_and(|c| c.is_value()) {
        vec![
            hint_el(m, input, &["confirm"], "Adjust", false),
            hint_el(m, input, &["back"], back_label, false),
        ]
    } else if waiting {
        let label = if cur == Some(PauseItem::GoOn) {
            "Continue"
        } else {
            "Select"
        };
        vec![hint_el(m, input, &["confirm"], label, false)]
    } else {
        // SingPause renders its hints without `main`, so none is filled
        vec![
            hint_el(m, input, &["confirm"], "Select", false),
            hint_el(m, input, &["back"], back_label, false),
        ]
    };
    let mut hint_row = row().gap(m.px(28.0)).center_y();
    for h in hints {
        hint_row = hint_row.child(h);
    }
    motion::fade_in(m, el().key("encs_pause"), 0.25)
        .size(m.px(stage_w()), m.px(stage_h()))
        .absolute(0.0, 0.0)
        .fill(hexa("#14110F", 0.8))
        .backdrop_blur(m.px(20.0))
        .child(
            col()
                .w(m.px(680.0))
                .gap(m.px(32.0))
                .absolute(m.px((stage_w() - 680.0) / 2.0), 0.0)
                .h_full()
                .justify_center()
                .child(header)
                .child(rows),
        )
        .child(
            row()
                .h(m.px(30.0))
                .justify_end()
                .center_y()
                .pin(Some(m.px(96.0)), None, Some(m.px(96.0)), Some(m.px(44.0)))
                .child(hint_row),
        )
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    song: &LibrarySongItem,
    chart: &Song,
    st: &SingRuntimeState,
    fly: Option<(f32, &[u32])>,
) -> El {
    let fly_t = fly.map(|f| f.0);
    let layout = compute_layout(chart.parts.len(), &st.singers, false);
    let multi_part = chart.parts.len() > 1;
    let pos = st.song_ms;
    let title_up =
        fly.is_some() || (pos < 4000.0 && st.first_line_ms.is_none_or(|f| f - pos > 1000.0));

    let mut root = el()
        .key("encs_root")
        .w_full()
        .h_full()
        .fill(tokens::stage())
        .child(backdrop(m, assets, song, st));
    for lane in &layout.lanes {
        root = root.child(risen(
            m,
            lane_el(m, assets, chart, st, lane, multi_part),
            fly_t,
        ));
    }
    for b in &layout.lyrics {
        root = root.child(risen(m, lyric_block(m, chart, st, b, title_up), fly_t));
    }
    let live = fly.is_none() && !st.paused_menu;
    root = root
        .child(risen(m, overview(m, chart, st, live), fly_t))
        .child(score_bar(m, assets, st, &layout, fly));
    if fly.is_some() {
        root = root.child(song_title(m, assets, song, fly_t));
    } else {
        // It comes up and goes in 0.6 s, 12 px lower while hidden
        let last = st.title_seen.get();
        if last.is_none_or(|(up, _)| up != title_up) {
            // Coming out of the flight it is up already
            let at = if last.is_none() {
                f64::NEG_INFINITY
            } else {
                st.now
            };
            st.title_seen.set(Some((title_up, at)));
        }
        let since = st
            .title_seen
            .get()
            .map_or(f64::INFINITY, |(_, at)| st.now - at);
        let gone = |k: f32| if title_up { 1.0 - k } else { k };
        let p = if st.still {
            1.0
        } else {
            (since / 0.6).clamp(0.0, 1.0) as f32
        };
        let o = 1.0 - gone(motion::EASE.eval(p));
        if o > 0.0 {
            let t = song_title(m, assets, song, None);
            root = root.child(if o < 1.0 {
                t.opacity(o)
                    .offset(0.0, m.px(12.0 * gone(motion::EASE_OUT.eval(p))))
            } else {
                t
            });
        }
    }
    if let Some(confetti) = st.confetti(m, st.now) {
        root = root.child(confetti);
    }
    if !st.paused_menu && fly.is_none() && st.waiting_for_split.is_none() {
        if let Some(g) = st.active_gap() {
            root = root.child(skip_offer(m, input, &g));
        }
    }
    if let Some(c) = st.count_until.filter(|_| !st.paused_menu) {
        let n = ((c - st.song_ms) / 1000.0).ceil().clamp(0.0, 3.0) as u32;
        if n > 0 {
            let top = layout
                .lanes
                .first()
                .map(|l| (l.y + (l.h - 220.0) / 2.0).max(160.0))
                .unwrap_or(160.0);
            root = root.child(
                row()
                    .absolute(0.0, m.px(top))
                    .w_full()
                    .justify_center()
                    .drop_shadow(0.0, m.px(6.0), m.px(40.0), hexa("#14110F", 0.75))
                    .child(
                        text(n.to_string())
                            .font(lh(display_tracked(m.px(220.0), 800.0, -0.04), 1.0))
                            .color(tokens::ivory())
                            .nowrap(),
                    ),
            );
        }
    }
    if let Some(t0) = st.waiting_for_split.filter(|_| !st.paused_menu) {
        root = root.child(split_wait(m, st, t0));
    }
    if st.paused_menu {
        root = root.child(pause_menu(m, input, song, st));
    }
    // No grain on Sing (`data-bg="plain"`)
    stage_shell(assets, false, root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{poll, view, EncoreApp};
    use crate::shell::ScreenRoute;
    use encore_core::ultrastar::{Note, SongHeader, SongPart};
    use rune::{Env, Runtime};

    #[test]
    fn highway_notes_keep_constant_color_when_earlier_notes_scroll_off() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        let note = |note_type, start_ms: f64, end_ms: f64, pitch, lyric: &str| Note {
            note_type,
            start_beat: 0,
            duration_beats: 4,
            pitch,
            lyric: lyric.to_string(),
            start_ms,
            end_ms,
            duration_ms: end_ms - start_ms,
        };
        // Note 0 is golden and scrolls off first; Note 1 is regular with an empty lyric (only
        // 1 child); Note 2 is regular with a lyric (2 children), so when Note 0 leaves, Note 1
        // takes Note 0's golden slot and Note 2's cap takes Note 1's/Note 0's word slot.
        let line = Line {
            start_beat: 0,
            end_beat: 30,
            start_ms: 0.0,
            end_ms: 6000.0,
            notes: vec![
                note(NoteType::Golden, 500.0, 1000.0, 12, "Gold"),
                note(NoteType::Regular, 1800.0, 2300.0, 12, ""),
                note(NoteType::Regular, 2600.0, 3100.0, 12, "Reg"),
            ],
        };
        app.chart = Song {
            header: SongHeader {
                bpm: 120.0,
                gap: 0.0,
                ..Default::default()
            },
            parts: vec![SongPart {
                name: "Part 1".to_string(),
                is_name_from_file: false,
                lines: vec![line],
            }],
            is_duet: false,
            min_pitch: 12,
            max_pitch: 12,
            total_duration_ms: 8000.0,
            warnings: Vec::new(),
        };
        app.shell.route = ScreenRoute::Sing {
            song_id: app.active_song_id.clone(),
            duet: false,
            key_shift: 0,
        };
        app.sing.still = false;
        app.sing.playing = true;
        app.sing.paused_menu = false;
        app.sing.song_ms = 0.0;
        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        rt.poll = Some(poll);
        rt.core_mut().enable_motion_needs_cause();

        let expected_fill = hexa("#2E2925", 0.92);
        let expected_next_border = hex("#CFC7BC");
        let expected_past_border = hex("#5E5750");
        let close = |a: Color, b: Color| {
            (a.r - b.r).abs() < 0.01
                && (a.g - b.g).abs() < 0.01
                && (a.b - b.b).abs() < 0.01
                && (a.a - b.a).abs() < 0.01
        };

        // Advance past when Note 0 (500..1000 ms) scrolls off the left edge (now_x=456, pps=300
        // => off-screen around song_ms ~ 2280 ms), while Note 1 (1800..2300 ms) is crossing the
        // now-line and Note 2 (2600..3100 ms) is still upcoming.
        let mut saw_scroll_off = false;
        let mut saw_split = false;
        for step in 0..160 {
            rt.frame(1.0 / 60.0);
            let pos = rt.state.sing.song_ms;
            if (2200.0..=2550.0).contains(&pos) {
                saw_scroll_off = true;
                let els: Vec<_> = rt.elements().into_iter().filter(|e| !e.exiting).collect();
                let by_key = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k));
                // Check Note 1 and Note 2 fills never blink.
                for key in ["n_0_1", "n_0_2"] {
                    let cap = by_key(key).unwrap_or_else(|| panic!("missing {key} at pos={pos}"));
                    assert!(
                        close(cap.fill, expected_fill),
                        "step {step} pos={pos:.1}ms: {key} fill blinked! {:?} (expected {:?})",
                        cap.fill,
                        expected_fill
                    );
                }
                // Check Note 2's upcoming border stays bright ivory-gray.
                let bn2 =
                    by_key("bni_0_2").unwrap_or_else(|| panic!("missing bni_0_2 at pos={pos}"));
                assert!(
                    close(bn2.border_color.unwrap(), expected_next_border),
                    "step {step} pos={pos:.1}ms: bni_0_2 border blinked! {:?} (expected {:?})",
                    bn2.border_color,
                    expected_next_border
                );
                // While Note 1 crosses the now-line, both its past and upcoming halves render.
                if pos > 1900.0 && pos < 2250.0 {
                    let bp1 = by_key("bpi_0_1").expect("past half of crossing note");
                    let bn1 = by_key("bni_0_1").expect("upcoming half of crossing note");
                    assert!(close(bp1.border_color.unwrap(), expected_past_border));
                    assert!(close(bn1.border_color.unwrap(), expected_next_border));
                    saw_split = true;
                }
            }
        }
        assert!(saw_scroll_off && saw_split);
    }

    #[test]
    fn highway_overlay_and_lane_never_flash_red_when_trails_or_gold_appear() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        let note = |note_type, start_ms: f64, end_ms: f64, pitch, lyric: &str| Note {
            note_type,
            start_beat: 0,
            duration_beats: 4,
            pitch,
            lyric: lyric.to_string(),
            start_ms,
            end_ms,
            duration_ms: end_ms - start_ms,
        };
        // Regular note at start (no golden star visible yet, no trail -> has_over = false),
        // followed by a golden note that enters the lane later (has_over flips false -> true).
        app.chart = Song {
            header: SongHeader {
                bpm: 120.0,
                gap: 0.0,
                ..Default::default()
            },
            parts: vec![
                SongPart {
                    name: "Part 1".to_string(),
                    is_name_from_file: false,
                    lines: vec![
                        Line {
                            start_beat: 0,
                            end_beat: 10,
                            start_ms: 0.0,
                            end_ms: 2000.0,
                            notes: vec![note(NoteType::Regular, 500.0, 1200.0, 60, "Hi")],
                        },
                        Line {
                            start_beat: 40,
                            end_beat: 50,
                            start_ms: 8000.0,
                            end_ms: 9000.0,
                            notes: vec![note(NoteType::Golden, 8000.0, 8800.0, 60, "Gold")],
                        },
                    ],
                },
                SongPart {
                    name: "Part 2".to_string(),
                    is_name_from_file: false,
                    lines: vec![Line {
                        start_beat: 0,
                        end_beat: 10,
                        start_ms: 0.0,
                        end_ms: 2000.0,
                        notes: vec![note(NoteType::Regular, 500.0, 1200.0, 60, "Lo")],
                    }],
                },
            ],
            is_duet: true,
            min_pitch: 60,
            max_pitch: 60,
            total_duration_ms: 12_000.0,
            warnings: Vec::new(),
        };
        let red = mic_color("red");
        app.sing.singers = vec![
            SingSinger {
                mic: 1,
                part: 0,
                name: "Singer 1".into(),
                color: red,
                emoji: None,
            },
            SingSinger {
                mic: 2,
                part: 1,
                name: "Singer 2".into(),
                color: mic_color("cyan"),
                emoji: None,
            },
        ];
        app.shell.route = ScreenRoute::Sing {
            song_id: app.active_song_id.clone(),
            duet: true,
            key_shift: 0,
        };
        app.sing.still = false;
        app.sing.playing = true;
        app.sing.paused_menu = false;
        app.sing.song_ms = 0.0;
        let layout = compute_layout(app.chart.parts.len(), &app.sing.singers, false);
        let lane0 = &layout.lanes[0];
        let (lw, lh) = (lane0.w, lane0.h);

        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        rt.poll = Some(poll);
        rt.core_mut().enable_motion_needs_cause();

        let expected_lane_bg = hexa("#1B1714", 0.3);
        let expected_past_dim = hexa("#14110F", 0.14);
        let expected_now_line = hexa("#F4EFE6", 0.85);
        let close = |a: Color, b: Color| {
            (a.r - b.r).abs() < 0.01
                && (a.g - b.g).abs() < 0.01
                && (a.b - b.b).abs() < 0.01
                && (a.a - b.a).abs() < 0.01
        };

        let assert_steady = |rt: &Runtime<EncoreApp>, phase: &str, step: usize| {
            let els: Vec<_> = rt.elements().into_iter().filter(|e| !e.exiting).collect();
            // Inside lane 0's bounds, every full-lane element must be either the constant lane
            // background or transparent (the notes container / overlay canvas).
            let mut saw_lane_bg = false;
            for e in &els {
                let same_size =
                    |w: f32, h: f32| (e.rect[2] - w).abs() < 2.0 && (e.rect[3] - h).abs() < 2.0;
                let in_lane0 =
                    (e.rect[0] - lane0.x).abs() < 2.0 && (e.rect[1] - lane0.y).abs() < 2.0;
                if in_lane0 && same_size(lw, lh) {
                    if close(e.fill, expected_lane_bg) {
                        saw_lane_bg = true;
                    } else if e.fill.a > 0.01 {
                        panic!(
                            "{phase} step {step}: full-lane element {:?} flashed fill {:?} (expected transparent or lane bg {:?})",
                            e.key, e.fill, expected_lane_bg
                        );
                    }
                }
                if in_lane0 && same_size(lane0.now_x - lane0.x, lh) {
                    assert!(
                        close(e.fill, expected_past_dim),
                        "{phase} step {step}: lane past dim changed to {:?}",
                        e.fill
                    );
                }
                if (e.rect[0] - (lane0.now_x - 1.5)).abs() < 2.0
                    && (e.rect[1] - lane0.y).abs() < 2.0
                    && same_size(3.0, lh)
                {
                    assert!(
                        close(e.fill, expected_now_line),
                        "{phase} step {step}: now-line changed to {:?}",
                        e.fill
                    );
                }
            }
            assert!(saw_lane_bg, "{phase} step {step}: lane background missing");
            if let Some(dot) = els.iter().find(|e| e.key.as_deref() == Some("dot_1")) {
                assert!(
                    close(dot.fill, red),
                    "{phase} step {step}: dot_1 fill shifted to {:?}",
                    dot.fill
                );
            }
            if let Some(badge) = els.iter().find(|e| e.key.as_deref() == Some("badge")) {
                assert!(
                    close(badge.fill, hexa("#211D1A", 0.92)),
                    "{phase} step {step}: badge fill shifted to {:?}",
                    badge.fill
                );
            }
        };

        // Phase 1: Establish frames with has_over = false (dot occupies the slot after notes).
        for step in 0..10 {
            rt.frame(1.0 / 60.0);
            assert_steady(&rt, "idle", step);
        }
        assert!(
            !rt.elements()
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some("over")),
            "expected no overlay before trail or golden note"
        );

        // Phase 2: Singer starts voicing -> pitch trail turns has_over on.
        let pos = rt.state.sing.song_ms;
        rt.state
            .sing
            .trails
            .insert(1, vec![(pos - 40.0, 60.0), (pos, 60.0)]);
        for step in 0..20 {
            rt.frame(1.0 / 60.0);
            assert_steady(&rt, "trail-on", step);
        }
        assert!(
            rt.elements()
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some("over")),
            "expected overlay while trail is active"
        );

        // Phase 3: Trail stops -> has_over flips back to false.
        rt.state.sing.trails.clear();
        for step in 0..20 {
            rt.frame(1.0 / 60.0);
            assert_steady(&rt, "trail-off", step);
        }

        // Phase 4: Jump just before the golden note enters view and play across it.
        rt.state.sing.song_ms = 3000.0;
        rt.state.sing.pos_ms = 3000.0;
        let mut saw_gold_overlay = false;
        for step in 0..80 {
            rt.frame(1.0 / 60.0);
            assert_steady(&rt, "gold-enter", step);
            if rt
                .elements()
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some("over"))
            {
                saw_gold_overlay = true;
            }
        }
        assert!(
            saw_gold_overlay,
            "expected overlay when golden note entered view"
        );
    }

    #[test]
    fn the_first_syllable_has_no_box_behind_it_when_the_count_in_ends() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut app = EncoreApp::new(false);
        let note = |start_ms: f64, lyric: &str| Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 4,
            pitch: 60,
            lyric: lyric.to_string(),
            start_ms,
            end_ms: start_ms + 500.0,
            duration_ms: 500.0,
        };
        // More than 3 s before the first line, so the dots count it in
        app.chart = Song {
            header: SongHeader {
                bpm: 120.0,
                gap: 0.0,
                ..Default::default()
            },
            parts: vec![SongPart {
                name: "Part 1".to_string(),
                is_name_from_file: false,
                lines: vec![Line {
                    start_beat: 0,
                    end_beat: 10,
                    start_ms: 4000.0,
                    end_ms: 5000.0,
                    notes: vec![note(4000.0, "Hel"), note(4500.0, "lo")],
                }],
            }],
            is_duet: false,
            min_pitch: 60,
            max_pitch: 60,
            total_duration_ms: 8000.0,
            warnings: Vec::new(),
        };
        app.shell.route = ScreenRoute::Sing {
            song_id: app.active_song_id.clone(),
            duet: false,
            key_shift: 0,
        };
        app.sing.still = false;
        app.sing.playing = true;
        app.sing.paused_menu = false;
        app.sing.song_ms = 3500.0;
        let lyrics = compute_layout(1, &app.sing.singers, false).lyrics[0].clone();
        let mut rt = Runtime::new(app, view, (1920.0, 1080.0), env);
        rt.poll = Some(poll);
        rt.core_mut().enable_motion_needs_cause();

        let (mut counted, mut sung) = (false, false);
        while rt.state.sing.song_ms < 4400.0 {
            rt.frame(1.0 / 60.0);
            let pos = rt.state.sing.song_ms;
            // What has a colour of its own where the lyrics are: the dots, and nothing once they are gone
            let filled: Vec<_> = rt
                .elements()
                .into_iter()
                .filter(|e| {
                    !e.exiting
                        && e.fill.a > 0.01
                        && e.rect[0] >= lyrics.x
                        && e.rect[1] >= lyrics.y
                        && e.rect[1] + e.rect[3] <= lyrics.y + lyrics.h
                })
                .map(|e| (e.rect, e.fill))
                .collect();
            if pos < 4000.0 {
                counted |= filled.len() == 3;
            } else {
                sung = true;
                assert!(filled.is_empty(), "{pos:.0} ms: {filled:?}");
            }
        }
        assert!(counted && sung);
    }
}
