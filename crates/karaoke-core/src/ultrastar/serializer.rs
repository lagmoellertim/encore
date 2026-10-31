use super::model::*;

pub fn serialize_to_ultrastar_txt(song: &Song) -> String {
    let mut out = String::new();

    out.push_str(&format!("#TITLE:{}\n", song.header.title));
    out.push_str(&format!("#ARTIST:{}\n", song.header.artist));
    if !song.header.mp3.is_empty() {
        out.push_str(&format!("#MP3:{}\n", song.header.mp3));
    }
    if let Some(ref vocals) = song.header.vocals {
        out.push_str(&format!("#VOCALS:{}\n", vocals));
    }
    out.push_str(&format!("#BPM:{:.2}\n", song.header.bpm));
    out.push_str(&format!("#GAP:{:.2}\n", song.header.gap));

    if let Some(ref cover) = song.header.cover {
        out.push_str(&format!("#COVER:{}\n", cover));
    }
    if let Some(ref background) = song.header.background {
        out.push_str(&format!("#BACKGROUND:{}\n", background));
    }
    if let Some(ref video) = song.header.video {
        out.push_str(&format!("#VIDEO:{}\n", video));
    }
    if let Some(videogap) = song.header.videogap {
        out.push_str(&format!("#VIDEOGAP:{:.2}\n", videogap));
    }
    if let Some(ref genre) = song.header.genre {
        out.push_str(&format!("#GENRE:{}\n", genre));
    }
    if let Some(year) = song.header.year {
        out.push_str(&format!("#YEAR:{}\n", year));
    }
    if let Some(ref language) = song.header.language {
        out.push_str(&format!("#LANGUAGE:{}\n", language));
    }
    if let Some(ref edition) = song.header.edition {
        out.push_str(&format!("#EDITION:{}\n", edition));
    }
    if let Some(ref creator) = song.header.creator {
        out.push_str(&format!("#CREATOR:{}\n", creator));
    }

    if let Some(ref p1) = song.header.p1_name {
        out.push_str(&format!("#DUETARTISTP1:{}\n", p1));
    }
    if let Some(ref p2) = song.header.p2_name {
        out.push_str(&format!("#DUETARTISTP2:{}\n", p2));
    }

    for change in &song.header.bpm_changes {
        out.push_str(&format!("#BPM: {} {:.2}\n", change.beat, change.bpm));
    }

    let mut current_player: u8 = 0;

    for (line_idx, line) in song.lines.iter().enumerate() {
        if song.is_duet && line.player != current_player {
            current_player = line.player;
            out.push_str(&format!("P{}\n", current_player));
        }

        for note in &line.notes {
            out.push_str(&format!(
                "{} {} {} {} {}\n",
                note.note_type.to_char(),
                note.start_beat,
                note.duration_beats,
                note.pitch,
                note.lyric
            ));
        }

        if line_idx + 1 < song.lines.len() {
            // Next line break
            let next_start = song.lines[line_idx + 1].start_beat;
            out.push_str(&format!("- {}\n", next_start));
        }
    }

    out.push_str("E\n");
    out
}
