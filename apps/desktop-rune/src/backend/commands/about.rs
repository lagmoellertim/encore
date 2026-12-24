//! Settings › About: What's new, Licences and Credits (`crate::about`).

use crate::about::{self, AboutInfo, AboutState, Credits, Licences};

/// The version, the version Encore was just updated from (if it was), and the notes of every release.
pub fn about_info(state: &AboutState) -> AboutInfo {
    about::about_info(env!("CARGO_PKG_VERSION"), state.updated_from.clone())
}

/// Every component Encore is built from, by licence, with the licence texts.
pub fn about_licences() -> Licences {
    about::licences(None)
}

pub fn about_credits() -> Credits {
    about::credits()
}
