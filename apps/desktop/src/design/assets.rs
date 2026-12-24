//! Bundled Encore fonts, textures, brand SVG mark, all 36 stroke icons, and 177 emoji WebP assets.

use parking_lot::Mutex;
use rune::{Color, LineCap, Pixels, Shape};
use std::collections::HashMap;
use std::sync::Arc;

/// The emoji pictures by their code, like `1f3a4`, sorted (build.rs).
static EMOJIS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/emojis.rs"));
pub const BRICOLAGE_WOFF2: &[u8] = include_bytes!("../../assets/bricolage.woff2");
pub const INTER_WOFF2: &[u8] = include_bytes!("../../assets/inter.woff2");
pub const GRAIN_PNG: &[u8] = include_bytes!("../../assets/grain.png");
pub const MIC_EMOJI_WEBP: &[u8] = include_bytes!("../../assets/mic_emoji.webp");
pub const SYMBOL_PNG: &[u8] = include_bytes!("../../assets/encore-symbol.png");

pub const FONTS: &[&[u8]] = &[BRICOLAGE_WOFF2, INTER_WOFF2];

/// Exact 24×24 stroke SVG paths from `design-system/encore/icons.tsx`.
pub fn icon_path(name: &str) -> (&'static str, bool) {
    match name {
        "mic" => ("M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v4", false),
        "search" => ("M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14z M20 20l-3.5-3.5", false),
        "heart" => ("M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8l1 1.1L12 21l7.8-7.5 1-1.1a5.5 5.5 0 0 0 0-7.8z", false),
        "star" => ("m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z", false),
        "back" => ("M15 5l-7 7 7 7", false),
        "forward" => ("M9 5l7 7-7 7", false),
        "down" => ("M6 9l6 6 6-6", false),
        "plus" => ("M12 5v14 M5 12h14", false),
        "minus" => ("M5 12h14", false),
        "check" => ("M5 12l5 5 9-10", false),
        "close" => ("M6 6l12 12 M18 6L6 18", false),
        "play" => ("M7 4l13 8-13 8z", true),
        "pause" => ("M6 4h4v16H6z M14 4h4v16h-4z", true),
        "keyb" => ("M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10", false),
        "rotate" => ("M21 12a9 9 0 1 1-3-6.7L21 8 M21 3v5h-5", false),
        "swap" => ("M7 4 3 8l4 4 M3 8h14 M17 20l4-4-4-4 M21 16H7", false),
        "sort" => ("M7 4v16 M3 16l4 4 4-4 M17 20V4 M13 8l4-4 4 4", false),
        "gear" => ("M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-2.9 1.2V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-2.9-1.2l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0-1.2-2.9H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.2-2.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z", false),
        "sliders" => ("M10 8h4 M12 21v-9 M12 8V3 M17 16h4 M19 12V3 M19 21v-5 M3 14h4 M5 10V3 M5 21v-7", false),
        "download" => ("M12 4v11 M7 10l5 5 5-5 M5 20h14", false),
        "clock" => ("M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 7v5l3 2", false),
        "party" => ("M9 11a4 4 0 1 0 0-8a4 4 0 0 0 0 8z M2 21v-1a6 6 0 0 1 12 0v1 M16 3.5a4 4 0 0 1 0 7 M18 14a6 6 0 0 1 4 6v1", false),
        "speaker" => ("M4 9h4l5-4v14l-5-4H4z M16 9a4 4 0 0 1 0 6 M19 6a8 8 0 0 1 0 12", false),
        "display" => ("M3 5h18v12H3z M8 21h8 M12 17v4", false),
        "gamepad" => ("M6 8h12a4 4 0 0 1 4 4v1a4 4 0 0 1-7 2.6L14 14h-4l-1 1.6A4 4 0 0 1 2 13v-1a4 4 0 0 1 4-4z M7 11v3 M5.5 12.5h3 M16 12h.01 M18 13.5h.01", false),
        "warning" => ("M12 3l10 18H2z M12 10v5 M12 18h.01", false),
        "info" => ("M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 11v6 M12 7.5h.01", false),
        "folder" => ("M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z", false),
        "drive" => ("M3 14h18v6H3z M3 14l3-9h12l3 9 M7 17h.01 M11 17h6", false),
        "file" => ("M6 3h8l5 5v13H6z M14 3v5h5 M9 13h7 M9 17h7", false),
        "trash" => ("M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13", false),
        "plug" => ("M9 2v5 M15 2v5 M6 7h12v4a6 6 0 0 1-12 0z M12 17v5", false),
        "split" => ("M3 7.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0 M3 16.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0", false),
        "gauge" => ("M3.5 17.5a8.5 8.5 0 1 1 17 0 M12 17.5 16.5 10", false),
        "hourglass" => ("M6 3h12 M6 21h12 M7 3c0 4.5 5 6 5 9s-5 4.5-5 9 M17 3c0 4.5-5 6-5 9s5 4.5 5 9", false),
        _ => ("M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0-8 0", false),
    }
}

pub fn icon_shape(name: &str, color: Color, stroke_width: f32) -> Shape {
    let (d, filled) = icon_path(name);
    let base = Shape::new().view_box(24.0, 24.0);
    if filled {
        base.fill_svg(d, color)
    } else {
        let s = base.stroke_svg(d, stroke_width, LineCap::Round, color);
        // Filled details inside stroke icons (`FILLED_STROKED`, `FILLED_FLAT` in icons.tsx)
        match name {
            "gauge" => {
                let hub = "M13.6 17.5a1.6 1.6 0 1 1-3.2 0a1.6 1.6 0 1 1 3.2 0z";
                s.fill_svg(hub, color)
                    .stroke_svg(hub, stroke_width, LineCap::Round, color)
            }
            "hourglass" => s.fill_svg("M9.2 7h5.6L12 10z M12 17.2l3.6 2.3H8.4z", color),
            _ => s,
        }
    }
}

/// Splits the bilevel grain into its black and its white specks (each keeps its alpha; the rest is clear).
fn split_grain(bytes: &[u8]) -> (Pixels, Pixels) {
    let Ok(img) = image::load_from_memory(bytes) else {
        return (Pixels::new(), Pixels::new());
    };
    let img = img.to_rgba8();
    let (w, h) = img.dimensions();
    let raw = img.into_raw();
    let mut dark = raw.clone();
    let mut light = raw;
    for px in 0..(w * h) as usize {
        let i = px * 4;
        let white = dark[i] > 127;
        if white {
            dark[i + 3] = 0;
        } else {
            light[i + 3] = 0;
        }
    }
    (
        Pixels::from_rgba(w, h, dark),
        Pixels::from_rgba(w, h, light),
    )
}

pub fn decode_pixels(bytes: &[u8]) -> Option<Pixels> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(Pixels::from_rgba(w, h, img.into_raw()))
}

const COVER_READERS: usize = 3;
/// The bytes of decoded covers kept: more than the menu's wall (about 90 MB) and a few screens of the library.
const COVER_BYTES: usize = 200 << 20;
/// No cover is drawn larger, except blurred.
const COVER_PX: u32 = 1000;
/// A tile is 160 stage px wide: about 300 on a large screen with two pixels to a point.
const THUMB_PX: u32 = 360;
/// A tile of the menu's wall is about 500 px on the largest screens.
const WALL_PX: u32 = 512;
/// Instead of a size: the soft blur of a cover.
const SOFT: u32 = 0;

#[derive(Default)]
struct Covers {
    kept: HashMap<String, (Option<Pixels>, u64)>,
    uses: u64,
    /// The newest wish last; it is read first, as it is what shows now.
    wanted: Vec<String>,
    reading: std::collections::HashSet<String>,
    readers: usize,
    came: bool,
    wake: Option<rune::Waker>,
}

impl Covers {
    /// Over `most` bytes, drops the covers not used for longest until three quarters of it are left.
    fn forget_old(&mut self, most: usize) {
        let bytes = |px: &Option<Pixels>| {
            px.as_ref()
                .map_or(0, |p| p.size().0 as usize * p.size().1 as usize * 4)
        };
        if self.kept.values().map(|k| bytes(&k.0)).sum::<usize>() <= most {
            return;
        }
        let mut newest: Vec<(u64, usize)> =
            self.kept.values().map(|k| (k.1, bytes(&k.0))).collect();
        newest.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        let mut sum = 0;
        let kept = newest.iter().take_while(|n| {
            sum += n.1;
            sum <= most / 4 * 3
        });
        if let Some(oldest) = kept.last().map(|n| n.0) {
            self.kept.retain(|_, k| k.1 >= oldest);
        }
    }
}

/// `key`: the most px to a side, and the path.
fn read_cover(key: &str) -> Option<Pixels> {
    let (most, path) = key.split_once('|')?;
    let most: u32 = most.parse().ok()?;
    let img = image::load_from_memory(&std::fs::read(path).ok()?).ok()?;
    if most == SOFT {
        let img = img.to_rgba8();
        let size = (img.width() as usize, img.height() as usize);
        let (w, h, px) = crate::backend::video::soft_still(&img, size);
        return Some(Pixels::from_rgba(w, h, px));
    }
    let img = if img.width().max(img.height()) > most {
        img.resize(most, most, image::imageops::FilterType::Triangle)
    } else {
        img
    }
    .to_rgba8();
    let (w, h) = img.dimensions();
    Some(Pixels::from_rgba(w, h, img.into_raw()))
}

/// Reads the wanted covers until none is left.
fn read_covers(covers: &Mutex<Covers>) {
    loop {
        let path = {
            let mut c = covers.lock();
            let Some(p) = c.wanted.pop() else {
                c.readers -= 1;
                return;
            };
            c.reading.insert(p.clone());
            p
        };
        // A broken picture must not take the reader with it
        let px = std::panic::catch_unwind(|| read_cover(&path)).unwrap_or(None);
        let wake = {
            let mut c = covers.lock();
            c.reading.remove(&path);
            let now = c.uses;
            c.kept.insert(path, (px, now));
            c.forget_old(COVER_BYTES);
            c.came = true;
            c.wake.clone()
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}

#[derive(Default)]
struct MenuShade {
    made: Option<(u32, u32, Pixels)>,
    making: bool,
}

/// The menu's veil, grain and beam laid over each other. Each of them turns the colour `d` below into `d * keep + add`,
/// so all three together do too: a picture with the colour `add` and the opacity `1 - keep`.
fn menu_shade_rgba(w: u32, h: u32) -> Vec<u8> {
    const STAGE: [f32; 3] = [20.0 / 255.0, 17.0 / 255.0, 15.0 / 255.0];
    const IVORY: [f32; 3] = [244.0 / 255.0, 239.0 / 255.0, 230.0 / 255.0];
    let stops = |t: f32, stops: &[(f32, f32)]| -> f32 {
        let Some(i) = stops.iter().position(|s| t < s.0) else {
            return stops[stops.len() - 1].1;
        };
        if i == 0 {
            return stops[0].1;
        }
        let ((t0, a), (t1, b)) = (stops[i - 1], stops[i]);
        a + (b - a) * (t - t0) / (t1 - t0)
    };
    let grain = image::load_from_memory(GRAIN_PNG)
        .map(|i| i.to_rgba8())
        .ok();
    // The grain is a tile of 256 px of the 1920 px wide stage; how much black and how much white it has at a pixel
    let specks = |x: u32, y: u32| -> (f32, f32) {
        let Some(g) = &grain else { return (0.0, 0.0) };
        let k = g.width() as f32 / 256.0 * 1920.0 / w as f32;
        let (u, v) = ((x as f32 + 0.5) * k - 0.5, (y as f32 + 0.5) * k - 0.5);
        let (u0, v0) = (u.floor(), v.floor());
        let (mut black, mut white) = (0.0, 0.0);
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let share = (1.0 - (u - u0 - dx).abs()) * (1.0 - (v - v0 - dy).abs());
            let p = g
                .get_pixel(
                    (u0 + dx).rem_euclid(g.width() as f32) as u32,
                    (v0 + dy).rem_euclid(g.height() as f32) as u32,
                )
                .0;
            *(if p[0] > 127 { &mut white } else { &mut black }) += share * p[3] as f32 / 255.0;
        }
        (black, white)
    };
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let far = |cy: f32, rx: f32, ry: f32| {
                (((px - 0.5) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt()
            };
            let veil = stops(
                far(0.48, 0.66, 0.72),
                &[
                    (0.0, 0.88),
                    (0.40, 0.68),
                    (0.62, 0.72),
                    (0.98, 1.0),
                    (1.0, 1.0),
                ],
            );
            let beam = stops(far(0.22, 0.40, 0.62), &[(0.0, 0.16), (0.70, 0.0)]);
            let (black, white) = specks(x, y);
            let dark = 1.0 - 0.9 * black;
            let light = 0.9 * 0.15 * white;
            let keep = (1.0 - veil) * dark * (1.0 - beam);
            let alpha = 1.0 - keep;
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let add = (STAGE[c] * veil * dark + light) * (1.0 - beam) + IVORY[c] * beam;
                out[i + c] = (add / alpha.max(1e-4) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    out
}

pub struct AssetBank {
    pub grain: Pixels,
    /// The grain's black specks only (for the main menu's overlay grain, drawn as multiply).
    pub grain_dark: Pixels,
    /// The grain's white specks only (the light half of that overlay).
    pub grain_light: Pixels,
    pub mic_emoji: Pixels,
    pub symbol_mark: Pixels,
    /// Exact CSS radial-gradient backdrop veil from `main-menu.css` (`.enm-veil`).
    pub menu_veil: Pixels,
    /// Exact CSS radial-gradient spotlight beam from `main-menu.css` (`.enm-beam`).
    pub menu_beam: Pixels,
    /// Exact CSS radial-gradient dark halo behind logo from `main-menu.css` (`.enm-logo::before`).
    pub menu_logo_halo: Pixels,
    pub sample_emojis: Vec<(String, Pixels)>,
    covers: Arc<Mutex<Covers>>,
    menu_shade: Arc<Mutex<MenuShade>>,
    emoji_cache: Arc<Mutex<HashMap<String, Option<Pixels>>>>,
}

/// Evaluates an elliptical CSS radial-gradient stop list into an RGBA `Pixels` texture once at boot.
fn bake_radial_gradient(
    w: u32,
    h: u32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    stops: &[(f32, [u8; 3], f32)],
) -> Pixels {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let ny = ((y as f32 + 0.5) / h as f32 - cy) / ry;
        for x in 0..w {
            let nx = ((x as f32 + 0.5) / w as f32 - cx) / rx;
            let d = (nx * nx + ny * ny).sqrt();
            let (r, g, b, a) = if d <= stops[0].0 {
                (
                    stops[0].1[0] as f32,
                    stops[0].1[1] as f32,
                    stops[0].1[2] as f32,
                    stops[0].2,
                )
            } else if d >= stops[stops.len() - 1].0 {
                let last = stops[stops.len() - 1];
                (last.1[0] as f32, last.1[1] as f32, last.1[2] as f32, last.2)
            } else {
                let mut out = (0.0, 0.0, 0.0, 0.0);
                for win in stops.windows(2) {
                    if d >= win[0].0 && d <= win[1].0 {
                        let t = (d - win[0].0) / (win[1].0 - win[0].0).max(1e-6);
                        out = (
                            win[0].1[0] as f32 + (win[1].1[0] as f32 - win[0].1[0] as f32) * t,
                            win[0].1[1] as f32 + (win[1].1[1] as f32 - win[0].1[1] as f32) * t,
                            win[0].1[2] as f32 + (win[1].1[2] as f32 - win[0].1[2] as f32) * t,
                            win[0].2 + (win[1].2 - win[0].2) * t,
                        );
                        break;
                    }
                }
                out
            };
            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r.round() as u8;
            data[idx + 1] = g.round() as u8;
            data[idx + 2] = b.round() as u8;
            data[idx + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    Pixels::from_rgba(w, h, data)
}

impl Default for AssetBank {
    fn default() -> Self {
        Self::load()
    }
}

impl AssetBank {
    pub fn load() -> Self {
        let grain = decode_pixels(GRAIN_PNG).unwrap_or_default();
        let (grain_dark, grain_light) = split_grain(GRAIN_PNG);
        let mic_emoji = decode_pixels(MIC_EMOJI_WEBP).unwrap_or_default();
        let symbol_mark = decode_pixels(SYMBOL_PNG).unwrap_or_default();
        // .enm-veil: ellipse 66% 72% at 50% 48%, rgba(20,17,15, 0.88/0.68/0.72/1.0)
        let menu_veil = bake_radial_gradient(
            480,
            270,
            0.50,
            0.48,
            0.66,
            0.72,
            &[
                (0.00, [20, 17, 15], 0.88),
                (0.40, [20, 17, 15], 0.68),
                (0.62, [20, 17, 15], 0.72),
                (0.98, [20, 17, 15], 1.00),
            ],
        );
        // .enm-beam: ellipse 40% 62% at 50% 22%, rgba(244,239,230,0.16) -> transparent 70%
        let menu_beam = bake_radial_gradient(
            320,
            180,
            0.50,
            0.22,
            0.40,
            0.62,
            &[(0.00, [244, 239, 230], 0.16), (0.70, [244, 239, 230], 0.00)],
        );
        // .enm-logo::before: ellipse 50% 50% at 50% 42%, rgba(20,17,15,0.92 -> 0.70 -> 0)
        let menu_logo_halo = bake_radial_gradient(
            240,
            180,
            0.50,
            0.42,
            0.50,
            0.50,
            &[
                (0.00, [20, 17, 15], 0.92),
                (0.45, [20, 17, 15], 0.70),
                (1.00, [20, 17, 15], 0.00),
            ],
        );
        let mut bank = Self {
            grain,
            grain_dark,
            grain_light,
            mic_emoji,
            symbol_mark,
            menu_veil,
            menu_beam,
            menu_logo_halo,
            sample_emojis: Vec::new(),
            covers: Arc::default(),
            menu_shade: Arc::default(),
            emoji_cache: Arc::new(Mutex::new(HashMap::new())),
        };
        bank.sample_emojis = bank.load_initial_emojis();
        bank
    }

    fn load_initial_emojis(&self) -> Vec<(String, Pixels)> {
        let mut out = Vec::new();
        for (code, _) in EMOJIS.iter().take(24) {
            if let Some(px) = self.load_emoji_hex(code) {
                out.push((code.to_string(), px));
            }
        }
        out
    }

    pub fn sample_emoji_list(&self) -> &[(String, Pixels)] {
        &self.sample_emojis
    }

    /// What lies over the main menu's covers (`.enm-veil`, `.enm-grain`, `.enm-beam`) as one picture of `w` by `h` pixels:
    /// drawn as layers, they cost more than the rest of the menu. Made in the background; `None` until it is there.
    pub fn menu_shade(&self, w: u32, h: u32) -> Option<Pixels> {
        let mut s = self.menu_shade.lock();
        if let Some((_, _, px)) = s.made.as_ref().filter(|(mw, mh, _)| (*mw, *mh) == (w, h)) {
            return Some(px.clone());
        }
        if !s.making && w > 0 && h > 0 {
            s.making = true;
            let slot = self.menu_shade.clone();
            std::thread::spawn(move || {
                let px = Pixels::from_rgba(w, h, menu_shade_rgba(w, h));
                let mut s = slot.lock();
                s.made = Some((w, h, px));
                s.making = false;
            });
        }
        None
    }

    /// A cover, or `None` while it is read and decoded in the background (and for good, if it can't be): scrolling
    /// through a library must not wait for its pictures. The view is drawn again once it is there.
    pub fn load_cover(&self, path: &str) -> Option<Pixels> {
        self.load_cover_at(path, COVER_PX)
    }

    /// A cover blurred and dimmed, for behind the singing.
    pub fn load_soft(&self, path: &str) -> Option<Pixels> {
        self.load_cover_at(path, SOFT)
    }

    /// A cover small enough for a tile of the library: hundreds of them scroll by.
    pub fn load_thumb(&self, path: &str) -> Option<Pixels> {
        self.load_cover_at(path, THUMB_PX)
    }

    /// The covers of the menu's wall, in order and without those that can't be read; `None` until all are read, so the
    /// wall doesn't rearrange itself with every one that comes in.
    pub fn load_wall(&self, paths: &[String]) -> Option<Vec<Pixels>> {
        let covers: Vec<_> = paths
            .iter()
            .map(|p| self.load_cover_at(p, WALL_PX))
            .collect();
        let c = self.covers.lock();
        let read = paths
            .iter()
            .all(|p| c.kept.contains_key(&format!("{WALL_PX}|{p}")));
        read.then(|| covers.into_iter().flatten().collect())
    }

    fn load_cover_at(&self, path: &str, px: u32) -> Option<Pixels> {
        let path = &format!("{px}|{path}");
        let mut c = self.covers.lock();
        c.uses += 1;
        let now = c.uses;
        if let Some((px, used)) = c.kept.get_mut(path) {
            *used = now;
            return px.clone();
        }
        // Screenshots don't wait for a second drawing
        if crate::screens::main_menu::frozen_for_tests() || cfg!(test) {
            let px = read_cover(path);
            c.kept.insert(path.to_string(), (px.clone(), now));
            return px;
        }
        if !c.wanted.iter().any(|p| p == path) && !c.reading.contains(path) {
            c.wanted.push(path.to_string());
            if c.readers < COVER_READERS {
                c.readers += 1;
                let covers = self.covers.clone();
                std::thread::spawn(move || read_covers(&covers));
            }
        }
        None
    }

    /// Called when a cover has come in.
    pub fn on_cover(&self, wake: rune::Waker) {
        self.covers.lock().wake = Some(wake);
    }

    /// Whether covers came in since the last call.
    pub fn covers_came(&self) -> bool {
        std::mem::take(&mut self.covers.lock().came)
    }

    /// An emoji by its characters (the webp is named by its code points, joined by `-`, without FE0F).
    pub fn emoji_pixels(&self, e: &str) -> Option<Pixels> {
        let code: Vec<String> = e
            .chars()
            .filter(|c| *c != '\u{fe0f}')
            .map(|c| format!("{:x}", c as u32))
            .collect();
        self.load_emoji_hex(&code.join("-"))
            .or_else(|| code.first().and_then(|c| self.load_emoji_hex(c)))
    }

    pub fn load_emoji_hex(&self, code_hex: &str) -> Option<Pixels> {
        let mut cache = self.emoji_cache.lock();
        if let Some(hit) = cache.get(code_hex) {
            return hit.clone();
        }
        let picture = EMOJIS
            .binary_search_by_key(&code_hex, |e| e.0)
            .ok()
            .map(|i| EMOJIS[i].1);
        let loaded = picture.and_then(decode_pixels);
        cache.insert(code_hex.to_string(), loaded.clone());
        loaded
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    #[test]
    fn every_emoji_is_in_the_program() {
        let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/emoji"))
            .unwrap()
            .filter(|f| {
                f.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|e| e == "webp")
            }) // not the licence
            .count();
        assert_eq!(EMOJIS.len(), files);
        assert!(
            EMOJIS.is_sorted_by_key(|e| e.0),
            "looked up by binary search"
        );
        assert!(EMOJIS.iter().all(|e| decode_pixels(e.1).is_some()));
    }

    #[test]
    fn the_covers_used_last_are_kept() {
        let mut c = Covers::default();
        for i in 0..10u64 {
            c.kept.insert(
                format!("{i}"),
                (Some(Pixels::from_rgba(10, 10, vec![0; 400])), i),
            );
        }
        c.forget_old(4000);
        assert_eq!(c.kept.len(), 10, "just full");
        c.forget_old(3999);
        let mut left: Vec<u64> = c.kept.values().map(|k| k.1).collect();
        left.sort_unstable();
        assert_eq!(left, [3, 4, 5, 6, 7, 8, 9][7 - left.len()..].to_vec());
        assert!(left.len() * 400 <= 3000 && left.len() >= 7);
    }
}
