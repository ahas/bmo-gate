//! The gate's ports (`docs/boundary-api.md`, 「Calls the gate makes」): every call the gate makes on another
//! unit, each unit's declared by a trait the gate's code is written against and made by an HTTP client, so a
//! test hands the code a stand-in of its own.

pub mod accounts;
pub mod agency;
pub mod audience;
pub mod brain;
pub mod brain_rows;
pub mod http;
pub mod http_brain;
pub mod receiver;

pub use http::{Answer, Peer, PortError};
