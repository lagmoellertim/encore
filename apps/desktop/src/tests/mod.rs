//! Encore run by its tests: the whole app, drawn and driven with keys, pad and mouse, without a window.
//!
//! [`Screen::demo`] shows the made-up songs of the scenes and touches nothing outside; [`own`] runs a test in a
//! process of its own, with the real backend on folders of its own.

mod mics;
mod motion;
mod own;
mod plugins;
mod rounds;
mod rules;
mod sessions;
mod support;
mod trackpad;
mod walks;

pub use own::Home;
pub use support::*;
