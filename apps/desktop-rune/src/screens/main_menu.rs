//! Main Menu — a port of `components/main-menu/MainMenuView.tsx`, `MainMenuScreen.tsx` and `main-menu.css`.
//! Sizes are the CSS px at 1920×1080 (`m.px`).

use crate::backend::LibrarySongItem;
use crate::design::assets::AssetBank;
use crate::design::kit::{hint_bar_el, hint_text, icon, screen_frame, stage_shell};
use crate::design::kit::{FocusRing, MouseEnter};
use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{self, display_tracked, hexa, lh, R_PILL};
use crate::input::{InputDevice, InputState};
use crate::screens::moves::MenuParts;
use rune::{col, el, row, text, BlendMode, Color, Cursor, El, SurfaceFit};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuEntry {
    Sing,
    Events,
    Settings,
    Quit,
}

impl MainMenuEntry {
    pub const ALL: [MainMenuEntry; 4] = [
        MainMenuEntry::Sing,
        MainMenuEntry::Events,
        MainMenuEntry::Settings,
        MainMenuEntry::Quit,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Sing => 0,
            Self::Events => 1,
            Self::Settings => 2,
            Self::Quit => 3,
        }
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(3)]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sing => "Sing",
            Self::Events => "Event",
            Self::Settings => "Settings",
            Self::Quit => "Quit",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Sing => "play",
            Self::Events => "party",
            Self::Settings => "gear",
            Self::Quit => "close",
        }
    }
}

const WALL_COLUMNS: usize = 10;
const WALL_ROWS: usize = 9;
/// Covers the wall can show without repeating one in view (`MAIN_MENU_WALL_SLOTS`).
pub const WALL_SLOTS: usize = WALL_COLUMNS * WALL_ROWS;

/// FNV-1a over UTF-16 code units, as `MainMenuScreen.tsx`'s `hash`.
fn hash(text: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for unit in text.encode_utf16() {
        h = (h ^ unit as u32).wrapping_mul(16777619);
    }
    h
}

/// `encodeURIComponent`.
fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The URL Tauri's `convertFileSrc` gives a file (the wall is ordered by its hash).
fn media_url(path: &str) -> String {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        format!("http://asset.localhost/{}", encode_uri_component(path))
    } else {
        format!("asset://localhost/{}", encode_uri_component(path))
    }
}

/// Distinct covers in a stable shuffled order, at most one per wall slot (`MainMenuScreen.tsx`).
pub fn wall_covers(songs: &[LibrarySongItem]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut urls: Vec<(u32, String)> = Vec::new();
    for s in songs {
        if let Some(p) = s.cover_path.as_deref() {
            let url = media_url(p);
            if seen.insert(url.clone()) {
                urls.push((hash(&url), p.to_string()));
            }
        }
    }
    urls.sort_by_key(|(h, _)| *h);
    urls.into_iter().take(WALL_SLOTS).map(|(_, p)| p).collect()
}

/// `wall_covers`, worked out again only when the songs change: it runs for every frame of the drift.
fn wall_covers_kept(songs: &[LibrarySongItem]) -> std::rc::Rc<Vec<String>> {
    type Kept = Option<((usize, usize), std::rc::Rc<Vec<String>>)>;
    thread_local! {
        static KEPT: std::cell::RefCell<Kept> = const { std::cell::RefCell::new(None) };
    }
    let letters = songs
        .iter()
        .map(|s| {
            s.cover_path
                .as_ref()
                .map_or(0, |p| p.len() + p.bytes().last().unwrap_or(0) as usize)
        })
        .sum();
    let key = (songs.len(), letters);
    KEPT.with_borrow_mut(|k| match k {
        Some((was, covers)) if *was == key => covers.clone(),
        _ => {
            let covers = std::rc::Rc::new(wall_covers(songs));
            *k = Some((key, covers.clone()));
            covers
        }
    })
}

/// Debug builds: `ENCORE_FREEZE_ANIMATIONS=1` holds looping animations at their start, as a hidden webview does, so
/// screenshots compare with the Tauri app's headless ones.
pub fn frozen_for_tests() -> bool {
    cfg!(debug_assertions) && std::env::var_os("ENCORE_FREEZE_ANIMATIONS").is_some()
}

/// The wall's pictures once all are read, and how far they have faded in. They are kept: the wall is there at once when
/// the menu comes back, and stays as it is while a changed library's covers are read.
fn wall_pixels(
    assets: &AssetBank,
    covers: &std::rc::Rc<Vec<String>>,
    now: f64,
    still: bool,
) -> (std::rc::Rc<Vec<rune::Pixels>>, f32) {
    #[derive(Default)]
    struct Wall {
        covers: std::rc::Rc<Vec<String>>,
        pixels: std::rc::Rc<Vec<rune::Pixels>>,
        shown: Option<crate::design::motion::Start>,
    }
    thread_local! {
        static WALL: std::cell::RefCell<Wall> = std::cell::RefCell::default();
    }
    WALL.with_borrow_mut(|w| {
        if w.covers != *covers {
            if let Some(read) = assets.load_wall(covers) {
                if w.pixels.is_empty() {
                    w.shown = Some(Default::default());
                }
                w.pixels = std::rc::Rc::new(read);
                w.covers = covers.clone();
            }
        }
        if still || frozen_for_tests() || w.shown.as_ref().is_some_and(|s| s.over(now, WALL_FADE_S))
        {
            w.shown = None;
        }
        let shown = w
            .shown
            .as_ref()
            .map_or(1.0, |s| (s.age(now) / WALL_FADE_S).min(1.0) as f32);
        (w.pixels.clone(), shown)
    })
}

/// The wall fades in once its covers are read.
const WALL_FADE_S: f64 = 0.6;

type Mat4 = [f32; 16];

/// Column-major product `a * b` (CSS `matrix3d` order).
fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for rr in 0..4 {
            let mut v = 0.0;
            for k in 0..4 {
                v += a[k * 4 + rr] * b[c * 4 + k];
            }
            r[c * 4 + rr] = v;
        }
    }
    r
}

/// `perspective(1500px) rotateX(30deg) rotateZ(-10deg) scale(k)`, with the perspective in window points.
fn tilt_matrix(m: StageMetrics, k: f32) -> Mat4 {
    let d = m.px(1500.0);
    let persp: Mat4 = [
        1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        -1.0 / d,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let (sx, cx) = 30f32.to_radians().sin_cos();
    let rot_x: Mat4 = [
        1.0, 0.0, 0.0, 0.0, 0.0, cx, sx, 0.0, 0.0, -sx, cx, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let (sz, cz) = (-10f32).to_radians().sin_cos();
    let rot_z: Mat4 = [
        cz, sz, 0.0, 0.0, -sz, cz, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let scale: Mat4 = [
        k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    mul(&mul(&mul(&persp, &rot_x), &rot_z), &scale)
}

/// `T(t)` in window points.
fn translate(x: f32, y: f32) -> Mat4 {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, 0.0, 1.0,
    ]
}

/// `.enm-wall`: ten columns of square covers, tilted as one, each holding three copies of its nine tiles and drifting
/// one copy up or down in turn (`enm-up` / `enm-down`) over `110 + col * 9` seconds.
///
/// Each column carries the wall's tilt itself, re-centred on the column (`T(O-C) * M * T(C-O)`), which projects it exactly
/// where the shared tilt would; only the rows that land on screen are drawn.
fn cover_wall(
    m: StageMetrics,
    pixels: &[rune::Pixels],
    wall_t: f64,
    still: bool,
    scale: f32,
) -> Option<El> {
    if pixels.is_empty() {
        return None;
    }
    let sw = m.px(stage_w());
    let sh = m.px(stage_h());
    let tile = sw / WALL_COLUMNS as f32;
    let copy_h = tile * WALL_ROWS as f32;
    let tilt = tilt_matrix(m, scale);
    let (ox, oy) = (sw * 0.5, sh * 0.5);
    let project = |x: f32, y: f32| -> Option<(f32, f32)> {
        let (dx, dy) = (x - ox, y - oy);
        let w = tilt[3] * dx + tilt[7] * dy + tilt[15];
        (w > 1e-3).then(|| {
            (
                ox + (tilt[0] * dx + tilt[4] * dy + tilt[12]) / w,
                oy + (tilt[1] * dx + tilt[5] * dy + tilt[13]) / w,
            )
        })
    };
    let mut wall = el()
        .key("enm_wall")
        .w(sw)
        .h(sh)
        .clip_rounded(0.0)
        .absolute(0.0, 0.0);
    for c in 0..WALL_COLUMNS {
        let duration = 110.0 + c as f64 * 9.0;
        let p = if still || frozen_for_tests() {
            0.0
        } else {
            ((wall_t / duration) % 1.0) as f32
        };
        let col_y = if c % 2 == 1 {
            -2.0 * copy_h + p * copy_h
        } else {
            -copy_h - p * copy_h
        };
        let x = c as f32 * tile;
        // The rows of the column that show: those whose projected box touches the stage
        let shows = |i: usize| {
            let y = col_y + i as f32 * tile;
            let corners = [
                project(x, y),
                project(x + tile, y),
                project(x, y + tile),
                project(x + tile, y + tile),
            ];
            if corners.iter().any(|c| c.is_none()) {
                return false;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for (px, py) in corners.iter().flatten() {
                x0 = x0.min(*px);
                y0 = y0.min(*py);
                x1 = x1.max(*px);
                y1 = y1.max(*py);
            }
            !(x1 < 0.0 || y1 < 0.0 || x0 > sw || y0 > sh)
        };
        let (Some(first), Some(last)) = (
            (0..3 * WALL_ROWS).find(|i| shows(*i)),
            (0..3 * WALL_ROWS).rfind(|i| shows(*i)),
        ) else {
            continue;
        };
        let (y, h) = (
            col_y + first as f32 * tile,
            (last + 1 - first) as f32 * tile,
        );
        let (cx, cy) = (x + tile * 0.5, y + h * 0.5);
        let local = mul(
            &mul(&translate(ox - cx, oy - cy), &tilt),
            &translate(cx - ox, cy - oy),
        );
        let mut strip = el()
            .key(format!("wc_{c}"))
            .size(tile, h)
            .transform_4x4(local)
            .absolute(x, y);
        for i in first..=last {
            let px = &pixels[(c * WALL_ROWS + i % WALL_ROWS) % pixels.len()];
            strip = strip.child(
                el().key(format!("{i}"))
                    .size(tile, tile)
                    .pixels_fit(px, SurfaceFit::Fill)
                    .absolute(0.0, (i - first) as f32 * tile),
            );
        }
        // Only the column's place changes from frame to frame
        wall = wall.child(strip.cache());
    }
    Some(wall)
}

fn stage_rgba(a: f32) -> Color {
    hexa(tokens::STAGE_HEX, a)
}

/// `.enm-veil`: darkest behind the logo, clearest in a ring around it, black at the edges.
fn veil(m: StageMetrics) -> El {
    el().key("enm_veil")
        .w(m.px(stage_w()))
        .h(m.px(stage_h()))
        .radial_gradient(
            [0.5, 0.48],
            [m.px(stage_w() * 0.66), m.px(stage_h() * 0.72)],
            [
                (0.0, stage_rgba(0.88)),
                (0.40, stage_rgba(0.68)),
                (0.62, stage_rgba(0.72)),
                (0.98, stage_rgba(1.0)),
                (1.0, stage_rgba(1.0)),
            ],
        )
        .absolute(0.0, 0.0)
}

/// `.enm-beam`: the soft light from above.
fn beam(m: StageMetrics) -> El {
    el().key("enm_beam")
        .w(m.px(stage_w()))
        .h(m.px(stage_h()))
        .radial_gradient(
            [0.5, 0.22],
            [m.px(stage_w() * 0.40), m.px(stage_h() * 0.62)],
            [
                (0.0, hexa(tokens::IVORY_HEX, 0.16)),
                (0.70, hexa(tokens::IVORY_HEX, 0.0)),
                (1.0, hexa(tokens::IVORY_HEX, 0.0)),
            ],
        )
        .absolute(0.0, 0.0)
}

/// `.enm-grain`: the grain again, `mix-blend-mode: overlay` at 0.9. Over the dark stage overlay darkens under the
/// black specks and lifts under the white ones in proportion to what is below: multiply draws the dark half exactly,
/// the light half is a faint add.
fn grain_overlay(m: StageMetrics, assets: &AssetBank) -> El {
    let w = m.px(stage_w());
    let h = m.px(stage_h());
    let tile = [m.px(256.0), m.px(256.0)];
    el().key("enm_grain")
        .w(w)
        .h(h)
        .absolute(0.0, 0.0)
        .child(
            el().w(w)
                .h(h)
                .absolute(0.0, 0.0)
                .pixels_tile(&assets.grain_dark, tile)
                .opacity(0.9)
                .blend_mode(BlendMode::Multiply),
        )
        .child(
            el().w(w)
                .h(h)
                .absolute(0.0, 0.0)
                .pixels_tile(&assets.grain_light, tile)
                .opacity(0.9 * 0.15)
                .blend_mode(BlendMode::PlusLighter),
        )
}

/// A main menu button (`.enc-btn.enm-btn`): Sing is the big ivory one, the others are raised pills. The focus is a
/// 5 px ivory outline 8 px out, hidden while the mouse is in use.
fn menu_button(m: StageMetrics, entry: MainMenuEntry, focused: bool, show_ring: bool) -> El {
    let main = entry == MainMenuEntry::Sing;
    let (h, pl, pr, font, icon_sz) = if main {
        (108.0, 44.0, 56.0, 52.0, 44.0)
    } else {
        (84.0, 30.0, 36.0, 32.0, 32.0)
    };
    let (bg, fg) = if main {
        (tokens::ivory(), tokens::ink())
    } else {
        (tokens::raised_2(), tokens::ivory())
    };
    let button = el()
        .key(format!("mm_btn_{}", entry.index()))
        .h(m.px(h))
        .pl(m.px(pl))
        .pr(m.px(pr))
        .radius(R_PILL)
        .fill(bg)
        .cursor(Cursor::Pointer)
        .center_y()
        .on_mouse_enter(move |s: &mut crate::app::EncoreApp| {
            s.focus_menu(entry);
        })
        .on_press(move |s: &mut crate::app::EncoreApp| s.activate_main_menu(entry))
        .child(
            row()
                .gap(m.px(16.0))
                .center_y()
                .child(icon(entry.icon_name(), m.px(icon_sz), fg))
                .child(
                    text(entry.label())
                        .font(display_tracked(m.px(font), 800.0, 0.005))
                        .color(fg)
                        .nowrap(),
                ),
        );
    if focused && show_ring {
        button.focus_outline(m.px(5.0), m.px(8.0), tokens::ivory())
    } else {
        button
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    songs: &[LibrarySongItem],
    focused: MainMenuEntry,
    wall_t: f64,
    still: bool,
    version: &str,
    parts: MenuParts,
) -> El {
    let show_ring = input.device != InputDevice::Mouse;
    let covers = wall_covers_kept(songs);

    // .enm-logo: the symbol (280, tucked 36 under) over the word (230 px, line-height 0.9), on a dark halo.
    let halo_w = m.px(900.0);
    let halo = el()
        .key("enm_logo_halo")
        .size(halo_w, m.px(700.0))
        .radial_gradient(
            [0.5, 0.42],
            [halo_w * 0.5, m.px(350.0)],
            [
                (0.0, stage_rgba(0.92)),
                (0.45, stage_rgba(0.7)),
                (1.0, stage_rgba(0.0)),
            ],
        )
        .absolute(0.0, m.px(-30.0));
    let mut logo = col()
        .w(halo_w)
        .items_center()
        .child(halo)
        .child(
            el().size(m.px(280.0), m.px(280.0))
                .mb(m.px(-36.0))
                .pixels_fit(&assets.symbol_mark, SurfaceFit::Fit)
                .drop_shadow(0.0, 0.0, m.px(60.0), hexa("#ff401e", 0.35)),
        )
        .child(
            text("Encore")
                .font(lh(display_tracked(m.px(230.0), 800.0, -0.015), 0.9))
                .color(tokens::ivory())
                .nowrap(),
        );

    // .enm-row: gap 24, margin-bottom 28.
    let mut buttons = row().gap(m.px(24.0)).center_y().mb(m.px(28.0));
    for entry in MainMenuEntry::ALL {
        buttons = buttons.child(menu_button(m, entry, focused == entry, show_ring));
    }
    if parts.logo < 1.0 {
        logo = logo
            .opacity(parts.logo)
            .offset(0.0, m.px(-48.0 * (1.0 - parts.logo)))
            .scale(1.06 - 0.06 * parts.logo);
    }
    if parts.row < 1.0 {
        buttons = buttons
            .opacity(parts.row)
            .offset(0.0, m.px(40.0 * (1.0 - parts.row)));
    }
    let stage = col()
        .w_full()
        .h_full()
        .center()
        .gap(m.px(72.0))
        .child(logo)
        .child(buttons);

    let hints = [
        ("move", "Choose"),
        (
            "confirm",
            if focused == MainMenuEntry::Quit {
                "Quit"
            } else {
                "Open"
            },
        ),
    ];
    let ver_label = format!("Encore {version}");
    let frame = screen_frame(
        m,
        Some(el()),
        stage,
        Some(hint_bar_el(
            m,
            input,
            &hints,
            Some(hint_text(m, &ver_label)),
        )),
    );

    let mut root = el().key("enm_root").w_full().h_full().clip_rounded(0.0);
    let mut covered = false;
    let (pixels, read) = wall_pixels(assets, &covers, wall_t, still);
    if let Some(wall) = cover_wall(m, &pixels, wall_t, still, parts.wall_scale) {
        let shown = parts.wall * read;
        covered = shown >= 1.0;
        root = root.child(if shown < 1.0 {
            wall.opacity(shown)
        } else {
            wall
        });
    }
    let v = |e: El| {
        if parts.veil < 1.0 {
            e.opacity(parts.veil)
        } else {
            e
        }
    };
    let (w, h) = (m.px(stage_w()), m.px(stage_h()));
    let k = crate::design::motion::device_scale();
    root = match assets.menu_shade((w * k).round() as u32, (h * k).round() as u32) {
        Some(shade) => {
            let shade = el()
                .key("enm_shade")
                .size(w, h)
                .absolute(0.0, 0.0)
                .pixels_fit(&shade, SurfaceFit::Fill);
            root.child(v(shade.cache()))
        }
        // Until it is made, its three layers
        None => root
            .child(v(veil(m)))
            .child(v(grain_overlay(m, assets)))
            .child(v(beam(m))),
    }
    .child(frame);
    if parts.dark > 0.0 {
        root = root.child(
            el().w_full()
                .h_full()
                .absolute(0.0, 0.0)
                .fill(stage_rgba(parts.dark)),
        );
    }
    // The covers hide the ground's grain
    stage_shell(assets, !covered, root)
}
