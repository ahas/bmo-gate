//! The tools' calls under agency's key: the key presented first, one call under the gate's token where the gate
//! refuses the key 401 or 403, and no second call where it takes it.

use axum::http::Method;
use serde_json::{Value, json};

use crate::support::stub::Stub;

const KEY: &str = "agency-test-key";
const OLD: &str = "gate-test-token";

fn nothing(_: &str) -> Option<String> {
  None
}

fn call(entry: &str, arguments: &Value, variables: &Value, owner: Option<&str>) -> String {
  json!({
    "protocol": 1,
    "kind": "call",
    "entry": entry,
    "arguments": arguments,
    "session": { "holderName": "a-holder", "variables": variables, "ownerAccount": owner },
  })
  .to_string()
}

// A data root holding agency's key.
fn root() -> tempfile::TempDir {
  let root = tempfile::tempdir().unwrap();

  std::fs::create_dir_all(root.path().join("env/identity")).unwrap();
  std::fs::write(root.path().join("env/identity/agency.token"), format!("{KEY}\n")).unwrap();

  root
}

// The bearers the gate is asked under by each tool's one call, where it takes `only` and refuses any other.
async fn asked(only: &str, refusal: u16, token: Option<&str>) -> Vec<(Value, Vec<Option<String>>)> {
  let root = root();
  let readings = json!({ "readings": [] });
  let index = json!({ "groups": [] });
  let piece =
    json!({ "slug": "release", "group": "knowledge", "path": "knowledge/release.md", "text": "Whole." });
  let found = json!({ "entries": [] });
  let calls = [
    (gate_translate_tool::ENTRY, json!({ "language": "en", "texts": [] })),
    (gate_reference_tool::INDEX, json!({})),
    (gate_reference_tool::PIECE, json!({ "slug": "release", "group": "knowledge" })),
    (gate_reference_tool::SEARCH, json!({ "query": "release" })),
  ];
  let mut heard = Vec::new();

  for (entry, arguments) in calls {
    let gate = Stub::start().await;

    gate.admit_only(only, refusal);
    gate.answer(Method::POST, "/translations", 200, readings.clone());
    gate.answer(Method::GET, "/reference/index", 200, index.clone());
    gate.answer(Method::GET, "/reference/pieces/release", 200, piece.clone());
    gate.answer(Method::GET, "/reference/search", 200, found.clone());

    let mut variables = json!({
      "BMO_GATE_URL": gate.address,
      "BMO_DATA_DIR": root.path().display().to_string(),
      "BMO_RUN_AGENT": "agent-a",
      "BMO_RUN_CHAT": "-500",
    });

    if let Some(token) = token {
      variables["BMO_GATE_TOKEN"] = json!(token);
    }

    let asked = call(entry, &arguments, &variables, Some("7"));
    let answered = if entry == gate_translate_tool::ENTRY {
      gate_translate_tool::answer(&asked, nothing).await.unwrap()
    } else {
      gate_reference_tool::answer(&asked, nothing).await.unwrap()
    };

    assert!(
      gate.seen().iter().all(|seen| seen.header("Acting-Account").as_deref() == Some("7")),
      "{entry} names the person it acts for"
    );
    heard.push((answered, gate.bearers()));
  }

  heard
}

fn bearers(of: &[&str]) -> Vec<Option<String>> {
  of.iter().map(|bearer| Some((*bearer).to_owned())).collect()
}

#[tokio::test]
async fn a_key_the_gate_takes_makes_no_second_call() {
  for (answered, heard) in asked(KEY, 401, Some(OLD)).await {
    assert_eq!(answered["isError"], false, "{answered}");
    assert_eq!(heard, bearers(&[KEY]));
  }
}

#[tokio::test]
async fn a_key_the_gate_refuses_is_followed_by_one_call_under_its_token() {
  for refusal in [401, 403] {
    for (answered, heard) in asked(OLD, refusal, Some(OLD)).await {
      assert_eq!(answered["isError"], false, "{answered}");
      assert_eq!(heard, bearers(&[KEY, OLD]), "{refusal}");
    }
  }
}

#[tokio::test]
async fn a_token_the_gate_refuses_too_is_not_tried_again_and_no_token_leaves_the_key_alone() {
  for (answered, heard) in asked("another-token", 403, Some(OLD)).await {
    assert_eq!(answered["isError"], true);
    assert_eq!(heard, bearers(&[KEY, OLD]));
  }

  for (answered, heard) in asked("another-token", 401, None).await {
    assert_eq!(answered["isError"], true);
    assert_eq!(heard, bearers(&[KEY]));
  }
}

#[tokio::test]
async fn a_refusal_that_says_the_key_was_taken_is_not_called_again_under_the_token() {
  let root = root();
  let gate = Stub::start().await;

  gate.refuse_person(Method::POST, "/translations");

  let variables = json!({
    "BMO_GATE_URL": gate.address,
    "BMO_DATA_DIR": root.path().display().to_string(),
    "BMO_GATE_TOKEN": OLD,
  });
  let asked = call(
    gate_translate_tool::ENTRY,
    &json!({ "language": "en", "texts": [] }),
    &variables,
    Some("7"),
  );
  let answered = gate_translate_tool::answer(&asked, nothing).await.unwrap();

  assert_eq!(answered["isError"], true, "{answered}");
  assert_eq!(gate.bearers(), bearers(&[KEY]));
}
