//! Gate runs (`docs/api.md`, 「Runs」): no gate stands, so a run of any name is refused `no-gate`.

use axum::extract::Path;
use bmo_gate_client::StageRunAsk;

use crate::answer::{Body, Refused};
use crate::routes::gates::no_gate;

pub async fn run(Path(gate_name): Path<String>, Body(_): Body<StageRunAsk>) -> Refused {
  no_gate(&gate_name)
}
