//! NetGSM SMS notifications for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`NetgsmClient`], [`NetgsmMessage`], [`PhoneNumber`], [`Error`]) does not
//!   depend on any framework and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`NetgsmServiceProvider`], the `netgsm` notification channel and the
//!   `netgsm:test` command.
//!
//! The password is never logged, and message texts are never logged.

mod client;
mod error;
mod message;
pub mod messages;
mod phone;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{Balance, BalanceEntry, ClientConfig, DEFAULT_API_URL, NetgsmClient, SendReceipt};
pub use error::{ApiError, ChannelError, Endpoint, Error, Result};
pub use message::{Encoding, NetgsmMessage, SendOptions, UnknownEncoding};
pub use phone::{PhoneError, PhoneNumber, normalize as normalize_phone};

#[cfg(feature = "laravel")]
pub use integration::{Netgsm, NetgsmConfig, NetgsmServiceProvider};
