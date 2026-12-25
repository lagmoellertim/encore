//! Interactive Encore Design System Kitchen Sink — click tabs, flip spring toggles, step sliders,
//! pick mic colors, preview adaptive glyphs, trigger live toasts, open a modal, or jump straight
//! into any screen with mouse clicks or keys 1–9.

use crate::app::EncoreApp;
use crate::backend::events::PadFamily;
use crate::design::assets::AssetBank;
use crate::design::kit::{
    badge, emoji, glyph, icon, modal_card, section_overline, slider_bar, song_cover_tile,
    stage_shell, stepper_control, surface_panel, toggle_switch,
};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{self, body, display, hex, hexa, MIC_PALETTE, R_L, R_PILL, R_XL};
use crate::input::{InputDevice, InputState};
use crate::shell::{ScreenRoute, ToastKind};
use rune::tok::motion;
use rune::{col, el, row, text, Cursor, El};

const SHOWCASE_ICONS: &[&str] = &[
    "play",
    "pause",
    "mic",
    "search",
    "heart",
    "star",
    "gear",
    "sliders",
    "download",
    "clock",
    "party",
    "speaker",
    "display",
    "gamepad",
    "warning",
    "info",
    "folder",
    "drive",
    "file",
    "trash",
    "plug",
    "split",
    "gauge",
    "hourglass",
    "rotate",
    "swap",
    "sort",
    "plus",
    "minus",
    "check",
    "close",
    "back",
    "forward",
];

#[derive(Debug, Clone)]
pub struct KitchenSinkState {
    pub tab: usize, // 0=All, 1=Controls, 2=Icons & Emoji
    pub toggle_a: bool,
    pub toggle_b: bool,
    pub toggle_c: bool,
    pub music_vol: f32,
    pub guide_vol: f32,
    pub key_shift: i32,
    pub selected_mic_color: String,
    pub modal_open: bool,
    pub preview_device: usize, // 0=Keyboard, 1=Xbox, 2=PlayStation, 3=Nintendo
    pub clicks: u32,
}

impl Default for KitchenSinkState {
    fn default() -> Self {
        Self {
            tab: 0,
            toggle_a: true,
            toggle_b: false,
            toggle_c: true,
            music_vol: 0.78,
            guide_vol: 0.45,
            key_shift: 0,
            selected_mic_color: "red".into(),
            modal_open: false,
            preview_device: 0,
            clicks: 0,
        }
    }
}

fn swatch(m: StageMetrics, name: &str, hex_code: &str) -> El {
    col()
        .gap(m.px(4.0))
        .child(
            el().size(m.px(74.0), m.px(38.0))
                .radius(m.px(10.0))
                .fill(hex(hex_code))
                .border(m.px(1.0), hexa("#f4efe6", 0.12)),
        )
        .child(
            text(name)
                .font(body(m.px(12.0), 700.0))
                .color(tokens::ivory()),
        )
        .child(
            text(hex_code)
                .font(body(m.px(11.0), 500.0))
                .color(tokens::text_4()),
        )
}

fn ks_button(
    m: StageMetrics,
    key: &str,
    label: &str,
    ic: Option<&str>,
    primary: bool,
    on_click: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let bg = if primary {
        tokens::ivory()
    } else {
        tokens::raised_2()
    };
    let hbg = if primary {
        hex("#ffffff")
    } else {
        hex("#3b3530")
    };
    let fg = if primary {
        tokens::ink()
    } else {
        tokens::ivory()
    };
    let mut inner = row().gap(m.px(10.0)).center_y();
    if let Some(name) = ic {
        inner = inner.child(icon(name, m.px(18.0), fg));
    }
    inner = inner.child(text(label).font(display(m.px(20.0), 800.0)).color(fg));
    el().key(key.to_string())
        .h(m.px(48.0))
        .px(m.px(24.0))
        .radius(R_PILL)
        .fill(bg)
        .hover_fill(hbg)
        .press_scale(0.95)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY)
        .center()
        .on_press(on_click)
        .child(inner)
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    st: &KitchenSinkState,
) -> El {
    // Interactive header bar with clickable tabs
    let tab_names = ["Overview", "Controls", "Icons & Emoji"];
    let mut track = row()
        .gap(m.px(4.0))
        .padding(m.px(5.0))
        .radius(R_PILL)
        .fill(tokens::raised());
    for (i, lbl) in tab_names.iter().enumerate() {
        let active = st.tab == i;
        track = track.child(
            el().key(format!("ks_tab_{i}"))
                .h(m.px(40.0))
                .px(m.px(20.0))
                .radius(R_PILL)
                .fill(if active {
                    tokens::ivory()
                } else {
                    tokens::TRANSPARENT
                })
                .hover_fill(if active {
                    tokens::ivory()
                } else {
                    tokens::raised_2()
                })
                .cursor(Cursor::Pointer)
                .press_scale(0.96)
                .motion(motion::SNAPPY)
                .center()
                .on_press(move |s: &mut EncoreApp| s.ks.tab = i)
                .child(text(*lbl).font(body(m.px(15.0), 600.0)).color(if active {
                    tokens::ink()
                } else {
                    tokens::text_3()
                })),
        );
    }

    let header = row()
        .w_full()
        .px(m.px(96.0))
        .pt(m.px(36.0))
        .pb(m.px(18.0))
        .justify_between()
        .center_y()
        .child(
            row()
                .gap(m.px(28.0))
                .center_y()
                .child(
                    row()
                        .gap(m.px(14.0))
                        .items_baseline()
                        .child(
                            text("Design System")
                                .font(display(m.px(44.0), 800.0))
                                .color(tokens::ivory()),
                        )
                        .child(
                            text(format!("{} clicks", st.clicks))
                                .font(body(m.px(16.0), 600.0))
                                .color(tokens::text_3()),
                        ),
                )
                .child(track),
        )
        .child(
            row()
                .gap(m.px(10.0))
                .center_y()
                .child(ks_button(
                    m,
                    "ks_open_mm",
                    "Open Main Menu",
                    Some("play"),
                    true,
                    |s| {
                        s.kitchen_sink = false;
                        s.shell.route = ScreenRoute::MainMenu;
                    },
                ))
                .child(ks_button(m, "ks_open_lib", "Library", None, false, |s| {
                    s.kitchen_sink = false;
                    s.shell.route = ScreenRoute::Library { shelf: None };
                }))
                .child(ks_button(
                    m,
                    "ks_open_sing",
                    "Sing",
                    Some("mic"),
                    false,
                    |s| {
                        s.kitchen_sink = false;
                        s.shell.route = ScreenRoute::Sing {
                            song_id: "midnight-lights".into(),
                            key_shift: 0,
                            duet: false,
                        };
                    },
                )),
        );

    let accent_color = tokens::mic_color(&st.selected_mic_color);

    // Core content per tab — all 100% interactive with mouse clicks + spring feedback
    let main_body = match st.tab {
        1 => {
            // Controls Playground tab
            let switches = surface_panel(m, 26.0, 20.0, false)
                .gap(m.px(18.0))
                .grow(1.0)
                .child(section_overline(m, "SPRING TOGGLES — CLICK TO FLIP"))
                .child(
                    row()
                        .gap(m.px(24.0))
                        .center_y()
                        .child(
                            el().cursor(Cursor::Pointer)
                                .on_press(|s: &mut EncoreApp| {
                                    s.ks.toggle_a = !s.ks.toggle_a;
                                    s.ks.clicks += 1;
                                })
                                .child(toggle_switch(m, "ks_ta", st.toggle_a, false, false)),
                        )
                        .child(
                            text(if st.toggle_a { "Video on" } else { "Video off" })
                                .font(body(m.px(18.0), 600.0))
                                .color(tokens::ivory()),
                        ),
                )
                .child(
                    row()
                        .gap(m.px(24.0))
                        .center_y()
                        .child(
                            el().cursor(Cursor::Pointer)
                                .on_press(|s: &mut EncoreApp| {
                                    s.ks.toggle_b = !s.ks.toggle_b;
                                    s.ks.clicks += 1;
                                })
                                .child(toggle_switch(m, "ks_tb", st.toggle_b, false, false)),
                        )
                        .child(
                            text(if st.toggle_b {
                                "Reduce motion on"
                            } else {
                                "Reduce motion off"
                            })
                            .font(body(m.px(18.0), 600.0))
                            .color(tokens::ivory()),
                        ),
                )
                .child(
                    row()
                        .gap(m.px(24.0))
                        .center_y()
                        .child(
                            el().cursor(Cursor::Pointer)
                                .on_press(|s: &mut EncoreApp| {
                                    s.ks.toggle_c = !s.ks.toggle_c;
                                    s.ks.clicks += 1;
                                })
                                .child(toggle_switch(m, "ks_tc", st.toggle_c, false, false)),
                        )
                        .child(
                            text(if st.toggle_c {
                                "Line ratings on"
                            } else {
                                "Line ratings off"
                            })
                            .font(body(m.px(18.0), 600.0))
                            .color(tokens::ivory()),
                        ),
                );

            let steppers = surface_panel(m, 26.0, 20.0, false)
                .gap(m.px(18.0))
                .grow(1.0)
                .child(section_overline(m, "STEPPERS & SLIDERS — CLICK − / +"))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text("Key shift")
                                .font(body(m.px(18.0), 600.0))
                                .color(tokens::ivory()),
                        )
                        .child(stepper_control(
                            m,
                            &format!("{:+} st", st.key_shift),
                            |s| {
                                s.ks.key_shift = (s.ks.key_shift - 1).max(-6);
                                s.ks.clicks += 1;
                            },
                            |s| {
                                s.ks.key_shift = (s.ks.key_shift + 1).min(6);
                                s.ks.clicks += 1;
                            },
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text("Music")
                                .font(body(m.px(18.0), 600.0))
                                .color(tokens::ivory()),
                        )
                        .child(
                            row()
                                .gap(m.px(14.0))
                                .center_y()
                                .child(slider_bar(m, st.music_vol, 220.0, accent_color))
                                .child(stepper_control(
                                    m,
                                    &format!("{}%", (st.music_vol * 100.0).round() as i32),
                                    |s| {
                                        s.ks.music_vol = (s.ks.music_vol - 0.1).max(0.0);
                                        s.ks.clicks += 1;
                                    },
                                    |s| {
                                        s.ks.music_vol = (s.ks.music_vol + 0.1).min(1.0);
                                        s.ks.clicks += 1;
                                    },
                                )),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text("Guide vocal")
                                .font(body(m.px(18.0), 600.0))
                                .color(tokens::ivory()),
                        )
                        .child(
                            row()
                                .gap(m.px(14.0))
                                .center_y()
                                .child(slider_bar(m, st.guide_vol, 220.0, hex("#3e9bff")))
                                .child(stepper_control(
                                    m,
                                    &format!("{}%", (st.guide_vol * 100.0).round() as i32),
                                    |s| {
                                        s.ks.guide_vol = (s.ks.guide_vol - 0.1).max(0.0);
                                        s.ks.clicks += 1;
                                    },
                                    |s| {
                                        s.ks.guide_vol = (s.ks.guide_vol + 0.1).min(1.0);
                                        s.ks.clicks += 1;
                                    },
                                )),
                        ),
                );

            let dialogs = surface_panel(m, 26.0, 20.0, false)
                .gap(m.px(16.0))
                .child(section_overline(m, "MODALS & TOASTS"))
                .child(
                    row()
                        .gap(m.px(14.0))
                        .child(ks_button(
                            m,
                            "ks_toast_ok",
                            "Trigger success toast",
                            Some("check"),
                            false,
                            |s| {
                                s.ks.clicks += 1;
                                s.push_toast("Saved to Encore library", ToastKind::Success);
                            },
                        ))
                        .child(ks_button(
                            m,
                            "ks_toast_warn",
                            "Trigger warning toast",
                            Some("warning"),
                            false,
                            |s| {
                                s.ks.clicks += 1;
                                s.push_toast("Mic 3 disconnected", ToastKind::Warning);
                            },
                        ))
                        .child(ks_button(
                            m,
                            "ks_modal_btn",
                            "Open modal dialog",
                            Some("info"),
                            true,
                            |s| {
                                s.ks.clicks += 1;
                                s.ks.modal_open = true;
                            },
                        )),
                );

            col()
                .key("ks_body_controls")
                .w_full()
                .grow(1.0)
                .px(m.px(96.0))
                .gap(m.px(20.0))
                .child(
                    row()
                        .w_full()
                        .gap(m.px(20.0))
                        .child(switches)
                        .child(steppers),
                )
                .child(dialogs)
        }
        2 => {
            // Icons & Emoji full showcase
            let mut icon_grid = col().gap(m.px(14.0));
            for chunk in SHOWCASE_ICONS.chunks(11) {
                let mut r = row().gap(m.px(14.0));
                for name in chunk {
                    r = r.child(
                        col()
                            .w(m.px(92.0))
                            .py(m.px(12.0))
                            .radius(m.px(R_L))
                            .fill(tokens::panel())
                            .hover_fill(tokens::raised_2())
                            .cursor(Cursor::Pointer)
                            .center()
                            .gap(m.px(8.0))
                            .on_press(move |s: &mut EncoreApp| {
                                s.ks.clicks += 1;
                                s.push_toast(format!("Icon: {name}"), ToastKind::Info);
                            })
                            .child(icon(name, m.px(32.0), tokens::ivory()))
                            .child(
                                text(*name)
                                    .font(body(m.px(12.0), 600.0))
                                    .color(tokens::text_3()),
                            ),
                    );
                }
                icon_grid = icon_grid.child(r);
            }
            let mut emoji_grid = row().gap(m.px(12.0));
            for (_code, px) in assets.sample_emoji_list().iter().take(16) {
                emoji_grid = emoji_grid.child(
                    el().padding(m.px(10.0))
                        .radius(m.px(R_L))
                        .fill(tokens::panel())
                        .child(emoji(px, m.px(48.0))),
                );
            }
            col()
                .key("ks_body_icons")
                .w_full()
                .grow(1.0)
                .px(m.px(96.0))
                .gap(m.px(20.0))
                .child(
                    surface_panel(m, 24.0, 20.0, false)
                        .gap(m.px(14.0))
                        .child(section_overline(
                            m,
                            "ENCORE SVG ICONS (CLICK ANY TO INSPECT)",
                        ))
                        .child(icon_grid),
                )
                .child(
                    surface_panel(m, 24.0, 20.0, false)
                        .gap(m.px(14.0))
                        .child(section_overline(m, "BUNDLED EMOJI WEBP ASSETS"))
                        .child(emoji_grid),
                )
        }
        _ => {
            // Overview — fits comfortably inside 1920×1080 with generous margins & full interactivity!
            let palette = row()
                .gap(m.px(10.0))
                .child(swatch(m, "Stage", tokens::STAGE_HEX))
                .child(swatch(m, "Panel", tokens::PANEL_HEX))
                .child(swatch(m, "Raised", tokens::RAISED_HEX))
                .child(swatch(m, "Raised 2", tokens::RAISED_2_HEX))
                .child(swatch(m, "Ivory", tokens::IVORY_HEX))
                .child(swatch(m, "Text 2", tokens::TEXT_2_HEX))
                .child(swatch(m, "Text 3", tokens::TEXT_3_HEX))
                .child(swatch(m, "Accent", tokens::ACCENT_HEX))
                .child(swatch(m, "Gold", tokens::GOLD_HEX));

            let mut mics_row = row().gap(m.px(8.0));
            for (name, hex_code) in MIC_PALETTE {
                let c = hex(hex_code);
                let selected = st.selected_mic_color == *name;
                let name_owned = (*name).to_string();
                mics_row = mics_row.child(
                    row()
                        .key(format!("ks_mic_{name}"))
                        .gap(m.px(7.0))
                        .px(m.px(12.0))
                        .py(m.px(6.0))
                        .radius(R_PILL)
                        .fill(if selected {
                            hexa(hex_code, 0.30)
                        } else {
                            hexa(hex_code, 0.14)
                        })
                        .border(
                            m.px(if selected { 2.5 } else { 1.0 }),
                            if selected {
                                tokens::ivory()
                            } else {
                                hexa(hex_code, 0.5)
                            },
                        )
                        .cursor(Cursor::Pointer)
                        .press_scale(0.95)
                        .motion(motion::SNAPPY)
                        .center_y()
                        .on_press(move |s: &mut EncoreApp| {
                            s.ks.selected_mic_color = name_owned.clone();
                            s.ks.clicks += 1;
                        })
                        .child(el().size(m.px(11.0), m.px(11.0)).radius(R_PILL).fill(c))
                        .child(
                            text(*name)
                                .font(body(m.px(13.0), 700.0))
                                .color(tokens::ivory()),
                        ),
                );
            }

            let tokens_card = surface_panel(m, 20.0, 20.0, false)
                .gap(m.px(12.0))
                .child(section_overline(m, "COLOR TOKENS & CLICKABLE MIC ACCENT"))
                .child(palette)
                .child(mics_row);

            let type_card = surface_panel(m, 20.0, 20.0, false)
                .gap(m.px(6.0))
                .grow(1.0)
                .child(section_overline(
                    m,
                    "TYPOGRAPHY — BRICOLAGE GROTESQUE + INTER",
                ))
                .child(
                    text("Midnight Lights")
                        .font(display(m.px(48.0), 800.0))
                        .color(tokens::ivory()),
                )
                .child(
                    text("Display heading · 28 px Bold tight tracking")
                        .font(display(m.px(28.0), 700.0))
                        .color(tokens::text_2()),
                )
                .child(
                    text("Body 18 px Inter tabular: 01:24.8 · 9,840 pts")
                        .font(body(m.px(18.0), 500.0))
                        .color(tokens::text_2()),
                )
                .child(
                    text("Caption 15 px muted · Duet · Video · Stems ready")
                        .font(body(m.px(15.0), 500.0))
                        .color(tokens::text_3()),
                );

            let ctrl_card = surface_panel(m, 20.0, 20.0, false)
                .gap(m.px(12.0))
                .grow(1.0)
                .child(section_overline(m, "LIVE INTERACTIVE CONTROLS (CLICK ME)"))
                .child(
                    row()
                        .gap(m.px(12.0))
                        .center_y()
                        .child(ks_button(
                            m,
                            "ks_btn_toast",
                            "Show toast",
                            Some("check"),
                            true,
                            |s| {
                                s.ks.clicks += 1;
                                s.push_toast("Interactive button clicked!", ToastKind::Success);
                            },
                        ))
                        .child(ks_button(
                            m,
                            "ks_btn_modal",
                            "Open modal",
                            Some("info"),
                            false,
                            |s| {
                                s.ks.clicks += 1;
                                s.ks.modal_open = true;
                            },
                        ))
                        .child(badge(m, "DUET", hexa("#3e9bff", 0.25), hex("#8ac4ff")))
                        .child(badge(m, "GOLD", hexa("#ffc23d", 0.25), tokens::gold())),
                )
                .child(
                    row()
                        .gap(m.px(18.0))
                        .center_y()
                        .child(
                            el().cursor(Cursor::Pointer)
                                .on_press(|s: &mut EncoreApp| {
                                    s.ks.toggle_a = !s.ks.toggle_a;
                                    s.ks.clicks += 1;
                                })
                                .child(toggle_switch(m, "ov_ta", st.toggle_a, false, false)),
                        )
                        .child(
                            el().cursor(Cursor::Pointer)
                                .on_press(|s: &mut EncoreApp| {
                                    s.ks.toggle_b = !s.ks.toggle_b;
                                    s.ks.clicks += 1;
                                })
                                .child(toggle_switch(m, "ov_tb", st.toggle_b, false, false)),
                        )
                        .child(stepper_control(
                            m,
                            &format!("{:+} st", st.key_shift),
                            |s| {
                                s.ks.key_shift = (s.ks.key_shift - 1).max(-6);
                                s.ks.clicks += 1;
                            },
                            |s| {
                                s.ks.key_shift = (s.ks.key_shift + 1).min(6);
                                s.ks.clicks += 1;
                            },
                        )),
                )
                .child(
                    row()
                        .gap(m.px(14.0))
                        .center_y()
                        .child(
                            text("Volume")
                                .font(body(m.px(15.0), 600.0))
                                .color(tokens::text_3()),
                        )
                        .child(slider_bar(m, st.music_vol, 260.0, accent_color))
                        .child(ks_button(m, "ks_vdown", "−", None, false, |s| {
                            s.ks.music_vol = (s.ks.music_vol - 0.1).max(0.0);
                            s.ks.clicks += 1;
                        }))
                        .child(ks_button(m, "ks_vup", "+", None, false, |s| {
                            s.ks.music_vol = (s.ks.music_vol + 0.1).min(1.0);
                            s.ks.clicks += 1;
                        })),
                );

            let mut emoji_row = row().gap(m.px(8.0)).center_y();
            for (_code, px) in assets.sample_emoji_list().iter().take(11) {
                emoji_row = emoji_row.child(
                    el().padding(m.px(6.0))
                        .radius(m.px(10.0))
                        .fill(tokens::panel())
                        .child(emoji(px, m.px(32.0))),
                );
            }

            let mut icon_strip = row().gap(m.px(10.0)).center_y();
            for name in &SHOWCASE_ICONS[0..14] {
                icon_strip = icon_strip.child(
                    el().size(m.px(42.0), m.px(42.0))
                        .radius(m.px(10.0))
                        .fill(tokens::panel())
                        .center()
                        .child(icon(name, m.px(21.0), tokens::ivory())),
                );
            }

            let covers_row = row()
                .gap(m.px(12.0))
                .center_y()
                .child(song_cover_tile(m, None, 68.0, "Midnight", tokens::accent()))
                .child(song_cover_tile(m, None, 68.0, "Neon", hex("#3e9bff")))
                .child(song_cover_tile(m, None, 68.0, "Golden", tokens::gold()))
                .child(song_cover_tile(
                    m,
                    None,
                    68.0,
                    "Velvet",
                    tokens::mic_color("green"),
                ))
                .child(song_cover_tile(m, None, 68.0, "Disco", hex("#b57bff")));

            let assets_card = surface_panel(m, 20.0, 20.0, false)
                .gap(m.px(12.0))
                .child(section_overline(m, "ICONS, EMOJI WEBP & COVER TILES"))
                .child(icon_strip)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(emoji_row)
                        .child(covers_row),
                );

            // Interactive Glyph switcher (Keyboard / Xbox / PlayStation / Nintendo)
            let devices: [(&str, InputState); 4] = [
                (
                    "Keyboard",
                    InputState {
                        device: InputDevice::Keyboard,
                        ..Default::default()
                    },
                ),
                (
                    "Xbox",
                    InputState {
                        device: InputDevice::Pad,
                        pad_family: PadFamily::Xbox,
                        ..Default::default()
                    },
                ),
                (
                    "PlayStation",
                    InputState {
                        device: InputDevice::Pad,
                        pad_family: PadFamily::Playstation,
                        ..Default::default()
                    },
                ),
                (
                    "Nintendo",
                    InputState {
                        device: InputDevice::Pad,
                        pad_family: PadFamily::Nintendo,
                        ..Default::default()
                    },
                ),
            ];
            let mut dev_pills = row().gap(m.px(8.0)).center_y();
            for (i, (label, _)) in devices.iter().enumerate() {
                let active = st.preview_device == i;
                dev_pills = dev_pills.child(
                    el().key(format!("ks_dev_{i}"))
                        .px(m.px(16.0))
                        .py(m.px(6.0))
                        .radius(R_PILL)
                        .fill(if active {
                            tokens::ivory()
                        } else {
                            tokens::panel()
                        })
                        .hover_fill(if active {
                            tokens::ivory()
                        } else {
                            tokens::raised_2()
                        })
                        .cursor(Cursor::Pointer)
                        .press_scale(0.95)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut EncoreApp| {
                            s.ks.preview_device = i;
                            s.ks.clicks += 1;
                        })
                        .child(text(*label).font(body(m.px(14.0), 700.0)).color(if active {
                            tokens::ink()
                        } else {
                            tokens::text_3()
                        })),
                );
            }
            let preview_in = &devices[st.preview_device.min(3)].1;
            let glyphs_card = surface_panel(m, 20.0, 20.0, false)
                .gap(m.px(12.0))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(section_overline(m, "ADAPTIVE INPUT GLYPHS — CLICK DEVICE"))
                        .child(dev_pills),
                )
                .child(
                    row()
                        .gap(m.px(28.0))
                        .center_y()
                        .child(glyph(m, preview_in, "choose", "Browse"))
                        .child(glyph(m, preview_in, "confirm", "Confirm"))
                        .child(glyph(m, preview_in, "back", "Back"))
                        .child(glyph(m, preview_in, "search", "Search"))
                        .child(glyph(m, preview_in, "favorite", "Favorite"))
                        .child(glyph(m, preview_in, "tabs", "Switch tab"))
                        .child(glyph(m, preview_in, "pause", "Pause")),
                );

            col()
                .key("ks_body_overview")
                .w_full()
                .grow(1.0)
                .px(m.px(96.0))
                .gap(m.px(14.0))
                .child(tokens_card)
                .child(
                    row()
                        .w_full()
                        .gap(m.px(16.0))
                        .child(type_card)
                        .child(ctrl_card),
                )
                .child(assets_card)
                .child(glyphs_card)
        }
    };

    // Quick clickable screen launcher bar at the bottom
    let nav_items: [(&str, fn(&mut EncoreApp)); 7] = [
        ("Main Menu", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::MainMenu;
        }),
        ("Library", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::Library { shelf: None };
        }),
        ("Get Ready", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::GetReady {
                song_id: "midnight-lights".into(),
                from: crate::shell::GetReadyFrom::Library,
            };
        }),
        ("Sing", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::Sing {
                song_id: "midnight-lights".into(),
                key_shift: 0,
                duet: false,
            };
        }),
        ("Results", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::Results {
                result_id: "r1".into(),
                song_id: "midnight-lights".into(),
            };
        }),
        ("Sessions", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::Sessions { session_id: None };
        }),
        ("Settings", |s| {
            s.kitchen_sink = false;
            s.shell.route = ScreenRoute::Settings { section: None };
        }),
    ];
    let mut nav_row = row().gap(m.px(8.0)).center_y();
    for (lbl, go) in nav_items {
        nav_row = nav_row.child(
            el().px(m.px(16.0))
                .py(m.px(7.0))
                .radius(R_PILL)
                .fill(tokens::panel())
                .hover_fill(tokens::raised_2())
                .cursor(Cursor::Pointer)
                .press_scale(0.95)
                .on_press(go)
                .child(
                    text(lbl)
                        .font(body(m.px(14.0), 600.0))
                        .color(tokens::text_2()),
                ),
        );
    }

    let footer = row()
        .w_full()
        .px(m.px(96.0))
        .pt(m.px(8.0))
        .pb(m.px(24.0))
        .justify_between()
        .center_y()
        .child(nav_row)
        .child(
            text(format!("Device: {:?}", input.device))
                .font(body(m.px(14.0), 600.0))
                .color(tokens::text_4()),
        );

    let mut root = el().key("screen_kitchen_sink").w_full().h_full().child(
        col()
            .w_full()
            .h_full()
            .justify_between()
            .child(header)
            .child(main_body)
            .child(footer),
    );

    if st.modal_open {
        let content = col()
            .gap(m.px(18.0))
            .child(text("Native Rune modal dialog with click-outside dismiss, spring buttons, and crisp tonal elevation.").font(body(m.px(20.0), 500.0)).color(tokens::text_2()))
            .child(
                el().px(m.px(20.0))
                    .py(m.px(14.0))
                    .radius(m.px(R_XL))
                    .fill(tokens::panel())
                    .child(text(format!("Current accent: {} · Key shift: {:+}", st.selected_mic_color, st.key_shift)).font(body(m.px(18.0), 600.0)).color(tokens::ivory())),
            )
            .child(
                row()
                    .gap(m.px(12.0))
                    .child(ks_button(m, "ks_m_ok", "Got it", Some("check"), true, |s| { s.ks.modal_open = false; s.ks.clicks += 1; }))
                    .child(ks_button(m, "ks_m_close", "Cancel", None, false, |s| { s.ks.modal_open = false; s.ks.clicks += 1; })),
            );
        root = root.child(modal_card(m, "Encore Modal", content, 700.0));
    }

    stage_shell(assets, true, root)
}
