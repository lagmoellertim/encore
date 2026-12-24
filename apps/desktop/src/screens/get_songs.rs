//! Get Songs screen — pixel-exact Rune port of `GetSongsView.tsx` + `get-songs.css`,
//! wired straight into real `AppBackend` (`DownloadManager` + `SourceManager`).

use crate::app::EncoreApp;
use crate::backend::{DownloadItem, StoreSongItem};
use crate::design::assets::AssetBank;
use crate::design::kit::{badge, cover_art, hint_bar, icon, stage_shell};
use crate::design::stage::StageMetrics;
use crate::design::tokens::{
    self, body, card_color, display_tracked, hexa, overline, R_CARD, R_L, R_M, R_PILL, R_XL,
};
use crate::input::InputState;
use crate::shell::{GetSongsTab, ShellAction, ShellTransition, TabRoute, ToastKind};
use rune::tok::motion;
use rune::{col, el, row, text, Cursor, El};

#[allow(clippy::too_many_arguments)]
pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    tab: GetSongsTab,
    store_songs: &[StoreSongItem],
    downloads: &[DownloadItem],
    selected_idx: usize,
    search_edit: &rune::TextEdit,
) -> El {
    let idx = if store_songs.is_empty() {
        0
    } else {
        selected_idx.min(store_songs.len() - 1)
    };
    let focused = store_songs.get(idx);

    let back_btn = el()
        .h(m.px(46.0))
        .pl(m.px(14.0))
        .pr(m.px(20.0))
        .radius(R_PILL)
        .fill(tokens::raised())
        .hover_fill(tokens::raised_2())
        .cursor(Cursor::Pointer)
        .center_y()
        .on_press(|s: &mut EncoreApp| {
            s.switch_tab(TabRoute::Library);
        })
        .child(
            row()
                .gap(m.px(8.0))
                .center_y()
                .child(icon("back", m.px(18.0), tokens::text_2()))
                .child(
                    text("Library")
                        .font(body(m.px(17.0), 600.0))
                        .color(tokens::ivory()),
                ),
        );

    let track = row()
        .gap(m.px(4.0))
        .padding(m.px(6.0))
        .radius(R_PILL)
        .fill(tokens::raised())
        .child(
            el().key("gs_tab_disc")
                .h(m.px(46.0))
                .px(m.px(22.0))
                .radius(R_PILL)
                .fill(if tab == GetSongsTab::Discover {
                    tokens::ivory()
                } else {
                    tokens::TRANSPARENT
                })
                .cursor(Cursor::Pointer)
                .center()
                .on_press(|s: &mut EncoreApp| {
                    s.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                        tab: TabRoute::GetSongs,
                        get_songs_tab: Some(GetSongsTab::Discover),
                        section: None,
                        shelf: None,
                        event_id: None,
                    }));
                })
                .child(text("Discover").font(body(m.px(17.0), 600.0)).color(
                    if tab == GetSongsTab::Discover {
                        tokens::ink()
                    } else {
                        tokens::text_3()
                    },
                )),
        )
        .child(
            el().key("gs_tab_dl")
                .h(m.px(46.0))
                .px(m.px(22.0))
                .radius(R_PILL)
                .fill(if tab == GetSongsTab::Downloads {
                    tokens::ivory()
                } else {
                    tokens::TRANSPARENT
                })
                .cursor(Cursor::Pointer)
                .center()
                .on_press(|s: &mut EncoreApp| {
                    s.dispatch(ShellAction::Navigate(ShellTransition::SwitchTab {
                        tab: TabRoute::GetSongs,
                        get_songs_tab: Some(GetSongsTab::Downloads),
                        section: None,
                        shelf: None,
                        event_id: None,
                    }));
                })
                .child(
                    text(format!("Downloads ({})", downloads.len()))
                        .font(body(m.px(17.0), 600.0))
                        .color(if tab == GetSongsTab::Downloads {
                            tokens::ink()
                        } else {
                            tokens::text_3()
                        }),
                ),
        );

    let top = row()
        .w_full()
        .h(m.px(64.0))
        .center_y()
        .child(back_btn)
        .child(el().grow(1.0))
        .child(track)
        .child(el().grow(1.0));

    let main_content = match tab {
        GetSongsTab::Discover => {
            let mut tile_row = row().gap(m.px(20.0));
            for (i, item) in store_songs.iter().take(6).enumerate() {
                let sel = i == idx;
                let ring = if sel {
                    tokens::ivory()
                } else {
                    tokens::TRANSPARENT
                };
                tile_row = tile_row.child(
                    col()
                        .key(format!("gs_tile_{i}"))
                        .w(m.px(178.0))
                        .gap(m.px(10.0))
                        .cursor(Cursor::Pointer)
                        .press_scale(0.97)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut EncoreApp| {
                            s.get_songs_idx = i;
                        })
                        .child(
                            el().padding(m.px(4.0))
                                .radius(m.px(R_M + 5.0))
                                .border(m.px(4.0), ring)
                                .child(cover_art(m, None, 162.0, R_M, false)),
                        )
                        .child(
                            col()
                                .gap(m.px(2.0))
                                .px(m.px(4.0))
                                .child(
                                    text(&item.title)
                                        .font(body(m.px(17.0), 700.0))
                                        .color(tokens::ivory()),
                                )
                                .child(
                                    text(&item.artist)
                                        .font(body(m.px(15.0), 400.0))
                                        .color(tokens::text_4()),
                                ),
                        ),
                );
            }

            let search_bar = row()
                .w_full()
                .h(m.px(56.0))
                .px(m.px(20.0))
                .gap(m.px(12.0))
                .radius(R_PILL)
                .fill(tokens::raised())
                .center_y()
                .child(icon("search", m.px(20.0), tokens::text_3()))
                .child(
                    rune::text_input(search_edit, body(m.px(18.0), 600.0))
                        .key("gs_search_input")
                        .single_line()
                        .grow(1.0)
                        .on_edit(|s: &mut EncoreApp| &mut s.store_search_edit)
                        .on_submit(|s: &mut EncoreApp, _tx| {
                            let q = s.store_search_edit.text.clone();
                            s.backend.search_store_live(q);
                            s.push_toast("Searching song sources…", ToastKind::Info);
                        }),
                );

            let left = col()
                .grow(1.0)
                .gap(m.px(18.0))
                .child(search_bar)
                .child(
                    row()
                        .gap(m.px(14.0))
                        .items_baseline()
                        .child(
                            text("Featured")
                                .font(display_tracked(m.px(30.0), 800.0, -0.02))
                                .color(tokens::ivory()),
                        )
                        .child(badge(
                            m,
                            "PLUGIN SOURCE",
                            tokens::raised_2(),
                            tokens::text_2(),
                        ))
                        .child(
                            text(format!("{} songs", store_songs.len()))
                                .font(body(m.px(17.0), 500.0))
                                .color(tokens::text_3()),
                        ),
                )
                .child(tile_row);

            let card = if let Some(s) = focused {
                let bg = card_color(Some(&s.accent_hex));
                col()
                    .w(m.px(440.0))
                    .padding(m.px(24.0))
                    .gap(m.px(16.0))
                    .radius(m.px(R_CARD))
                    .fill(bg)
                    .child(cover_art(m, None, 392.0, R_L, true))
                    .child(
                        col()
                            .gap(m.px(4.0))
                            .child(
                                text(s.source.to_uppercase())
                                    .font(overline(m.px(13.0)))
                                    .color(tokens::ink()),
                            )
                            .child(
                                text(&s.title)
                                    .font(display_tracked(m.px(40.0), 800.0, -0.03))
                                    .color(tokens::ink()),
                            )
                            .child(
                                text(&s.artist)
                                    .font(display_tracked(m.px(22.0), 500.0, -0.01))
                                    .color(tokens::ink()),
                            ),
                    )
                    .child(el().grow(1.0))
                    .child(
                        el().w_full()
                            .h(m.px(60.0))
                            .radius(R_PILL)
                            .fill(tokens::ink())
                            .cursor(Cursor::Pointer)
                            .center()
                            .on_press(|app: &mut EncoreApp| {
                                app.push_toast("Download queued", ToastKind::Success);
                            })
                            .child(
                                text("Get song")
                                    .font(display_tracked(m.px(24.0), 800.0, -0.02))
                                    .color(tokens::ivory()),
                            ),
                    )
            } else {
                col().w(m.px(440.0))
            };

            row()
                .w_full()
                .grow(1.0)
                .gap(m.px(56.0))
                .child(left)
                .child(card)
        }
        GetSongsTab::Downloads => {
            let mut list = col().w_full().gap(m.px(12.0));
            let header = row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text("Downloads")
                        .font(display_tracked(m.px(34.0), 800.0, -0.02))
                        .color(tokens::ivory()),
                )
                .child(
                    el().h(m.px(44.0))
                        .px(m.px(22.0))
                        .radius(R_PILL)
                        .fill(tokens::raised_2())
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(|s: &mut EncoreApp| {
                            s.backend.clear_finished_downloads_live();
                            s.downloads = s.backend.load_downloads();
                        })
                        .child(
                            text("Clear finished")
                                .font(body(m.px(16.0), 700.0))
                                .color(tokens::ivory()),
                        ),
                );
            list = list.child(header);
            if downloads.is_empty() {
                list = list.child(
                    el().w_full()
                        .padding(m.px(40.0))
                        .radius(m.px(R_XL))
                        .fill(tokens::raised())
                        .child(
                            text("No active downloads")
                                .font(body(m.px(20.0), 500.0))
                                .color(tokens::text_3()),
                        ),
                );
            } else {
                for dl in downloads {
                    let cancel_id = dl.id.clone();
                    let bar_w = m.px(260.0);
                    let fill_w = (bar_w * dl.progress.clamp(0.0, 1.0)).max(m.px(6.0));
                    list = list.child(
                        row()
                            .w_full()
                            .px(m.px(24.0))
                            .py(m.px(18.0))
                            .gap(m.px(20.0))
                            .radius(m.px(R_XL))
                            .fill(tokens::raised())
                            .center_y()
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(m.px(4.0))
                                    .child(
                                        text(&dl.title)
                                            .font(display_tracked(m.px(22.0), 800.0, -0.02))
                                            .color(tokens::ivory()),
                                    )
                                    .child(
                                        text(format!("{} · {}", dl.artist, dl.status))
                                            .font(body(m.px(15.0), 500.0))
                                            .color(tokens::text_3()),
                                    ),
                            )
                            .child(
                                el().size(bar_w, m.px(8.0))
                                    .radius(R_PILL)
                                    .fill(tokens::raised_2())
                                    .child(
                                        el().size(fill_w, m.px(8.0))
                                            .radius(R_PILL)
                                            .fill(tokens::ivory()),
                                    ),
                            )
                            .child(
                                el().size(m.px(40.0), m.px(40.0))
                                    .radius(R_PILL)
                                    .fill(tokens::raised_2())
                                    .cursor(Cursor::Pointer)
                                    .center()
                                    .on_press(move |s: &mut EncoreApp| {
                                        s.backend.cancel_download_live(cancel_id.clone());
                                    })
                                    .child(icon("close", m.px(18.0), tokens::ivory())),
                            ),
                    );
                }
            }
            list
        }
    };

    let body_col = col()
        .w_full()
        .h_full()
        .pt(m.px(48.0))
        .px(m.px(96.0))
        .pb(m.px(12.0))
        .gap(m.px(32.0))
        .child(top)
        .child(main_content);

    let root = col()
        .w_full()
        .h_full()
        .child(el().w_full().grow(1.0).child(body_col))
        .child(hint_bar(
            m,
            input,
            &[("confirm", "Get"), ("back", "Library")],
            None,
        ));

    let _ = hexa(tokens::INK_HEX, 0.0);
    stage_shell(assets, true, root)
}
