//! The gate's contract in Rust (`docs/api.md`): every body and answer as a type, each call made on its routes,
//! and the OpenAPI document generated from those types. The server answers in these types, so the document, the server and the client never drift apart.

pub mod client;
pub mod keyed;
pub mod openapi;
pub mod types;

pub use client::{ClientFailure, GateClient};
pub use gate_codes::Code;
pub use keyed::Credentials;
pub use types::*;
