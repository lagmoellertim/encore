//! The parts a song from a source shows in the Library: a Rune port of `design-system/encore/store.tsx` (StoreCard,
//! Stars, NoCover, StateBadge), `arriving.tsx` (the ring, the Downloads chip) and `VersionsOverlay`.

use crate::app::EncoreApp;
use crate::design::assets::AssetBank;
use crate::design::dialog::overlay;
use crate::design::kit::MouseEnter;
use crate::design::kit::{focus_ring, glyph_el, hint_el, icon, star, GlyphKind};
use crate::design::motion;
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, card_color, display_tracked, hex, hexa, lh, ls, tnum, R_CARD, R_L, R_M, R_PILL,
};
use crate::input::InputState;
use crate::screens::library::{confirm_badge, group_thousands, meta_line, previewing_pill};
use encore_plugins::{DownloadJob, DownloadState, StoreSong};
use rune::{canvas, col, el, row, text, Color, Cursor, El, LineCap, Shape, SurfaceFit};

/// What the card's big button does.
pub enum Primary {
    Get,
    Sing,
    Waiting,
    Running { step: String, fraction: f32 },
    Retry(Option<String>),
}

pub fn primary_of(job: &DownloadJob) -> Primary {
    match job.state {
        DownloadState::Running => Primary::Running {
            step: job.step.clone(),
            fraction: fraction(job),
        },
        DownloadState::Waiting => Primary::Waiting,
        DownloadState::Failed => Primary::Retry(job.message.clone()),
        DownloadState::Done => Primary::Sing,
    }
}

pub fn busy(job: &DownloadJob) -> bool {
    matches!(job.state, DownloadState::Waiting | DownloadState::Running)
}

pub fn fraction(job: &DownloadJob) -> f32 {
    job.fraction.unwrap_or(0.0).clamp(0.0, 1.0) as f32
}

pub fn percent(f: f32) -> String {
    format!("{}%", (f * 100.0).round() as i32)
}

/// A cover's file: source covers come as `asset://localhost/<percent-encoded path>`.
pub fn cover_file(cover: &str) -> String {
    let rest = ["asset://localhost/", "http://asset.localhost/", "file://"]
        .iter()
        .find_map(|p| cover.strip_prefix(p));
    let Some(rest) = rest else {
        return cover.to_string();
    };
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let code = (b[i] == b'%')
            .then(|| rest.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| cover.to_string())
}

/// A cover, or its title's first letter on a quiet tile.
pub fn cover_or_letter(
    m: StageMetrics,
    assets: &AssetBank,
    cover: Option<&str>,
    title: &str,
    size: f32,
    radius: f32,
    on_song: bool,
) -> El {
    let base = el().size(m.px(size), m.px(size)).radius(m.px(radius));
    if let Some(px) = cover.and_then(|c| assets.load_cover(&cover_file(c))) {
        return base
            .clip_rounded(m.px(radius))
            .pixels_fit(&px, SurfaceFit::Fill);
    }
    let (bg, fg, font) = if on_song {
        (tokens::on_song_veil(), tokens::on_song_faint(), 160.0)
    } else {
        (tokens::raised_2(), tokens::text_3(), 28.0)
    };
    let initial: String = title
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    base.fill(bg).center().child(
        text(initial)
            .font(display_tracked(m.px(font), 800.0, -0.03))
            .color(fg)
            .nowrap(),
    )
}

/// Five stars from a 0–1 rating.
pub fn stars(m: StageMetrics, rating: f64, size: f32, on: Color, off: Color) -> El {
    let n = (rating * 5.0).round() as i32;
    let mut r = row().gap(m.px(2.0)).center_y();
    for k in 1..=5 {
        r = r.child(if k <= n {
            star(m.px(size), on)
        } else {
            icon("star", m.px(size), off)
        });
    }
    r
}

/// The state pill of a source row: In library, Waiting or Failed.
pub fn state_badge(m: StageMetrics, state: DownloadState) -> El {
    let (ic, label) = match state {
        DownloadState::Failed => (Some(("warning", hex("#ff6b4a"))), "Failed"),
        DownloadState::Done => (Some(("check", hex("#2fbf8f"))), "In library"),
        _ => (None, "Waiting"),
    };
    let mut r = row()
        .h(m.px(30.0))
        .pl(m.px(10.0))
        .pr(m.px(12.0))
        .gap(m.px(6.0))
        .radius(R_PILL)
        .fill(tokens::ink())
        .center_y();
    if let Some((name, c)) = ic {
        r = r.child(icon(name, m.px(16.0), c));
    }
    r.child(
        text(label)
            .font(body(m.px(14.0), 700.0))
            .color(tokens::ivory())
            .nowrap(),
    )
}

/// An arc from the top, clockwise, over a faint full ring (`.enck-ring-track`, `.enck-ring-fill`). `r` and `stroke`
/// are in the `view` box, drawn at `size` px.
pub fn ring(m: StageMetrics, size: f32, view: f32, r: f32, stroke: f32, part: f32) -> El {
    let c = view / 2.0;
    let w = m.px(stroke * size / view);
    let top = c - r;
    let track = format!(
        "M{c} {top}a{r} {r} 0 1 1 0 {d}a{r} {r} 0 1 1 0 -{d}",
        d = 2.0 * r
    );
    let part = part.clamp(0.0, 1.0);
    let arc = if part >= 0.999 {
        track.clone()
    } else {
        // An empty arc still shows its round cap
        let a = part.max(0.0005) * std::f32::consts::TAU;
        format!(
            "M{c} {top}A{r} {r} 0 {} 1 {} {}",
            i32::from(part > 0.5),
            c + r * a.sin(),
            c - r * a.cos()
        )
    };
    canvas(
        Shape::new()
            .view_box(view, view)
            .stroke_svg(&track, w, LineCap::Round, hexa(tokens::IVORY_HEX, 0.24))
            .stroke_svg(&arc, w, LineCap::Round, tokens::ivory()),
    )
    .size(m.px(size), m.px(size))
}

pub fn wait_pill(m: StageMetrics) -> El {
    el().px(m.px(14.0))
        .py(m.px(6.0))
        .radius(R_PILL)
        .fill(tokens::ink())
        .child(
            text("Waiting")
                .font(body(m.px(18.0), 700.0))
                .color(tokens::ivory())
                .nowrap(),
        )
}

/// `DownloadsChip`: how many songs come in and how many failed; a press opens their shelf.
pub fn downloads_chip(m: StageMetrics, jobs: &[DownloadJob], on: bool) -> Option<El> {
    let coming: Vec<&DownloadJob> = jobs.iter().filter(|j| busy(j)).collect();
    let failed = jobs
        .iter()
        .filter(|j| j.state == DownloadState::Failed)
        .count();
    if coming.is_empty() && failed == 0 {
        return None;
    }
    let fg = if on {
        tokens::ivory()
    } else {
        tokens::text_2()
    };
    let mut r = row()
        .key("lib_downloads")
        .h(m.px(44.0))
        .pl(m.px(16.0))
        .pr(m.px(18.0))
        .gap(m.px(10.0))
        .radius(R_PILL)
        .fill(if on {
            tokens::raised_2()
        } else {
            tokens::raised()
        })
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(crate::screens::library::open_downloads);
    let count = |n: usize, c: Color| {
        text(n.to_string())
            .font(tnum(body(m.px(17.0), 600.0)))
            .color(c)
            .nowrap()
    };
    if coming.is_empty() {
        r = r.child(icon("download", m.px(22.0), fg));
    } else {
        let avg = coming
            .iter()
            .map(|j| {
                if j.state == DownloadState::Running {
                    fraction(j)
                } else {
                    0.0
                }
            })
            .sum::<f32>()
            / coming.len() as f32;
        r = r
            .child(ring(m, 26.0, 24.0, 9.0, 3.5, avg.max(0.06)))
            .child(count(coming.len(), fg));
    }
    if failed > 0 {
        r = r.child(
            row()
                .gap(m.px(4.0))
                .center_y()
                .child(crate::design::kit::icon_stroke(
                    "warning",
                    m.px(18.0),
                    tokens::text_2(),
                    2.6,
                ))
                .child(count(failed, tokens::text_2())),
        );
    }
    Some(r)
}

/// `StoreCard`: the card of a song on a source, or of one on its way.
#[allow(clippy::too_many_arguments)]
pub fn store_card(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    s: &StoreSong,
    primary: Primary,
    previewing: bool,
    versions: usize,
    on_primary: fn(&mut EncoreApp),
    on_versions: fn(&mut EncoreApp),
) -> El {
    let bg = card_color(Some(&s.color));
    let ink = tokens::ink();
    let mut cover = el().size(m.px(392.0), m.px(392.0)).child(cover_or_letter(
        m,
        assets,
        s.cover.as_deref(),
        &s.title,
        392.0,
        R_L,
        true,
    ));
    if previewing {
        cover = cover.child(previewing_pill(m, bg, "Previewing", motion::now()));
    }

    let mut parts: Vec<String> = Vec::new();
    parts.extend(s.genre.clone().filter(|g| !g.is_empty()));
    parts.extend(s.year.filter(|y| *y > 0).map(|y| y.to_string()));
    parts.extend(
        s.duration_ms
            .filter(|d| *d > 0)
            .map(|d| tokens::format_minutes(d as f64)),
    );
    let mut meta = col().w_full().gap(m.px(4.0)).min_w(0.0);
    if !parts.is_empty() {
        meta = meta.child(meta_line(m, &parts));
    }
    let line = |t: El| el().w_full().clip_rounded(0.0).child(t);
    meta = meta.child(line(
        text(&s.title)
            .font(lh(display_tracked(m.px(48.0), 800.0, -0.035), 1.04))
            .color(ink)
            .nowrap(),
    ));
    if s.artist.is_empty() {
        // An empty line keeps only its gap
        meta = meta.child(el());
    } else {
        meta = meta.child(line(
            text(&s.artist)
                .font(display_tracked(m.px(24.0), 500.0, 0.0))
                .color(ink)
                .nowrap(),
        ));
    }

    let mut card = col()
        .w(m.px(440.0))
        .h_full()
        .padding(m.px(24.0))
        .gap(m.px(16.0))
        .radius(m.px(R_CARD))
        .fill(bg)
        .child(cover)
        .child(meta);

    let mut chips: Vec<String> = s.languages.clone().unwrap_or_default();
    chips.extend(s.edition.clone());
    if s.golden_notes == Some(true) {
        chips.push("Golden notes".into());
    }
    chips.extend(s.duet.map(|d| {
        if d {
            "Duet".to_string()
        } else {
            "Solo".to_string()
        }
    }));
    if s.has_video == Some(true) {
        chips.push("Video".into());
    }
    chips.retain(|c| !c.is_empty());
    if !chips.is_empty() {
        let mut r = row().w_full().gap(m.px(8.0)).flex_wrap();
        for c in &chips {
            r = r.child(
                row()
                    .h(m.px(30.0))
                    .px(m.px(14.0))
                    .radius(R_PILL)
                    .border(m.px(2.0), tokens::on_song_faint())
                    .center()
                    .child(text(c).font(body(m.px(15.0), 600.0)).color(ink).nowrap()),
            );
        }
        card = card.child(r);
    }

    let value = |t: String| {
        text(t)
            .font(body(m.px(17.0), 600.0))
            .color(ink)
            .truncate()
            .w_full()
    };
    let mut facts: Vec<(&str, El)> = Vec::new();
    if let Some(r) = s.rating {
        facts.push(("Rating", stars(m, r, 18.0, ink, tokens::on_song_faint())));
    }
    if let Some(v) = s.views {
        facts.push(("Views", value(group_thousands(v))));
    }
    if let Some(c) = s.creator.as_ref().filter(|c| !c.is_empty()) {
        facts.push(("Charted by", value(c.clone())));
    }
    if versions > 1 {
        facts.push(("Versions", value(versions.to_string())));
    }
    if !facts.is_empty() {
        let mut r = row().w_full().gap(m.px(16.0));
        let n = facts.len();
        let cell = || col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(m.px(6.0));
        for (label, v) in facts.into_iter().take(3) {
            r = r.child(
                cell()
                    .child(
                        text(label.to_uppercase())
                            .font(ls(body(m.px(13.0), 700.0), 0.06))
                            .color(ink)
                            .nowrap(),
                    )
                    .child(row().w_full().h(m.px(22.0)).center_y().child(v)),
            );
        }
        for _ in n..3 {
            r = r.child(cell());
        }
        card = card.child(r);
    }

    if s.duration_ms.is_none() && s.duet.is_none() && !matches!(primary, Primary::Sing) {
        card = card.child(
            text("Length and duet parts show once the song is in your library.")
                .w(m.px(392.0))
                .wrap()
                .font(body(m.px(20.0), 500.0))
                .color(hexa(tokens::INK_HEX, 0.8)),
        );
    }
    if let Primary::Retry(Some(msg)) = &primary {
        card = card.child(
            el().w_full()
                .max_h(m.px(96.0))
                .clip_rounded(m.px(R_M))
                .px(m.px(14.0))
                .py(m.px(10.0))
                .radius(m.px(R_M))
                .fill(tokens::on_song_veil())
                .child(
                    text(msg)
                        .w(m.px(364.0))
                        .wrap()
                        .font(body(m.px(16.0), 600.0))
                        .color(ink),
                ),
        );
    }

    let label = match &primary {
        Primary::Get => "Get",
        Primary::Sing => "Sing",
        Primary::Retry(_) => "Retry",
        _ => "Cancel",
    };
    let running = matches!(primary, Primary::Running { .. });
    let mut b = row()
        .key("lib_primary")
        .grow(1.0)
        .h(m.px(64.0))
        .pl(m.px(12.0))
        .pr(m.px(28.0))
        .gap(m.px(if running { 12.0 } else { 14.0 }))
        .radius(R_PILL)
        .clip_rounded(m.px(32.0))
        .fill(ink)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(on_primary);
    if let Primary::Running { fraction, .. } = &primary {
        b = b.child(
            el().size(m.px(392.0 * fraction), m.px(64.0))
                .fill(tokens::raised_2())
                .absolute(0.0, 0.0),
        );
    }
    let side = match &primary {
        Primary::Running { step, fraction } => Some(format!("{step} {}", percent(*fraction))),
        Primary::Waiting => Some("Waiting".into()),
        _ => None,
    };
    b = b.child(if side.is_some() {
        el().size(m.px(42.0), m.px(42.0))
            .radius(R_PILL)
            .fill(bg)
            .center()
            .child(crate::design::kit::icon_stroke(
                "download",
                m.px(22.0),
                ink,
                2.6,
            ))
    } else {
        confirm_badge(m, input, bg)
    });
    b = b.child(
        text(label)
            .font(display_tracked(m.px(20.0), 700.0, -0.01))
            .color(tokens::ivory())
            .nowrap(),
    );
    if let Some(t) = side {
        b = b.child(el().grow(1.0)).child(
            text(t)
                .font(tnum(display_tracked(m.px(22.0), 800.0, -0.02)))
                .color(tokens::text_2())
                .nowrap(),
        );
    }
    let mut actions = row().w_full().gap(m.px(12.0)).child(b);
    if versions > 1 {
        actions = actions.child(
            row()
                .key("lib_versions")
                .h(m.px(64.0))
                .pl(m.px(14.0))
                .pr(m.px(22.0))
                .gap(m.px(10.0))
                .radius(R_PILL)
                .border(m.px(2.0), ink)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press(on_versions)
                .child(
                    glyph_el(m, input, &["secondary"], GlyphKind::Ring, true, ink)
                        .size(m.px(32.0), m.px(32.0))
                        .px(0.0),
                )
                .child(
                    text("Versions")
                        .font(body(m.px(17.0), 600.0))
                        .color(ink)
                        .nowrap(),
                ),
        );
    }
    card.child(el().grow(1.0)).child(actions)
}

/// `VersionsOverlay`: a source song's charts, the best first.
pub fn versions_overlay(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    s: &StoreSong,
    at: usize,
) -> El {
    use crate::screens::library::{close_versions, pick_version};
    let mut head = row().w_full().gap(m.px(24.0)).center_y();
    if let Some(px) = s
        .cover
        .as_deref()
        .and_then(|c| assets.load_cover(&cover_file(c)))
    {
        head = head.child(
            el().size(m.px(120.0), m.px(120.0))
                .radius(m.px(R_L))
                .clip_rounded(m.px(R_L))
                .pixels_fit(&px, SurfaceFit::Fill),
        );
    }
    head = head.child(
        col()
            .child(
                text(format!("{} VERSIONS", s.versions.len()))
                    .font(ls(body(m.px(13.0), 700.0), 0.06))
                    .color(tokens::text_3())
                    .nowrap(),
            )
            .child(
                text(&s.title)
                    .font(display_tracked(m.px(40.0), 800.0, -0.03))
                    .color(tokens::ivory())
                    .nowrap()
                    .mt(m.px(4.0))
                    .mb(m.px(2.0)),
            )
            .child(
                text(&s.artist)
                    .font(body(m.px(20.0), 400.0))
                    .color(tokens::text_3())
                    .nowrap(),
            ),
    );
    let mut list = col().w_full().gap(m.px(10.0));
    for (i, v) in s.versions.iter().enumerate() {
        let title = match v.creator.as_ref().filter(|c| !c.is_empty()) {
            Some(c) => format!("Charted by {c}"),
            None => format!("Version {}", i + 1),
        };
        let mut t = row().center_y().child(
            text(title)
                .font(body(m.px(21.0), 600.0))
                .color(tokens::ivory())
                .nowrap(),
        );
        if i == 0 {
            t = t.child(
                row()
                    .ml(m.px(12.0))
                    .h(m.px(26.0))
                    .px(m.px(10.0))
                    .radius(R_PILL)
                    .fill(card_color(Some(&s.color)))
                    .center()
                    .child(
                        text("BEST")
                            .font(ls(body(m.px(13.0), 700.0), 0.04))
                            .color(tokens::ink())
                            .nowrap(),
                    ),
            );
        }
        let mut sub: Vec<String> = Vec::new();
        sub.extend(v.edition.clone().filter(|e| !e.is_empty()));
        sub.extend(v.golden_notes.map(|g| {
            if g {
                "Golden notes".to_string()
            } else {
                "No golden notes".to_string()
            }
        }));
        sub.extend(v.views.map(|n| format!("{} views", group_thousands(n))));
        let mut r = row()
            .key(format!("version_{i}"))
            .w_full()
            .min_h(m.px(80.0))
            .pt(m.px(12.0))
            .pb(m.px(12.0))
            .pl(m.px(24.0))
            .pr(m.px(20.0))
            .gap(m.px(18.0))
            .radius(m.px(R_L))
            .fill(tokens::raised_2())
            .center_y()
            .cursor(Cursor::Pointer)
            .on_press(move |a: &mut EncoreApp| pick_version(a, i))
            .on_mouse_enter(move |a: &mut EncoreApp| {
                if let Some((_, k)) = &mut a.library.search.versions {
                    *k = i;
                }
            })
            .child(
                col().grow(1.0).min_w(0.0).gap(m.px(4.0)).child(t).child(
                    text(sub.join(" · "))
                        .font(body(m.px(15.0), 500.0))
                        .color(tokens::text_3())
                        .nowrap(),
                ),
            );
        if let Some(x) = v.rating {
            r = r.child(stars(m, x, 20.0, tokens::ivory(), tokens::raised_2()));
        }
        list = list.child(focus_ring(m, input, r, i == at));
    }
    let panel = col()
        .w(m.px(960.0))
        .padding(m.px(36.0))
        .gap(m.px(24.0))
        .radius(m.px(R_CARD))
        .fill(tokens::raised())
        .shadow(m.px(30.0), m.px(80.0), hexa("#000000", 0.6))
        .child(head)
        .child(list)
        .child(
            row()
                .w_full()
                .h(m.px(30.0))
                .justify_between()
                .center_y()
                .child(hint_el(m, input, &["confirm"], "Get this version", true))
                .child(
                    hint_el(m, input, &["back"], "Close", false)
                        .key("versions_close")
                        .cursor(Cursor::Pointer)
                        .on_press(close_versions),
                ),
        );
    overlay(m, assets, false, panel, close_versions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_cover_address_becomes_its_file() {
        let url = crate::backend::commands::plugins::path_to_asset_url("/tmp/Ünï cover/a b.jpg");
        assert_eq!(cover_file(&url), "/tmp/Ünï cover/a b.jpg");
        assert_eq!(cover_file("/plain/50%.png"), "/plain/50%.png");
        assert_eq!(cover_file("https://x.y/c.jpg"), "https://x.y/c.jpg");
    }
}
