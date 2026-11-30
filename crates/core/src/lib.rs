//! Core of delulu_vpn: domain model, link parsing and sing-box config generation.
//!
//! This crate is UI- and privilege-agnostic: it is used by the Tauri backend,
//! the privileged daemon and the CLI.

pub mod config;
pub mod error;
pub mod model;
pub mod store;
pub mod vless;

pub use error::{Error, Result};
