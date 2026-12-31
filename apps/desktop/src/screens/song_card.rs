//! The song card, the same on every screen: its size and place, the head (cover, genre · year · length · duet, title, artist),
//! the facts under it and the buttons along its foot. A screen adds only what it is for. Px at 1920×1080.

use crate::design::assets::AssetBank;
use crate::design::motion;
use crate::design::stage::{stage_h, StageMetrics};
use crate::design::tokens::{self, body, display_tracked, lh, ls, tnum, R_CARD, R_L, R_M, R_PILL};
use crate::screens::store_card::cover_or_letter;
use rune::{col, el, row, text, Color, Cursor, El};

pub const W: f32 = 440.0;
pub const PAD: f32 = 24.0;
/// The room inside, and the side of the cover.
pub const INNER: f32 = W - 2.0 * PAD;
/// Between the blocks of the card.
pub const GAP: f32 = 16.0;
/// The buttons along the foot.
pub const BUTTON_H: f32 = 64.0;

/// What is over and under the card on its screens: the top line and the hints, with the gaps to them.
pub const SCREEN_TOP: f32 = 48.0;
pub const TOP_LINE_H: f32 = 64.0;
pub const SCREEN_GAP: f32 = 36.0;
const HINTS_H: f32 = 30.0;
pub const SCREEN_BOTTOM: f32 = 44.0;
/// The card's top edge.
pub const Y: f32 = SCREEN_TOP + TOP_LINE_H + SCREEN_GAP;

pub fn height() -> f32 {
    stage_h() - Y - SCREEN_GAP - HINTS_H - SCREEN_BOTTOM
}

/// The song, as the head shows it.
pub struct Head<'a> {
    /// The screen it is on: two cards can be there at once while one screen makes way for another.
    pub on: &'static str,
    pub cover: Option<&'a str>,
    pub title: &'a str,
    pub artist: &'a str,
    pub meta: Vec<String>,
}

/// Genre · year · length, and that it is a duet, without what isn't known. Of several genres, the first.
pub fn meta(genre: &str, year: &str, length: &str, duet: bool) -> Vec<String> {
    let genre = genre.split([',', ';', '/', '|']).next().unwrap_or("");
    [genre, year, length, if duet { "Duet" } else { "" }]
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty() && *p != "0")
        .map(str::to_string)
        .collect()
}

/// The card in the song's colour. `foot` stays at its bottom edge.
pub fn card(
    m: StageMetrics,
    assets: &AssetBank,
    bg: Color,
    head: Head,
    pill: Option<El>,
    middle: Vec<El>,
    foot: Option<El>,
) -> El {
    let cover = cover_or_letter(m, assets, head.cover, head.title, INNER, R_L, true);
    let mut c = col()
        .key(format!("song_card:{}", head.on))
        .w(m.px(W))
        .h_full()
        .padding(m.px(PAD))
        .gap(m.px(GAP))
        .radius(m.px(R_CARD))
        .fill(bg)
        .child(
            el().key(format!("song_card_cover:{}", head.on))
                .size(m.px(INNER), m.px(INNER))
                .child(cover)
                .children(pill),
        )
        .child(words(m, &head))
        .children(middle);
    if let Some(f) = foot {
        c = c.child(col().w_full().grow(1.0).justify_end().child(f));
    }
    c
}

/// Every line keeps its height, also without words, so what comes under it is in one place on every card.
fn words(m: StageMetrics, head: &Head) -> El {
    let ink = tokens::ink();
    let line = |h: f32, e: El| row().w_full().h(m.px(h)).center_y().child(e);
    let runs = |what: &str, words: &str, t: El| {
        motion::marquee(
            m,
            format!("{}_{what}:{words}", head.on),
            t.color(ink).nowrap(),
        )
    };
    let title = text(head.title).font(lh(display_tracked(m.px(48.0), 800.0, -0.035), 1.04));
    let artist = text(head.artist).font(display_tracked(m.px(24.0), 500.0, 0.0));
    col()
        .key(format!("song_card_words:{}", head.on))
        .w_full()
        .min_w(0.0)
        .gap(m.px(4.0))
        .child(line(18.0, meta_line(m, &head.meta)))
        .child(line(50.0, runs("title", head.title, title)))
        .child(line(30.0, runs("artist", head.artist, artist)))
}

/// Genre · year · length · duet.
pub fn meta_line(m: StageMetrics, parts: &[String]) -> El {
    let word = |t: String| {
        text(t)
            .font(ls(body(m.px(14.0), 700.0), 0.06))
            .color(tokens::ink())
            .nowrap()
    };
    let mut line = row().w_full().gap(m.px(10.0));
    for (i, p) in parts.iter().enumerate() {
        let p = word(p.to_uppercase());
        line = if i > 0 {
            line.child(word("·".into()).shrink_by(0.0))
                .child(p.shrink_by(0.0))
        } else {
            // A long genre makes room for the rest
            line.child(p.truncate().shrink())
        };
    }
    line
}

/// The preview lane, and what other screens have in its place.
pub const LANE_H: f32 = 52.0;

/// A quiet block in the card, like the preview lane.
pub fn block(m: StageMetrics) -> El {
    col()
        .w_full()
        .radius(m.px(R_M))
        .fill(tokens::on_song_veil())
}

/// A line of facts, three to a line. `facts` are label, value and over how many thirds it goes.
pub fn facts(m: StageMetrics, facts: Vec<(&str, El, u8)>) -> El {
    let third = (INNER - 2.0 * GAP) / 3.0;
    row()
        .w_full()
        .gap(m.px(GAP))
        .children(facts.into_iter().map(|(label, value, thirds)| {
            let n = thirds as f32;
            col()
                .w(m.px(third * n + GAP * (n - 1.0)))
                .gap(m.px(6.0))
                .child(
                    text(label.to_uppercase())
                        .font(lh(ls(body(m.px(13.0), 700.0), 0.06), 1.2))
                        .color(tokens::ink())
                        .nowrap(),
                )
                .child(
                    row()
                        .w_full()
                        .h(m.px(22.0))
                        .gap(m.px(8.0))
                        .center_y()
                        .child(value),
                )
        }))
}

/// What a fact says, with a word on it in smaller letters.
pub fn value(m: StageMetrics, says: impl Into<String>, more: Option<&str>) -> El {
    let v = row().w_full().min_w(0.0).gap(m.px(8.0)).center_y().child(
        text(says.into())
            .font(tnum(body(m.px(17.0), 600.0)))
            .color(tokens::ink())
            .nowrap(),
    );
    match more {
        Some(t) => v.child(
            text(t)
                .font(body(m.px(14.0), 500.0))
                .color(tokens::ink())
                .truncate()
                .min_w(0.0),
        ),
        None => v,
    }
}

/// The big button of the card, dark on the song's colour.
pub fn main_button(m: StageMetrics) -> El {
    row()
        .grow(1.0)
        .h(m.px(BUTTON_H))
        .pl(m.px(12.0))
        .pr(m.px(28.0))
        .gap(m.px(14.0))
        .radius(R_PILL)
        .fill(tokens::ink())
        .center_y()
        .cursor(Cursor::Pointer)
}

pub fn main_label(m: StageMetrics, label: &str) -> El {
    text(label)
        .font(display_tracked(m.px(28.0), 800.0, -0.02))
        .color(tokens::ivory())
        .nowrap()
}

/// Another button on the card, only its outline.
pub fn side_button(m: StageMetrics) -> El {
    row()
        .h(m.px(BUTTON_H))
        // Padding 12 / 20, and the 2 px border inside it
        .pl(m.px(14.0))
        .pr(m.px(22.0))
        .gap(m.px(10.0))
        .radius(R_PILL)
        .border(m.px(2.0), tokens::ink())
        .center_y()
        .cursor(Cursor::Pointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_over_the_title_has_the_first_genre_and_only_what_is_known() {
        let all = meta(
            "Nu Metal, Rap Rock, Alternative Rock",
            "2000",
            "3:36",
            false,
        );
        assert_eq!(all, ["Nu Metal", "2000", "3:36"]);
        assert_eq!(meta("Pop", "", "3:36", true), ["Pop", "3:36", "Duet"]);
        assert_eq!(meta("", "0", "3:36", false), ["3:36"]);
        assert!(meta("", "", "", false).is_empty());
    }
}
