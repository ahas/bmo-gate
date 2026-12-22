//! The fragment rows the brain's index lists (`docs/reference-selection.md`, 「The index an agent reads」): the rows a
//! turn's agent's own brain holds for a room.

use gate_ports::PortError;
use gate_ports::brain::{BrainKey, Fragment};

use crate::Reference;

/// The active rows of one kind the turn's agent's own brain, `key`, offers in the room, in the order the brain gives
/// them.
pub async fn rows(
  reference: &Reference,
  key: &BrainKey,
  chat_id: i64,
  kind: &str,
) -> Result<Vec<Fragment>, PortError> {
  let kinds = [kind.to_owned()];
  let rows = reference.brain.offered(key, chat_id, &kinds).await?;

  Ok(rows.into_iter().filter(|row| row.kind == kind).collect())
}
