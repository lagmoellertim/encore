use crate::backend::events::AppEvents;
use crate::updates::{check_updates_noop, UpdateStatus};

pub fn updates_status() -> UpdateStatus {
    UpdateStatus::Idle
}

pub fn updates_check(app: &AppEvents) -> UpdateStatus {
    check_updates_noop(app)
}
