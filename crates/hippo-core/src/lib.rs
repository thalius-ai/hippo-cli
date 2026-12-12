//! Shared core of the hippo CLI (and later the desktop apps): configuration,
//! sign-in through the Hippocampus authorization server, token storage and
//! a typed client for the public Hippocampus API (`/api/v1`).

pub mod ai;
pub mod api;
pub mod auth;
pub mod clouds;
pub mod config;
pub mod error;
pub mod store;

pub use api::Client;
pub use config::Settings;
pub use error::{Error, Result};
