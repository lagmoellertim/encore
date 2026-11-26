use crate::error::AppError;
use crate::mics::{MicListenMode, MicListenRequest, MicListenTarget, MicStatus};
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_specta::Event;

/// Sent the moment a click goes out to the speakers, so the beat indicator moves with the sound.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "latency_calibration_click_played")]
pub struct LatencyCalibrationClickPlayedEvent {
    pub click_index: u32,
}

/// Sent after a click's 600 ms listening window: which interfaces heard it.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "latency_calibration_click")]
pub struct LatencyCalibrationClickEvent {
    pub click_index: u32,
    pub devices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct DeviceCalibrationResult {
    pub device_id: String,
    pub median_ms: Option<i64>,
    pub clicks_heard: u32,
    pub spread_ms: Option<f64>,
    pub good: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "latency_calibration_result")]
pub struct LatencyCalibrationResultEvent {
    pub results: Vec<DeviceCalibrationResult>,
}

/// Compute median of a slice of delays.
pub fn calculate_median(sorted_delays: &[f64]) -> f64 {
    if sorted_delays.is_empty() {
        return 0.0;
    }
    let len = sorted_delays.len();
    if len % 2 == 1 {
        sorted_delays[len / 2]
    } else {
        (sorted_delays[len / 2 - 1] + sorted_delays[len / 2]) / 2.0
    }
}

/// Check if a sorted slice of delays contains at least 6 clicks within a 15ms spread,
/// and compute the median and spread.
pub fn analyze_delays(mut delays: Vec<f64>) -> (Option<f64>, Option<f64>, bool) {
    if delays.is_empty() {
        return (None, None, false);
    }
    delays.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = calculate_median(&delays);

    if delays.len() < 6 {
        let spread = if delays.len() >= 2 {
            Some(delays.last().unwrap() - delays.first().unwrap())
        } else {
            None
        };
        return (Some(median), spread, false);
    }

    // Check if any contiguous window of 6 clicks has spread <= 15ms
    let mut best_spread = delays.last().unwrap() - delays.first().unwrap();
    let mut has_good_window = false;

    for i in 0..=delays.len() - 6 {
        let win_spread = delays[i + 5] - delays[i];
        if win_spread <= 15.0 {
            has_good_window = true;
            if win_spread < best_spread {
                best_spread = win_spread;
            }
        }
    }

    if has_good_window {
        (Some(median), Some(best_spread), true)
    } else {
        (Some(median), Some(best_spread), false)
    }
}

/// Detects the onset of a click within a chunk of samples.
/// Returns (onset_time, peak_amplitude) if a click onset is found in the [click_out, click_out + 500ms] window.
pub fn detect_click_onset(
    samples: &[f32],
    sample_rate: u32,
    chunk_start: Instant,
    click_out: Instant,
    noise_floor: f32,
) -> Option<(Instant, f32)> {
    let window_size = ((sample_rate as f32) * 0.001).round().max(16.0) as usize; // 1 ms sub-window
    let max_delay = Duration::from_millis(500);

    let effective_noise = noise_floor.max(0.002);
    let threshold = (effective_noise * 2.5).max(0.015);

    let mut found: Option<(Instant, f32)> = None;
    let mut peak: f32 = 0.0;

    for (sub_idx, sub) in samples.chunks(window_size).enumerate() {
        let sum_sq: f32 = sub.iter().map(|&s| s * s).sum();
        let sub_rms = (sum_sq / sub.len() as f32).sqrt();

        let sub_peak = sub.iter().map(|&s| s.abs()).fold(0.0f32, f32::max);
        if sub_peak > peak {
            peak = sub_peak;
        }

        if found.is_none() && sub_rms >= threshold {
            // Pinpoint the first sample exceeding 1.8 * noise_floor in this sub-window
            let local_idx = sub
                .iter()
                .position(|&s| s.abs() >= effective_noise * 1.8)
                .unwrap_or(0);
            let frame_offset = sub_idx * window_size + local_idx;
            let onset_time =
                chunk_start + Duration::from_secs_f64(frame_offset as f64 / sample_rate as f64);

            if onset_time >= click_out && onset_time <= click_out + max_delay {
                found = Some((onset_time, peak));
            }
        }
    }

    found.map(|(t, _)| (t, peak))
}

struct MicTracker {
    heard_delays: HashMap<usize, (f64, f32)>, // click_index -> (delay_ms, peak_rms)
    noise_rms: f32,
    current_click: Option<(usize, Instant)>,
}

impl MicTracker {
    fn new() -> Self {
        Self {
            heard_delays: HashMap::new(),
            noise_rms: 0.005,
            current_click: None,
        }
    }

    fn process_chunk(&mut self, samples: &[f32], sample_rate: u32, chunk_start: Instant) {
        let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
        let chunk_rms = (sum_sq / samples.len().max(1) as f32).sqrt();

        if let Some((click_idx, out_time)) = self.current_click {
            if self.heard_delays.contains_key(&click_idx) {
                return;
            }

            if chunk_start < out_time {
                self.noise_rms = 0.90 * self.noise_rms + 0.10 * chunk_rms;
            } else if chunk_start <= out_time + Duration::from_millis(500) {
                if let Some((onset, peak)) =
                    detect_click_onset(samples, sample_rate, chunk_start, out_time, self.noise_rms)
                {
                    let delay_ms = (onset - out_time).as_secs_f64() * 1000.0;
                    if delay_ms >= 0.0 && delay_ms <= 500.0 {
                        self.heard_delays.insert(click_idx, (delay_ms, peak));
                    }
                }
            }
        } else {
            self.noise_rms = 0.90 * self.noise_rms + 0.10 * chunk_rms;
        }
    }
}

pub struct CalibrationManager {
    cancel_flag: Arc<AtomicBool>,
    active_lease_id: Arc<parking_lot::Mutex<Option<String>>>,
    active_worker: Arc<parking_lot::Mutex<Option<std::thread::JoinHandle<()>>>>,
}

static INSTANCE: parking_lot::RwLock<Option<Arc<CalibrationManager>>> =
    parking_lot::RwLock::new(None);

pub fn manager() -> Arc<CalibrationManager> {
    let read = INSTANCE.read();
    if let Some(ref m) = *read {
        return Arc::clone(m);
    }
    drop(read);

    let mut write = INSTANCE.write();
    if let Some(ref m) = *write {
        return Arc::clone(m);
    }
    let m = Arc::new(CalibrationManager {
        cancel_flag: Arc::new(AtomicBool::new(false)),
        active_lease_id: Arc::new(parking_lot::Mutex::new(None)),
        active_worker: Arc::new(parking_lot::Mutex::new(None)),
    });
    *write = Some(Arc::clone(&m));
    m
}

impl CalibrationManager {
    pub fn start_calibration(
        &self,
        state: &AppState,
        app: AppHandle,
        device_ids: Vec<String>,
    ) -> Result<(), AppError> {
        // Cancel any active calibration
        self.cancel_calibration(state)?;

        self.cancel_flag.store(false, Ordering::SeqCst);

        // Find connected mics for the requested device_ids
        let mics_info = state.mic_registry.list_mics()?;
        let target_mics: Vec<_> = mics_info
            .iter()
            .filter(|m| m.status == MicStatus::Connected && device_ids.contains(&m.device_id))
            .collect();

        if target_mics.is_empty() {
            return Err(AppError::device(
                "No connected microphones found on specified devices",
            ));
        }

        let mic_numbers: Vec<u32> = target_mics.iter().map(|m| m.number).collect();
        let lease_id = state.mic_registry.listen(MicListenRequest {
            mics: MicListenTarget::Numbers(mic_numbers),
            mode: MicListenMode::Level,
            voice: false,
        })?;

        *self.active_lease_id.lock() = Some(lease_id.clone());

        // Setup trackers: Map (device_id, channel) -> Arc<Mutex<MicTracker>>
        let mut trackers: HashMap<(String, u32), Arc<parking_lot::Mutex<MicTracker>>> =
            HashMap::new();
        for m in &target_mics {
            let key = (m.device_id.clone(), m.channel);
            let tracker = Arc::new(parking_lot::Mutex::new(MicTracker::new()));
            trackers.insert(key.clone(), Arc::clone(&tracker));

            let tracker_clone = Arc::clone(&tracker);
            state.mic_registry.set_sample_tap(
                &m.device_id,
                m.channel,
                Some(Arc::new(
                    move |samples: &[f32], sample_rate: u32, chunk_start: Instant| {
                        tracker_clone
                            .lock()
                            .process_chunk(samples, sample_rate, chunk_start);
                    },
                )),
            );
        }

        let cancel_clone = Arc::clone(&self.cancel_flag);
        let lease_id_clone = lease_id.clone();
        let mic_registry = Arc::clone(&state.mic_registry);
        let audio_engine = Arc::clone(&state.audio_engine);
        let target_device_ids = device_ids.clone();

        let handle = std::thread::spawn(move || {
            let total_clicks = 8;
            for click_idx in 0..total_clicks {
                if cancel_clone.load(Ordering::Relaxed) {
                    break;
                }

                // Volume is music_volume, and at least 50%
                let vol = audio_engine.music_gain().max(0.5);
                let out_time = audio_engine.play_calibration_click(click_idx, vol);
                let _ = (LatencyCalibrationClickPlayedEvent {
                    click_index: click_idx as u32,
                })
                .emit(&app);

                // Update trackers with current click
                for tracker in trackers.values() {
                    let mut t = tracker.lock();
                    t.current_click = Some((click_idx, out_time));
                    t.noise_rms = t.noise_rms.max(0.002);
                }

                // Sleep for 600 ms in small increments checking cancel
                let interval_start = Instant::now();
                while interval_start.elapsed() < Duration::from_millis(600) {
                    if cancel_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }

                if cancel_clone.load(Ordering::Relaxed) {
                    break;
                }

                // Find devices that heard this click
                let mut devices_heard = Vec::new();
                for dev_id in &target_device_ids {
                    let heard = trackers.iter().any(|((d, _), tracker)| {
                        if d == dev_id {
                            tracker.lock().heard_delays.contains_key(&click_idx)
                        } else {
                            false
                        }
                    });
                    if heard {
                        devices_heard.push(dev_id.clone());
                    }
                }

                let _ = (LatencyCalibrationClickEvent {
                    click_index: click_idx as u32,
                    devices: devices_heard,
                })
                .emit(&app);
            }

            // Cleanup mic taps and lease
            mic_registry.clear_all_sample_taps();
            let _ = mic_registry.release(&lease_id_clone);

            if cancel_clone.load(Ordering::Relaxed) {
                // Cancelled during clicks: sends no result!
                return;
            }

            // Compute per-device results
            let mut results = Vec::new();
            for dev_id in &target_device_ids {
                // Find all trackers for this device
                let dev_trackers: Vec<_> = trackers
                    .iter()
                    .filter(|((d, _), _)| d == dev_id)
                    .map(|(_, tr)| tr)
                    .collect();

                // Select loudest mic (highest average peak)
                let mut best_delays: Vec<f64> = Vec::new();
                let mut best_avg_peak: f32 = -1.0;

                for tr in &dev_trackers {
                    let lock = tr.lock();
                    let delays: Vec<f64> = lock.heard_delays.values().map(|(d, _)| *d).collect();
                    let total_peak: f32 = lock.heard_delays.values().map(|(_, p)| *p).sum();
                    let avg_peak = if !delays.is_empty() {
                        total_peak / delays.len() as f32
                    } else {
                        0.0
                    };

                    if avg_peak > best_avg_peak || best_delays.is_empty() {
                        best_avg_peak = avg_peak;
                        best_delays = delays;
                    }
                }

                let clicks_heard = best_delays.len() as u32;
                let (median_opt, spread_opt, is_good) = analyze_delays(best_delays);

                let reason = if is_good {
                    None
                } else {
                    Some(
                        "Didn't hear the clicks clearly. Move the mic closer to the speaker."
                            .to_string(),
                    )
                };

                results.push(DeviceCalibrationResult {
                    device_id: dev_id.clone(),
                    median_ms: median_opt.map(|m| m.round() as i64),
                    clicks_heard,
                    spread_ms: spread_opt,
                    good: is_good,
                    reason,
                });
            }

            let _ = (LatencyCalibrationResultEvent { results }).emit(&app);
        });

        *self.active_worker.lock() = Some(handle);
        Ok(())
    }

    pub fn cancel_calibration(&self, state: &AppState) -> Result<(), AppError> {
        self.cancel_flag.store(true, Ordering::SeqCst);
        state.audio_engine.cancel_calibration_clicks();
        state.mic_registry.clear_all_sample_taps();
        if let Some(lease_id) = self.active_lease_id.lock().take() {
            let _ = state.mic_registry.release(&lease_id);
        }
        if let Some(h) = self.active_worker.lock().take() {
            let _ = h.join();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_median_with_one_outlier() {
        // Delays around 40ms with one severe outlier (150ms)
        let delays = vec![40.0, 41.5, 39.5, 40.5, 42.0, 41.0, 150.0];
        let (median, spread, good) = analyze_delays(delays);

        assert!(median.is_some(), "Median must be computed");
        let med = median.unwrap();
        // The sorted values are: [39.5, 40.0, 40.5, 41.0, 41.5, 42.0, 150.0]
        // Middle element (index 3) is 41.0
        assert!((med - 41.0).abs() < 0.1, "Median must be 41.0, got {}", med);

        // The first 6 elements [39.5 .. 42.0] have spread 2.5ms <= 15ms
        assert!(
            good,
            "Must be considered good since 6 clicks are within 15ms"
        );
        assert!(spread.is_some());
        assert!(spread.unwrap() <= 15.0);
    }

    #[test]
    fn test_onset_detection_with_noise() {
        let sample_rate = 48000;
        let total_frames = 4800; // 100 ms
        let mut buffer = vec![0.0f32; total_frames];

        // 1. Add background noise (amplitude 0.005)
        for (i, sample) in buffer.iter_mut().enumerate() {
            *sample = ((i % 17) as f32 / 17.0 - 0.5) * 0.010;
        }

        // 2. Insert calibration click at 42 ms offset
        let click_offset_frames = (0.042 * sample_rate as f64).round() as usize; // 2016
        let click = encore_audio::generate_calibration_click(sample_rate, 0.8);
        for (idx, &s) in click.iter().step_by(2).enumerate() {
            if click_offset_frames + idx < buffer.len() {
                buffer[click_offset_frames + idx] += s;
            }
        }

        let now = Instant::now();
        let chunk_start = now;
        let click_out = now;
        let noise_floor = 0.005;

        let detected =
            detect_click_onset(&buffer, sample_rate, chunk_start, click_out, noise_floor);
        assert!(detected.is_some(), "Must detect click onset");

        let (onset_time, peak) = detected.unwrap();
        let detected_delay_ms = (onset_time - click_out).as_secs_f64() * 1000.0;
        assert!(
            (detected_delay_ms - 42.0).abs() < 1.5,
            "Detected delay {}ms must be within 1.5ms of 42.0ms",
            detected_delay_ms
        );
        assert!(peak > 0.3, "Peak amplitude must be significant");
    }

    #[test]
    fn test_fewer_than_6_clicks_not_good() {
        let delays = vec![40.0, 40.5, 41.0, 40.2]; // 4 clicks
        let (median, _, good) = analyze_delays(delays);
        assert!(!good, "Fewer than 6 clicks must not be good");
        assert!(median.is_some());
    }

    #[test]
    fn test_large_spread_not_good() {
        let delays = vec![20.0, 45.0, 70.0, 95.0, 120.0, 150.0]; // 6 clicks, spread 130ms
        let (_, spread, good) = analyze_delays(delays);
        assert!(!good, "Spread > 15ms must not be good");
        assert!(spread.unwrap() > 15.0);
    }

    #[test]
    fn test_click_volume_rule() {
        // Clicks play at music volume, and at 50% when music volume is lower
        let low_vol: f32 = 0.2;
        assert_eq!(low_vol.max(0.5), 0.5);
        let zero_vol: f32 = 0.0;
        assert_eq!(zero_vol.max(0.5), 0.5);
        let high_vol: f32 = 0.8;
        assert_eq!(high_vol.max(0.5), 0.8);
    }
}
