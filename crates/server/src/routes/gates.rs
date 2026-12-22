//! Gates (`docs/api.md`, 「Gates」): the gate order, which holds no gate, so a gate named by any route is refused
//! `no-gate`; and a companion's options copied.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use bmo_gate_client::{Gate, GateOptionChange, OptionsCopied, Page};
use gate_codes::Code;
use gate_policy::fill_marks;
use gate_store::records::now;
use gate_words::options::NOT_GATE;

use crate::App;
use crate::answer::{Answered, Body, Refused};

pub async fn gates() -> Json<Page<Gate>> {
  Json(Page::of(Vec::new(), false))
}

fn not_gate(key: &str) -> Refused {
  Refused::new(Code::NoGate, fill_marks(NOT_GATE, &[("key", key)]))
}

pub async fn options(Path(gate_name): Path<String>) -> Refused {
  not_gate(&gate_name)
}

pub async fn change(Path(gate_name): Path<String>, Body(_): Body<GateOptionChange>) -> Refused {
  not_gate(&gate_name)
}

pub async fn change_for(
  Path((gate_name, _)): Path<(String, String)>,
  Body(_): Body<GateOptionChange>,
) -> Refused {
  not_gate(&gate_name)
}

pub async fn copy(
  State(app): State<Arc<App>>,
  Body(copied): Body<OptionsCopied>,
) -> Answered<StatusCode> {
  gate_store::options::copy(&app.stages.db, &copied.agent_name, &copied.from_agent_name, now())
    .await
    .map_err(Refused::database)?;

  Ok(StatusCode::NO_CONTENT)
}

/// The refusal of a run or a trial of the gate named.
pub fn no_gate(name: &str) -> Refused {
  Refused::new(Code::NoGate, format!("{name} is no gate of the gate order"))
}
