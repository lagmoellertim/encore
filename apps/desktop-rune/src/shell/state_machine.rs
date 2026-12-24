//! 1:1 Rust port of `apps/desktop/src/shell/stateMachine.ts` and `shell/types.ts`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TabRoute {
    MainMenu,
    Library,
    Settings,
    GetSongs,
    Events,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayId {
    Search,
    Players,
    Confirm,
    Pause,
    FilePicker,
    SongMenu,
    EmojiPicker,
    NamePicker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GetSongsTab {
    Discover,
    Downloads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GetReadyFrom {
    Library,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: String,
    pub message: String,
    pub kind: ToastKind,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenRoute {
    MainMenu,
    Library {
        shelf: Option<String>,
    },
    Settings {
        section: Option<String>,
    },
    GetSongs {
        tab: Option<GetSongsTab>,
    },
    Events {
        event_id: Option<String>,
    },
    GetReady {
        song_id: String,
        from: GetReadyFrom,
    },
    Sing {
        song_id: String,
        key_shift: i32,
        duet: bool,
    },
    Results {
        result_id: String,
        song_id: String,
    },
}

impl ScreenRoute {
    pub fn screen_name(&self) -> &'static str {
        match self {
            Self::MainMenu => "main-menu",
            Self::Library { .. } => "library",
            Self::Settings { .. } => "settings",
            Self::GetSongs { .. } => "get-songs",
            Self::Events { .. } => "events",
            Self::GetReady { .. } => "get-ready",
            Self::Sing { .. } => "sing",
            Self::Results { .. } => "results",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellState {
    pub route: ScreenRoute,
    pub overlays: Vec<OverlayId>,
    pub toasts: Vec<ToastItem>,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            route: ScreenRoute::MainMenu,
            overlays: Vec::new(),
            toasts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellTransition {
    SwitchTab {
        tab: TabRoute,
        get_songs_tab: Option<GetSongsTab>,
        section: Option<String>,
        shelf: Option<String>,
        event_id: Option<String>,
    },
    OpenGetReady {
        song_id: String,
        from: Option<GetReadyFrom>,
    },
    StartSinging {
        song_id: String,
        key_shift: i32,
        duet: bool,
    },
    FinishSinging {
        result_id: String,
        song_id: String,
    },
    ExitSinging,
    SingAgain {
        direct: Option<(String, i32, bool)>,
    },
    BackToLibrary,
    ShowDebugResults {
        result_id: String,
        song_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellAction {
    Navigate(ShellTransition),
    Back,
    PushOverlay(OverlayId),
    PopOverlay,
    CloseAllOverlays,
    AddToast(ToastItem),
    RemoveToast(String),
}

pub fn shell_reducer(state: &ShellState, action: ShellAction) -> ShellState {
    let mut next = state.clone();
    match action {
        ShellAction::Navigate(transition) => {
            let cur = state.route.screen_name();
            match transition {
                ShellTransition::SwitchTab {
                    tab,
                    get_songs_tab,
                    section,
                    shelf,
                    event_id,
                } => {
                    if matches!(
                        cur,
                        "main-menu" | "library" | "settings" | "get-songs" | "get-ready" | "events"
                    ) {
                        next.route = match tab {
                            TabRoute::MainMenu => ScreenRoute::MainMenu,
                            TabRoute::Library => ScreenRoute::Library { shelf },
                            TabRoute::Settings => ScreenRoute::Settings { section },
                            TabRoute::GetSongs => ScreenRoute::GetSongs { tab: get_songs_tab },
                            TabRoute::Events => ScreenRoute::Events { event_id },
                        };
                        next.overlays.clear();
                    }
                }
                ShellTransition::OpenGetReady { song_id, from } => {
                    if matches!(cur, "library" | "results" | "get-ready" | "get-songs") {
                        let resolved_from = from.unwrap_or_else(|| {
                            if state.overlays.last() == Some(&OverlayId::Search) {
                                GetReadyFrom::Search
                            } else {
                                GetReadyFrom::Library
                            }
                        });
                        next.route = ScreenRoute::GetReady {
                            song_id,
                            from: resolved_from,
                        };
                        next.overlays.clear();
                    }
                }
                ShellTransition::StartSinging {
                    song_id,
                    key_shift,
                    duet,
                } => {
                    if matches!(cur, "get-ready" | "results") {
                        next.route = ScreenRoute::Sing {
                            song_id,
                            key_shift,
                            duet,
                        };
                        next.overlays.clear();
                    }
                }
                ShellTransition::FinishSinging { result_id, song_id } => {
                    if cur == "sing" {
                        next.route = ScreenRoute::Results { result_id, song_id };
                        next.overlays.clear();
                    }
                }
                ShellTransition::ExitSinging => {
                    if cur == "sing" {
                        next.route = ScreenRoute::Library { shelf: None };
                        next.overlays.clear();
                    }
                }
                ShellTransition::SingAgain { direct } => {
                    if let ScreenRoute::Results { song_id, .. } = &state.route {
                        next.route = if let Some((sid, key_shift, duet)) = direct {
                            ScreenRoute::Sing {
                                song_id: sid,
                                key_shift,
                                duet,
                            }
                        } else {
                            ScreenRoute::GetReady {
                                song_id: song_id.clone(),
                                from: GetReadyFrom::Library,
                            }
                        };
                        next.overlays.clear();
                    }
                }
                ShellTransition::ShowDebugResults { result_id, song_id } => {
                    if cur != "sing" {
                        next.route = ScreenRoute::Results { result_id, song_id };
                        next.overlays.clear();
                    }
                }
                ShellTransition::BackToLibrary => {
                    next.route = ScreenRoute::Library { shelf: None };
                    next.overlays.clear();
                }
            }
        }
        ShellAction::Back => {
            if !next.overlays.is_empty() {
                next.overlays.pop();
                return next;
            }
            next.route = match &state.route {
                ScreenRoute::Events { event_id: Some(_) } => ScreenRoute::Events { event_id: None },
                ScreenRoute::Events { event_id: None } => ScreenRoute::MainMenu,
                ScreenRoute::Settings { .. } | ScreenRoute::Library { .. } => ScreenRoute::MainMenu,
                ScreenRoute::Results { .. } | ScreenRoute::GetSongs { .. } => {
                    ScreenRoute::Library { shelf: None }
                }
                ScreenRoute::GetReady { from, .. } => {
                    if *from == GetReadyFrom::Search {
                        next.overlays = vec![OverlayId::Search];
                    }
                    ScreenRoute::Library { shelf: None }
                }
                ScreenRoute::Sing { .. } => state.route.clone(),
                ScreenRoute::MainMenu => ScreenRoute::MainMenu,
            };
        }
        ShellAction::PushOverlay(overlay) => {
            if state.route.screen_name() != "sing" || overlay == OverlayId::Pause {
                if next.overlays.last() != Some(&overlay) {
                    next.overlays.push(overlay);
                }
            }
        }
        ShellAction::PopOverlay => {
            next.overlays.pop();
        }
        ShellAction::CloseAllOverlays => {
            next.overlays.clear();
        }
        ShellAction::AddToast(toast) => {
            next.toasts.push(toast);
            if next.toasts.len() > 3 {
                let drop_n = next.toasts.len() - 3;
                next.toasts.drain(0..drop_n);
            }
        }
        ShellAction::RemoveToast(id) => {
            next.toasts.retain(|t| t.id != id);
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_main_menu() {
        let s = ShellState::default();
        assert_eq!(s.route, ScreenRoute::MainMenu);
        assert!(s.overlays.is_empty());
        assert!(s.toasts.is_empty());
    }

    #[test]
    fn back_pops_overlay_before_navigating() {
        let s = shell_reducer(
            &ShellState {
                route: ScreenRoute::Library { shelf: None },
                overlays: vec![OverlayId::Search],
                toasts: vec![],
            },
            ShellAction::Back,
        );
        assert_eq!(s.route, ScreenRoute::Library { shelf: None });
        assert!(s.overlays.is_empty());

        let s2 = shell_reducer(&s, ShellAction::Back);
        assert_eq!(s2.route, ScreenRoute::MainMenu);
    }

    #[test]
    fn get_ready_from_search_restores_search_on_back() {
        let s = shell_reducer(
            &ShellState {
                route: ScreenRoute::Library { shelf: None },
                overlays: vec![OverlayId::Search],
                toasts: vec![],
            },
            ShellAction::Navigate(ShellTransition::OpenGetReady {
                song_id: "s1".into(),
                from: None,
            }),
        );
        assert_eq!(
            s.route,
            ScreenRoute::GetReady {
                song_id: "s1".into(),
                from: GetReadyFrom::Search
            }
        );
        let back = shell_reducer(&s, ShellAction::Back);
        assert_eq!(back.route, ScreenRoute::Library { shelf: None });
        assert_eq!(back.overlays, vec![OverlayId::Search]);
    }

    #[test]
    fn sing_lifecycle_and_invalid_transitions() {
        let s = ShellState {
            route: ScreenRoute::GetReady {
                song_id: "s1".into(),
                from: GetReadyFrom::Library,
            },
            overlays: vec![],
            toasts: vec![],
        };
        let singing = shell_reducer(
            &s,
            ShellAction::Navigate(ShellTransition::StartSinging {
                song_id: "s1".into(),
                key_shift: 2,
                duet: true,
            }),
        );
        assert_eq!(singing.route.screen_name(), "sing");

        // SwitchTab invalid during Sing
        let ignored = shell_reducer(
            &singing,
            ShellAction::Navigate(ShellTransition::SwitchTab {
                tab: TabRoute::Settings,
                get_songs_tab: None,
                section: None,
                shelf: None,
                event_id: None,
            }),
        );
        assert_eq!(ignored.route.screen_name(), "sing");

        // Finish -> Results
        let results = shell_reducer(
            &singing,
            ShellAction::Navigate(ShellTransition::FinishSinging {
                result_id: "r1".into(),
                song_id: "s1".into(),
            }),
        );
        assert_eq!(results.route.screen_name(), "results");

        // Back from Results -> Library
        let lib = shell_reducer(&results, ShellAction::Back);
        assert_eq!(lib.route, ScreenRoute::Library { shelf: None });
    }

    #[test]
    fn events_detail_back_returns_to_events_then_main_menu() {
        let detail = ShellState {
            route: ScreenRoute::Events {
                event_id: Some("e1".into()),
            },
            overlays: vec![],
            toasts: vec![],
        };
        let list = shell_reducer(&detail, ShellAction::Back);
        assert_eq!(list.route, ScreenRoute::Events { event_id: None });
        let root = shell_reducer(&list, ShellAction::Back);
        assert_eq!(root.route, ScreenRoute::MainMenu);
        // Back at root stays at root
        let still_root = shell_reducer(&root, ShellAction::Back);
        assert_eq!(still_root.route, ScreenRoute::MainMenu);
    }

    #[test]
    fn toast_queue_caps_at_three() {
        let mut s = ShellState::default();
        for i in 0..5 {
            s = shell_reducer(
                &s,
                ShellAction::AddToast(ToastItem {
                    id: format!("t{i}"),
                    message: format!("m{i}"),
                    kind: ToastKind::Info,
                    duration_ms: 3000,
                }),
            );
        }
        assert_eq!(s.toasts.len(), 3);
        assert_eq!(s.toasts[0].id, "t2");
        assert_eq!(s.toasts[2].id, "t4");
    }
}
