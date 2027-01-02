//! The brain's index tool answering calls against a stand-in gate: the index for the turn's room and session, a
//! piece by its slug and group, a search with its limit, each for the agent the record names, and a call whose record
//! names no agent, or no room where the call names none, refused.

use axum::http::Method;
use gate_reference_tool::{ADDRESS, INDEX, PIECE, SEARCH, TOKEN, answer};
use serde_json::{Value, json};

use crate::support::stub::Stub;

fn call(entry: &str, arguments: Value, variables: Value) -> String {
  json!({
    "protocol": 1,
    "kind": "call",
    "entry": entry,
    "arguments": arguments,
    "session": { "holderName": "a-holder", "namespaces": ["gate"], "capabilities": ["gate.reference"], "grants": [], "variables": variables },
  })
  .to_string()
}

fn nothing(_: &str) -> Option<String> {
  None
}

#[tokio::test]
async fn the_index_a_piece_and_a_search_go_to_the_gate_for_the_turns_room_and_session() {
  let gate = Stub::start().await;
  let index = json!({ "groups": [{ "group": "knowledge", "unread": 1, "hint": null, "entries": [
    { "slug": "release", "holds": "How a release goes out", "readWhen": "needed when releasing", "path": "knowledge/release.md" }
  ] }] });
  let piece = json!({ "slug": "release", "group": "knowledge", "path": "knowledge/release.md", "text": "The whole piece." });
  let found = json!({ "entries": [{ "slug": "release", "group": "knowledge", "holds": "How a release goes out", "readWhen": null }] });

  gate.answer(Method::GET, "/reference/index", 200, index.clone());
  gate.answer(Method::GET, "/reference/pieces/release", 200, piece.clone());
  gate.answer(Method::GET, "/reference/search", 200, found.clone());

  let variables = json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "-500", "BMO_RUN_SESSION": "session-a" });
  let result = answer(&call(INDEX, json!({}), variables.clone()), nothing).await.unwrap();

  assert_eq!(result["isError"], false);
  let mut listed = index.clone();
  listed["groups"][0]["total"] = json!(1);
  listed["groups"][0]["more"] = Value::Null;

  assert_eq!(result["structuredContent"], listed);

  let result = answer(
    &call(PIECE, json!({ "slug": "release", "group": "knowledge" }), variables.clone()),
    nothing,
  )
  .await
  .unwrap();

  assert_eq!(result["structuredContent"], piece);

  let result = answer(&call(SEARCH, json!({ "query": "release", "limit": 3 }), variables), nothing)
    .await
    .unwrap();

  assert_eq!(result["structuredContent"], found);

  let asked = gate.one("/reference/index");
  let query = asked.query.clone().unwrap_or_default();

  assert_eq!(asked.bearer().as_deref(), Some("a-token"));
  assert!(
    query.contains("room=-500") && query.contains("session=session-a") && query.contains("agent=agent-a"),
    "{query}"
  );
  assert!(
    gate
      .one("/reference/pieces/release")
      .query
      .unwrap_or_default()
      .contains("group=knowledge")
  );
  assert!(gate.one("/reference/search").query.unwrap_or_default().contains("limit=3"));
}

#[tokio::test]
async fn a_call_whose_record_names_no_agent_or_no_room_is_refused() {
  let gate = Stub::start().await;

  for variables in [
    json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": "agent-a" }),
    json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_CHAT": "-500" }),
    json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": " ", "BMO_RUN_CHAT": "-500" }),
  ] {
    for (entry, arguments) in [
      (INDEX, json!({})),
      (PIECE, json!({ "slug": "release", "group": "knowledge" })),
      (SEARCH, json!({ "query": "release" })),
    ] {
      let result = answer(&call(entry, arguments, variables.clone()), nothing).await.unwrap();

      assert_eq!(result["isError"], true, "{entry} {variables}");
    }
  }

  assert!(gate.seen().is_empty(), "nothing went to the gate");
  assert!(answer(&call("gate/other", json!({}), json!({})), nothing).await.is_err());
}

#[tokio::test]
async fn a_call_for_another_room_than_the_turns_says_so_to_the_gate() {
  let gate = Stub::start().await;

  gate.answer(Method::GET, "/reference/index", 200, json!({ "groups": [] }));

  for (room, arguments) in [
    (Some("-500"), json!({})),
    (Some("-500"), json!({ "room": -500 })),
    (Some("-500"), json!({ "room": -600 })),
    (None, json!({ "room": -600 })),
  ] {
    let mut variables = json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": "agent-a" });

    if let Some(room) = room {
      variables["BMO_RUN_CHAT"] = json!(room);
    }

    answer(&call(INDEX, arguments, variables), nothing).await.unwrap();
  }

  let elsewhere: Vec<bool> = gate
    .seen()
    .into_iter()
    .map(|seen| seen.query.unwrap_or_default().contains("elsewhere=true"))
    .collect();

  assert_eq!(elsewhere, [false, false, true, true]);
}

// A call as the tool host hands it for a resident program: no run name among the variables, the run in its place.
fn placed(entry: &str, arguments: Value, address: &str, run: &Value) -> (tempfile::TempDir, String) {
  let place = tempfile::tempdir().unwrap();

  std::fs::write(place.path().join("run.json"), run.to_string()).unwrap();

  let asked = json!({
    "protocol": 1,
    "kind": "call",
    "entry": entry,
    "arguments": arguments,
    "session": {
      "holderName": "a-holder",
      "variables": { "BMO_GATE_URL": address, "BMO_GATE_TOKEN": "a-token" },
      "labels": { "place": place.path() },
    },
  })
  .to_string();

  (place, asked)
}

fn calls() -> [(&'static str, Value); 3] {
  [
    (INDEX, json!({})),
    (PIECE, json!({ "slug": "release", "group": "knowledge" })),
    (SEARCH, json!({ "query": "release" })),
  ]
}

#[tokio::test]
async fn the_agent_room_and_session_are_read_from_the_run_in_the_records_place() {
  let gate = Stub::start().await;

  gate.answer(Method::GET, "/reference/index", 200, json!({ "groups": [] }));
  gate.answer(
    Method::GET,
    "/reference/pieces/release",
    200,
    json!({ "slug": "release", "group": "knowledge", "path": "knowledge/release.md", "text": "Whole." }),
  );
  gate.answer(Method::GET, "/reference/search", 200, json!({ "entries": [] }));

  let run = json!({ "person": false, "env": {
    "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "-500", "BMO_RUN_SESSION": "session-a"
  } });

  for (entry, arguments) in calls() {
    let (_place, asked) = placed(entry, arguments, &gate.address, &run);
    let result = answer(&asked, nothing).await.unwrap();

    assert_eq!(result["isError"], false, "{result}");
  }

  for path in ["/reference/index", "/reference/pieces/release", "/reference/search"] {
    let query = gate.one(path).query.clone().unwrap_or_default();

    assert!(query.contains("agent=agent-a") && query.contains("room=-500"), "{path} {query}");
    assert_eq!(query.contains("session=session-a"), path != "/reference/search", "{path} {query}");
  }
}

#[tokio::test]
async fn a_persons_run_and_a_run_in_no_room_are_refused() {
  let gate = Stub::start().await;

  for run in [
    json!({ "person": true, "env": { "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "-500" } }),
    json!({ "person": false, "env": { "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "0" } }),
  ] {
    for (entry, arguments) in calls() {
      let (_place, asked) = placed(entry, arguments, &gate.address, &run);
      let result = answer(&asked, nothing).await.unwrap();

      assert_eq!(result["isError"], true, "{entry} {run}");
    }
  }

  assert!(gate.seen().is_empty(), "nothing went to the gate");
}

// The most characters of an index as printed: under the 30,000 a shell shows whole.
const MOST: usize = 28_000;

// A group of the gate's index holding `count` entries, each far longer than a listed line.
fn long_group(name: &str, count: usize) -> Value {
  let entries: Vec<Value> = (0..count)
    .map(|at| {
      let text = "a \"quoted\" line\n".repeat(if at % 50 == 0 { 400 } else { 20 });

      json!({ "slug": format!("{name}-{at}"), "holds": text, "readWhen": text, "path": format!("{name}/{at}.md") })
    })
    .collect();

  json!({ "group": name, "unread": count, "hint": null, "entries": entries })
}

async fn listed(gate: &Stub, arguments: Value) -> Value {
  let variables =
    json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "-500" });
  let result = answer(&call(INDEX, arguments, variables), nothing).await.unwrap();

  assert_eq!(result["isError"], false, "{result}");
  // Measured indented, as `bmo use` prints it.
  let printed = serde_json::to_string_pretty(&result["structuredContent"]).unwrap();

  assert!(printed.chars().count() <= MOST, "{}", printed.chars().count());

  result["structuredContent"].clone()
}

#[tokio::test]
async fn an_index_of_any_size_is_answered_within_the_bound_with_every_group_and_what_is_left() {
  let gate = Stub::start().await;
  let sizes = [
    ("system-documents", 2),
    ("situation-rules", 2_000),
    ("knowledge", 30),
    ("people", 0),
    ("room-memories", 5_000),
    ("organisation", 1),
    ("shared", 300),
    ("service-instructions", 60),
  ];
  let groups: Vec<Value> = sizes.iter().map(|(name, count)| long_group(name, *count)).collect();

  gate.answer(Method::GET, "/reference/index", 200, json!({ "groups": groups }));

  let index = listed(&gate, json!({})).await;
  let answered = index["groups"].as_array().unwrap();

  assert_eq!(answered.len(), sizes.len());

  for (group, (name, count)) in answered.iter().zip(sizes) {
    let given = group["entries"].as_array().unwrap().len();
    let left = group["more"]["left"].as_u64().unwrap_or(0) as usize;

    assert_eq!((group["group"].as_str(), given + left), (Some(name), count), "{group}");

    if left > 0 {
      assert_eq!(group["more"]["readOn"], json!({ "group": name, "from": given }));
    }
  }

  assert_eq!(answered[0]["more"], Value::Null, "a short group stands whole");
}

#[tokio::test]
async fn a_group_is_read_on_to_its_end_by_what_each_answer_says() {
  let gate = Stub::start().await;

  gate.answer(
    Method::GET,
    "/reference/index",
    200,
    json!({ "groups": [long_group("room-memories", 200)] }),
  );

  let mut arguments = json!({ "group": "room-memories", "room": -600 });
  let mut slugs = vec![];

  loop {
    let index = listed(&gate, arguments).await;
    let group = &index["groups"][0];

    slugs.extend(
      group["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["slug"].as_str().unwrap().to_owned()),
    );

    if group["more"].is_null() {
      break;
    }

    arguments = group["more"]["readOn"].clone();
    assert_eq!(arguments["room"], -600);
    assert_eq!(arguments["from"], slugs.len(), "the read moves on");
  }

  assert_eq!(slugs, (0..200).map(|at| format!("room-memories-{at}")).collect::<Vec<_>>());
  assert!(
    gate.seen().iter().all(|seen| seen
      .query
      .as_deref()
      .unwrap_or_default()
      .contains("group=room-memories"))
  );

  let asked = gate.seen().len();
  let variables =
    json!({ ADDRESS: gate.address, TOKEN: "a-token", "BMO_RUN_AGENT": "agent-a", "BMO_RUN_CHAT": "-500" });
  let result = answer(&call(INDEX, json!({ "from": 0 }), variables), nothing).await.unwrap();

  assert_eq!(result["isError"], true, "{result}");
  assert_eq!(gate.seen().len(), asked, "nothing went to the gate");
}

#[tokio::test]
async fn hundreds_of_short_entries_are_bounded_as_they_are_printed() {
  let gate = Stub::start().await;
  let entries: Vec<Value> = (0..600)
    .map(|at| json!({ "slug": format!("{at}"), "holds": "a", "readWhen": null, "path": format!("p/{at}") }))
    .collect();

  gate.answer(
    Method::GET,
    "/reference/index",
    200,
    json!({ "groups": [{ "group": "people", "unread": 600, "hint": null, "entries": entries }] }),
  );

  for arguments in [json!({}), json!({ "group": "people" })] {
    listed(&gate, arguments).await;
  }
}
