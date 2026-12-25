//! The audio system the app talks to, and the devices it offers.
//!
//! On Linux there are three, tried in order: PipeWire, PulseAudio, ALSA. The first that works is kept for the life of
//! the app, because a mic is saved under the id its system gives it. Everywhere else there is one (CoreAudio, WASAPI).
//! All device lookups go through here, never through `cpal::default_host()`.

#[cfg(target_os = "linux")]
mod pipewire_graph;
#[cfg(target_os = "linux")]
mod pipewire_lib;

#[cfg(target_os = "linux")]
pub(crate) use linux::AudioHost;
#[cfg(not(target_os = "linux"))]
pub(crate) use single::AudioHost;

/// The buffer sizes, in frames, to ask `device` for before its default.
///
/// PulseAudio goes through a socket and can't refill 128 frames in time, which is audible as stutter. The others hand
/// over the device's own buffer.
pub(crate) fn preferred_buffer_frames(device: &cpal::Device) -> &'static [u32] {
    #[cfg(target_os = "linux")]
    if cpal::traits::DeviceTrait::id(device).is_ok_and(|id| id.host() == cpal::HostId::PulseAudio) {
        return &[512, 1024];
    }
    let _ = device;
    &[128, 256]
}

/// The sample rate the device runs at now, where a change goes unreported: on a Mac an open stream plays on at the old
/// one, such as the 16 kHz of Bluetooth headphones while their microphone is on. Windows ends the stream, and on Linux
/// the sound server converts.
pub(crate) fn unreported_rate(device: &cpal::Device) -> Option<u32> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let config = cpal::traits::DeviceTrait::default_output_config(device);
    config.ok().map(|c| c.sample_rate())
}

/// Whether a stream error means the stream is dead and has to be opened again. An xrun is a single glitch, and the
/// other two leave the stream running.
pub(crate) fn is_fatal_stream_error(error: &cpal::Error) -> bool {
    !matches!(
        error.kind(),
        cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied
    )
}

#[cfg(not(target_os = "linux"))]
mod single {
    use cpal::traits::HostTrait;

    /// The devices as they are now. Make one per lookup.
    pub struct AudioHost(cpal::Host);

    impl AudioHost {
        pub fn open() -> Self {
            Self(cpal::default_host())
        }

        pub fn default_output_device(&self) -> Option<cpal::Device> {
            self.0.default_output_device()
        }

        pub fn default_input_device(&self) -> Option<cpal::Device> {
            self.0.default_input_device()
        }

        /// The inputs a singer can use.
        pub fn input_devices(&self) -> Vec<cpal::Device> {
            self.0
                .input_devices()
                .map(Iterator::collect)
                .unwrap_or_default()
        }

        pub fn device_by_id(&self, id: &cpal::DeviceId) -> Option<cpal::Device> {
            self.0.device_by_id(id)
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::pipewire_graph::{self, Graph};
    use super::pipewire_lib;
    use cpal::traits::{DeviceTrait, HostTrait};
    use std::sync::{Arc, OnceLock};

    /// The devices as they are now. Make one per lookup: PipeWire's list doesn't change after it is made.
    pub enum AudioHost {
        /// `None` while the server can't be reached (it is restarting): no devices until it is back.
        PipeWire(Option<(cpal::Host, Graph)>),
        /// One host for the life of the app: each one keeps a server connection, and its lists are always current.
        PulseAudio(Arc<cpal::Host>),
        Alsa(cpal::Host),
    }

    enum Backend {
        PipeWire,
        PulseAudio(Arc<cpal::Host>),
        Alsa,
    }

    fn open_pipewire() -> Option<(cpal::Host, Graph)> {
        if !pipewire_lib::load() {
            return None;
        }
        let host = cpal::host_from_id(cpal::HostId::PipeWire).ok()?;
        Some((host, pipewire_graph::read()?))
    }

    fn backend() -> &'static Backend {
        static BACKEND: OnceLock<Backend> = OnceLock::new();
        BACKEND.get_or_init(|| {
            if open_pipewire().is_some() {
                tracing::info!("audio goes through PipeWire");
                return Backend::PipeWire;
            }
            // The device lists have to work too: the client can't read some servers' HDMI outputs.
            let pulse = cpal::host_from_id(cpal::HostId::PulseAudio)
                .ok()
                .filter(|h| h.default_output_device().is_some() && h.input_devices().is_ok());
            if let Some(host) = pulse {
                tracing::info!("audio goes through PulseAudio");
                return Backend::PulseAudio(Arc::new(host));
            }
            tracing::info!("audio goes through ALSA");
            Backend::Alsa
        })
    }

    impl AudioHost {
        pub fn open() -> Self {
            match backend() {
                Backend::PipeWire => Self::PipeWire(open_pipewire()),
                Backend::PulseAudio(host) => Self::PulseAudio(Arc::clone(host)),
                Backend::Alsa => Self::Alsa(
                    cpal::host_from_id(cpal::HostId::Alsa).expect("ALSA is always available"),
                ),
            }
        }

        fn host(&self) -> Option<&cpal::Host> {
            match self {
                Self::PipeWire(open) => open.as_ref().map(|(host, _)| host),
                Self::PulseAudio(host) => Some(host),
                Self::Alsa(host) => Some(host),
            }
        }

        /// The PipeWire node with this name. cpal's own PipeWire defaults are stand-ins without the device's name or
        /// channel count, so the defaults are looked up as the real nodes.
        fn node(host: &cpal::Host, name: Option<&str>) -> Option<cpal::Device> {
            let name = name?;
            host.devices()
                .ok()?
                .find(|d| d.id().is_ok_and(|id| id.id() == name))
        }

        pub fn default_output_device(&self) -> Option<cpal::Device> {
            match self {
                Self::PipeWire(open) => open
                    .as_ref()
                    .and_then(|(host, graph)| Self::node(host, graph.default_sink.as_deref())),
                _ => self.host()?.default_output_device(),
            }
        }

        pub fn default_input_device(&self) -> Option<cpal::Device> {
            match self {
                // The default source can be a monitor, which is not an input here.
                Self::PipeWire(open) => open.as_ref().and_then(|(host, graph)| {
                    let name = graph
                        .default_source
                        .as_deref()
                        .filter(|n| graph.sources.contains(*n));
                    Self::node(host, name)
                }),
                _ => self.host()?.default_input_device(),
            }
        }

        /// The inputs a singer can use: no monitors (what an output plays), other apps' streams or silent devices.
        pub fn input_devices(&self) -> Vec<cpal::Device> {
            let Some(devices) = self.host().and_then(|h| h.input_devices().ok()) else {
                return Vec::new();
            };
            devices
                .filter(|d| {
                    let Ok(id) = d.id() else { return false };
                    match self {
                        Self::PipeWire(Some((_, graph))) => graph.sources.contains(id.id()),
                        Self::PipeWire(None) => false,
                        Self::PulseAudio(_) => !id.id().ends_with(".monitor"),
                        Self::Alsa(_) => id.id() != "null",
                    }
                })
                .collect()
        }

        pub fn device_by_id(&self, id: &cpal::DeviceId) -> Option<cpal::Device> {
            self.host()?.device_by_id(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::traits::DeviceTrait;

    #[test]
    fn only_dead_streams_are_reopened() {
        for kind in [
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
        ] {
            assert!(!is_fatal_stream_error(&kind.into()), "{kind:?}");
        }
        for kind in [
            cpal::ErrorKind::DeviceNotAvailable,
            cpal::ErrorKind::StreamInvalidated,
        ] {
            assert!(is_fatal_stream_error(&kind.into()), "{kind:?}");
        }
    }

    /// Reads the device lists only; opens no stream. Passes on a machine without audio.
    #[test]
    fn listed_inputs_are_found_by_id() {
        let host = AudioHost::open();
        for device in host.input_devices() {
            let id = device.id().expect("a listed input has an id");
            assert!(host.device_by_id(&id).is_some(), "{id}");
            assert!(!id.id().ends_with(".monitor"), "{id} is a monitor");
        }
    }
}
