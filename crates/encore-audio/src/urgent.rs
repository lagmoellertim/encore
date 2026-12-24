//! Raises the calling thread's priority while it holds a lock the audio callback also takes.
//!
//! The callback has under 3 ms per buffer. A decoder or a vocal split that is put aside while it holds such a lock
//! makes the callback wait until the thread runs again, which is heard as a crackle.

/// The thread is urgent until this is dropped. Make it before taking the lock, so the lock is let go first.
pub(crate) struct Urgent {
    #[cfg(target_os = "macos")]
    before: libc::qos_class_t,
}

impl Urgent {
    #[cfg(target_os = "macos")]
    pub fn begin() -> Self {
        // SAFETY: the calls only read and change the calling thread, with valid pointers and
        // QoS constants.
        unsafe {
            let mut before = libc::qos_class_t::QOS_CLASS_DEFAULT;
            libc::pthread_get_qos_class_np(libc::pthread_self(), &mut before, &mut 0);
            libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
            Self { before }
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn begin() -> Self {
        Self {}
    }
}

#[cfg(target_os = "macos")]
impl Drop for Urgent {
    fn drop(&mut self) {
        use libc::qos_class_t::{QOS_CLASS_DEFAULT, QOS_CLASS_UNSPECIFIED};
        // "Unspecified" can be read but not set.
        let before = match self.before {
            QOS_CLASS_UNSPECIFIED => QOS_CLASS_DEFAULT,
            other => other,
        };
        // SAFETY: changes only the calling thread, with a valid QoS constant.
        unsafe {
            libc::pthread_set_qos_class_self_np(before, 0);
        }
    }
}
