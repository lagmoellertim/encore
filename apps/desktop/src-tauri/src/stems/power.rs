//! Cross-platform battery / power detection for pausing background stem splitting on battery
//! Battery/AC detection. Desktops have no battery and report `has_battery = false, on_battery = false`.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

/// How often the stems worker polls battery status when idle or between chunks. Short enough that
/// plugging in or out shows on the Vocal splitting page within a few seconds.
pub const BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Snapshot of the machine's battery / AC power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PowerStatus {
    /// True when the machine has at least one battery (laptop / handheld). False on desktops.
    pub has_battery: bool,
    /// True when running on battery power (discharging). Always false when `!has_battery`.
    pub on_battery: bool,
}

/// Source of [`PowerStatus`] samples, abstracted for deterministic tests.
pub trait PowerMonitor: Send + Sync {
    fn sample(&self) -> PowerStatus;
}

/// Real cross-platform battery monitor backed by `starship-battery` (macOS, Windows, Linux).
#[derive(Debug, Default)]
pub struct SystemPowerMonitor;

impl PowerMonitor for SystemPowerMonitor {
    fn sample(&self) -> PowerStatus {
        let manager = match starship_battery::Manager::new() {
            Ok(m) => m,
            Err(err) => {
                tracing::debug!(error = %err, "battery manager unavailable; treating machine as desktop");
                return PowerStatus::default();
            }
        };

        let batteries = match manager.batteries() {
            Ok(b) => b,
            Err(err) => {
                tracing::debug!(error = %err, "battery enumeration failed; treating machine as desktop");
                return PowerStatus::default();
            }
        };

        let mut has_battery = false;
        let mut on_battery = false;

        for battery in batteries {
            match battery {
                Ok(b) => {
                    has_battery = true;
                    if b.state() == starship_battery::State::Discharging {
                        on_battery = true;
                    }
                }
                Err(err) => {
                    tracing::debug!(error = %err, "skipping unreadable battery entry");
                }
            }
        }

        PowerStatus {
            has_battery,
            on_battery: has_battery && on_battery,
        }
    }
}

/// Controllable [`PowerMonitor`] for unit and integration tests.
#[derive(Debug, Clone)]
pub struct MockPowerMonitor {
    status: Arc<Mutex<PowerStatus>>,
}

impl MockPowerMonitor {
    pub fn new(status: PowerStatus) -> Self {
        Self {
            status: Arc::new(Mutex::new(status)),
        }
    }

    pub fn desktop() -> Self {
        Self::new(PowerStatus {
            has_battery: false,
            on_battery: false,
        })
    }

    pub fn laptop(on_battery: bool) -> Self {
        Self::new(PowerStatus {
            has_battery: true,
            on_battery,
        })
    }

    pub fn set(&self, status: PowerStatus) {
        *self.status.lock() = status;
    }

    pub fn set_on_battery(&self, on_battery: bool) {
        let mut guard = self.status.lock();
        guard.has_battery = true;
        guard.on_battery = on_battery;
    }
}

impl PowerMonitor for MockPowerMonitor {
    fn sample(&self) -> PowerStatus {
        *self.status.lock()
    }
}
