//! Platform-independent logic for ActiveScreen.
//!
//! Everything in this crate is pure and unit-testable on any OS. Win32 calls
//! live in the `activescreen` binary crate.

pub mod config;
pub mod keys;
pub mod layout;
pub mod log_rotate;
pub mod mru;
