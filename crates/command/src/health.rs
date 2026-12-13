//! `bmo-gate health` (`docs/boundary-api.md`, 「Health」): the service the settings name asked whether it is
//! ready, at its own address under the gate's key, the deployment's check of a release it has just started.

use std::path::Path;

use bmo_gate_client::{Credentials, GateClient};
use gate_server::settings::Settings;

use crate::{Answered, Fault, credentials};

/// Whether the service the settings at `path` name answers ready.
pub async fn health(path: &Path) -> Answered {
  let settings =
    Settings::read(path).map_err(|why| Fault::failed(format!("the settings do not stand: {why}")))?;
  let gate = credentials(&settings)?;
  let ask = |client: GateClient| async move { client.health().await };
  let answered = match gate.call(&settings.address, ask).await {
    // A key is judged by the account service, and the deployment's check does not wait on that one answering.
    Err(failure) if failure.status() == Some(503) && gate.key.is_some() && gate.token.is_some() => {
      let token_alone = Credentials {
        token: gate.token.clone(),
        ..Credentials::default()
      };

      token_alone.call(&settings.address, ask).await
    }
    answered => answered,
  };
  let health = answered.map_err(|why| Fault::failed(format!("{}: {why}", settings.address)))?;

  if health.ready {
    Ok(vec![format!("ready, version {}", health.version)])
  } else {
    Err(Fault::failed(format!(
      "{} answers, version {}, and is not ready",
      settings.address, health.version
    )))
  }
}
