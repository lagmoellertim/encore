use crate::backend::events::AppHandle;
use crate::backend::events::EmitEvent;
use crate::error::AppError;
use encore_audio::{AudioDeviceInfo, MicPitchStream, SampleTapCallback};
use encore_store::{MicRecord, Store};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

/// A mic's colour. The twelve base colours come first (new mics take them in this order), then a light and a dark
/// shade of each, so mics that share a body colour can still be told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MicColor {
    Red,
    Blue,
    Green,
    Yellow,
    Orange,
    Purple,
    Pink,
    Cyan,
    White,
    Grey,
    Mint,
    Magenta,
    LightRed,
    LightBlue,
    LightGreen,
    LightYellow,
    LightOrange,
    LightPurple,
    LightPink,
    LightCyan,
    LightWhite,
    LightGrey,
    LightMint,
    LightMagenta,
    DarkRed,
    DarkBlue,
    DarkGreen,
    DarkYellow,
    DarkOrange,
    DarkPurple,
    DarkPink,
    DarkCyan,
    DarkWhite,
    DarkGrey,
    DarkMint,
    DarkMagenta,
}

impl MicColor {
    pub const PALETTE: [MicColor; 36] = [
        MicColor::Red,
        MicColor::Blue,
        MicColor::Green,
        MicColor::Yellow,
        MicColor::Orange,
        MicColor::Purple,
        MicColor::Pink,
        MicColor::Cyan,
        MicColor::White,
        MicColor::Grey,
        MicColor::Mint,
        MicColor::Magenta,
        MicColor::LightRed,
        MicColor::LightBlue,
        MicColor::LightGreen,
        MicColor::LightYellow,
        MicColor::LightOrange,
        MicColor::LightPurple,
        MicColor::LightPink,
        MicColor::LightCyan,
        MicColor::LightWhite,
        MicColor::LightGrey,
        MicColor::LightMint,
        MicColor::LightMagenta,
        MicColor::DarkRed,
        MicColor::DarkBlue,
        MicColor::DarkGreen,
        MicColor::DarkYellow,
        MicColor::DarkOrange,
        MicColor::DarkPurple,
        MicColor::DarkPink,
        MicColor::DarkCyan,
        MicColor::DarkWhite,
        MicColor::DarkGrey,
        MicColor::DarkMint,
        MicColor::DarkMagenta,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            MicColor::Red => "red",
            MicColor::Blue => "blue",
            MicColor::Green => "green",
            MicColor::Yellow => "yellow",
            MicColor::Orange => "orange",
            MicColor::Purple => "purple",
            MicColor::Pink => "pink",
            MicColor::Cyan => "cyan",
            MicColor::White => "white",
            MicColor::Grey => "grey",
            MicColor::Mint => "mint",
            MicColor::Magenta => "magenta",
            MicColor::LightRed => "light-red",
            MicColor::LightBlue => "light-blue",
            MicColor::LightGreen => "light-green",
            MicColor::LightYellow => "light-yellow",
            MicColor::LightOrange => "light-orange",
            MicColor::LightPurple => "light-purple",
            MicColor::LightPink => "light-pink",
            MicColor::LightCyan => "light-cyan",
            MicColor::LightWhite => "light-white",
            MicColor::LightGrey => "light-grey",
            MicColor::LightMint => "light-mint",
            MicColor::LightMagenta => "light-magenta",
            MicColor::DarkRed => "dark-red",
            MicColor::DarkBlue => "dark-blue",
            MicColor::DarkGreen => "dark-green",
            MicColor::DarkYellow => "dark-yellow",
            MicColor::DarkOrange => "dark-orange",
            MicColor::DarkPurple => "dark-purple",
            MicColor::DarkPink => "dark-pink",
            MicColor::DarkCyan => "dark-cyan",
            MicColor::DarkWhite => "dark-white",
            MicColor::DarkGrey => "dark-grey",
            MicColor::DarkMint => "dark-mint",
            MicColor::DarkMagenta => "dark-magenta",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase();
        MicColor::PALETTE.iter().copied().find(|c| c.as_str() == s)
    }
}

impl std::fmt::Display for MicColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicStatus {
    Connected,
    Missing,
    NeedsIdentifying,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mic {
    pub number: u32,
    pub device_id: String,
    pub device_name: String,
    pub channel: u32,
    pub gain: f64,
    pub color: MicColor,
    pub connected: bool,
    pub status: MicStatus,
    pub latency_ms: i64,
    pub calibrated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicLevel {
    pub number: Option<u32>,
    pub device_id: String,
    pub channel: u32,
    pub rms: f32,
    pub voiced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicLevelsEvent(pub Vec<MicLevel>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicsChangedEvent {
    pub mics: Vec<Mic>,
}

/// The input devices changed (one was plugged in, unplugged or renamed). Carries the whole list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputDevicesChangedEvent {
    pub devices: Vec<AudioDeviceInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FreeInputTarget {
    pub device_id: String,
    pub channel: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstVoiceResult {
    pub device_id: String,
    pub channel: u32,
    pub mic_number: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MicListenTarget {
    All(String),
    Numbers(Vec<u32>),
    FreeInputs(Vec<FreeInputTarget>),
}

impl MicListenTarget {
    pub fn covers_input(&self, device_id: &str, channel: u32, mic_number: Option<u32>) -> bool {
        match self {
            Self::All(s) if s == "all" => mic_number.is_some(),
            Self::Numbers(nums) => mic_number.is_some_and(|n| nums.contains(&n)),
            Self::FreeInputs(inputs) => inputs
                .iter()
                .any(|inp| inp.device_id == device_id && inp.channel == channel),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicListenMode {
    Level,
    Pitch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicListenRequest {
    pub mics: MicListenTarget,
    pub mode: MicListenMode,
    #[serde(default)]
    pub voice: bool,
}

#[derive(Debug, Clone)]
pub struct Lease {
    pub target: MicListenTarget,
    pub mode: MicListenMode,
    pub voice: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedMic {
    pub number: u32,
    pub device_id: String,
    pub device_name: String,
    pub channel: u32,
    pub gain: f64,
    pub color: MicColor,
    pub status: MicStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicRebind {
    pub number: u32,
    pub old_device_id: String,
    pub new_device_id: String,
    pub new_device_name: String,
}

pub fn get_default_color(number: u32, used_colors: &[MicColor]) -> MicColor {
    for &color in &MicColor::PALETTE {
        if !used_colors.contains(&color) {
            return color;
        }
    }
    let idx = (number.saturating_sub(1) as usize) % MicColor::PALETTE.len();
    MicColor::PALETTE[idx]
}

pub fn get_lowest_free_mic_number(mics: &[MicRecord]) -> u32 {
    let mut num = 1u32;
    while mics.iter().any(|m| m.number == num) {
        num += 1;
    }
    num
}

/// Pure matching algorithm implementing the 4 identity & rebinding rules in order:
/// 1. Same device_id: connected.
/// 2. Id gone, exactly one unassigned device with the same name and channel count: rebind and log.
/// 3. Several candidates: mark needs identifying.
/// 4. Nothing: missing.
///
/// Invariant: Two configured mics never bind to the same device + channel.
pub fn match_mics_to_devices(
    configured: &[MicRecord],
    devices: &[AudioDeviceInfo],
) -> (Vec<ResolvedMic>, Vec<MicRebind>) {
    let mut resolved: Vec<Option<ResolvedMic>> = vec![None; configured.len()];
    let mut rebinds = Vec::new();
    let mut assigned_device_channels: HashSet<(String, u32)> = HashSet::new();

    let mut configured_sorted: Vec<(usize, &MicRecord)> = configured.iter().enumerate().collect();
    configured_sorted.sort_by_key(|(_, m)| m.number);

    let mut used_colors: Vec<MicColor> = configured_sorted
        .iter()
        .filter_map(|(_, m)| m.color.as_deref().and_then(MicColor::from_str_opt))
        .collect();

    let mut mic_colors: HashMap<u32, MicColor> = HashMap::new();
    for &(_, mic) in &configured_sorted {
        let col = match mic.color.as_deref().and_then(MicColor::from_str_opt) {
            Some(c) => c,
            None => {
                let default_c = get_default_color(mic.number, &used_colors);
                used_colors.push(default_c);
                default_c
            }
        };
        mic_colors.insert(mic.number, col);
    }

    // Pass 1: Same device_id match
    for &(orig_idx, mic) in &configured_sorted {
        if let Some(dev) = devices.iter().find(|d| d.id == mic.device_id) {
            let max_ch = dev.max_channels as u32;
            let ch_valid = mic.channel == 0 || mic.channel <= max_ch;
            let key = (dev.id.clone(), mic.channel);
            if ch_valid && !assigned_device_channels.contains(&key) {
                assigned_device_channels.insert(key);
                let color = *mic_colors.get(&mic.number).unwrap_or(&MicColor::Red);
                resolved[orig_idx] = Some(ResolvedMic {
                    number: mic.number,
                    device_id: dev.id.clone(),
                    device_name: dev.display_name.clone(),
                    channel: mic.channel,
                    gain: mic.gain,
                    color,
                    status: MicStatus::Connected,
                });
            }
        }
    }

    // Pass 2: Unmatched mics evaluated against remaining candidates
    for &(orig_idx, mic) in &configured_sorted {
        if resolved[orig_idx].is_some() {
            continue;
        }

        let candidates: Vec<&AudioDeviceInfo> = devices
            .iter()
            .filter(|d| {
                let name_match = d.name == mic.device_name;
                let ch_valid = mic.channel == 0 || mic.channel <= d.max_channels as u32;
                let not_assigned = !assigned_device_channels.contains(&(d.id.clone(), mic.channel));
                name_match && ch_valid && not_assigned
            })
            .collect();

        let color = *mic_colors.get(&mic.number).unwrap_or(&MicColor::Red);

        if candidates.len() == 1 {
            let candidate = candidates[0];
            assigned_device_channels.insert((candidate.id.clone(), mic.channel));
            rebinds.push(MicRebind {
                number: mic.number,
                old_device_id: mic.device_id.clone(),
                new_device_id: candidate.id.clone(),
                new_device_name: candidate.display_name.clone(),
            });
            resolved[orig_idx] = Some(ResolvedMic {
                number: mic.number,
                device_id: candidate.id.clone(),
                device_name: candidate.display_name.clone(),
                channel: mic.channel,
                gain: mic.gain,
                color,
                status: MicStatus::Connected,
            });
        } else if candidates.len() > 1 {
            resolved[orig_idx] = Some(ResolvedMic {
                number: mic.number,
                device_id: mic.device_id.clone(),
                device_name: mic.device_name.clone(),
                channel: mic.channel,
                gain: mic.gain,
                color,
                status: MicStatus::NeedsIdentifying,
            });
        } else {
            resolved[orig_idx] = Some(ResolvedMic {
                number: mic.number,
                device_id: mic.device_id.clone(),
                device_name: mic.device_name.clone(),
                channel: mic.channel,
                gain: mic.gain,
                color,
                status: MicStatus::Missing,
            });
        }
    }

    let mut final_resolved: Vec<ResolvedMic> = resolved.into_iter().flatten().collect();
    final_resolved.sort_by_key(|m| m.number);
    (final_resolved, rebinds)
}

struct ActiveStream {
    stream: MicPitchStream,
    mode: MicListenMode,
    voice_active: bool,
    voice_slot: Option<usize>,
    device_id: String,
    channel: u32,
    mic_number: Option<u32>,
}

struct RegistryInner {
    configured: Vec<MicRecord>,
    /// `None` until the hardware has answered for the first time.
    devices: Option<Vec<AudioDeviceInfo>>,
    leases: HashMap<String, Lease>,
    lease_generation: u64,
    streams: HashMap<(String, u32), ActiveStream>,
    levels_active: Arc<AtomicBool>,
}

impl RegistryInner {
    fn known_devices(&self) -> &[AudioDeviceInfo] {
        self.devices.as_deref().unwrap_or_default()
    }
}

/// Called with every analysed hop of a numbered mic, including hops without a pitch that counts.
pub type PitchCallback = Arc<dyn Fn(u32, &encore_audio::PitchHop) + Send + Sync>;
type DesiredInputSpec = (Option<u32>, f32, MicListenMode, bool);

/// How long the start waits for the list of input devices. A sound system that is stuck answers after
/// minutes; the device watcher then brings the list later.
const FIRST_LIST_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// What `list` answers, or `None` when it takes longer than `limit`.
fn answer_within<T: Send + 'static>(
    limit: std::time::Duration,
    list: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(list());
    });
    rx.recv_timeout(limit).ok()
}

/// The configured mics and the streams they are heard with.
///
/// Opening a device or listing the devices can block for minutes when the system's sound is stuck. So
/// what the UI thread calls (`list_mics`, `input_devices`, `set_gain`, `set_color`,
/// `set_device_latency`) never touches the hardware; everything else belongs on a worker thread. A change of the
/// mics is done and told before their streams follow ([`MicRegistry::sync_streams_soon`]).
pub struct MicRegistry {
    me: Weak<Self>,
    /// A sync waits for its turn and will see every change made until then.
    sync_waits: AtomicBool,
    configuration_write: parking_lot::Mutex<()>,
    stream_sync: parking_lot::Mutex<()>,
    store: Store,
    audio_engine: parking_lot::RwLock<Option<Arc<encore_audio::AudioEngine>>>,
    app_handle: Arc<parking_lot::RwLock<Option<AppHandle>>>,
    inner: Arc<parking_lot::Mutex<RegistryInner>>,
    pitch_callback: Arc<parking_lot::RwLock<Option<PitchCallback>>>,
}

impl MicRegistry {
    pub fn new(store: Store, audio_engine: Option<Arc<encore_audio::AudioEngine>>) -> Arc<Self> {
        let initial_configured = store.list_mics().unwrap_or_default();
        let initial_devices =
            answer_within(FIRST_LIST_WAIT, encore_audio::list_input_devices).and_then(Result::ok);
        if initial_devices.is_none() {
            tracing::warn!("The input devices are not known yet; starting without them");
        }

        let registry = Arc::new_cyclic(|me| Self {
            me: Weak::clone(me),
            sync_waits: AtomicBool::new(false),
            configuration_write: parking_lot::Mutex::new(()),
            stream_sync: parking_lot::Mutex::new(()),
            store,
            audio_engine: parking_lot::RwLock::new(audio_engine),
            app_handle: Arc::new(parking_lot::RwLock::new(None)),
            inner: Arc::new(parking_lot::Mutex::new(RegistryInner {
                configured: initial_configured,
                devices: initial_devices,
                leases: HashMap::new(),
                lease_generation: 0,
                streams: HashMap::new(),
                levels_active: Arc::new(AtomicBool::new(false)),
            })),
            pitch_callback: Arc::new(parking_lot::RwLock::new(None)),
        });

        // Run initial matching and apply any pending rebindings
        let _ = registry.refresh_matching();
        registry
    }

    pub fn set_pitch_callback(&self, callback: Option<PitchCallback>) {
        *self.pitch_callback.write() = callback;
    }

    pub fn dispatch_pitch(&self, mic_number: u32, hop: &encore_audio::PitchHop) {
        if let Some(ref cb) = *self.pitch_callback.read() {
            cb(mic_number, hop);
        }
    }

    pub fn get_mic_latency(&self, mic_number: u32) -> Option<i64> {
        let inner = self.inner.lock();
        let rec = inner.configured.iter().find(|m| m.number == mic_number)?;
        self.store.get_device_latency(&rec.device_id).ok().flatten()
    }

    pub fn get_stream_input_latency(&self, mic_number: u32) -> Option<f64> {
        let inner = self.inner.lock();
        inner
            .streams
            .values()
            .find(|s| s.mic_number == Some(mic_number))
            .map(|s| s.stream.input_latency_ms())
            .or_else(|| {
                inner
                    .streams
                    .values()
                    .next()
                    .map(|s| s.stream.input_latency_ms())
            })
    }

    pub fn set_app_handle(&self, handle: AppHandle) {
        *self.app_handle.write() = Some(handle);
    }

    pub fn set_sample_tap(&self, device_id: &str, channel: u32, tap: Option<SampleTapCallback>) {
        let inner = self.inner.lock();
        if let Some(active) = inner.streams.get(&(device_id.to_string(), channel)) {
            active.stream.set_sample_tap(tap);
        }
    }

    pub fn clear_all_sample_taps(&self) {
        let inner = self.inner.lock();
        for active in inner.streams.values() {
            active.stream.set_sample_tap(None);
        }
    }

    /// Update available audio devices from device watcher and emit mics_changed if statuses changed.
    pub fn update_devices(&self, devices: Vec<AudioDeviceInfo>) {
        self.store_devices(devices);
        let _ = self.refresh_matching();
    }

    /// The input devices as last seen by the device watcher or a fresh listing. Never enumerates
    /// hardware, so it answers at once.
    pub fn input_devices(&self) -> Vec<AudioDeviceInfo> {
        self.inner.lock().devices.clone().unwrap_or_default()
    }

    /// Whether the hardware has said which input devices there are.
    pub fn devices_known(&self) -> bool {
        self.inner.lock().devices.is_some()
    }

    /// Keeps the device list and tells the UI when it differs from the one it had.
    fn store_devices(&self, devices: Vec<AudioDeviceInfo>) {
        let changed = {
            let mut inner = self.inner.lock();
            let changed = !same_devices(inner.known_devices(), &devices);
            inner.devices = Some(devices.clone());
            changed
        };
        if changed {
            if let Some(ref app) = *self.app_handle.read() {
                let _ = (InputDevicesChangedEvent { devices }).emit(app);
            }
        }
    }

    pub fn active_mic_numbers(&self) -> Vec<String> {
        let inner = self.inner.lock();
        let mut nums: Vec<String> = inner
            .streams
            .values()
            .map(|s| {
                if let Some(num) = s.mic_number {
                    num.to_string()
                } else {
                    format!("{}:{}", s.device_id, s.channel)
                }
            })
            .collect();
        nums.sort();
        nums
    }

    /// The configured mics with the devices as last seen: answers at once, also while a device is
    /// being opened. `mics_changed` reports every later change.
    pub fn list_mics(&self) -> Vec<Mic> {
        let inner = self.inner.lock();
        let (resolved, _) = match_mics_to_devices(&inner.configured, inner.known_devices());
        self.with_latency(resolved)
    }

    fn with_latency(&self, resolved: Vec<ResolvedMic>) -> Vec<Mic> {
        resolved
            .into_iter()
            .map(|rm| {
                let (latency_ms, calibrated) = self
                    .store
                    .get_device_latency_and_calibrated(&rm.device_id)
                    .unwrap_or((50, false));
                Mic {
                    number: rm.number,
                    device_id: rm.device_id,
                    device_name: rm.device_name,
                    channel: rm.channel,
                    gain: rm.gain,
                    color: rm.color,
                    connected: rm.status == MicStatus::Connected,
                    status: rm.status,
                    latency_ms,
                    calibrated,
                }
            })
            .collect()
    }

    pub fn add_mic(
        &self,
        device_id: String,
        channel: u32,
        color: Option<MicColor>,
    ) -> Result<u32, AppError> {
        let devs = {
            let inner_devs = self.input_devices();
            if inner_devs.iter().any(|d| d.id == device_id) {
                inner_devs
            } else {
                encore_audio::list_input_devices().map_err(|e| AppError::device(e.to_string()))?
            }
        };
        let dev = devs
            .iter()
            .find(|d| d.id == device_id)
            .ok_or_else(|| AppError::device(format!("Device '{}' not found", device_id)))?;

        let write = self.configuration_write.lock();
        let (number, mic_color) = {
            let inner = self.inner.lock();
            // Invariant: Two configured mics never bind to the same device + channel
            if inner
                .configured
                .iter()
                .any(|m| m.device_id == device_id && m.channel == channel)
            {
                return Err(AppError::device(format!(
                    "Device '{}' input channel {} is already assigned to a mic",
                    device_id, channel
                )));
            }
            let num = get_lowest_free_mic_number(&inner.configured);
            let used: Vec<MicColor> = inner
                .configured
                .iter()
                .filter_map(|m| m.color.as_deref().and_then(MicColor::from_str_opt))
                .collect();
            let c = match color {
                Some(col) => {
                    if used.contains(&col) {
                        return Err(AppError::invalid_argument(format!(
                            "Color '{}' is already in use by another mic",
                            col
                        )));
                    }
                    col
                }
                None => get_default_color(num, &used),
            };
            (num, c)
        };

        let now = chrono::Utc::now().timestamp();
        let record = MicRecord {
            number,
            device_id: dev.id.clone(),
            device_name: dev.display_name.clone(),
            channel,
            gain: 1.0,
            color: Some(mic_color.as_str().to_string()),
            created_at: now,
        };

        self.store
            .upsert_mic(&record)
            .map_err(|e| AppError::internal(e.to_string()))?;

        {
            let mut inner = self.inner.lock();
            inner.configured.push(record);
            inner.devices = Some(devs);
        }
        drop(write);

        self.refresh_matching()?;
        Ok(number)
    }

    pub fn remove_mic(&self, number: u32) -> Result<(), AppError> {
        let write = self.configuration_write.lock();
        self.store
            .delete_mic(number)
            .map_err(|e| AppError::internal(e.to_string()))?;

        {
            let mut inner = self.inner.lock();
            inner.configured.retain(|m| m.number != number);
        }
        drop(write);

        self.refresh_matching()?;
        Ok(())
    }

    pub fn set_input(&self, number: u32, device_id: String, channel: u32) -> Result<(), AppError> {
        let devs = {
            let inner_devs = self.input_devices();
            if inner_devs.iter().any(|d| d.id == device_id) {
                inner_devs
            } else {
                encore_audio::list_input_devices().map_err(|e| AppError::device(e.to_string()))?
            }
        };
        let dev = devs
            .iter()
            .find(|d| d.id == device_id)
            .ok_or_else(|| AppError::device(format!("Device '{}' not found", device_id)))?;

        let write = self.configuration_write.lock();
        {
            let inner = self.inner.lock();
            if !inner.configured.iter().any(|m| m.number == number) {
                return Err(AppError::device(format!("Mic {} not found", number)));
            }
            if inner
                .configured
                .iter()
                .any(|m| m.number != number && m.device_id == device_id && m.channel == channel)
            {
                return Err(AppError::invalid_argument(format!(
                    "Device '{}' input channel {} is already assigned to another mic",
                    device_id, channel
                )));
            }
        }

        self.store
            .update_mic_input(number, &dev.id, &dev.display_name, channel)
            .map_err(|e| AppError::internal(e.to_string()))?;

        {
            let mut inner = self.inner.lock();
            if let Some(m) = inner.configured.iter_mut().find(|m| m.number == number) {
                m.device_id = dev.id.clone();
                m.device_name = dev.display_name.clone();
                m.channel = channel;
            }
            inner.devices = Some(devs);
        }
        drop(write);

        self.refresh_matching()?;
        Ok(())
    }

    pub fn set_gain(&self, number: u32, gain: f64) -> Result<(), AppError> {
        let (min, max) = (encore_audio::MIC_GAIN_MIN, encore_audio::MIC_GAIN_MAX);
        if !(min..=max).contains(&gain) || gain.is_nan() {
            return Err(AppError::invalid_argument(format!(
                "Gain out of range ({min}..={max}): {gain}"
            )));
        }
        let write = self.configuration_write.lock();
        self.store
            .update_mic_gain(number, gain)
            .map_err(|e| AppError::internal(e.to_string()))?;

        {
            let mut inner = self.inner.lock();
            if let Some(m) = inner.configured.iter_mut().find(|m| m.number == number) {
                m.gain = gain;
            }
            for active in inner.streams.values_mut() {
                if active.mic_number == Some(number) {
                    active.stream.set_gain(gain as f32);
                }
            }
        }
        drop(write);

        self.emit_mics_changed();
        Ok(())
    }

    pub fn set_color(&self, number: u32, color: MicColor) -> Result<(), AppError> {
        let write = self.configuration_write.lock();
        {
            let inner = self.inner.lock();
            if !inner.configured.iter().any(|m| m.number == number) {
                return Err(AppError::device(format!("Mic {} not found", number)));
            }
            if inner.configured.iter().any(|m| {
                m.number != number
                    && m.color.as_deref().and_then(MicColor::from_str_opt) == Some(color)
            }) {
                return Err(AppError::invalid_argument(format!(
                    "Color '{}' is already in use by another mic",
                    color
                )));
            }
        }
        self.store
            .update_mic_color(number, color.as_str())
            .map_err(|e| AppError::internal(e.to_string()))?;

        {
            let mut inner = self.inner.lock();
            if let Some(m) = inner.configured.iter_mut().find(|m| m.number == number) {
                m.color = Some(color.as_str().to_string());
            }
        }
        drop(write);

        self.emit_mics_changed();
        Ok(())
    }

    pub fn set_device_latency(
        &self,
        device_id: String,
        ms: i64,
        calibrated: Option<bool>,
    ) -> Result<(), AppError> {
        self.store
            .set_device_latency(&device_id, ms, calibrated)
            .map_err(|e| AppError::internal(e.to_string()))?;
        self.emit_mics_changed();
        Ok(())
    }

    pub fn listen(&self, request: MicListenRequest) -> Result<String, AppError> {
        self.listen_for_generation(request, self.lease_generation())
    }

    pub fn lease_generation(&self) -> u64 {
        self.inner.lock().lease_generation
    }

    pub fn listen_for_generation(
        &self,
        request: MicListenRequest,
        generation: u64,
    ) -> Result<String, AppError> {
        let lease_id = uuid::Uuid::new_v4().to_string();
        let lease = Lease {
            target: request.mics,
            mode: request.mode,
            voice: request.voice,
        };

        {
            let mut inner = self.inner.lock();
            if inner.lease_generation != generation {
                return Err(AppError::device(
                    "Microphone listen request canceled by page load",
                ));
            }
            inner.leases.insert(lease_id.clone(), lease);
        }

        self.sync_streams();
        self.ensure_levels_loop();
        Ok(lease_id)
    }

    pub fn release(&self, lease_id: &str) -> Result<(), AppError> {
        {
            let mut inner = self.inner.lock();
            inner.leases.remove(lease_id);
        }

        self.sync_streams();
        Ok(())
    }

    pub fn release_all(&self) {
        {
            let mut inner = self.inner.lock();
            inner.lease_generation += 1;
            inner.leases.clear();
        }
        self.sync_streams();
    }

    pub fn first_voice(
        &self,
        lease_id: &str,
        timeout_ms: u64,
        exclude: &[u32],
    ) -> Result<FirstVoiceResult, AppError> {
        let lease =
            {
                let inner = self.inner.lock();
                inner.leases.get(lease_id).cloned().ok_or_else(|| {
                    AppError::device(format!("Lease '{}' is not active", lease_id))
                })?
            };

        let start = std::time::Instant::now();
        let max_duration = std::time::Duration::from_millis(timeout_ms.max(500));
        let tick = std::time::Duration::from_millis(25);

        let mut voiced_ms: HashMap<(String, u32), u64> = HashMap::new();

        while start.elapsed() < max_duration {
            std::thread::sleep(tick);

            let levels = {
                let inner = self.inner.lock();
                // The chooser released its lease (closed, or stopped listening): stop waiting.
                if !inner.leases.contains_key(lease_id) {
                    return Err(AppError::not_found(format!(
                        "Lease '{}' was released",
                        lease_id
                    )));
                }
                let mut res = Vec::new();
                for active in inner.streams.values() {
                    if !lease.target.covers_input(
                        &active.device_id,
                        active.channel,
                        active.mic_number,
                    ) {
                        continue;
                    }
                    if let Some(num) = active.mic_number {
                        if exclude.contains(&num) {
                            continue;
                        }
                    }
                    let (rms, voiced) = active.stream.get_live_level();
                    res.push((
                        active.device_id.clone(),
                        active.channel,
                        active.mic_number,
                        rms,
                        voiced,
                    ));
                }
                res
            };

            for (device_id, channel, mic_number, rms, voiced) in levels {
                let is_voicing = voiced && rms >= 0.02;
                let current = voiced_ms.entry((device_id.clone(), channel)).or_insert(0);
                if is_voicing {
                    *current += 25;
                    if *current >= 300 {
                        return Ok(FirstVoiceResult {
                            device_id,
                            channel,
                            mic_number,
                        });
                    }
                } else {
                    *current = current.saturating_sub(50);
                }
            }
        }

        Err(AppError::not_found(
            "No voiced singing detected within timeout",
        ))
    }

    fn refresh_matching(&self) -> Result<(), AppError> {
        let write = self.configuration_write.lock();
        let rebinds = {
            let inner = self.inner.lock();
            match_mics_to_devices(&inner.configured, inner.known_devices()).1
        };

        // Persist any device rebindings to SQLite store
        for rb in rebinds {
            tracing::info!(
                "Rebound mic {} from '{}' to new device '{}' ('{}')",
                rb.number,
                rb.old_device_id,
                rb.new_device_id,
                rb.new_device_name
            );
            self.store
                .rebind_mic(rb.number, &rb.new_device_id, &rb.new_device_name)
                .map_err(|e| AppError::internal(e.to_string()))?;
            let _ = self
                .store
                .rebind_device_latency(&rb.old_device_id, &rb.new_device_id);

            let mut inner = self.inner.lock();
            if let Some(m) = inner.configured.iter_mut().find(|m| m.number == rb.number) {
                m.device_id = rb.new_device_id;
                m.device_name = rb.new_device_name;
            }
        }
        drop(write);

        self.emit_mics_changed();
        self.sync_streams_soon();
        Ok(())
    }

    /// `sync_streams` on a thread of its own, for who must not wait for the hardware.
    fn sync_streams_soon(&self) {
        let Some(me) = self.me.upgrade() else { return };
        if !self.sync_waits.swap(true, Ordering::SeqCst) {
            std::thread::spawn(move || me.sync_streams());
        }
    }

    /// Opens and closes streams until they are what the leases ask for. Can take minutes.
    fn sync_streams(&self) {
        let _sync = self.stream_sync.lock();
        self.sync_waits.store(false, Ordering::SeqCst);
        let (mics, leases) = {
            let inner = self.inner.lock();
            let (resolved, _) = match_mics_to_devices(&inner.configured, inner.known_devices());
            let leases: Vec<Lease> = inner.leases.values().cloned().collect();
            (resolved, leases)
        };

        // Determine all inputs desired by active leases
        // Map from (device_id, channel) -> (Option<mic_number>, gain, effective_mode, voice_active)
        let mut desired: HashMap<(String, u32), DesiredInputSpec> = HashMap::new();

        for lease in &leases {
            match &lease.target {
                MicListenTarget::All(s) if s == "all" => {
                    for rm in &mics {
                        if rm.status == MicStatus::Connected {
                            let key = (rm.device_id.clone(), rm.channel);
                            let entry = desired.entry(key).or_insert((
                                Some(rm.number),
                                rm.gain as f32,
                                lease.mode,
                                lease.voice,
                            ));
                            if lease.mode == MicListenMode::Pitch {
                                entry.2 = MicListenMode::Pitch;
                            }
                            if lease.voice {
                                entry.3 = true;
                            }
                        }
                    }
                }
                MicListenTarget::Numbers(nums) => {
                    for rm in &mics {
                        if rm.status == MicStatus::Connected && nums.contains(&rm.number) {
                            let key = (rm.device_id.clone(), rm.channel);
                            let entry = desired.entry(key).or_insert((
                                Some(rm.number),
                                rm.gain as f32,
                                lease.mode,
                                lease.voice,
                            ));
                            if lease.mode == MicListenMode::Pitch {
                                entry.2 = MicListenMode::Pitch;
                            }
                            if lease.voice {
                                entry.3 = true;
                            }
                        }
                    }
                }
                MicListenTarget::FreeInputs(inputs) => {
                    for inp in inputs {
                        let key = (inp.device_id.clone(), inp.channel);
                        let mic_info = mics.iter().find(|m| {
                            m.device_id == inp.device_id
                                && m.channel == inp.channel
                                && m.status == MicStatus::Connected
                        });
                        let mic_num = mic_info.map(|m| m.number);
                        let gain = mic_info.map_or(1.0f32, |m| m.gain as f32);
                        let entry =
                            desired
                                .entry(key)
                                .or_insert((mic_num, gain, lease.mode, lease.voice));
                        if lease.mode == MicListenMode::Pitch {
                            entry.2 = MicListenMode::Pitch;
                        }
                        if lease.voice {
                            entry.3 = true;
                        }
                    }
                }
                _ => {}
            }
        }

        let mut to_start = Vec::new();
        let mut to_stop = Vec::new();

        {
            let inner = self.inner.lock();

            for (key, active) in &inner.streams {
                if let Some(&(mic_num, _, desired_mode, desired_voice)) = desired.get(key) {
                    if active.mic_number != mic_num
                        || active.mode != desired_mode
                        || active.voice_active != desired_voice
                        || !active.stream.is_running()
                    {
                        to_stop.push(key.clone());
                    }
                } else {
                    to_stop.push(key.clone());
                }
            }

            // Check desired inputs: start missing ones or restarted ones
            for (key, &(mic_num, gain, mode, voice)) in &desired {
                if !inner.streams.contains_key(key) || to_stop.contains(key) {
                    to_start.push((key.clone(), mic_num, gain, mode, voice));
                }
            }
        }

        // Apply stream stops
        for key in to_stop {
            let removed = {
                let mut inner = self.inner.lock();
                inner.streams.remove(&key)
            };
            if let Some(s) = removed {
                if let Some(slot) = s.voice_slot {
                    if let Some(ref engine) = *self.audio_engine.read() {
                        engine.detach_voice(slot);
                    }
                }
                s.stream.stop();
            }
        }

        // Apply stream starts
        for ((device_id, channel), mic_num_opt, gain, mode, voice_active) in to_start {
            let (tx, rx) = crossbeam_channel::unbounded::<encore_audio::PitchHop>();
            let stream_res = encore_audio::start_mic_stream_full(
                Some(&device_id),
                Some(channel),
                Some(gain),
                mode == MicListenMode::Pitch,
                if mode == MicListenMode::Pitch {
                    Some(tx)
                } else {
                    None
                },
                voice_active,
                self.audio_engine
                    .read()
                    .as_ref()
                    .map(|e| e.output_level())
                    .unwrap_or_else(|| std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0))),
            );

            match stream_res {
                Ok(stream) => {
                    let mut voice_slot = None;
                    if voice_active {
                        if let Some((ring, target_fill)) = stream.voice_ring() {
                            if let Some(ref engine) = *self.audio_engine.read() {
                                voice_slot =
                                    engine.attach_voice(ring, stream.sample_rate(), target_fill);
                                if voice_slot.is_none() {
                                    tracing::warn!(
                                        "Failed to attach voice to audio engine (no free slots)"
                                    );
                                }
                            }
                        }
                    }

                    if mode == MicListenMode::Pitch {
                        let pitch_cb_holder = Arc::clone(&self.pitch_callback);

                        std::thread::spawn(move || {
                            while let Ok(hop) = rx.recv() {
                                if let Some(mic_num) = mic_num_opt {
                                    if let Some(ref cb) = *pitch_cb_holder.read() {
                                        cb(mic_num, &hop);
                                    }
                                }
                            }
                        });
                    }

                    let mut inner = self.inner.lock();
                    if let Some(mic) = inner
                        .configured
                        .iter()
                        .find(|m| Some(m.number) == mic_num_opt)
                    {
                        stream.set_gain(mic.gain as f32);
                    }
                    inner.streams.insert(
                        (device_id.clone(), channel),
                        ActiveStream {
                            stream,
                            mode,
                            voice_active,
                            voice_slot,
                            device_id,
                            channel,
                            mic_number: mic_num_opt,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to open mic stream for {}:{}: {}",
                        device_id,
                        channel,
                        e
                    );
                }
            }
        }
    }

    fn ensure_levels_loop(&self) {
        let inner = self.inner.lock();
        if inner.levels_active.load(Ordering::Relaxed) {
            return;
        }
        inner.levels_active.store(true, Ordering::SeqCst);

        let levels_active = inner.levels_active.clone();
        let app_handle_clone = Arc::clone(&self.app_handle);
        let inner_clone = Arc::clone(&self.inner);

        // 20 Hz loop: emits mic_levels event every 50ms while at least one lease is active
        std::thread::spawn(move || {
            while levels_active.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(50));

                let mut levels = Vec::new();
                let has_leases = {
                    let inner = inner_clone.lock();
                    if inner.leases.is_empty() {
                        false
                    } else {
                        for active in inner.streams.values() {
                            let (rms, voiced) = active.stream.get_live_level();
                            levels.push(MicLevel {
                                number: active.mic_number,
                                device_id: active.device_id.clone(),
                                channel: active.channel,
                                rms,
                                voiced,
                            });
                        }
                        true
                    }
                };

                if !has_leases {
                    break;
                }

                levels.sort_by(|a, b| {
                    a.number
                        .cmp(&b.number)
                        .then_with(|| a.device_id.cmp(&b.device_id))
                        .then_with(|| a.channel.cmp(&b.channel))
                });

                if let Some(ref app) = *app_handle_clone.read() {
                    let _ = (MicLevelsEvent(levels)).emit(app);
                }
            }
            levels_active.store(false, Ordering::SeqCst);
        });
    }

    fn emit_mics_changed(&self) {
        if let Some(ref app) = *self.app_handle.read() {
            let mics = self.list_mics();
            let _ = (MicsChangedEvent { mics }).emit(app);
        }
    }
}

fn same_devices(a: &[AudioDeviceInfo], b: &[AudioDeviceInfo]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.id == y.id
                && x.name == y.name
                && x.display_name == y.display_name
                && x.default == y.default
                && x.max_channels == y.max_channels
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_devices_follow_the_watcher() {
        let registry = MicRegistry::new(Store::open_in_memory().unwrap(), None);
        let usb = AudioDeviceInfo {
            id: "usb".into(),
            name: "USB".into(),
            display_name: "USB".into(),
            default: false,
            max_channels: 2,
        };
        registry.update_devices(vec![usb.clone()]);
        assert_eq!(registry.input_devices().len(), 1);

        let mut bigger = usb.clone();
        bigger.max_channels = 4;
        let one = std::slice::from_ref(&usb);
        assert!(same_devices(one, one));
        assert!(!same_devices(one, std::slice::from_ref(&bigger)));
        assert!(!same_devices(one, &[]));

        registry.update_devices(vec![bigger]);
        assert_eq!(registry.input_devices()[0].max_channels, 4);
    }

    #[test]
    fn a_stuck_sound_system_keeps_neither_the_start_nor_the_mics_waiting() {
        let short = std::time::Duration::from_millis(20);
        let (_never, stuck) = std::sync::mpsc::channel::<()>();
        assert!(answer_within(short, move || stuck.recv()).is_none());
        assert_eq!(answer_within(FIRST_LIST_WAIT, || 7), Some(7));

        let registry = MicRegistry::new(Store::open_in_memory().unwrap(), None);
        registry.update_devices(vec![AudioDeviceInfo {
            id: "usb".into(),
            name: "USB".into(),
            display_name: "USB".into(),
            default: true,
            max_channels: 1,
        }]);

        // As while a device is being opened
        let opening = registry.stream_sync.lock();
        let (sent, received) = std::sync::mpsc::channel();
        let ui = registry.clone();
        let thread = std::thread::spawn(move || {
            ui.add_mic("usb".into(), 1, None).unwrap();
            ui.set_device_latency("usb".into(), 30, None).unwrap();
            sent.send((ui.list_mics(), ui.input_devices())).unwrap();
        });
        let answer = received.recv_timeout(std::time::Duration::from_secs(2));
        drop(opening);
        thread.join().unwrap();
        let (mics, devices) = answer.expect("waited for the device to open");
        assert_eq!((mics.len(), devices.len()), (1, 1));
        assert!(mics[0].connected && mics[0].latency_ms == 30);
    }

    #[test]
    fn test_matching_rule_1_exact_device_id_match() {
        let configured = vec![MicRecord {
            number: 1,
            device_id: "dev-exact-1".to_string(),
            device_name: "Focusrite 2i2".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("blue".to_string()),
        }];

        let devices = vec![AudioDeviceInfo {
            id: "dev-exact-1".to_string(),
            name: "Focusrite 2i2".to_string(),
            display_name: "Focusrite 2i2".to_string(),
            default: true,
            max_channels: 2,
        }];

        let (resolved, rebinds) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].number, 1);
        assert_eq!(resolved[0].status, MicStatus::Connected);
        assert_eq!(resolved[0].device_id, "dev-exact-1");
        assert!(rebinds.is_empty());
    }

    #[test]
    fn test_matching_rule_2_id_gone_single_candidate_rebinds() {
        let configured = vec![MicRecord {
            number: 1,
            device_id: "dev-old-usb".to_string(),
            device_name: "USB Mic".to_string(),
            channel: 1,
            gain: 1.5,
            created_at: 100,
            color: Some("red".to_string()),
        }];

        let devices = vec![AudioDeviceInfo {
            id: "dev-new-usb-port".to_string(),
            name: "USB Mic".to_string(),
            display_name: "USB Mic".to_string(),
            default: true,
            max_channels: 2,
        }];

        let (resolved, rebinds) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].number, 1);
        assert_eq!(resolved[0].status, MicStatus::Connected);
        assert_eq!(resolved[0].device_id, "dev-new-usb-port");

        assert_eq!(rebinds.len(), 1);
        assert_eq!(rebinds[0].old_device_id, "dev-old-usb");
        assert_eq!(rebinds[0].new_device_id, "dev-new-usb-port");
    }

    #[test]
    fn test_matching_rule_3_multiple_candidates_needs_identifying() {
        let configured = vec![MicRecord {
            number: 1,
            device_id: "dev-old-1".to_string(),
            device_name: "Identical Wireless Mic".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("green".to_string()),
        }];

        let devices = vec![
            AudioDeviceInfo {
                id: "dev-cand-1".to_string(),
                name: "Identical Wireless Mic".to_string(),
                display_name: "Identical Wireless Mic".to_string(),
                default: false,
                max_channels: 1,
            },
            AudioDeviceInfo {
                id: "dev-cand-2".to_string(),
                name: "Identical Wireless Mic".to_string(),
                display_name: "Identical Wireless Mic (2)".to_string(),
                default: false,
                max_channels: 1,
            },
        ];

        let (resolved, rebinds) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].number, 1);
        assert_eq!(resolved[0].status, MicStatus::NeedsIdentifying);
        assert!(rebinds.is_empty());
    }

    #[test]
    fn test_matching_rule_4_nothing_missing() {
        let configured = vec![MicRecord {
            number: 1,
            device_id: "dev-missing".to_string(),
            device_name: "Desk Mic".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("cyan".to_string()),
        }];

        let devices = vec![AudioDeviceInfo {
            id: "dev-other".to_string(),
            name: "Other Device".to_string(),
            display_name: "Other Device".to_string(),
            default: true,
            max_channels: 2,
        }];

        let (resolved, rebinds) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].status, MicStatus::Missing);
        assert!(rebinds.is_empty());
    }

    #[test]
    fn test_matching_two_mics_never_bind_to_same_device_and_channel() {
        let configured = vec![
            MicRecord {
                number: 1,
                device_id: "shared-dev".to_string(),
                device_name: "AudioBox".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 100,
                color: Some("blue".to_string()),
            },
            MicRecord {
                number: 2,
                device_id: "old-broken-id".to_string(),
                device_name: "AudioBox".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 101,
                color: Some("red".to_string()),
            },
        ];

        let devices = vec![AudioDeviceInfo {
            id: "shared-dev".to_string(),
            name: "AudioBox".to_string(),
            display_name: "AudioBox".to_string(),
            default: true,
            max_channels: 2,
        }];

        let (resolved, rebinds) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 2);
        // Mic 1 took (shared-dev, 1) via exact match
        assert_eq!(resolved[0].number, 1);
        assert_eq!(resolved[0].status, MicStatus::Connected);
        assert_eq!(resolved[0].device_id, "shared-dev");

        // Mic 2 cannot rebind to (shared-dev, 1) because it's already assigned
        assert_eq!(resolved[1].number, 2);
        assert_eq!(resolved[1].status, MicStatus::Missing);
        assert!(rebinds.is_empty());
    }

    #[test]
    fn test_lowest_free_number_and_color_defaulting() {
        let mics = vec![
            MicRecord {
                number: 1,
                device_id: "d1".to_string(),
                device_name: "m1".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 1,
                color: Some("blue".to_string()),
            },
            MicRecord {
                number: 3,
                device_id: "d3".to_string(),
                device_name: "m3".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 3,
                color: Some("red".to_string()),
            },
        ];

        assert_eq!(get_lowest_free_mic_number(&mics), 2);

        let used = vec![MicColor::Cyan, MicColor::Pink];
        let default_c = get_default_color(2, &used);
        assert_eq!(default_c, MicColor::Red);
    }

    #[test]
    fn test_default_color_assignment_order_and_repeat_past_palette() {
        let mut used = Vec::new();
        let mut assigned = Vec::new();
        for i in 1..=36 {
            let c = get_default_color(i, &used);
            assert_eq!(c, MicColor::PALETTE[(i - 1) as usize]);
            used.push(c);
            assigned.push(c);
        }
        assert_eq!(assigned.len(), 36);
        let set: HashSet<_> = assigned.iter().collect();
        assert_eq!(set.len(), 36);
        // The base colours go first, then their light shades
        assert_eq!(assigned[11], MicColor::Magenta);
        assert_eq!(assigned[12], MicColor::LightRed);
        assert_eq!(
            MicColor::from_str_opt("Dark-Blue"),
            Some(MicColor::DarkBlue)
        );

        // When all 36 are used, colors repeat based on mic number
        let mic_37 = get_default_color(37, &used);
        assert_eq!(mic_37, MicColor::Red);
        let mic_38 = get_default_color(38, &used);
        assert_eq!(mic_38, MicColor::Blue);
    }

    #[test]
    fn test_legacy_stored_colors_amber_and_hex_load_with_distinct_valid_keys() {
        let configured = vec![
            MicRecord {
                number: 1,
                device_id: "dev-1".to_string(),
                device_name: "Mic 1".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 100,
                color: Some("amber".to_string()),
            },
            MicRecord {
                number: 2,
                device_id: "dev-2".to_string(),
                device_name: "Mic 2".to_string(),
                channel: 1,
                gain: 1.0,
                created_at: 101,
                color: Some("#06B6D4".to_string()),
            },
        ];

        let devices = vec![
            AudioDeviceInfo {
                id: "dev-1".to_string(),
                name: "Mic 1".to_string(),
                display_name: "Mic 1".to_string(),
                default: true,
                max_channels: 2,
            },
            AudioDeviceInfo {
                id: "dev-2".to_string(),
                name: "Mic 2".to_string(),
                display_name: "Mic 2".to_string(),
                default: false,
                max_channels: 2,
            },
        ];

        let (resolved, _) = match_mics_to_devices(&configured, &devices);
        assert_eq!(resolved.len(), 2);
        // Neither failed to load
        assert_eq!(resolved[0].number, 1);
        assert_eq!(resolved[1].number, 2);
        // They get distinct valid MicColor keys
        assert_ne!(resolved[0].color, resolved[1].color);
        assert_eq!(resolved[0].color, MicColor::Red);
        assert_eq!(resolved[1].color, MicColor::Blue);
    }

    #[test]
    fn test_mic_gain_bounds_enforced() {
        let store = Store::open_in_memory().unwrap();
        let registry = MicRegistry::new(store, None);
        registry.update_devices(vec![AudioDeviceInfo {
            id: "dev-1".to_string(),
            name: "Mic 1".to_string(),
            display_name: "Mic 1".to_string(),
            default: true,
            max_channels: 2,
        }]);

        // Manually insert mic 1
        let record = MicRecord {
            number: 1,
            device_id: "dev-1".to_string(),
            device_name: "Mic 1".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("red".to_string()),
        };
        registry.store.upsert_mic(&record).unwrap();
        registry.inner.lock().configured.push(record);
        registry.refresh_matching().unwrap();

        // 0.05 and 2.5 refused
        assert!(registry.set_gain(1, 0.05).is_err());
        assert!(registry.set_gain(1, 2.5).is_err());

        let opening = registry.stream_sync.lock();
        let (sent, received) = std::sync::mpsc::channel();
        let updating = registry.clone();
        let worker = std::thread::spawn(move || {
            sent.send(updating.set_gain(1, 0.1)).unwrap();
        });
        let result = received.recv_timeout(std::time::Duration::from_secs(2));
        drop(opening);
        worker.join().unwrap();
        result
            .expect("gain update waited for the device to open")
            .unwrap();
        let mics = registry.list_mics();
        assert_eq!(mics[0].gain, 0.1);

        assert!(registry.set_gain(1, 2.0).is_ok());
        let mics = registry.list_mics();
        assert_eq!(mics[0].gain, 2.0);
    }

    #[test]
    fn test_mic_color_uniqueness_and_defaulting() {
        let store = Store::open_in_memory().unwrap();
        let registry = MicRegistry::new(store, None);
        registry.update_devices(vec![
            AudioDeviceInfo {
                id: "dev-1".to_string(),
                name: "Mic 1".to_string(),
                display_name: "Mic 1".to_string(),
                default: true,
                max_channels: 2,
            },
            AudioDeviceInfo {
                id: "dev-2".to_string(),
                name: "Mic 2".to_string(),
                display_name: "Mic 2".to_string(),
                default: false,
                max_channels: 2,
            },
        ]);

        let r1 = MicRecord {
            number: 1,
            device_id: "dev-1".to_string(),
            device_name: "Mic 1".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("red".to_string()),
        };
        let r2 = MicRecord {
            number: 2,
            device_id: "dev-2".to_string(),
            device_name: "Mic 2".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 101,
            color: Some("blue".to_string()),
        };
        registry.store.upsert_mic(&r1).unwrap();
        registry.store.upsert_mic(&r2).unwrap();
        registry.inner.lock().configured.extend(vec![r1, r2]);
        registry.refresh_matching().unwrap();

        // Mic 1 cannot take blue because mic 2 uses it
        assert!(registry.set_color(1, MicColor::Blue).is_err());

        // Mic 1 can take green (unused)
        assert!(registry.set_color(1, MicColor::Green).is_ok());
        let mics = registry.list_mics();
        assert_eq!(mics[0].color, MicColor::Green);
    }

    #[test]
    fn concurrent_mic_changes_keep_inputs_unique_and_persisted() {
        let registry = MicRegistry::new(Store::open_in_memory().unwrap(), None);
        registry.update_devices(vec![AudioDeviceInfo {
            id: "usb".into(),
            name: "USB".into(),
            display_name: "USB".into(),
            default: true,
            max_channels: 3,
        }]);
        let registry = &registry;
        let start = &std::sync::Barrier::new(4);
        let mut numbers = std::thread::scope(|scope| {
            let adds = [1, 2, 1, 2].map(|channel| {
                scope.spawn(move || {
                    start.wait();
                    registry.add_mic("usb".into(), channel, None)
                })
            });
            adds.into_iter()
                .filter_map(|add| add.join().unwrap().ok())
                .collect::<Vec<_>>()
        });
        numbers.sort_unstable();
        assert_eq!(numbers, [1, 2]);

        let start = &std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let moves = [1, 2].map(|number| {
                scope.spawn(move || {
                    start.wait();
                    registry.set_input(number, "usb".into(), 3)
                })
            });
            let results = moves.map(|task| task.join().unwrap());
            assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        });
        let stored = registry.store.list_mics().unwrap();
        let inner = registry.inner.lock();
        assert_eq!(stored.len(), 2);
        assert_eq!(inner.configured.len(), 2);
        for mic in stored {
            assert!(inner.configured.iter().any(|m| m.number == mic.number
                && m.channel == mic.channel
                && m.color == mic.color));
        }
    }

    #[test]
    fn test_mic_set_input_moves_input_and_refuses_conflict() {
        let store = Store::open_in_memory().unwrap();
        let registry = MicRegistry::new(store, None);
        registry.update_devices(vec![
            AudioDeviceInfo {
                id: "dev-1".to_string(),
                name: "Mic 1".to_string(),
                display_name: "Mic 1".to_string(),
                default: true,
                max_channels: 2,
            },
            AudioDeviceInfo {
                id: "dev-2".to_string(),
                name: "Mic 2".to_string(),
                display_name: "Mic 2".to_string(),
                default: false,
                max_channels: 2,
            },
        ]);

        let r1 = MicRecord {
            number: 1,
            device_id: "dev-1".to_string(),
            device_name: "Mic 1".to_string(),
            channel: 1,
            gain: 1.5,
            created_at: 100,
            color: Some("cyan".to_string()),
        };
        let r2 = MicRecord {
            number: 2,
            device_id: "dev-2".to_string(),
            device_name: "Mic 2".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 101,
            color: Some("magenta".to_string()),
        };
        registry.store.upsert_mic(&r1).unwrap();
        registry.store.upsert_mic(&r2).unwrap();
        registry.inner.lock().configured.extend(vec![r1, r2]);
        registry.refresh_matching().unwrap();

        // Moving mic 1 to (dev-2, 1) is refused because mic 2 uses it
        assert!(registry.set_input(1, "dev-2".to_string(), 1).is_err());

        // Moving mic 1 to (dev-1, 2) succeeds
        assert!(registry.set_input(1, "dev-1".to_string(), 2).is_ok());

        // Verify mic 1 kept its number, color, and gain
        let mics = registry.list_mics();
        let mic1 = mics.iter().find(|m| m.number == 1).unwrap();
        assert_eq!(mic1.channel, 2);
        assert_eq!(mic1.device_id, "dev-1");
        assert_eq!(mic1.gain, 1.5);
        assert_eq!(mic1.color, MicColor::Cyan);
    }

    #[test]
    fn test_device_set_latency_calibrated_flag() {
        let store = Store::open_in_memory().unwrap();
        let registry = MicRegistry::new(store, None);
        registry.update_devices(vec![AudioDeviceInfo {
            id: "dev-1".to_string(),
            name: "Mic 1".to_string(),
            display_name: "Mic 1".to_string(),
            default: true,
            max_channels: 2,
        }]);

        let r1 = MicRecord {
            number: 1,
            device_id: "dev-1".to_string(),
            device_name: "Mic 1".to_string(),
            channel: 1,
            gain: 1.0,
            created_at: 100,
            color: Some("pink".to_string()),
        };
        registry.store.upsert_mic(&r1).unwrap();
        registry.inner.lock().configured.push(r1);
        registry.refresh_matching().unwrap();

        // Initially not calibrated
        let mics = registry.list_mics();
        assert!(!mics[0].calibrated);

        // Calibrated: Some(true)
        registry
            .set_device_latency("dev-1".to_string(), 30, Some(true))
            .unwrap();
        let mics = registry.list_mics();
        assert_eq!(mics[0].latency_ms, 30);
        assert!(mics[0].calibrated);

        // Calibrated: None preserves existing calibrated flag
        registry
            .set_device_latency("dev-1".to_string(), 45, None)
            .unwrap();
        let mics = registry.list_mics();
        assert_eq!(mics[0].latency_ms, 45);
        assert!(mics[0].calibrated);

        // Calibrated: Some(false)
        registry
            .set_device_latency("dev-1".to_string(), 20, Some(false))
            .unwrap();
        let mics = registry.list_mics();
        assert_eq!(mics[0].latency_ms, 20);
        assert!(!mics[0].calibrated);
    }

    #[test]
    fn test_free_inputs_listen_target_deserialization_and_covers_input() {
        // String "all"
        let target_all: MicListenTarget = serde_json::from_str("\"all\"").unwrap();
        assert!(target_all.covers_input("dev-1", 1, Some(1)));
        assert!(!target_all.covers_input("dev-1", 1, None));

        // Array of numbers [1, 2]
        let target_nums: MicListenTarget = serde_json::from_str("[1, 2]").unwrap();
        assert!(target_nums.covers_input("dev-1", 1, Some(1)));
        assert!(!target_nums.covers_input("dev-1", 1, Some(3)));
        assert!(!target_nums.covers_input("dev-1", 1, None));

        // Array of free input targets
        let json = r#"[{"device_id":"dev-a","channel":1},{"device_id":"dev-b","channel":2}]"#;
        let target_free: MicListenTarget = serde_json::from_str(json).unwrap();
        assert!(target_free.covers_input("dev-a", 1, None));
        assert!(target_free.covers_input("dev-b", 2, Some(1)));
        assert!(!target_free.covers_input("dev-a", 2, None));
        assert!(!target_free.covers_input("dev-c", 1, None));
    }

    #[test]
    fn page_load_rejects_pending_listen_requests() {
        let registry = MicRegistry::new(Store::open_in_memory().unwrap(), None);
        let request = || MicListenRequest {
            mics: MicListenTarget::Numbers(vec![]),
            mode: MicListenMode::Level,
            voice: false,
        };
        let old_generation = registry.lease_generation();
        registry.listen(request()).unwrap();

        registry.release_all();

        assert!(registry
            .listen_for_generation(request(), old_generation)
            .is_err());
        assert!(registry.inner.lock().leases.is_empty());
        let lease = registry.listen(request()).unwrap();
        assert!(registry.inner.lock().leases.contains_key(&lease));
        registry.release(&lease).unwrap();
    }

    #[test]
    fn test_free_inputs_lease_lifecycle_and_active_mics() {
        let store = Store::open_in_memory().unwrap();
        let registry = MicRegistry::new(store, None);

        // Initially no active streams
        assert!(registry.active_mic_numbers().is_empty());

        let free_inputs = vec![
            FreeInputTarget {
                device_id: "dev-a".to_string(),
                channel: 1,
            },
            FreeInputTarget {
                device_id: "dev-a".to_string(),
                channel: 2,
            },
            FreeInputTarget {
                device_id: "dev-b".to_string(),
                channel: 1,
            },
        ];

        let lease_id = registry
            .listen(MicListenRequest {
                mics: MicListenTarget::FreeInputs(free_inputs.clone()),
                mode: MicListenMode::Level,
                voice: false,
            })
            .unwrap();

        // Leases map has our lease
        {
            let inner = registry.inner.lock();
            assert!(inner.leases.contains_key(&lease_id));
        }

        // Release the lease
        registry.release(&lease_id).unwrap();

        // Leases map is empty
        {
            let inner = registry.inner.lock();
            assert!(!inner.leases.contains_key(&lease_id));
        }
        assert!(registry.active_mic_numbers().is_empty());
    }
}
