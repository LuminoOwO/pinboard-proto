//! Boards, pins, folders and lines: the data behind pinboard-proto.
//!
//! Every board is a folder with a `board.json` and an `assets/` folder for
//! pictures, under one data folder that the app, the `pin` command and the MCP
//! server all share:
//!
//! ```text
//! <data>/boards/<board-id>/board.json
//! <data>/boards/<board-id>/assets/<picture>
//! <data>/config.json            (which board is the default)
//! ```
//!
//! `<data>` is `$PINBOARD_DIR` if set, else the system's data folder +
//! `pinboard` (Linux: `~/.local/share/pinboard`). Every change goes through
//! [`Store::update`], which takes a file lock, so the app, the CLI and Claude
//! can all write at the same time without losing each other's changes.

mod model;
pub mod ops;
mod store;

pub use model::*;
pub use store::*;

use std::fmt;

/// Something went wrong; the message is meant for people.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error(format!("board file: {e}"))
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error(msg.into()))
}

/// Milliseconds since 1970.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
