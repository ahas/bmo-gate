//! What the modules of the test harness share: a scratch store of a test's own, a stand-in unit on the loopback,
//! one whose connections go by a script, a stand-in agency the test stops and starts, and a port that refuses.

pub mod agency;
pub mod closed;
pub mod fake_agency;
pub mod scratch;
pub mod stub;
pub mod turns;
