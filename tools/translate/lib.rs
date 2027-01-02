//! The translator's tool (`docs/api.md`, 「The tools a tool host places」): a call of `gate/translate` read from
//! what the tool host hands it, put to the gate's `POST /translations` at the address the record carries, under
//! agency's key and once more under the token the record carries where the key is refused, and the readings answered
//! as a tool result.

use bmo_gate_client::TranslationAsk;
use gate_tool_call::{arguments, failed, read, refusal, result};
use serde::Deserialize;
use serde_json::Value;

pub use gate_tool_call::{ADDRESS, TOKEN, TOKEN_FILE};

/// The entry's full name.
pub const ENTRY: &str = "gate/translate";

/// The entry's arguments, as its input schema states them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
  language: String,
  texts: Vec<String>,
}

/// The tool result answering one call handed as `asked`, where `environment` reads the call's own environment.
/// A request that does not read, of another protocol, kind or entry, is answered `Err` with why, for the
/// executable to end unclean on.
pub async fn answer(asked: &str, environment: impl Fn(&str) -> Option<String>) -> Result<Value, String> {
  let call = read(asked)?;
  let entry = call.entry;

  if entry != ENTRY {
    return Err(format!("the call names {entry}, and this tool answers {ENTRY} alone"));
  }

  let arguments: Arguments = match arguments(call.arguments) {
    Ok(arguments) => arguments,
    Err(refused) => return Ok(refused),
  };
  let (address, gate) = match call.record.gate(environment) {
    Ok(gate) => gate,
    Err(why) => return Ok(refusal(why)),
  };

  let asked = TranslationAsk {
    language: arguments.language,
    originals: arguments.texts,
    note: None,
  };
  let asked = &asked;
  let translated = gate
    .call("translate", &address, |client| async move { client.translate(asked).await })
    .await;

  Ok(match translated {
    Ok(readings) => result(serde_json::to_value(&readings).map_err(|error| error.to_string())?),
    Err(failure) => failed(failure, "the translation"),
  })
}
