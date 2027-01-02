//! A call under the calling unit's key first, and once more under the gate's token where the gate refuses the key,
//! being still a release that knows only its token. The second answer stands.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::client::{ClientFailure, GateClient};

// The calls said to have been made again under the old token, each said once a process.
static SAID: Mutex<BTreeSet<(&'static str, u16)>> = Mutex::new(BTreeSet::new());

/// What a calling unit presents: its key where the data root holds one, the gate's token behind it, and the person
/// the call acts for.
#[derive(Default)]
pub struct Credentials {
  pub key: Option<String>,
  pub token: Option<String>,
  pub acting: Option<String>,
}

impl Credentials {
  /// The key `env/identity/<namespace>.token` of the data root holds, none where it holds none.
  pub fn identity_key(data_root: &Path, namespace: &str) -> Option<String> {
    let file = data_root.join("env/identity").join(format!("{namespace}.token"));

    std::fs::read_to_string(file)
      .ok()
      .map(|key| key.trim().to_owned())
      .filter(|key| !key.is_empty())
  }

  /// `call` made of the gate at `base` under the key, and once more under the token where the gate refuses the key
  /// (`ClientFailure::refused_key`); under the token alone where there is no key. Never a third try. `name` is what
  /// the retry's line calls it.
  pub async fn call<T, F>(
    &self,
    name: &'static str,
    base: &str,
    call: impl Fn(GateClient) -> F,
  ) -> Result<T, ClientFailure>
  where
    F: Future<Output = Result<T, ClientFailure>>,
  {
    let client =
      |bearer: &str| GateClient::new(base, bearer).map(|client| client.acting_for(self.acting.as_deref()));
    let first = self.key.as_deref().or(self.token.as_deref()).unwrap_or_default();
    let answered = call(client(first)?).await;
    let refused = answered.as_ref().err().and_then(ClientFailure::refused_key);

    match (&self.key, &self.token, refused) {
      (Some(key), Some(token), Some(status)) if key != token => {
        if SAID.lock().unwrap_or_else(PoisonError::into_inner).insert((name, status)) {
          eprintln!("the gate refused the key with {status} for {name}, retried under the old token");
        }

        call(client(token)?).await
      }
      _ => answered,
    }
  }
}
