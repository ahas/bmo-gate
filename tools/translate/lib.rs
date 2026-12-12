//! The translator's tool (`docs/api.md`, 「The tools a tool host places」): a call of `gate/translate` read from
//! what the tool host hands it, put to the gate's `POST /translations` at the address the record carries, under
//! agency's key and once more under the token the record carries where the key is refused, and the readings answered
//! as a tool result.

use std::collections::BTreeMap;
use std::path::Path;

use bmo_gate_client::{ClientFailure, Credentials, TranslationAsk};
use serde::Deserialize;
use serde_json::{Value, json};

/// The entry's full name.
pub const ENTRY: &str = "gate/translate";

/// The variable naming the gate's base address.
pub const ADDRESS: &str = "BMO_GATE_URL";

/// The variable holding the gate's token.
pub const TOKEN: &str = "BMO_GATE_TOKEN";

/// The variable naming a file that holds the gate's token.
pub const TOKEN_FILE: &str = "BMO_GATE_TOKEN_FILE";

/// The variable naming the data root, where the key of the tool's host stands.
pub const DATA_ROOT: &str = "BMO_DATA_DIR";

// The unit the tool runs as: its host is a process of agency's.
const HOST_NAMESPACE: &str = "agency";

/// What the tool host hands a call: the protocol, the kind with its fields, and the record it is made under. Every
/// field the tool does not read is passed over.
#[derive(Deserialize)]
struct Asked {
  protocol: u32,
  #[serde(flatten)]
  kind: Kind,
  #[serde(default)]
  session: Record,
}

/// The kinds the tool answers: a call alone, since it serves no resources and is no helper.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Kind {
  Call {
    entry: String,
    #[serde(default)]
    arguments: Value,
  },
}

/// The part of the session record the tool reads.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
  #[serde(default)]
  variables: BTreeMap<String, String>,
  #[serde(default)]
  owner_account: Option<String>,
}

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
  let asked: Asked =
    serde_json::from_str(asked).map_err(|error| format!("the call does not read: {error}"))?;

  if asked.protocol != 1 {
    return Err(format!("the call speaks protocol {}, and this tool speaks 1", asked.protocol));
  }

  let record = asked.session;
  let Kind::Call { entry, arguments } = asked.kind;

  if entry != ENTRY {
    return Err(format!("the call names {entry}, and this tool answers {ENTRY} alone"));
  }

  let arguments: Arguments = match serde_json::from_value(arguments) {
    Ok(arguments) => arguments,
    Err(error) => return Ok(refusal(format!("The arguments do not read: {error}."))),
  };
  let variable = |name: &str| {
    record
      .variables
      .get(name)
      .cloned()
      .or_else(|| environment(name))
      .filter(|value| !value.trim().is_empty())
  };

  let Some(address) = variable(ADDRESS) else {
    return Ok(refusal(format!("ERROR: the record names no gate address in {ADDRESS}.")));
  };
  let key =
    variable(DATA_ROOT).and_then(|root| Credentials::identity_key(Path::new(&root), HOST_NAMESPACE));
  let token = match (variable(TOKEN), variable(TOKEN_FILE)) {
    (Some(token), _) => Ok(token),
    (None, Some(file)) => match std::fs::read_to_string(&file) {
      Ok(token) if !token.trim().is_empty() => Ok(token.trim().to_owned()),
      Ok(_) => Err(format!("ERROR: the file {TOKEN_FILE} names holds no token.")),
      Err(error) => Err(format!("ERROR: the file {TOKEN_FILE} names could not be read: {error}.")),
    },
    (None, None) => Err(format!("ERROR: the record names no gate token in {TOKEN} or {TOKEN_FILE}.")),
  };
  let token = match token {
    Ok(token) => Some(token),
    Err(why) if key.is_none() => return Ok(refusal(why)),
    Err(_) => None,
  };
  let gate = Credentials {
    key,
    token,
    acting: record.owner_account.clone(),
  };

  let asked = TranslationAsk {
    language: arguments.language,
    originals: arguments.texts,
    note: None,
  };
  let asked = &asked;
  let translated = gate.call(&address, |client| async move { client.translate(asked).await }).await;

  Ok(match translated {
    Ok(readings) => {
      let structured = serde_json::to_value(&readings).map_err(|error| error.to_string())?;

      json!({
        "content": [{ "type": "text", "text": structured.to_string() }],
        "isError": false,
        "structuredContent": structured,
      })
    }
    Err(ClientFailure::Answered {
      status,
      answer,
      body,
    }) => refusal(match answer {
      Some(answer) => {
        format!("The gate refused the translation with {status} {}: {}", answer.code, answer.error)
      }
      None => format!("The gate refused the translation with {status}: {}", body.trim()),
    }),
    Err(failure) => refusal(format!("ERROR: {failure}.")),
  })
}

/// A tool result the model reads as a refusal.
fn refusal(text: String) -> Value {
  json!({
    "content": [{ "type": "text", "text": text }],
    "isError": true,
  })
}
