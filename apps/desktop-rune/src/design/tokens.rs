//! Exact Encore design tokens (ported 1:1 from `design-system/encore/encore.css`, `mics.ts`, and `song.ts`).

use rune::tok::{Family, OpticalSize, TextStyle};
use rune::Color;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Converts sRGB hex `#RRGGBB` to a Rune linear `Color` using Rune's exact parser.
pub fn hex(s: &str) -> Color {
    rune::hex(s).unwrap_or(WHITE)
}

pub fn hexa(s: &str, alpha: f32) -> Color {
    let mut c = hex(s);
    c.a = alpha.clamp(0.0, 1.0);
    c
}

pub fn with_alpha(mut c: Color, alpha: f32) -> Color {
    c.a = alpha.clamp(0.0, 1.0);
    c
}

// Ground and ink (`encore.css`)
pub const STAGE_HEX: &str = "#14110f";
pub const INK_HEX: &str = "#14110f";
pub const IVORY_HEX: &str = "#f4efe6";
pub const ACCENT_HEX: &str = "#f04c28";
pub const ACCENT_BRIGHT_HEX: &str = "#ff401e";
pub const LYRIC_SUNG_HEX: &str = "#ff4a26";
pub const GOLD_HEX: &str = "#ffc23d";
pub const PANEL_HEX: &str = "#1b1714";
pub const RAISED_HEX: &str = "#211d1a";
pub const RAISED_2_HEX: &str = "#2e2925";
pub const TEXT_2_HEX: &str = "#cfc7bc";
pub const TEXT_3_HEX: &str = "#a39b91";
pub const TEXT_4_HEX: &str = "#8c847a";
pub const TEXT_OFF_HEX: &str = "#5e5750";
pub const LINE_HEX: &str = "#6e675f";
pub const RULE_HEX: &str = "#2e2925";
pub const GREEN_HEX: &str = "#3ecf8e"; // exact event/live green from library.css & results.css
pub const WARN_HEX: &str = "#ffc23d";
pub const DANGER_HEX: &str = "#ff4d4f";

pub const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
pub const TRANSPARENT: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

pub fn stage() -> Color {
    hex(STAGE_HEX)
}
pub fn ink() -> Color {
    hex(INK_HEX)
}
pub fn ivory() -> Color {
    hex(IVORY_HEX)
}
pub fn accent() -> Color {
    hex(ACCENT_HEX)
}
pub fn accent_bright() -> Color {
    hex(ACCENT_BRIGHT_HEX)
}
pub fn lyric_sung() -> Color {
    hex(LYRIC_SUNG_HEX)
}
pub fn gold() -> Color {
    hex(GOLD_HEX)
}
pub fn panel() -> Color {
    hex(PANEL_HEX)
}
pub fn raised() -> Color {
    hex(RAISED_HEX)
}
pub fn raised_2() -> Color {
    hex(RAISED_2_HEX)
}
pub fn text_1() -> Color {
    hex(IVORY_HEX)
}
pub fn text_2() -> Color {
    hex(TEXT_2_HEX)
}
pub fn text_3() -> Color {
    hex(TEXT_3_HEX)
}
pub fn text_4() -> Color {
    hex(TEXT_4_HEX)
}
pub fn text_off() -> Color {
    hex(TEXT_OFF_HEX)
}
pub fn line() -> Color {
    hex(LINE_HEX)
}
pub fn rule() -> Color {
    hex(RULE_HEX)
}
pub fn green() -> Color {
    hex(GREEN_HEX)
}
pub fn warn() -> Color {
    hex(WARN_HEX)
}
pub fn danger() -> Color {
    hex(DANGER_HEX)
}
pub fn on_song_veil() -> Color {
    hexa(INK_HEX, 0.12)
}
pub fn on_song_faint() -> Color {
    hexa(INK_HEX, 0.20)
}

/// Exact 36 mic colours from `design-system/encore/mics.ts`.
pub const MIC_PALETTE: &[(&str, &str)] = &[
    ("red", "#FF6B4A"),
    ("blue", "#4C7DFF"),
    ("green", "#2FBF8F"),
    ("yellow", "#FFC23D"),
    ("orange", "#FF9A3D"),
    ("purple", "#9C7BFF"),
    ("pink", "#FF6FB5"),
    ("cyan", "#3CC8E0"),
    ("white", "#F4EFE6"),
    ("grey", "#A39B91"),
    ("mint", "#7FE0B8"),
    ("magenta", "#E05CE0"),
    ("light-red", "#FFA690"),
    ("light-blue", "#97B4FF"),
    ("light-green", "#88DEC1"),
    ("light-yellow", "#FFDD8F"),
    ("light-orange", "#FFC48E"),
    ("light-purple", "#C7B3FF"),
    ("light-pink", "#FFABD3"),
    ("light-cyan", "#8FE2F0"),
    ("light-white", "#FFFFFF"),
    ("light-grey", "#CBC5BD"),
    ("light-mint", "#B8F0D8"),
    ("light-magenta", "#EFA0EF"),
    ("dark-red", "#D9472A"),
    ("dark-blue", "#3561E0"),
    ("dark-green", "#1E9A71"),
    ("dark-yellow", "#D99B12"),
    ("dark-orange", "#DB7417"),
    ("dark-purple", "#7B55EB"),
    ("dark-pink", "#DB4993"),
    ("dark-cyan", "#1EA2BA"),
    ("dark-white", "#D8CFBF"),
    ("dark-grey", "#7D756C"),
    ("dark-mint", "#4EC496"),
    ("dark-magenta", "#B83CBB"),
];

pub fn mic_color(name: &str) -> Color {
    let trimmed = name.trim();
    if trimmed.starts_with('#') {
        return hex(trimmed);
    }
    let key = trimmed.to_ascii_lowercase();
    let key = key.strip_prefix("mic-").unwrap_or(&key);
    for (k, h) in MIC_PALETTE {
        if *k == key {
            return hex(h);
        }
    }
    hex("#A39B91")
}

pub fn mic_color_by_slot(slot: usize) -> (&'static str, Color) {
    let (k, h) = MIC_PALETTE[slot % 12];
    (k, hex(h))
}

pub fn mic_color_name(color: &str) -> String {
    let key = color.trim().to_ascii_lowercase();
    let key = key.strip_prefix("mic-").unwrap_or(&key);
    if MIC_PALETTE.iter().any(|(k, _)| *k == key) {
        let spoken = key.replace('-', " ");
        let mut chars = spoken.chars();
        match chars.next() {
            Some(c) => c.to_uppercase().chain(chars).collect(),
            None => "Mic".into(),
        }
    } else {
        "Mic".into()
    }
}

// ─── Exact OKLCH song card colour lifter (1:1 port of `design-system/encore/song.ts`) ─────────

fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_gamma(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn from_oklab(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m_ = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s_ = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
        -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
        -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
    ]
}

fn lift_color_hex(input: &str) -> Option<String> {
    let h = input.trim().trim_start_matches('#');
    let full = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => h.to_string(),
        _ => return None,
    };
    let r = to_linear(u8::from_str_radix(&full[0..2], 16).ok()? as f64 / 255.0);
    let g = to_linear(u8::from_str_radix(&full[2..4], 16).ok()? as f64 / 255.0);
    let b = to_linear(u8::from_str_radix(&full[4..6], 16).ok()? as f64 / 255.0);

    let l_ = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m_ = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s_ = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l_ - 2.428592205 * m_ + 0.4505937099 * s_;
    let bb = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.808675766 * s_;
    let hue = bb.atan2(a);
    let chroma = (a.hypot(bb) * 3.0).min(0.17);

    let mut c = chroma;
    while c >= 0.0 {
        let rgb = from_oklab(0.78, c * hue.cos(), c * hue.sin());
        if rgb.iter().all(|&v| (-0.0005..=1.0005).contains(&v)) {
            let rr = (to_gamma(rgb[0].clamp(0.0, 1.0)) * 255.0).round() as u8;
            let gg = (to_gamma(rgb[1].clamp(0.0, 1.0)) * 255.0).round() as u8;
            let bl = (to_gamma(rgb[2].clamp(0.0, 1.0)) * 255.0).round() as u8;
            return Some(format!("#{rr:02x}{gg:02x}{bl:02x}"));
        }
        c -= 0.005;
    }
    None
}

/// Exact lifted card colour for a song's `screen_color` (falls back to ivory `#F4EFE6`).
pub fn card_color_hex(screen_color: Option<&str>) -> String {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let Some(c) = screen_color.filter(|s| !s.trim().is_empty()) else {
        return IVORY_HEX.to_string();
    };
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = map.lock() {
        if let Some(hit) = guard.get(c) {
            return hit.clone();
        }
    }
    let out = lift_color_hex(c).unwrap_or_else(|| IVORY_HEX.to_string());
    if let Ok(mut guard) = map.lock() {
        guard.insert(c.to_string(), out.clone());
    }
    out
}

pub fn card_color(screen_color: Option<&str>) -> Color {
    hex(&card_color_hex(screen_color))
}

pub fn format_minutes(ms: f64) -> String {
    let total_s = (ms / 1000.0).max(0.0).floor() as u32;
    format!("{}:{:02}", total_s / 60, total_s % 60)
}

// Radii (px at 1920x1080)
pub const R_XS: f32 = 6.0;
pub const R_S: f32 = 9.0;
pub const R_M: f32 = 12.0;
pub const R_L: f32 = 16.0;
pub const R_XL: f32 = 20.0;
pub const R_CARD: f32 = 28.0;
pub const R_PILL: f32 = 999.0;

// Typography — Bricolage Grotesque Variable (display) & Inter Variable (body).
// CSS defaults (Tailwind preflight): `line-height: 1.5`, no tabular figures. Sizes passed in are already scaled to the
// window; optical size follows the 1080p CSS size, as the browser does inside the scaled stage.

thread_local! {
    static STAGE_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Called once per frame from `view` with the stage scale, so text styles know their 1080p (CSS) size.
pub fn set_stage_scale(scale: f32) {
    STAGE_SCALE.with(|s| s.set(scale.max(0.01)));
}

/// Window points per 1080p px, from the last frame.
pub fn stage_scale() -> f32 {
    STAGE_SCALE.with(|s| s.get())
}

fn css_px(size: f32) -> f32 {
    size / STAGE_SCALE.with(|s| s.get())
}

pub fn display(size: f32, weight: f32) -> TextStyle {
    display_tracked(size, weight, 0.0)
}

/// The bundled file names its family after its default instance ("… 96pt ExtraBold"); the axes still apply.
/// Bricolage at `size` with `letter-spacing: <tracking_em>em` and the default `line-height: 1.5`.
pub fn display_tracked(size: f32, weight: f32, tracking_em: f32) -> TextStyle {
    TextStyle {
        size,
        weight,
        family: Family::Named("Bricolage Grotesque 96pt ExtraBold, Bricolage Grotesque"),
        line_height: size * 1.5,
        tracking: tracking_em * size,
        variations: "",
        features: "",
        // The opsz file is loaded (`@fontsource-variable/bricolage-grotesque/opsz.css`), sized auto at the CSS size.
        optical_size: OpticalSize::Fixed(css_px(size).clamp(12.0, 96.0)),
        italic: false,
    }
}

/// `.enck-overline`-style caps label: Inter 700, `letter-spacing: 0.08em`.
pub fn overline(size: f32) -> TextStyle {
    TextStyle {
        tracking: 0.08 * size,
        ..body(size, 700.0)
    }
}

/// Inter at `size`, `line-height: 1.5`, proportional figures (the wght-only file: no optical sizing, opsz 14).
pub fn body(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        size,
        weight,
        family: Family::Named("Inter"),
        line_height: size * 1.5,
        tracking: 0.0,
        variations: "",
        features: "",
        optical_size: OpticalSize::Fixed(14.0),
        italic: false,
    }
}

pub fn body_plain(size: f32, weight: f32) -> TextStyle {
    body(size, weight)
}

/// `font-variant-numeric: tabular-nums`.
pub fn tnum(style: TextStyle) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..style
    }
}

/// Sets `line-height` as a multiple of the size (CSS unitless line-height).
pub fn lh(style: TextStyle, mult: f32) -> TextStyle {
    TextStyle {
        line_height: style.size * mult,
        ..style
    }
}

/// Sets `letter-spacing` in em.
pub fn ls(style: TextStyle, em: f32) -> TextStyle {
    TextStyle {
        tracking: style.size * em,
        ..style
    }
}
