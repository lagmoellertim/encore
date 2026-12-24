//! Settings › About: What's new, Licences and Credits (`crate::about`).

use crate::about::{self, Credits, Licences};

/// Every component Encore is built from, by licence, with the licence texts.
pub fn about_licences() -> Licences {
    about::licences(None)
}

pub fn about_credits() -> Credits {
    about::credits()
}
