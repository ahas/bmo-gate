//! What the gate's tools share (`docs/api.md`, 「The tools a tool host places」): a call read from what the tool host
//! hands it, the gate's address the record carries, agency's key and the record's token behind it, and the tool
//! results a call is answered with.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bmo_gate_client::{ClientFailure, Credentials};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The variable naming the gate's base address.
pub const ADDRESS: &str = "BMO_GATE_URL";

/// The variable holding the gate's token.
pub const TOKEN: &str = "BMO_GATE_TOKEN";

/// The variable naming a file that holds the gate's token.
pub const TOKEN_FILE: &str = "BMO_GATE_TOKEN_FILE";

/// The variable naming the data root, where the key of the tool's host stands.
pub const DATA_ROOT: &str = "BMO_DATA_DIR";

// The unit a tool runs as: its host is a process of agency's.
const HOST_NAMESPACE: &str = "agency";

/// What the tool host hands a call: the protocol, the kind with its fields, and the record it is made under. Every
/// field a tool does not read is passed over.
#[derive(Deserialize)]
struct Asked {
  protocol: u32,
  #[serde(flatten)]
  kind: Kind,
  #[serde(default)]
  session: Record,
}

/// The kinds a tool answers: a call alone, since it serves no resources and is no helper.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Kind {
  Call {
    entry: String,
    #[serde(default)]
    arguments: Value,
  },
}

/// The part of the session record a tool reads.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
  #[serde(default)]
  variables: BTreeMap<String, String>,
  #[serde(default)]
  owner_account: Option<String>,
  #[serde(default)]
  labels: Labels,
}

#[derive(Default, Deserialize)]
struct Labels {
  #[serde(default)]
  place: Option<PathBuf>,
}

impl Record {
  /// A variable of the call: the record's, else what `environment` answers; a blank one is none.
  pub fn variable(&self, name: &str, environment: impl Fn(&str) -> Option<String>) -> Option<String> {
    self
      .variables
      .get(name)
      .cloned()
      .or_else(|| environment(name))
      .filter(|value| !value.trim().is_empty())
  }

  /// A variable of the send the call is made in: the one of the run the record's place names, none for a person's
  /// send, else what `variable` answers.
  pub fn run_variable(&self, name: &str, environment: impl Fn(&str) -> Option<String>) -> Option<String> {
    let placed = self.labels.place.as_ref().and_then(|place| {
      let run: Value = serde_json::from_str(&std::fs::read_to_string(place.join("run.json")).ok()?).ok()?;

      if run.get("person").and_then(Value::as_bool) == Some(true) {
        return None;
      }

      run.get("env")?.get(name)?.as_str().map(str::to_owned)
    });

    placed
      .filter(|value| !value.trim().is_empty())
      .or_else(|| self.variable(name, environment))
  }

  /// The gate's address and what the call presents to it, or the words the call is refused with: the key of the
  /// tool's host where the data root holds one, and the token the record carries, which may be missing where the
  /// key stands.
  pub fn gate(
    &self,
    environment: impl Fn(&str) -> Option<String>,
  ) -> Result<(String, Credentials), String> {
    let variable = |name: &str| self.variable(name, &environment);
    let Some(address) = variable(ADDRESS) else {
      return Err(format!("ERROR: the record names no gate address in {ADDRESS}."));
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
      Err(why) if key.is_none() => return Err(why),
      Err(_) => None,
    };

    Ok((
      address,
      Credentials {
        key,
        token,
        acting: self.owner_account.clone(),
      },
    ))
  }
}

/// One call as the tool host hands it.
pub struct Call {
  pub entry: String,
  pub arguments: Value,
  pub record: Record,
}

/// The call handed as `asked`; one that does not read, or of another protocol, is answered `Err` with why.
pub fn read(asked: &str) -> Result<Call, String> {
  let asked: Asked =
    serde_json::from_str(asked).map_err(|error| format!("the call does not read: {error}"))?;

  if asked.protocol != 1 {
    return Err(format!("the call speaks protocol {}, and this tool speaks 1", asked.protocol));
  }

  let Kind::Call { entry, arguments } = asked.kind;

  Ok(Call {
    entry,
    arguments,
    record: asked.session,
  })
}

/// The arguments read as an entry takes them, or the refusal of ones that do not read.
pub fn arguments<T: DeserializeOwned>(arguments: Value) -> Result<T, Value> {
  serde_json::from_value(arguments).map_err(|error| refusal(format!("The arguments do not read: {error}.")))
}

/// A tool result carrying what the gate answered.
pub fn result(structured: Value) -> Value {
  json!({
    "content": [{ "type": "text", "text": structured.to_string() }],
    "isError": false,
    "structuredContent": structured,
  })
}

/// A tool result the model reads as a refusal.
pub fn refusal(text: String) -> Value {
  json!({
    "content": [{ "type": "text", "text": text }],
    "isError": true,
  })
}

/// The refusal a call on the gate that failed is answered with, `what` naming the thing the gate refused.
pub fn failed(failure: ClientFailure, what: &str) -> Value {
  match failure {
    ClientFailure::Answered {
      status,
      answer,
      body,
      ..
    } => refusal(match answer {
      Some(answer) => format!("The gate refused {what} with {status} {}: {}", answer.code, answer.error),
      None => format!("The gate refused {what} with {status}: {}", body.trim()),
    }),
    failure => refusal(format!("ERROR: {failure}.")),
  }
}

/// A tool's executable: the call read from standard input, what `answer` makes of it printed, and an unclean end
/// with why where it makes nothing.
pub async fn serve(answer: impl AsyncFnOnce(&str) -> Result<Value, String>) -> ExitCode {
  let mut asked = String::new();

  if let Err(error) = std::io::stdin().read_to_string(&mut asked) {
    eprintln!("the call could not be read from standard input: {error}");

    return ExitCode::FAILURE;
  }

  match answer(&asked).await {
    Ok(result) => {
      println!("{result}");

      ExitCode::SUCCESS
    }
    Err(why) => {
      eprintln!("{why}");

      ExitCode::FAILURE
    }
  }
}
