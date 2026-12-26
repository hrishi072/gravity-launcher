//! Install, update and remove Google Antigravity apps on Linux.
//!
//! Two processes use this crate. The CLI and the window run as the user and
//! call [`ops`]. The helper runs as root and calls [`helper`]. Code that root
//! executes must not trust anything the user process hands over; see
//! docs/THREAT.md.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod app;
pub mod archive;
pub mod digest;
pub mod doctor;
pub mod error;
pub mod feed;
pub mod helper;
pub mod launch;
pub mod net;
pub mod ops;
pub mod release;
pub mod store;

pub use app::{App, Arch};
pub use error::{Error, Result};
pub use release::{Release, ReleaseId};
