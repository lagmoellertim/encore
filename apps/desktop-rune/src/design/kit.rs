//! Encore UI kit components — pixel-true to `design-system/encore/kit.css` and `encore.css`.
//! Flat tonal elevation (`#14110f` → `#1b1714` → `#211d1a` → `#2e2925`), zero harsh wireframe
//! borders, smooth spring toggles (`motion::SNAPPY`), floating ivory focus rings (hidden in mouse
//! mode), real `Cursor::Pointer`, hover fills, and press scale feedback.

use crate::app::EncoreApp;
use crate::design::assets::{icon_path, icon_shape, AssetBank};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{self, body, display, hex, hexa, overline, R_CARD, R_L, R_PILL, R_XL};
use crate::input::InputState;
use crate::shell::{TabRoute, ToastItem, ToastKind};
use rune::tok::motion;
use rune::{canvas, col, el, row, text, Color, Cursor, El, Pixels, SurfaceFit};

pub fn icon(name: &str, size: f32, color: Color) -> El {
    // Rune keeps stroke widths in points under a view box; SVG scales them with the icon.
    icon_stroke(name, size, color, 2.2)
}

/// `Icon` with its own `strokeWidth`.
pub fn icon_stroke(name: &str, size: f32, color: Color, width: f32) -> El {
    canvas(icon_shape(name, color, width * size / 24.0)).size(size, size)
}

/// The filled star (`Icon name="star" filled`): only its fill.
pub fn star(size: f32, color: Color) -> El {
    let (d, _) = icon_path("star");
    canvas(rune::Shape::new().view_box(24.0, 24.0).fill_svg(d, color)).size(size, size)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    M,
    L,
    Xl,
}

/// `.enck-button`: a pill with an optional icon and its label; the caller adds the press and [`focus_ring`].
pub fn button(
    m: StageMetrics,
    label: &str,
    kind: ButtonKind,
    size: ButtonSize,
    icon_name: Option<&str>,
) -> El {
    let (h, pad, font) = match size {
        ButtonSize::M => (52.0, 22.0, 18.0),
        ButtonSize::L => (64.0, 30.0, 20.0),
        ButtonSize::Xl => (76.0, 38.0, 22.0),
    };
    let (bg, fg) = match kind {
        ButtonKind::Primary => (tokens::ivory(), tokens::ink()),
        ButtonKind::Secondary => (tokens::raised_2(), tokens::ivory()),
        ButtonKind::Ghost => (tokens::TRANSPARENT, tokens::text_2()),
        ButtonKind::Danger => (hex("#ff6b4a"), tokens::ink()),
    };
    let mut b = row()
        .h(m.px(h))
        .px(m.px(pad))
        .gap(m.px(12.0))
        .radius(R_PILL)
        .fill(bg)
        .center()
        .cursor(Cursor::Pointer);
    if let Some(i) = icon_name {
        b = b.child(icon(
            i,
            m.px(if size == ButtonSize::M { 20.0 } else { 24.0 }),
            fg,
        ));
    }
    b.child(text(label).font(body(m.px(font), 700.0)).color(fg).nowrap())
}

/// The ivory focus ring: 3 px, 3 px off the element; hidden while the mouse is in use.
pub fn focus_ring(m: StageMetrics, input: &InputState, e: El, on: bool) -> El {
    if on && input.show_focus_ring() {
        e.outline(m.px(3.0), m.px(3.0), tokens::ivory())
    } else {
        e
    }
}

/// `.enck-top`: the round back button, the title, and `status` on the right.
pub fn screen_top(
    m: StageMetrics,
    title: &str,
    on_back: impl Fn(&mut EncoreApp) + 'static,
    status: Option<El>,
) -> El {
    let back = el()
        .size(m.px(52.0), m.px(52.0))
        .radius(R_PILL)
        .fill(tokens::raised_2())
        .center()
        .cursor(Cursor::Pointer)
        .on_press(on_back)
        .child(canvas(icon_shape("back", tokens::ivory(), m.px(2.4))).size(m.px(24.0), m.px(24.0)));
    let mut r = row()
        .w_full()
        .h(m.px(64.0))
        .gap(m.px(20.0))
        .center_y()
        .child(back)
        .child(
            text(title)
                .font(tokens::lh(
                    tokens::display_tracked(m.px(48.0), 800.0, -0.035),
                    1.0,
                ))
                .color(tokens::ivory())
                .nowrap(),
        )
        .child(el().grow(1.0));
    if let Some(s) = status {
        r = r.child(s);
    }
    r
}

/// The mic in a singer's circle without an emoji (`MicTag` dot): half the circle, stroke 2.4.
pub fn mic_glyph(m: StageMetrics, circle: f32, color: Color) -> El {
    let size = (circle * 0.5).round();
    canvas(icon_shape("mic", color, m.px(2.4 * size / 24.0))).size(m.px(size), m.px(size))
}

pub fn emoji(px: &Pixels, size: f32) -> El {
    el().pixels_fit(px, SurfaceFit::Fit).size(size, size)
}

pub fn section_overline(m: StageMetrics, label: &str) -> El {
    text(label)
        .font(overline(m.px(13.0)))
        .color(tokens::text_3())
}

/// How a glyph is drawn (`components.tsx` GlyphKind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphKind {
    Ring,
    Filled,
    SmallBox,
}

/// Encore's own legends for pad buttons that have no letter, on a 24 px grid (`components.tsx` SYMBOLS).
fn glyph_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "Cross" => "M7 7l10 10M17 7 7 17",
        "Circle" => "M12 6a6 6 0 1 0 0 12a6 6 0 1 0 0-12z",
        "Square" => "M7.5 6.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1z",
        "Triangle" => "M12 5.5 18.5 17h-13Z",
        "Menu" | "Options" => "M6 8h12M6 12h12M6 16h12",
        "View" => "M6.5 4.5h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2z M11.5 9.5h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2z",
        "Create" => "M12 15V5M8.5 8.5 12 5l3.5 3.5M6 12.5V18h12v-5.5",
        "Plus" => "M12 6v12M6 12h12",
        "Minus" => "M6 12h12",
        _ => return None,
    })
}

/// `.enc-glyph`: the button for one or more actions as the device used last names it. `color` is the inherited text
/// colour (the glyph's letters use it; a ring's border is `--enc-text-3`).
pub fn glyph_el(
    m: StageMetrics,
    input: &InputState,
    actions: &[&str],
    kind: GlyphKind,
    on_song: bool,
    color: Color,
) -> El {
    let labels: Vec<&'static str> = actions
        .iter()
        .filter_map(|a| crate::input::GlyphAction::parse(a))
        .map(|a| input.glyph_name(a))
        .collect();
    let is_key = input.glyph_is_key();
    let single = if labels.len() == 1 {
        Some(labels[0])
    } else {
        None
    };
    let face = !is_key && single.is_some_and(|l| crate::input::router::FACE_GLYPHS.contains(&l));
    let symbol = if is_key {
        None
    } else {
        single.and_then(glyph_symbol)
    };
    let filled = kind == GlyphKind::Filled;
    let small_box = !face && kind == GlyphKind::SmallBox;
    let is_box = !face && !small_box;

    let (h, font_px) = if small_box {
        (34.0, 14.0)
    } else {
        (30.0, if is_box { 12.0 } else { 13.0 })
    };
    let fg = if filled {
        tokens::ink()
    } else if small_box {
        tokens::text_3()
    } else {
        color
    };
    let border_col = if on_song {
        tokens::ink()
    } else if small_box {
        tokens::line()
    } else {
        tokens::text_3()
    };
    let mut cap = el().h(m.px(h)).center();
    cap = if face {
        cap.w(m.px(30.0)).radius(R_PILL)
    } else {
        cap.min_w(m.px(30.0))
            .px(m.px(if small_box { 11.0 } else { 10.0 }))
            .radius(m.px(if small_box { 9.0 } else { 8.0 }))
    };
    cap = if filled {
        cap.fill(tokens::ivory())
    } else {
        cap.border(m.px(2.0), border_col)
    };
    let inner = if let Some(d) = symbol {
        let sz = m.px(if is_box { 15.0 } else { 16.0 });
        canvas(rune::Shape::new().view_box(24.0, 24.0).stroke_svg(
            d,
            2.4 * sz / 24.0,
            rune::LineCap::Round,
            fg,
        ))
        .size(sz, sz)
    } else {
        text(labels.join(" "))
            .font(tokens::lh(body(m.px(font_px), 700.0), 1.0))
            .color(fg)
            .nowrap()
    };
    cap.child(inner)
}

/// One `.enc-hint`: the glyph (a ring or box; filled and ivory when `main`) and its label.
pub fn hint_el(
    m: StageMetrics,
    input: &InputState,
    actions: &[&str],
    label: &str,
    main: bool,
) -> El {
    let color = if main {
        tokens::ivory()
    } else {
        tokens::text_3()
    };
    let mut r = row().gap(m.px(10.0)).center_y();
    if !actions.is_empty() {
        r = r.child(glyph_el(
            m,
            input,
            actions,
            if main {
                GlyphKind::Filled
            } else {
                GlyphKind::Ring
            },
            false,
            color,
        ));
    }
    r.child(
        text(label)
            .font(body(m.px(16.0), if main { 600.0 } else { 400.0 }))
            .color(color)
            .nowrap(),
    )
}

/// Compatibility: a hint for one action (`action` may join several with `+`, e.g. `prev+next`).
pub fn glyph(m: StageMetrics, input: &InputState, action: &str, label: &str) -> El {
    let acts: Vec<&str> = action.split('+').filter(|a| !a.is_empty()).collect();
    hint_el(m, input, &acts, label, false)
}

/// A group of hints laid out like `.enc-hints > div` (gap 28).
pub fn hint_group(m: StageMetrics, input: &InputState, hints: &[(&str, &str)]) -> El {
    let mut g = row().gap(m.px(28.0)).center_y();
    for (act, lbl) in hints {
        g = g.child(glyph(m, input, act, lbl));
    }
    g
}

/// `.enc-hints.enck-hintbar`: 30 px tall, the hints left and the end (`hintEnd`) right. Placed by [`screen_frame`].
pub fn hint_bar_el(
    m: StageMetrics,
    input: &InputState,
    hints: &[(&str, &str)],
    end: Option<El>,
) -> El {
    let mut bar = row()
        .w_full()
        .h(m.px(30.0))
        .justify_between()
        .center_y()
        .child(hint_group(m, input, hints));
    if let Some(e) = end {
        bar = bar.child(row().gap(m.px(28.0)).center_y().child(e));
    }
    bar
}

/// `.enc-hint` text on the end of a hint bar (e.g. the version on the main menu).
pub fn hint_text(m: StageMetrics, label: &str) -> El {
    text(label)
        .font(body(m.px(16.0), 400.0))
        .color(tokens::text_3())
        .nowrap()
}

/// Compatibility wrapper for screens not yet moved to [`screen_frame`]: the bar with the screen's side and bottom
/// padding (`.enck-screen` 96 px sides, 44 px bottom, 32 px gap above).
pub fn hint_bar(
    m: StageMetrics,
    input: &InputState,
    hints: &[(&str, &str)],
    right_label: Option<&str>,
) -> El {
    el().w_full()
        .px(m.px(96.0))
        .pt(m.px(32.0))
        .pb(m.px(44.0))
        .child(hint_bar_el(
            m,
            input,
            hints,
            right_label.map(|l| hint_text(m, l)),
        ))
}

/// `.enck-screen`: padding `48px 96px 44px`, a column with gap 32: the top line (`.enck-top`, 64 px; omitted when
/// `top` is `None`, as `variant='none'`), the body (`.enck-body`, flex 1) and the hint bar.
pub fn screen_frame(m: StageMetrics, top: Option<El>, body_el: El, hints: Option<El>) -> El {
    let mut c = col()
        .w_full()
        .h_full()
        .pt(m.px(48.0))
        .px(m.px(96.0))
        .pb(m.px(44.0))
        .gap(m.px(32.0));
    if let Some(t) = top {
        c = c.child(
            row()
                .w_full()
                .h(m.px(64.0))
                .center_y()
                .gap(m.px(20.0))
                .child(t),
        );
    }
    c = c.child(el().w_full().grow(1.0).min_h(0.0).child(body_el));
    if let Some(h) = hints {
        c = c.child(h);
    }
    c
}

/// Interactive top bar matching `.enck-top` (`48px 96px 24px`) with clickable tabs.
pub fn top_bar(
    m: StageMetrics,
    title: &str,
    count_label: Option<&str>,
    tabs: &[(&str, bool, Option<TabRoute>)],
    right: Option<El>,
) -> El {
    let mut title_row = row().gap(m.px(16.0)).items_baseline().child(
        text(title)
            .font(display(m.px(48.0), 800.0))
            .color(tokens::ivory()),
    );
    if let Some(cnt) = count_label {
        title_row = title_row.child(
            text(cnt)
                .font(body(m.px(20.0), 600.0))
                .color(tokens::text_3()),
        );
    }

    let mut left = row().gap(m.px(32.0)).center_y().child(title_row);
    if !tabs.is_empty() {
        let mut track = row()
            .gap(m.px(4.0))
            .padding(m.px(6.0))
            .radius(R_PILL)
            .fill(tokens::raised());
        for (lbl, active, route) in tabs {
            let bg = if *active {
                tokens::ivory()
            } else {
                tokens::TRANSPARENT
            };
            let fg = if *active {
                tokens::ink()
            } else {
                tokens::text_3()
            };
            let mut tab_el = el()
                .key(format!("tab_{lbl}"))
                .h(m.px(46.0))
                .px(m.px(22.0))
                .radius(R_PILL)
                .fill(bg)
                .hover_fill(if *active {
                    tokens::ivory()
                } else {
                    tokens::raised_2()
                })
                .cursor(Cursor::Pointer)
                .press_scale(0.96)
                .motion(motion::SNAPPY)
                .center()
                .child(text(*lbl).font(body(m.px(17.0), 600.0)).color(fg));
            if let Some(target_tab) = *route {
                tab_el = tab_el.on_press(move |s: &mut EncoreApp| {
                    s.switch_tab(target_tab);
                });
            }
            track = track.child(tab_el);
        }
        left = left.child(track);
    }

    let mut bar = row()
        .w_full()
        .px(m.px(96.0))
        .pt(m.px(42.0))
        .pb(m.px(22.0))
        .justify_between()
        .center_y()
        .child(left);
    if let Some(r) = right {
        bar = bar.child(r);
    }
    bar
}

/// Interactive pill button with hover tint, spring press scale, cursor pointer, and floating
/// ivory focus ring (only visible in keyboard/pad mode).
pub fn pill_button(
    m: StageMetrics,
    key: impl Into<String>,
    label: &str,
    icon_name: Option<&str>,
    primary: bool,
    focused: bool,
    show_ring: bool,
    height_px: f32,
    font_px: f32,
) -> El {
    let bg = if primary {
        tokens::ivory()
    } else {
        tokens::raised_2()
    };
    let hover_bg = if primary {
        hex("#ffffff")
    } else {
        hex("#3c3631")
    };
    let fg = if primary {
        tokens::ink()
    } else {
        tokens::ivory()
    };
    let ring = if focused && show_ring {
        tokens::ivory()
    } else {
        tokens::TRANSPARENT
    };

    let mut inner = row().gap(m.px(12.0)).center_y();
    if let Some(ic) = icon_name {
        inner = inner.child(icon(ic, m.px(font_px * 0.92), fg));
    }
    inner = inner.child(text(label).font(display(m.px(font_px), 800.0)).color(fg));

    let pill = el()
        .h(m.px(height_px))
        .px(m.px(if primary { 38.0 } else { 28.0 }))
        .radius(R_PILL)
        .fill(bg)
        .hover_fill(hover_bg)
        .press_scale(0.96)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .center()
        .child(inner);

    el().key(key.into())
        .padding(m.px(5.0))
        .radius(R_PILL)
        .border(m.px(3.5), ring)
        .center()
        .focusable(true)
        .child(pill)
}

/// Interactive spring-animated toggle switch matching Encore's warm vermilion accent.
pub fn toggle_switch(
    m: StageMetrics,
    key: impl Into<String>,
    on: bool,
    focused: bool,
    show_ring: bool,
) -> El {
    let w = m.px(62.0);
    let h = m.px(34.0);
    let knob = m.px(26.0);
    let inset = m.px(4.0);
    let x = if on { w - knob - inset } else { inset };
    let track_bg = if on {
        tokens::accent()
    } else {
        tokens::raised_2()
    };
    let hover_bg = if on {
        tokens::accent_bright()
    } else {
        hex("#3b3530")
    };
    let ring = if focused && show_ring {
        tokens::ivory()
    } else {
        tokens::TRANSPARENT
    };

    let sw = el()
        .key(format!("{}_track", key.into()))
        .size(w, h)
        .radius(R_PILL)
        .fill(track_bg)
        .hover_fill(hover_bg)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .child(
            el().key("knob")
                .size(knob, knob)
                .radius(R_PILL)
                .fill(tokens::ivory())
                .shadow(0.0, m.px(2.0), hexa("#000000", 0.32))
                .absolute(x, inset),
        );

    el().padding(m.px(4.0))
        .radius(R_PILL)
        .border(m.px(3.0), ring)
        .child(sw)
}

/// Exact Encore stepper (`− value +`) matching `.enck-stepper` in `kit.css`.
pub fn stepper_control(
    m: StageMetrics,
    value_text: &str,
    on_dec: impl Fn(&mut EncoreApp) + 'static,
    on_inc: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let btn_sz = m.px(40.0);
    let dec = el()
        .size(btn_sz, btn_sz)
        .radius(R_PILL)
        .border(m.px(2.0), tokens::line())
        .hover_fill(tokens::raised_2())
        .hover_border(tokens::ivory())
        .cursor(Cursor::Pointer)
        .press_scale(0.92)
        .motion(motion::SNAPPY)
        .center()
        .on_press(on_dec)
        .child(icon("minus", m.px(18.0), tokens::text_2()));

    let inc = el()
        .size(btn_sz, btn_sz)
        .radius(R_PILL)
        .border(m.px(2.0), tokens::line())
        .hover_fill(tokens::raised_2())
        .hover_border(tokens::ivory())
        .cursor(Cursor::Pointer)
        .press_scale(0.92)
        .motion(motion::SNAPPY)
        .center()
        .on_press(on_inc)
        .child(icon("plus", m.px(18.0), tokens::text_2()));

    row()
        .gap(m.px(10.0))
        .center_y()
        .child(dec)
        .child(
            el().min_w(m.px(88.0)).center().child(
                text(value_text)
                    .font(display(m.px(22.0), 800.0))
                    .color(tokens::ivory()),
            ),
        )
        .child(inc)
}

/// Slider bar with smooth fill + thumb.
pub fn slider_bar(m: StageMetrics, value_01: f32, width_px: f32, color: Color) -> El {
    let v = value_01.clamp(0.0, 1.0);
    let w = m.px(width_px);
    let h = m.px(10.0);
    let fill_w = (w * v).max(m.px(8.0));
    let thumb = m.px(20.0);
    let thumb_x = (w * v - thumb * 0.5).clamp(0.0, w - thumb);
    el().size(w, thumb)
        .center_y()
        .child(
            el().size(w, h)
                .radius(R_PILL)
                .fill(tokens::raised_2())
                .child(el().size(fill_w, h).radius(R_PILL).fill(color)),
        )
        .child(
            el().size(thumb, thumb)
                .radius(R_PILL)
                .fill(tokens::ivory())
                .shadow(0.0, m.px(2.0), hexa("#000000", 0.35))
                .absolute(thumb_x, 0.0),
        )
}

/// Flat tonal Encore surface panel (`.enck-panel`: `#211d1a`, no wireframe stroke).
pub fn surface_panel(m: StageMetrics, pad_px: f32, radius_px: f32, sunken: bool) -> El {
    col()
        .padding(m.px(pad_px))
        .radius(m.px(radius_px))
        .fill(if sunken {
            tokens::panel()
        } else {
            tokens::raised()
        })
}

/// Encore setting row (`.enck-row`: `min-height: 80px`, `16px` radius, `#211d1a`, `48px` round icon).
pub fn encore_row(
    m: StageMetrics,
    icon_name: Option<&str>,
    title: &str,
    subtitle: &str,
    control: El,
) -> El {
    let mut left = row().gap(m.px(18.0)).center_y().grow(1.0);
    if let Some(ic) = icon_name {
        left = left.child(
            el().size(m.px(48.0), m.px(48.0))
                .radius(R_PILL)
                .fill(tokens::raised_2())
                .center()
                .child(icon(ic, m.px(22.0), tokens::text_2())),
        );
    }
    left = left.child(
        col()
            .grow(1.0)
            .gap(m.px(3.0))
            .child(
                text(title)
                    .font(body(m.px(21.0), 600.0))
                    .color(tokens::ivory()),
            )
            .child(
                text(subtitle)
                    .w_full()
                    .wrap()
                    .font(body(m.px(15.0), 500.0))
                    .color(tokens::text_3()),
            ),
    );
    row()
        .w_full()
        .min_h(m.px(78.0))
        .px(m.px(24.0))
        .py(m.px(12.0))
        .gap(m.px(18.0))
        .radius(m.px(R_L))
        .fill(tokens::raised())
        .center_y()
        .child(left)
        .child(control)
}

pub fn badge(m: StageMetrics, label: &str, bg: Color, fg: Color) -> El {
    el().px(m.px(12.0))
        .py(m.px(4.0))
        .radius(R_PILL)
        .fill(bg)
        .child(text(label).font(body(m.px(13.0), 700.0)).color(fg))
}

pub fn song_cover_tile(
    m: StageMetrics,
    cover: Option<&Pixels>,
    size_px: f32,
    title: &str,
    accent_color: Color,
) -> El {
    let sz = m.px(size_px);
    if let Some(px) = cover {
        el().size(sz, sz)
            .radius(m.px(R_L))
            .clip_x()
            .pixels_fit(px, SurfaceFit::Fill)
    } else {
        let initial = title
            .chars()
            .next()
            .unwrap_or('♪')
            .to_uppercase()
            .to_string();
        el().size(sz, sz)
            .radius(m.px(R_L))
            .fill(accent_color)
            .center()
            .child(
                text(initial)
                    .font(display(m.px(size_px * 0.42), 800.0))
                    .color(tokens::ink()),
            )
    }
}

/// The shell's toasts: at most three, newest at the bottom, lower right inside the safe area (lower left on Get Ready
/// and the Library). A click dismisses one.
pub fn toast_stack(m: StageMetrics, toasts: &[ToastItem], left: bool) -> El {
    let mut stack = col().gap(m.px(10.0));
    stack = if left {
        stack.items_start()
    } else {
        stack.items_end()
    };
    for t in toasts {
        let ic = match t.kind {
            ToastKind::Success => Some(("star", hex("#2fbf8f"))),
            ToastKind::Warning => Some(("warning", hex("#ffc23d"))),
            ToastKind::Error => Some(("warning", hex("#ff6b4a"))),
            ToastKind::Info => None,
        };
        let id = t.id.clone();
        let mut r = row()
            .key(format!("toast_{}", t.id))
            .min_h(m.px(56.0))
            .gap(m.px(12.0))
            .pl(m.px(18.0))
            .pr(m.px(24.0))
            .py(m.px(12.0))
            .radius(R_PILL)
            .fill(tokens::raised_2())
            .shadow(m.px(12.0), m.px(30.0), hexa("#000000", 0.45))
            .center_y()
            .cursor(Cursor::Pointer)
            .on_press(move |a: &mut EncoreApp| a.press_toast(id.clone()));
        if let Some((name, c)) = ic {
            r = r.child(icon(name, m.px(22.0), c));
        }
        r = r.child(
            text(&t.message)
                .font(body(m.px(18.0), 600.0))
                .color(tokens::ivory())
                .nowrap(),
        );
        stack = stack.child(crate::design::motion::enter(
            m,
            r,
            (0.0, 16.0),
            0.35,
            crate::design::motion::EASE_OUT,
        ));
    }
    let (l, r) = if left {
        (Some(m.px(96.0)), None)
    } else {
        (None, Some(m.px(96.0)))
    };
    stack.pin(l, None, r, Some(m.px(96.0)))
}

pub fn modal_card(m: StageMetrics, title: &str, body_el: El, width_px: f32) -> El {
    el().key("modal_backdrop")
        .w_full()
        .h_full()
        .fill(hexa("#14110f", 0.78))
        .center()
        .absolute(0.0, 0.0)
        .on_press(|s: &mut EncoreApp| {
            s.close_top_overlay();
        })
        .child(
            col()
                .w(m.px(width_px))
                .padding(m.px(40.0))
                .gap(m.px(24.0))
                .radius(m.px(R_CARD))
                .fill(tokens::raised())
                .shadow(0.0, m.px(24.0), hexa("#000000", 0.55))
                .child(
                    text(title)
                        .font(display(m.px(38.0), 800.0))
                        .color(tokens::ivory()),
                )
                .child(body_el),
        )
}

/// Full-stage Encore shell wrapper: `#14110f` ground + soft `grain.png` texture overlay (`--enc-grain-strength: 0.42`).
pub fn stage_shell(assets: &AssetBank, show_grain: bool, content: El) -> El {
    let mut root = el().key("stage_root").w_full().h_full();
    if show_grain {
        // The grain is drawn once and kept: tiled anew it takes most of a frame's GPU time
        let ground = el()
            .key("stage_ground")
            .w_full()
            .h_full()
            .absolute(0.0, 0.0)
            .fill(tokens::stage())
            .child(
                el().w_full()
                    .h_full()
                    .absolute(0.0, 0.0)
                    .pixels_tile(&assets.grain, [256.0, 256.0])
                    .opacity(0.42),
            );
        root = root.child(ground.cache());
    } else {
        root = root.fill(tokens::stage());
    }
    root.child(content)
}

/// Exact `.enc-steps` progress bar from `get-ready.css` (`Pick a song — Get ready — Sing`).
pub fn progress_steps(m: StageMetrics, active_step: usize) -> El {
    let labels = ["Pick a song", "Get ready", "Sing"];
    let mut r = row().gap(m.px(14.0)).center_y();
    for (i, lbl) in labels.iter().enumerate() {
        if i > 0 {
            r = r.child(el().size(m.px(28.0), m.px(2.0)).fill(tokens::rule()));
        }
        if i == active_step {
            r = r.child(
                el().px(m.px(18.0))
                    .py(m.px(8.0))
                    .radius(R_PILL)
                    .fill(tokens::raised_2())
                    .child(
                        text(*lbl)
                            .font(body(m.px(18.0), 600.0))
                            .color(tokens::ivory()),
                    ),
            );
        } else {
            r = r.child(
                text(*lbl)
                    .font(body(m.px(18.0), 600.0))
                    .color(tokens::text_4()),
            );
        }
    }
    el().w_full().h(m.px(64.0)).center().child(r)
}

/// Exact `.enck-micnum` circle dot (mic colour background, emoji or mic number inside).
pub fn mic_dot(
    m: StageMetrics,
    size_px: f32,
    color: Color,
    number: u32,
    emoji_px: Option<&Pixels>,
) -> El {
    let sz = m.px(size_px);
    let inner = if let Some(px) = emoji_px {
        el().pixels_fit(px, SurfaceFit::Fit)
            .size(m.px(size_px * 0.62), m.px(size_px * 0.62))
    } else {
        text(format!("{number}"))
            .font(display(m.px(size_px * 0.46), 800.0))
            .color(tokens::ink())
    };
    el().size(sz, sz)
        .radius(R_PILL)
        .fill(color)
        .center()
        .child(inner)
}

/// Exact square cover image or `.encl-cover-none` subtle veil (never cartoonish letter tiles).
pub fn cover_art(
    m: StageMetrics,
    cover: Option<&Pixels>,
    size_px: f32,
    radius_px: f32,
    on_song: bool,
) -> El {
    let sz = m.px(size_px);
    let bg = if on_song {
        tokens::on_song_veil()
    } else {
        tokens::raised()
    };
    if let Some(px) = cover {
        el().size(sz, sz)
            .radius(m.px(radius_px))
            .clip_rounded(m.px(radius_px))
            .fill(bg)
            .pixels_fit(px, SurfaceFit::Fill)
    } else {
        el().size(sz, sz)
            .radius(m.px(radius_px))
            .fill(bg)
            .center()
            .child(icon(
                "mic",
                m.px(size_px * 0.24),
                if on_song {
                    hexa(tokens::INK_HEX, 0.28)
                } else {
                    tokens::text_off()
                },
            ))
    }
}

/// Hover that takes the focus, as `onMouseEnter` does behind `InputRouter.tsx`: only a moving mouse counts, so an item
/// that slides under a still pointer (a list scrolled by the keyboard) doesn't. The root sets the mouse mode first
/// (`InputState::pointer_at`), so the item under the pointer gets its hover as soon as the mouse is back.
pub trait MouseEnter {
    fn on_mouse_enter(self, f: impl Fn(&mut crate::app::EncoreApp) + 'static) -> El;
}

impl MouseEnter for El {
    fn on_mouse_enter(self, f: impl Fn(&mut crate::app::EncoreApp) + 'static) -> El {
        self.on_pointer_move_local(move |a: &mut crate::app::EncoreApp, _p, tx| {
            if a.input.show_focus_ring() {
                tx.live_only();
            } else {
                f(a);
            }
        })
    }
}
