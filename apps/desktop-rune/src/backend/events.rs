use crossbeam_channel::{unbounded, Receiver, Sender};
use encore_audio::{AudioOutputStateEvent, PlaybackState};
use encore_store::Settings;
use rune::Waker;
use std::sync::{Arc, Mutex};

use crate::calibration::{
    LatencyCalibrationClickEvent, LatencyCalibrationClickPlayedEvent, LatencyCalibrationResultEvent,
};
use crate::commands::library::LibraryScanProgressEvent;
use crate::commands::plugins::PluginsChangedEvent;
use crate::commands::stems::{StemsOverview, StemsSongChangedEvent};
use crate::commands::store::{
    DownloadsChangedEvent, SongAddedEvent, StoreCoversEvent, StoreSourcesChangedEvent,
};
pub use crate::gamepad::{PadButton, PadDeviceInfo, PadDevicesEvent, PadFamily, PadInputEvent};
use crate::mics::{InputDevicesChangedEvent, MicLevelsEvent, MicPitchEvent, MicsChangedEvent};
use crate::singing::{SingFrameEvent, SingLineEndEvent, SingScoreEvent};
use crate::updates::UpdateStatus;

/// Drop-in replacement for `tauri::AppHandle` inside the copied real backend modules.
pub type AppHandle = AppEvents;

/// Every event flowing from Rust background services (audio, mics, SDL3 gamepads, scanner,
/// singing, calibration, downloads, stems, plugins, updates) into the Rune UI.
#[derive(Debug, Clone)]
pub enum AppEvent {
    MicPitch(MicPitchEvent),
    MicLevels(MicLevelsEvent),
    MicsChanged(MicsChangedEvent),
    InputDevicesChanged(InputDevicesChangedEvent),
    LatencyCalibrationClickPlayed(LatencyCalibrationClickPlayedEvent),
    LatencyCalibrationClick(LatencyCalibrationClickEvent),
    LatencyCalibrationResult(LatencyCalibrationResultEvent),
    SingFrame(SingFrameEvent),
    SingScore(SingScoreEvent),
    SingLineEnd(SingLineEndEvent),
    PlaybackState(PlaybackState),
    AudioOutputState(AudioOutputStateEvent),
    SettingsChanged(Settings),
    LibraryScanProgress(LibraryScanProgressEvent),
    PadInput(PadInputEvent),
    PadDevices(PadDevicesEvent),
    PluginsChanged(PluginsChangedEvent),
    StoreSourcesChanged(StoreSourcesChangedEvent),
    StoreCovers(StoreCoversEvent),
    DownloadsChanged(DownloadsChangedEvent),
    SongAdded(SongAddedEvent),
    StemsOverview(StemsOverview),
    StemsSongChanged(StemsSongChangedEvent),
    UpdateStatus(UpdateStatus),
    StoreResults(Vec<crate::backend::StoreSongItem>),
    /// A page of the Library search's sources part.
    StorePage {
        seq: u64,
        first: bool,
        songs: Vec<encore_plugins::StoreSong>,
        /// Where the next page starts, when there is one.
        cursor: Option<String>,
        failed: bool,
    },
    /// The sample of the source song with this key plays.
    StorePreview {
        key: String,
    },
    CalibrationResult(String),
    VideoFrameReady,
    /// Work done off the UI thread hands its result back.
    Then(Then),
    Toast {
        message: String,
        kind: ToastKind,
    },
}

/// What to do on the UI thread once, with a result worked out elsewhere (`AppEvents::then`).
type ThenFn = Box<dyn FnOnce(&mut crate::app::EncoreApp) + Send>;
#[derive(Clone)]
pub struct Then(Arc<Mutex<Option<ThenFn>>>);

impl std::fmt::Debug for Then {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Then")
    }
}

impl Then {
    pub fn run(self, app: &mut crate::app::EncoreApp) {
        let act = self.0.lock().ok().and_then(|mut g| g.take());
        if let Some(act) = act {
            act(app);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// Replaces `tauri_specta::Event::emit` so real backend modules stay verbatim.
pub trait EmitEvent {
    fn emit(&self, app: &AppEvents) -> Result<(), ()>;
}

macro_rules! impl_emit {
    ($ty:ty, $variant:path) => {
        impl EmitEvent for $ty {
            fn emit(&self, app: &AppEvents) -> Result<(), ()> {
                app.emit($variant(self.clone()));
                Ok(())
            }
        }
    };
}

impl_emit!(MicPitchEvent, AppEvent::MicPitch);
impl_emit!(MicLevelsEvent, AppEvent::MicLevels);
impl_emit!(MicsChangedEvent, AppEvent::MicsChanged);
impl_emit!(InputDevicesChangedEvent, AppEvent::InputDevicesChanged);
impl_emit!(
    LatencyCalibrationClickPlayedEvent,
    AppEvent::LatencyCalibrationClickPlayed
);
impl_emit!(
    LatencyCalibrationClickEvent,
    AppEvent::LatencyCalibrationClick
);
impl_emit!(
    LatencyCalibrationResultEvent,
    AppEvent::LatencyCalibrationResult
);
impl_emit!(SingFrameEvent, AppEvent::SingFrame);
impl_emit!(SingScoreEvent, AppEvent::SingScore);
impl_emit!(SingLineEndEvent, AppEvent::SingLineEnd);
impl_emit!(PlaybackState, AppEvent::PlaybackState);
impl_emit!(AudioOutputStateEvent, AppEvent::AudioOutputState);
impl_emit!(Settings, AppEvent::SettingsChanged);
impl_emit!(LibraryScanProgressEvent, AppEvent::LibraryScanProgress);
impl_emit!(PadInputEvent, AppEvent::PadInput);
impl_emit!(PadDevicesEvent, AppEvent::PadDevices);
impl_emit!(PluginsChangedEvent, AppEvent::PluginsChanged);
impl_emit!(StoreSourcesChangedEvent, AppEvent::StoreSourcesChanged);
impl_emit!(StoreCoversEvent, AppEvent::StoreCovers);
impl_emit!(DownloadsChangedEvent, AppEvent::DownloadsChanged);
impl_emit!(SongAddedEvent, AppEvent::SongAdded);
impl_emit!(StemsOverview, AppEvent::StemsOverview);
impl_emit!(StemsSongChangedEvent, AppEvent::StemsSongChanged);
impl_emit!(UpdateStatus, AppEvent::UpdateStatus);

/// In-process event bus backed by a lock-free channel + `rune::Waker`.
/// Calling `emit` from any audio/gamepad/scanner thread wakes the Rune window immediately.
#[derive(Clone)]
pub struct AppEvents {
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    waker: Arc<Mutex<Option<Waker>>>,
    state: Arc<Mutex<Option<crate::state::AppState>>>,
}

impl Default for AppEvents {
    fn default() -> Self {
        Self::new()
    }
}

impl AppEvents {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        Self {
            tx,
            rx,
            waker: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach_state(&self, state: crate::state::AppState) {
        if let Ok(mut guard) = self.state.lock() {
            *guard = Some(state);
        }
    }

    /// Mimics `tauri::Manager::state::<AppState>()` for backend background tasks.
    pub fn state(&self) -> crate::state::AppState {
        self.state
            .lock()
            .expect("AppEvents state lock poisoned")
            .clone()
            .expect("AppEvents::attach_state was not called")
    }

    pub fn set_waker(&self, waker: Waker) {
        if let Ok(mut guard) = self.waker.lock() {
            *guard = Some(waker);
        }
    }

    pub fn emit(&self, event: AppEvent) {
        let _ = self.tx.send(event);
        if let Ok(guard) = self.waker.lock() {
            if let Some(waker) = guard.as_ref() {
                waker();
            }
        }
    }

    /// Runs `act` on the UI thread at its next turn.
    pub fn then(&self, act: impl FnOnce(&mut crate::app::EncoreApp) + Send + 'static) {
        self.emit(AppEvent::Then(Then(Arc::new(Mutex::new(Some(Box::new(
            act,
        )))))));
    }

    pub fn drain(&self) -> Vec<AppEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}
