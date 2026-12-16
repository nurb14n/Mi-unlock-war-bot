//! Client dan parser API Mi Community untuk pengajuan unlock bootloader.
//!
//! Endpoint ada di [`config`], pemetaan respons di [`parsers`], dan pembungkus
//! HTTP di [`client`]. Parser sengaja tidak melakukan I/O agar mudah diuji.

pub mod client;
pub mod config;
pub mod error;
pub mod parsers;

pub use client::MiCommunityClient;
pub use config::{APPLY_URL, INFO_URL, STATE_URL};
pub use error::{Error, Result};
pub use parsers::{
    API_ERROR, InfoOutcome, ParsedResult, apply, apply_code, check_code_response, info, state,
    state_code,
};
