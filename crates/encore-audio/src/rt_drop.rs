use crate::engine::{DecodedPreviewSource, PreviewSlot, SongSession};
use crossbeam_channel::{bounded, Sender};
use std::sync::{Arc, OnceLock};

#[cfg(test)]
use std::thread::ThreadId;

pub enum Garbage {
    Slot(PreviewSlot),
    Source(Arc<DecodedPreviewSource>),
    Session(Arc<SongSession>),
    Samples(Vec<f32>),
}

#[cfg(test)]
type DropHook = Box<dyn Fn(ThreadId, &Garbage) + Send + Sync + 'static>;
#[cfg(test)]
static DROP_HOOK: parking_lot::Mutex<Option<DropHook>> = parking_lot::Mutex::new(None);

#[cfg(test)]
pub fn set_drop_hook<F: Fn(ThreadId, &Garbage) + Send + Sync + 'static>(hook: F) {
    *DROP_HOOK.lock() = Some(Box::new(hook));
}

#[cfg(test)]
pub fn clear_drop_hook() {
    *DROP_HOOK.lock() = None;
}

static SENDER: OnceLock<Sender<Garbage>> = OnceLock::new();

fn sender() -> &'static Sender<Garbage> {
    SENDER.get_or_init(|| {
        let (tx, rx) = bounded::<Garbage>(64);
        std::thread::Builder::new()
            .name("rt-drop-worker".to_string())
            .spawn(move || {
                while let Ok(item) = rx.recv() {
                    #[cfg(test)]
                    {
                        let thread_id = std::thread::current().id();
                        if let Some(ref hook) = *DROP_HOOK.lock() {
                            hook(thread_id, &item);
                        }
                    }
                    drop(item);
                }
            })
            .expect("Failed to spawn rt_drop worker thread");
        tx
    })
}

/// Initializes the rt_drop worker thread immediately.
/// Calling this multiple times or after first use is a safe no-op.
pub fn init() {
    let _ = sender();
}

/// Returns whether the rt_drop background worker thread has been initialized.
pub fn is_initialized() -> bool {
    SENDER.get().is_some()
}

/// Attempts to send an item to the background deallocation thread without blocking.
///
/// If the bounded channel is full, returns `Err(item)` so the real-time audio thread
/// can retain the item and retry on the next buffer, never deallocating inline.
#[allow(clippy::result_large_err)] // Returns ownership without allocating on the real-time audio thread.
pub fn try_drop(item: Garbage) -> Result<(), Garbage> {
    sender().try_send(item).map_err(|e| e.into_inner())
}
