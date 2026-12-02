//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::NetgsmClient`], [`crate::NetgsmMessage`]) never depends on it.

mod channel;
mod command;
mod config;
mod provider;

pub use channel::Netgsm;
pub use config::NetgsmConfig;
pub use provider::NetgsmServiceProvider;
