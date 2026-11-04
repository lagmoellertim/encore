use crate::pitch::ProcessedPitchFrame;
use crate::ultrastar::{NoteType, Song, SongPart};
use serde::{Deserialize, Serialize};

/// Maximum allowed elapsed time between consecutive frames before treating it as a clock jump/gap.
/// A normal frame interval is ~10-12 ms. Any gap > 100 ms earns zero credit.
pub const MAX_FRAME_GAP_MS: f64 = 100.0;

/// A whole note is credited as a hit if at least 50% of its duration was sung on-pitch.
pub const NOTE_HIT_THRESHOLD_RATIO: f64 = 0.50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum RatingGrade {
    ToneDeaf,
    Amateur,
    Wannabe,
    Hopeful,
    RisingStar,
    LeadSinger,
    Superstar,
}

impl RatingGrade {
    pub fn from_score(score: u32) -> Self {
        match score {
            0..=1999 => Self::ToneDeaf,
            2000..=3999 => Self::Amateur,
            4000..=5999 => Self::Wannabe,
            6000..=7499 => Self::Hopeful,
            7500..=8499 => Self::RisingStar,
            8500..=9199 => Self::LeadSinger,
            _ => Self::Superstar,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::ToneDeaf => "Tone Deaf",
            Self::Amateur => "Amateur",
            Self::Wannabe => "Wannabe",
            Self::Hopeful => "Hopeful",
            Self::RisingStar => "Rising Star",
            Self::LeadSinger => "Lead Singer",
            Self::Superstar => "Superstar",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BestLineInfo {
    pub line_index: usize,
    pub text: String,
    pub hit_ratio: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ScoreStats {
    pub score: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub regular_hits: u32,
    pub regular_total: u32,
    pub golden_hits: u32,
    pub golden_total: u32,
    pub notes_hit: u32,
    pub notes_total: u32,
    pub accuracy: f32,
    pub rating: RatingGrade,
}

#[derive(Debug, Clone)]
pub struct TrackedNote {
    pub line_index: usize,
    pub note_index: usize,
    pub note_type: NoteType,
    pub start_ms: f64,
    pub end_ms: f64,
    pub duration_ms: f64,
    pub duration_beats: u32,
    pub credited_ms: f64,
    pub is_settled: bool,
}

#[derive(Debug, Clone)]
pub struct TrackedLine {
    pub line_index: usize,
    pub text: String,
    pub total_beats: u32,
    pub credited_beats: f64,
    pub end_ms: f64,
    pub is_settled: bool,
}

pub struct ScoreCalculator {
    pub total_regular_beats: u32,
    pub total_golden_beats: u32,
    pts_per_regular_beat: f64,
    pts_per_golden_beat: f64,

    pub notes: Vec<TrackedNote>,
    pub lines: Vec<TrackedLine>,

    prev_mic_local_ms: Option<f64>,

    // Live state
    pub score_accum: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub regular_hits: u32,
    pub regular_total: u32,
    pub golden_hits: u32,
    pub golden_total: u32,
}

impl ScoreCalculator {
    pub fn new(part: &SongPart) -> Self {
        let mut regular_beats = 0u32;
        let mut golden_beats = 0u32;
        let mut notes = Vec::new();
        let mut lines = Vec::new();

        for (l_idx, line) in part.lines.iter().enumerate() {
            let mut line_beats = 0u32;
            for (n_idx, note) in line.notes.iter().enumerate() {
                if note.note_type.is_golden() {
                    golden_beats += note.duration_beats;
                    line_beats += note.duration_beats;
                } else if !note.note_type.is_freestyle() {
                    regular_beats += note.duration_beats;
                    line_beats += note.duration_beats;
                }

                notes.push(TrackedNote {
                    line_index: l_idx,
                    note_index: n_idx,
                    note_type: note.note_type,
                    start_ms: note.start_ms,
                    end_ms: note.end_ms,
                    duration_ms: note.duration_ms,
                    duration_beats: note.duration_beats,
                    credited_ms: 0.0,
                    is_settled: false,
                });
            }

            lines.push(TrackedLine {
                line_index: l_idx,
                text: line.full_text(),
                total_beats: line_beats,
                credited_beats: 0.0,
                end_ms: line.end_ms,
                is_settled: false,
            });
        }

        // Standard UltraStar distribution:
        // 9000 points distributed across regular notes
        // 1000 points distributed across golden notes
        // If a part has no golden notes, regular gets all 10000;
        // If a part has only golden notes, golden gets all 10000.
        let (pts_per_regular_beat, pts_per_golden_beat) = match (regular_beats > 0, golden_beats > 0) {
            (true, true) => (9000.0 / regular_beats as f64, 1000.0 / golden_beats as f64),
            (true, false) => (10000.0 / regular_beats as f64, 0.0),
            (false, true) => (0.0, 10000.0 / golden_beats as f64),
            (false, false) => (0.0, 0.0),
        };

        Self {
            total_regular_beats: regular_beats,
            total_golden_beats: golden_beats,
            pts_per_regular_beat,
            pts_per_golden_beat,
            notes,
            lines,
            prev_mic_local_ms: None,
            score_accum: 0.0,
            combo: 0,
            max_combo: 0,
            regular_hits: 0,
            regular_total: 0,
            golden_hits: 0,
            golden_total: 0,
        }
    }

    pub fn from_song(song: &Song, part_index: usize) -> Option<Self> {
        song.parts.get(part_index).map(Self::new)
    }

    /// Process a frame from the pitch pipeline for this part slot.
    /// Returns any lines that finished during this frame: Vec<(line_index, hit_ratio)>
    pub fn process_frame(&mut self, frame: &ProcessedPitchFrame) -> Vec<(usize, f32)> {
        let mic_local_ms = frame.mic_local_ms;
        let dt = match self.prev_mic_local_ms {
            Some(prev_ms) => mic_local_ms - prev_ms,
            None => 0.0,
        };
        self.prev_mic_local_ms = Some(mic_local_ms);

        // 1. Credit is time on the note, not frames.
        // Skip credit if clock jumped (dt <= 0 or dt > MAX_FRAME_GAP_MS)
        if dt > 0.0 && dt <= MAX_FRAME_GAP_MS && frame.is_hit {
            if let Some(ref active) = frame.active_note {
                if !active.note_type.is_freestyle() {
                    if let Some(note) = self.notes.iter_mut().find(|n| {
                        n.line_index == active.line_index && n.note_index == active.note_index
                    }) {
                        let remaining_ms = (note.duration_ms - note.credited_ms).max(0.0);
                        let credit_ms = dt.min(remaining_ms);
                        if credit_ms > 0.0 && note.duration_ms > 0.0 {
                            note.credited_ms += credit_ms;
                            let beats_credited = credit_ms * (note.duration_beats as f64 / note.duration_ms);
                            if note.note_type.is_golden() {
                                self.score_accum += beats_credited * self.pts_per_golden_beat;
                            } else {
                                self.score_accum += beats_credited * self.pts_per_regular_beat;
                            }
                            if let Some(line) = self.lines.get_mut(note.line_index) {
                                line.credited_beats += beats_credited;
                            }
                        }
                    }
                }
            }
        }

        // 2. Settle notes that have ended
        for note in &mut self.notes {
            if !note.is_settled && mic_local_ms >= note.end_ms {
                note.is_settled = true;
                if !note.note_type.is_freestyle() {
                    let hit_ratio = if note.duration_ms > 0.0 {
                        note.credited_ms / note.duration_ms
                    } else {
                        0.0
                    };
                    let is_hit = hit_ratio >= NOTE_HIT_THRESHOLD_RATIO;
                    if is_hit {
                        self.combo += 1;
                        if self.combo > self.max_combo {
                            self.max_combo = self.combo;
                        }
                        if note.note_type.is_golden() {
                            self.golden_hits += 1;
                        } else {
                            self.regular_hits += 1;
                        }
                    } else {
                        self.combo = 0;
                    }

                    if note.note_type.is_golden() {
                        self.golden_total += 1;
                    } else {
                        self.regular_total += 1;
                    }
                }
            }
        }

        // 3. Check for lines that ended during this frame
        let mut finished_lines = Vec::new();
        for line in &mut self.lines {
            if !line.is_settled && mic_local_ms >= line.end_ms {
                line.is_settled = true;
                let ratio = if line.total_beats > 0 {
                    ((line.credited_beats / line.total_beats as f64) as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                finished_lines.push((line.line_index, ratio));
            }
        }

        finished_lines
    }

    /// Settle all remaining unsettled notes and lines (called when the song ends).
    pub fn settle_all(&mut self) -> Vec<(usize, f32)> {
        for note in &mut self.notes {
            if !note.is_settled {
                note.is_settled = true;
                if !note.note_type.is_freestyle() {
                    let hit_ratio = if note.duration_ms > 0.0 {
                        note.credited_ms / note.duration_ms
                    } else {
                        0.0
                    };
                    let is_hit = hit_ratio >= NOTE_HIT_THRESHOLD_RATIO;
                    if is_hit {
                        self.combo += 1;
                        if self.combo > self.max_combo {
                            self.max_combo = self.combo;
                        }
                        if note.note_type.is_golden() {
                            self.golden_hits += 1;
                        } else {
                            self.regular_hits += 1;
                        }
                    } else {
                        self.combo = 0;
                    }

                    if note.note_type.is_golden() {
                        self.golden_total += 1;
                    } else {
                        self.regular_total += 1;
                    }
                }
            }
        }

        let mut finished_lines = Vec::new();
        for line in &mut self.lines {
            if !line.is_settled {
                line.is_settled = true;
                let ratio = if line.total_beats > 0 {
                    ((line.credited_beats / line.total_beats as f64) as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                finished_lines.push((line.line_index, ratio));
            }
        }

        finished_lines
    }

    /// Best line in the performance, based on beat-weighted hit ratio (excluding freestyle).
    pub fn best_line(&self) -> Option<BestLineInfo> {
        let mut best: Option<(usize, f32, &str)> = None;
        for line in &self.lines {
            if line.total_beats > 0 {
                let ratio = ((line.credited_beats / line.total_beats as f64) as f32).clamp(0.0, 1.0);
                match best {
                    None => best = Some((line.line_index, ratio, &line.text)),
                    Some((_, best_ratio, _)) => {
                        if ratio > best_ratio {
                            best = Some((line.line_index, ratio, &line.text));
                        }
                    }
                }
            }
        }

        best.map(|(line_index, hit_ratio, text)| BestLineInfo {
            line_index,
            text: text.to_string(),
            hit_ratio,
        })
    }

    pub fn get_stats(&self) -> ScoreStats {
        let score = (self.score_accum.round() as u32).min(10000);
        let total_notes = self.regular_total + self.golden_total;
        let hit_notes = self.regular_hits + self.golden_hits;

        let accuracy = if total_notes > 0 {
            (hit_notes as f32 / total_notes as f32) * 100.0
        } else {
            0.0
        };

        ScoreStats {
            score,
            combo: self.combo,
            max_combo: self.max_combo,
            regular_hits: self.regular_hits,
            regular_total: self.regular_total,
            golden_hits: self.golden_hits,
            golden_total: self.golden_total,
            notes_hit: hit_notes,
            notes_total: total_notes,
            accuracy: (accuracy * 10.0).round() / 10.0,
            rating: RatingGrade::from_score(score),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::{ActiveNoteRef, ProcessedPitchFrame};
    use crate::ultrastar::{Line, Note, NoteType, SongHeader, SongPart};

    fn make_test_frame(
        mic_local_ms: f64,
        is_hit: bool,
        active_note: Option<ActiveNoteRef>,
    ) -> ProcessedPitchFrame {
        ProcessedPitchFrame {
            mic_local_ms,
            song_ms: mic_local_ms + 45.0,
            is_voicing: true,
            is_hit,
            active_note,
            projected_pitch: 12.0,
            display_pitch: 12.0,
            smoothed_pitch: 12.0,
            octave_offset: 48,
            raw_midi: 60.0,
            filtered_midi: 60.0,
            clarity: 0.95,
            rms: 0.05,
            glitch: None,
        }
    }

    fn make_active_ref(note: &Note, line_index: usize, note_index: usize) -> ActiveNoteRef {
        ActiveNoteRef {
            part_index: 0,
            line_index,
            note_index,
            note_type: note.note_type,
            start_ms: note.start_ms,
            end_ms: note.end_ms,
            duration_ms: note.duration_ms,
            pitch: note.pitch,
            lyric: note.lyric.clone(),
        }
    }

    #[test]
    fn test_golden_split_9000_1000() {
        let note_reg = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 18,
            pitch: 12,
            lyric: "Reg".to_string(),
            start_ms: 1000.0,
            duration_ms: 1800.0,
            end_ms: 2800.0,
        };
        let note_gold = Note {
            note_type: NoteType::Golden,
            start_beat: 18,
            duration_beats: 2,
            pitch: 14,
            lyric: "Gold".to_string(),
            start_ms: 3000.0,
            duration_ms: 200.0,
            end_ms: 3200.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note_reg.clone(), note_gold.clone()],
                start_beat: 0,
                end_beat: 20,
                start_ms: 1000.0,
                end_ms: 3200.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        assert_eq!(scorer.total_regular_beats, 18);
        assert_eq!(scorer.total_golden_beats, 2);

        // Sing regular note perfectly in 10 ms steps (1000 to 2800)
        let ref_reg = make_active_ref(&note_reg, 0, 0);
        let mut t = 1000.0;
        while t <= 2800.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_reg.clone())));
            t += 10.0;
        }

        // Sing golden note perfectly in 10 ms steps (3000 to 3200)
        let ref_gold = make_active_ref(&note_gold, 0, 1);
        t = 3000.0;
        while t <= 3200.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_gold.clone())));
            t += 10.0;
        }

        scorer.settle_all();
        let stats = scorer.get_stats();
        assert_eq!(stats.score, 10000, "Perfect score with golden split must be 10000");
        assert_eq!(stats.combo, 2);
        assert_eq!(stats.max_combo, 2);
        assert_eq!(stats.notes_hit, 2);
        assert_eq!(stats.notes_total, 2);
        assert_eq!(stats.golden_hits, 1);
        assert_eq!(stats.golden_total, 1);
        assert_eq!(stats.regular_hits, 1);
        assert_eq!(stats.regular_total, 1);
        assert_eq!(stats.rating, RatingGrade::Superstar);
    }

    #[test]
    fn test_no_golden_part_reaches_10000() {
        let note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "NoGold".to_string(),
            start_ms: 500.0,
            duration_ms: 1000.0,
            end_ms: 1500.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note.clone()],
                start_beat: 0,
                end_beat: 10,
                start_ms: 500.0,
                end_ms: 1500.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        assert_eq!(scorer.total_regular_beats, 10);
        assert_eq!(scorer.total_golden_beats, 0);

        let ref_n = make_active_ref(&note, 0, 0);
        let mut t = 500.0;
        while t <= 1500.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_n.clone())));
            t += 10.0;
        }

        scorer.settle_all();
        let stats = scorer.get_stats();
        assert_eq!(stats.score, 10000, "Song without golden notes must reach 10,000 points");
        assert_eq!(stats.rating, RatingGrade::Superstar);
    }

    #[test]
    fn test_only_golden_part_reaches_10000() {
        let note = Note {
            note_type: NoteType::Golden,
            start_beat: 0,
            duration_beats: 8,
            pitch: 16,
            lyric: "AllGold".to_string(),
            start_ms: 500.0,
            duration_ms: 800.0,
            end_ms: 1300.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note.clone()],
                start_beat: 0,
                end_beat: 8,
                start_ms: 500.0,
                end_ms: 1300.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        assert_eq!(scorer.total_regular_beats, 0);
        assert_eq!(scorer.total_golden_beats, 8);

        let ref_n = make_active_ref(&note, 0, 0);
        let mut t = 500.0;
        while t <= 1300.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_n.clone())));
            t += 10.0;
        }

        scorer.settle_all();
        let stats = scorer.get_stats();
        assert_eq!(stats.score, 10000, "Song with only golden notes must reach 10,000 points");
        assert_eq!(stats.rating, RatingGrade::Superstar);
    }

    #[test]
    fn test_freestyle_ignored_no_points_no_combo_not_in_total() {
        let note_reg = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "Reg".to_string(),
            start_ms: 500.0,
            duration_ms: 1000.0,
            end_ms: 1500.0,
        };
        let note_free = Note {
            note_type: NoteType::Freestyle,
            start_beat: 10,
            duration_beats: 10,
            pitch: 14,
            lyric: "Free".to_string(),
            start_ms: 1600.0,
            duration_ms: 1000.0,
            end_ms: 2600.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note_reg.clone(), note_free.clone()],
                start_beat: 0,
                end_beat: 20,
                start_ms: 500.0,
                end_ms: 2600.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        assert_eq!(scorer.total_regular_beats, 10);
        assert_eq!(scorer.total_golden_beats, 0);

        // Sing regular note
        let ref_reg = make_active_ref(&note_reg, 0, 0);
        let mut t = 500.0;
        while t <= 1500.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_reg.clone())));
            t += 10.0;
        }

        // Sing freestyle note
        let ref_free = make_active_ref(&note_free, 0, 1);
        t = 1600.0;
        while t <= 2600.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_free.clone())));
            t += 10.0;
        }

        scorer.settle_all();
        let stats = scorer.get_stats();
        assert_eq!(stats.score, 10000, "Regular note alone gives all 10000 points");
        assert_eq!(stats.combo, 1, "Freestyle does not increment combo");
        assert_eq!(stats.notes_hit, 1, "Freestyle not counted in notes_hit");
        assert_eq!(stats.notes_total, 1, "Freestyle not counted in notes_total");
        assert_eq!(stats.accuracy, 100.0);
    }

    #[test]
    fn test_rap_notes_score_and_advance_combo() {
        let note_rap = Note {
            note_type: NoteType::Rap,
            start_beat: 0,
            duration_beats: 8,
            pitch: 12,
            lyric: "Yo".to_string(),
            start_ms: 1000.0,
            duration_ms: 800.0,
            end_ms: 1800.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note_rap.clone()],
                start_beat: 0,
                end_beat: 8,
                start_ms: 1000.0,
                end_ms: 1800.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        let ref_rap = make_active_ref(&note_rap, 0, 0);

        let mut t = 1000.0;
        while t <= 1800.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_rap.clone())));
            t += 10.0;
        }

        scorer.settle_all();
        let stats = scorer.get_stats();
        assert_eq!(stats.score, 10000);
        assert_eq!(stats.combo, 1);
        assert_eq!(stats.notes_hit, 1);
        assert_eq!(stats.notes_total, 1);
    }

    #[test]
    fn test_per_part_totals_on_duet() {
        let p1_note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "Part1".to_string(),
            start_ms: 1000.0,
            duration_ms: 1000.0,
            end_ms: 2000.0,
        };
        let p2_note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 40,
            pitch: 16,
            lyric: "Part2".to_string(),
            start_ms: 1000.0,
            duration_ms: 4000.0,
            end_ms: 5000.0,
        };
        let song = Song {
            header: SongHeader::default(),
            parts: vec![
                SongPart {
                    name: "Singer1".to_string(),
                    lines: vec![Line {
                        notes: vec![p1_note.clone()],
                        start_beat: 0,
                        end_beat: 10,
                        start_ms: 1000.0,
                        end_ms: 2000.0,
                    }],
                },
                SongPart {
                    name: "Singer2".to_string(),
                    lines: vec![Line {
                        notes: vec![p2_note.clone()],
                        start_beat: 0,
                        end_beat: 40,
                        start_ms: 1000.0,
                        end_ms: 5000.0,
                    }],
                },
            ],
            total_duration_ms: 6000.0,
            min_pitch: 0,
            max_pitch: 24,
            is_duet: true,
            warnings: Vec::new(),
        };

        // Scorer for Singer 1 (part 0)
        let mut scorer1 = ScoreCalculator::new(&song.parts[0]);
        let ref1 = make_active_ref(&p1_note, 0, 0);
        let mut t = 1000.0;
        while t <= 2000.0 {
            scorer1.process_frame(&make_test_frame(t, true, Some(ref1.clone())));
            t += 10.0;
        }
        scorer1.settle_all();
        assert_eq!(scorer1.get_stats().score, 10000, "Duet singer 1 must reach 10,000 on their own part");

        // Scorer for Singer 2 (part 1)
        let mut scorer2 = ScoreCalculator::new(&song.parts[1]);
        let ref2 = make_active_ref(&p2_note, 0, 0);
        t = 1000.0;
        while t <= 5000.0 {
            scorer2.process_frame(&make_test_frame(t, true, Some(ref2.clone())));
            t += 10.0;
        }
        scorer2.settle_all();
        assert_eq!(scorer2.get_stats().score, 10000, "Duet singer 2 must reach 10,000 on their own part");
    }

    #[test]
    fn test_tempo_independence_same_performance_two_bpms() {
        // Chart A: 120 BPM -> 1 beat = 125 ms (UltraStar 4 beats/sec * 4 = 16 beats per bar)
        // Chart B: 240 BPM -> 1 beat = 62.5 ms
        // Both charts have a 1000 ms note. In Chart A it's 8 beats; in Chart B it's 16 beats.
        let note_a = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 8,
            pitch: 12,
            lyric: "A".to_string(),
            start_ms: 1000.0,
            duration_ms: 1000.0,
            end_ms: 2000.0,
        };
        let note_b = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 16,
            pitch: 12,
            lyric: "B".to_string(),
            start_ms: 1000.0,
            duration_ms: 1000.0,
            end_ms: 2000.0,
        };

        let part_a = SongPart {
            name: "PartA".to_string(),
            lines: vec![Line {
                notes: vec![note_a.clone()],
                start_beat: 0,
                end_beat: 8,
                start_ms: 1000.0,
                end_ms: 2000.0,
            }],
        };
        let part_b = SongPart {
            name: "PartB".to_string(),
            lines: vec![Line {
                notes: vec![note_b.clone()],
                start_beat: 0,
                end_beat: 16,
                start_ms: 1000.0,
                end_ms: 2000.0,
            }],
        };

        let mut scorer_a = ScoreCalculator::new(&part_a);
        let mut scorer_b = ScoreCalculator::new(&part_b);

        let ref_a = make_active_ref(&note_a, 0, 0);
        let ref_b = make_active_ref(&note_b, 0, 0);

        // Sing 600 ms of the 1000 ms note (60% hit)
        let mut t = 1000.0;
        while t <= 1600.0 {
            scorer_a.process_frame(&make_test_frame(t, true, Some(ref_a.clone())));
            scorer_b.process_frame(&make_test_frame(t, true, Some(ref_b.clone())));
            t += 10.0;
        }

        scorer_a.settle_all();
        scorer_b.settle_all();

        let stats_a = scorer_a.get_stats();
        let stats_b = scorer_b.get_stats();

        assert_eq!(stats_a.score, stats_b.score, "Scores must be identical regardless of BPM");
        assert_eq!(stats_a.accuracy, stats_b.accuracy);
        assert_eq!(stats_a.combo, stats_b.combo);
    }

    #[test]
    fn test_clock_jumps_pause_seek_gap_earn_nothing() {
        let note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "Jump".to_string(),
            start_ms: 1000.0,
            duration_ms: 1000.0,
            end_ms: 2000.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note.clone()],
                start_beat: 0,
                end_beat: 10,
                start_ms: 1000.0,
                end_ms: 2000.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        let ref_n = make_active_ref(&note, 0, 0);

        // Frame 1 at 1000 ms
        scorer.process_frame(&make_test_frame(1000.0, true, Some(ref_n.clone())));
        // Frame 2 at 1010 ms (+10 ms): earns 10 ms
        scorer.process_frame(&make_test_frame(1010.0, true, Some(ref_n.clone())));
        let score_after_10ms = scorer.score_accum;
        assert!(score_after_10ms > 0.0);

        // Backward seek / pause repeat (dt <= 0)
        scorer.process_frame(&make_test_frame(1010.0, true, Some(ref_n.clone()))); // dt == 0
        scorer.process_frame(&make_test_frame(1005.0, true, Some(ref_n.clone()))); // dt < 0
        assert_eq!(scorer.score_accum, score_after_10ms, "dt <= 0 earns nothing");

        // Forward jump / gap > 100 ms (dt == 200 ms)
        scorer.process_frame(&make_test_frame(1205.0, true, Some(ref_n.clone())));
        assert_eq!(scorer.score_accum, score_after_10ms, "dt > 100 ms earns nothing");

        // Next normal frame (+10 ms) earns normally
        scorer.process_frame(&make_test_frame(1215.0, true, Some(ref_n.clone())));
        assert!(scorer.score_accum > score_after_10ms);
    }

    #[test]
    fn test_per_note_cap_stops_counting_twice() {
        let note = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "Cap".to_string(),
            start_ms: 1000.0,
            duration_ms: 500.0,
            end_ms: 1500.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![Line {
                notes: vec![note.clone()],
                start_beat: 0,
                end_beat: 10,
                start_ms: 1000.0,
                end_ms: 1500.0,
            }],
        };

        let mut scorer = ScoreCalculator::new(&part);
        let ref_n = make_active_ref(&note, 0, 0);

        // Sing full 500 ms note
        let mut t = 1000.0;
        while t <= 1500.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_n.clone())));
            t += 10.0;
        }

        assert_eq!(scorer.score_accum.round() as u32, 10000);

        // Try singing for another 500 ms on the same note
        while t <= 2000.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref_n.clone())));
            t += 10.0;
        }

        assert_eq!(scorer.score_accum.round() as u32, 10000, "Per-note cap prevents exceeding 10000");
    }

    #[test]
    fn test_line_hit_ratio_and_best_line() {
        let note1 = Note {
            note_type: NoteType::Regular,
            start_beat: 0,
            duration_beats: 10,
            pitch: 12,
            lyric: "First line".to_string(),
            start_ms: 1000.0,
            duration_ms: 1000.0,
            end_ms: 2000.0,
        };
        let note2 = Note {
            note_type: NoteType::Regular,
            start_beat: 10,
            duration_beats: 10,
            pitch: 14,
            lyric: "Second line".to_string(),
            start_ms: 2500.0,
            duration_ms: 1000.0,
            end_ms: 3500.0,
        };
        let part = SongPart {
            name: "Lead".to_string(),
            lines: vec![
                Line {
                    notes: vec![note1.clone()],
                    start_beat: 0,
                    end_beat: 10,
                    start_ms: 1000.0,
                    end_ms: 2000.0,
                },
                Line {
                    notes: vec![note2.clone()],
                    start_beat: 10,
                    end_beat: 20,
                    start_ms: 2500.0,
                    end_ms: 3500.0,
                },
            ],
        };

        let mut scorer = ScoreCalculator::new(&part);
        let ref1 = make_active_ref(&note1, 0, 0);
        let ref2 = make_active_ref(&note2, 1, 0);

        // Line 1: Sing half (500 ms)
        let mut t = 1000.0;
        while t <= 1500.0 {
            scorer.process_frame(&make_test_frame(t, true, Some(ref1.clone())));
            t += 10.0;
        }
        // Advance past line 1 end without hits
        let ended_lines1 = scorer.process_frame(&make_test_frame(2010.0, false, None));
        assert_eq!(ended_lines1.len(), 1);
        assert_eq!(ended_lines1[0].0, 0);
        assert!((ended_lines1[0].1 - 0.50).abs() < 0.05);

        // Line 2: Sing fully (1000 ms)
        let mut ended_lines2 = Vec::new();
        t = 2500.0;
        while t <= 3510.0 {
            let active = if t <= 3500.0 { Some(ref2.clone()) } else { None };
            ended_lines2.extend(scorer.process_frame(&make_test_frame(t, t <= 3500.0, active)));
            t += 10.0;
        }
        assert_eq!(ended_lines2.len(), 1);
        assert_eq!(ended_lines2[0].0, 1);
        assert!((ended_lines2[0].1 - 1.0).abs() < 0.01);

        let best = scorer.best_line().expect("Should have best line");
        assert_eq!(best.line_index, 1);
        assert_eq!(best.text, "Second line");
        assert!((best.hit_ratio - 1.0).abs() < 0.01);
    }
}
