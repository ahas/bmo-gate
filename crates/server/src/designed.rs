//! The relations the gate's own design needs, declared to the account service as it starts
//! (`docs/boundary-api.md`, 「The relations the gate declares」): the file `relations.toml` at the root, compiled into
//! the binary, read as `[[relation]]` lines and sent whole under the gate's key, and the key itself, the file the
//! deployment makes under the data root.

use std::path::Path;
use std::time::Duration;

use gate_ports::accounts::{Designed, HttpAccounts};
use serde::Deserialize;

/// The relations as the file at the root of the repository holds them.
pub const RELATIONS: &str = include_str!("../../../relations.toml");

/// The namespace the gate's objects, its declaration and its key stand under.
pub const NAMESPACE: &str = "gate";

/// How long the gate waits before it declares again while the account service does not answer.
pub const PAUSE: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
  #[serde(default)]
  relation: Vec<Designed>,
}

/// The relations of a `relations.toml`, each `[[relation]]` with its `subject`, `relation`, `object` and `why`. A line
/// missing one of them, or naming a field this reading does not know, is refused.
pub fn read_designed(text: &str) -> Result<Vec<Designed>, String> {
  toml::from_str::<File>(text)
    .map(|file| file.relation)
    .map_err(|why| format!("the relations do not read: {why}"))
}

/// The relations the gate's file holds.
pub fn designed() -> Result<Vec<Designed>, String> {
  read_designed(RELATIONS)
}

/// The key the gate calls under, read from the data root's `env/identity/gate.token`.
pub fn identity_key(data_root: &Path) -> Result<String, String> {
  let path = data_root.join("env/identity").join(format!("{NAMESPACE}.token"));
  let key = std::fs::read_to_string(&path)
    .map_err(|why| format!("the key {} is not read: {why}", path.display()))?;
  let key = key.trim();

  if key.is_empty() {
    return Err(format!("the key {} is empty", path.display()));
  }

  Ok(key.to_owned())
}

/// Declares the relations once the account service answers, asking again after `pause` while it does not, then ends.
/// A refusal, which asking again does not change, is said once on the standard error; the service goes on.
pub async fn keep_declared(accounts: HttpAccounts, pause: Duration) {
  let lines = match designed() {
    Ok(lines) => lines,
    Err(why) => {
      eprintln!("gate-server: the relations are not declared: {why}");
      return;
    }
  };

  loop {
    match accounts.declare(&lines).await {
      Ok(()) => return,
      Err(why)
        if why.unanswered() || matches!(&why, gate_ports::PortError::Refused { status: 500.., .. }) =>
      {
        tokio::time::sleep(pause).await;
      }
      Err(why) => {
        eprintln!("gate-server: the relations are not declared: {why}");
        return;
      }
    }
  }
}
