//! What Get Ready loads for a song, as `components/get-ready/GetReadyScreen.tsx` does: the parts and slots
//! (`get_ready_setup`), the mics, the name list and emojis, and whether the guide vocal can change.

use super::commands;
use super::mics::{Mic, MicStatus};
use super::{AppBackend, LibrarySongItem};
use encore_core::{GetReadyPart, GetReadySlot};
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct GetReadyData {
    pub parts: Vec<GetReadyPart>,
    pub slots: Vec<GetReadySlot>,
    pub key: i32,
    pub mics: Vec<Mic>,
    pub names: Vec<String>,
    pub emojis: HashMap<String, String>,
    pub has_vocal_track: bool,
}

/// A mic that a singer can take now (`freeMics` in GetReadyView, before taking the slots out).
pub fn mic_ready(m: &Mic) -> bool {
    m.connected && m.status == MicStatus::Connected
}

/// The mic colour's token name (`micColor`): `LightRed` is `light-red`.
pub fn mic_color_name(m: &Mic) -> String {
    let dbg = format!("{:?}", m.color);
    let mut out = String::new();
    for (i, c) in dbg.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl AppBackend {
    pub fn get_ready_data(&self, song: &LibrarySongItem) -> GetReadyData {
        let Some(st) = &self.app_state else {
            let chart = self.load_chart(song);
            let parts = chart
                .parts
                .iter()
                .enumerate()
                .map(|(i, p)| GetReadyPart {
                    part_index: i,
                    name_from_file: if p.is_name_from_file {
                        Some(p.name.clone())
                    } else {
                        None
                    },
                    voice_label: None,
                })
                .collect();
            return GetReadyData {
                parts,
                ..Default::default()
            };
        };
        // get_ready_setup measures the video's bars on the Tokio runtime
        let _guard = self.runtime.as_ref().map(|rt| rt.enter());
        let setup = commands::get_ready::get_ready_setup(st, song.id.clone()).ok();
        let mics = commands::mics::mics_list(st).unwrap_or_default();
        let names = commands::get_ready::names_list(st).unwrap_or_default();
        let emojis = commands::get_ready::names_emojis(st).unwrap_or_default();
        let chart = self.load_chart(song);
        let has_vocal_track = match (&song.audio_path, &chart.header.vocals) {
            (Some(a), Some(_)) => commands::playback::song_has_guide_vocal(
                st,
                a.clone(),
                chart.header.vocals.clone(),
                chart.header.instrumental.clone(),
            ),
            _ => false,
        };
        let (parts, slots, key) = match setup {
            Some(s) => (s.parts, s.slots, s.key),
            None => (
                vec![GetReadyPart {
                    part_index: 0,
                    name_from_file: None,
                    voice_label: None,
                }],
                Vec::new(),
                0,
            ),
        };
        GetReadyData {
            parts,
            slots,
            key,
            mics,
            names,
            emojis,
            has_vocal_track,
        }
    }

    pub fn get_ready_save(&self, slots: &[GetReadySlot]) {
        if let Some(st) = &self.app_state {
            let _ = commands::get_ready::setup_save(st, slots.to_vec());
        }
    }

    /// The saved names, the most recently used first.
    pub fn names(&self) -> Vec<String> {
        self.app_state
            .as_ref()
            .and_then(|st| commands::get_ready::names_list(st).ok())
            .unwrap_or_default()
    }

    pub fn name_emojis(&self) -> HashMap<String, String> {
        self.app_state
            .as_ref()
            .and_then(|st| commands::get_ready::names_emojis(st).ok())
            .unwrap_or_default()
    }

    pub fn name_removed(&self, name: &str) {
        if let Some(st) = &self.app_state {
            let _ = commands::get_ready::names_remove(st, name.to_string());
        }
    }

    pub fn name_set_emoji(&self, name: &str, emoji: Option<String>) {
        if let Some(st) = &self.app_state {
            let _ = commands::get_ready::names_set_emoji(st, name.to_string(), emoji);
        }
    }

    /// A name given on Results counts the round for that singer in its event.
    pub fn round_named(&self, round: &str, mic: u32, name: &str) {
        if let Some(st) = &self.app_state {
            let _ =
                commands::events::event_name_singer(st, round.to_string(), mic, name.to_string());
        }
    }

    pub fn name_used(&self, name: &str) {
        if let Some(st) = &self.app_state {
            let _ = commands::get_ready::names_add(st, name.to_string());
        }
    }
}
