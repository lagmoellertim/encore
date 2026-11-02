use crate::ultrastar::Song;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreStats {
    pub current_score: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub regular_hits: u32,
    pub regular_total: u32,
    pub golden_hits: u32,
    pub golden_total: u32,
    pub line_bonuses: u32,
    pub accuracy: f32,
    pub rating: RatingGrade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

pub struct ScoreCalculator {
    pub total_regular_beats: u32,
    pub total_golden_beats: u32,
    pts_per_regular_beat: f64,
    pts_per_golden_beat: f64,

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
    pub fn new(song: &Song) -> Self {
        let mut regular_beats = 0u32;
        let mut golden_beats = 0u32;

        for line in song.lines() {
            for note in &line.notes {
                if note.note_type.is_golden() {
                    golden_beats += note.duration_beats;
                } else if !note.note_type.is_freestyle() {
                    regular_beats += note.duration_beats;
                }
            }
        }

        // Standard UltraStar distribution:
        // 9000 points distributed across regular notes
        // 1000 points distributed across golden notes
        let pts_per_regular_beat = if regular_beats > 0 {
            9000.0 / regular_beats as f64
        } else {
            0.0
        };

        let pts_per_golden_beat = if golden_beats > 0 {
            1000.0 / golden_beats as f64
        } else {
            0.0
        };

        Self {
            total_regular_beats: regular_beats,
            total_golden_beats: golden_beats,
            pts_per_regular_beat,
            pts_per_golden_beat,
            score_accum: 0.0,
            combo: 0,
            max_combo: 0,
            regular_hits: 0,
            regular_total: 0,
            golden_hits: 0,
            golden_total: 0,
        }
    }

    pub fn record_sample(&mut self, is_hit: bool, is_golden: bool, is_freestyle: bool, beat_fraction: f64) {
        if is_freestyle {
            // Freestyle note gives points regardless of pitch
            self.score_accum += self.pts_per_regular_beat * beat_fraction;
            self.combo += 1;
            if self.combo > self.max_combo {
                self.max_combo = self.combo;
            }
            return;
        }

        if is_golden {
            self.golden_total += 1;
            if is_hit {
                self.golden_hits += 1;
                self.score_accum += self.pts_per_golden_beat * beat_fraction;
                self.combo += 1;
            } else {
                self.combo = 0;
            }
        } else {
            self.regular_total += 1;
            if is_hit {
                self.regular_hits += 1;
                self.score_accum += self.pts_per_regular_beat * beat_fraction;
                self.combo += 1;
            } else {
                self.combo = 0;
            }
        }

        if self.combo > self.max_combo {
            self.max_combo = self.combo;
        }
    }

    pub fn get_stats(&self) -> ScoreStats {
        let score = (self.score_accum.round() as u32).min(10000);
        let total_samples = self.regular_total + self.golden_total;
        let hit_samples = self.regular_hits + self.golden_hits;

        let accuracy = if total_samples > 0 {
            (hit_samples as f32 / total_samples as f32) * 100.0
        } else {
            0.0
        };

        ScoreStats {
            current_score: score,
            combo: self.combo,
            max_combo: self.max_combo,
            regular_hits: self.regular_hits,
            regular_total: self.regular_total,
            golden_hits: self.golden_hits,
            golden_total: self.golden_total,
            line_bonuses: 0,
            accuracy,
            rating: RatingGrade::from_score(score),
        }
    }
}
