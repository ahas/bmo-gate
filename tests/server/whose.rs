//! Whose reference it is (`docs/reference-selection.md`, 「Whose reference it is」): each supervisor reads its own
//! brain alone, on a chat turn, on a turn with no room and on its index, a supervisor filed under an organisation
//! unit is named to the brain by its own key, an agent keeping no brain has none, one filed under nobody is refused
//! and read from no brain, and a turn or an index asked for nobody is refused.

use gate_ports::agency::Supervisor;
use gate_ports::brain::BrainKey;
use reqwest::StatusCode;
use serde_json::{Value, json};

use super::{Ground, ROOM, ground};
use crate::reference::fakes::{fragment, memory};

// Two supervisors of two accounts, one filed under a unit and no account, one filed under neither, and one of an
// account the brain keeps no brain of; each brain the service holds keeps a note of its own.
fn furnished(ground: &Ground) {
  for (name, account, unit) in [
    ("u7", Some(7), None),
    ("u8", Some(8), None),
    ("the-chat-agent", None, Some(3)),
    ("nobody", None, None),
    ("u9", Some(9), None),
  ] {
    ground.agency.supervisors.lock().unwrap().insert(
      name.to_owned(),
      Supervisor {
        owner_account: account,
        owner_unit: unit,
      },
    );
  }

  ground.brain.own.lock().unwrap().extend([
    (
      BrainKey::owned("u7", 7),
      vec![fragment("library-knowledge", "u7-notes", "the first account's notes", None, None)],
    ),
    (
      BrainKey::owned("u8", 8),
      vec![fragment("library-knowledge", "u8-notes", "the second account's notes", None, None)],
    ),
    (
      BrainKey::by_agent("the-chat-agent"),
      vec![fragment("library-knowledge", "unit-notes", "the unit's notes", None, None)],
    ),
  ]);
}

// Each of the three brains holding one due promise of its own.
fn promised(ground: &Ground) {
  ground.brain.standing_of.lock().unwrap().extend(
    [("u7", Some(7), 1), ("u8", Some(8), 2), ("the-chat-agent", None, 3)].map(|(name, account, id)| {
      let mut due = memory(id, "promise", "", &format!("{name} keeps its promise."));

      due.event_met_at = Some(100);
      (
        account.map_or_else(|| BrainKey::by_agent(name), |account| BrainKey::owned(name, account)),
        vec![due],
      )
    }),
  );
}

// A turn with no room and no situation, a supervisor's job or its double, read for whom `agent` names.
fn roomless(agent: Value) -> Value {
  json!({
    "roomId": 0,
    "lines": ["Do the work the brief describes."],
    "speakerIds": [],
    "agent": agent,
    "peopleSpoke": false,
    "records": false,
  })
}

// Every slug an index answers, across its groups.
fn slugs(index: &Value) -> Vec<String> {
  index["groups"]
    .as_array()
    .unwrap()
    .iter()
    .flat_map(|group| group["entries"].as_array().unwrap().iter())
    .map(|entry| entry["slug"].as_str().unwrap().to_owned())
    .collect()
}

#[tokio::test]
async fn each_supervisor_reads_only_the_brain_its_filing_points_to() {
  let ground = ground("whose-own", |_| None).await;

  furnished(&ground);

  for (agent, own) in [("u7", "u7-notes"), ("u8", "u8-notes"), ("the-chat-agent", "unit-notes")] {
    let (status, index) = ground.get(&format!("/reference/index?room={ROOM}&agent={agent}")).await;

    assert_eq!(status, StatusCode::OK, "{index}");
    assert_eq!(slugs(&index), [own], "{agent}");

    let (_, found) = ground.get(&format!("/reference/search?q=notes&room={ROOM}&agent={agent}")).await;
    let found: Vec<&str> = found["entries"]
      .as_array()
      .unwrap()
      .iter()
      .map(|entry| entry["slug"].as_str().unwrap())
      .collect();

    assert_eq!(found, [own], "{agent}");
  }

  let (status, _) = ground
    .get(&format!("/reference/pieces/u7-notes?room={ROOM}&group=knowledge&agent=u8"))
    .await;

  assert_eq!(status, StatusCode::NOT_FOUND, "one account's piece is not another's");

  let read = ground.brain.read.lock().unwrap().clone();

  assert!(read.contains(&BrainKey::owned("u7", 7)) && read.contains(&BrainKey::owned("u8", 8)));
  assert!(
    read.iter().all(|key| [
      BrainKey::owned("u7", 7),
      BrainKey::owned("u8", 8),
      BrainKey::by_agent("the-chat-agent")
    ]
    .contains(key)),
    "{read:?}"
  );
}

#[tokio::test]
async fn an_agent_keeping_no_brain_has_no_index_and_nobody_named_is_refused() {
  let ground = ground("whose-none", |_| None).await;

  furnished(&ground);

  // Filed under an account the brain keeps no brain of: read, and answered nothing.
  let (status, index) = ground.get(&format!("/reference/index?room={ROOM}&agent=u9")).await;

  assert_eq!(status, StatusCode::OK, "{index}");
  assert_eq!(index["groups"], json!([]), "no memory index at all");

  let (_, found) = ground.get(&format!("/reference/search?q=notes&room={ROOM}&agent=u9")).await;

  assert_eq!(found["entries"], json!([]));

  for asked in [
    format!("/reference/index?room={ROOM}"),
    format!("/reference/index?room={ROOM}&agent=%20"),
    format!("/reference/search?q=notes&room={ROOM}"),
    format!("/reference/pieces/unit-notes?room={ROOM}&group=knowledge"),
  ] {
    assert_eq!(ground.get(&asked).await.0, StatusCode::BAD_REQUEST, "{asked}");
  }
  assert!(
    !ground.brain.read.lock().unwrap().contains(&BrainKey::by_agent("the-chat-agent")),
    "nothing is read from the chat agent's brain in its place"
  );
}

#[tokio::test]
async fn a_supervisor_filed_under_nobody_is_refused_and_read_from_no_brain() {
  let ground = ground("whose-nobody", |_| None).await;

  furnished(&ground);

  // The agency's own row names neither an account nor a unit, and a-stranger is no supervisor at all.
  for agent in ["nobody", "a-stranger"] {
    for asked in [
      format!("/reference/index?room={ROOM}&agent={agent}"),
      format!("/reference/search?q=notes&room={ROOM}&agent={agent}"),
      format!("/reference/pieces/unit-notes?room={ROOM}&group=knowledge&agent={agent}"),
    ] {
      assert_eq!(ground.get(&asked).await.0, StatusCode::NOT_FOUND, "{asked}");
    }

    let (status, body) = ground.post("/reference/selected", roomless(json!(agent))).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["entries"], json!([]), "{agent}: nothing is handed in place of a reading");
  }

  assert!(
    ground.brain.read.lock().unwrap().is_empty(),
    "no brain is asked for a supervisor nobody stands under"
  );
}

#[tokio::test]
async fn a_turn_is_handed_only_what_its_own_supervisors_brain_holds() {
  let ground = ground("whose-turn", |_| None).await;

  furnished(&ground);

  let (status, body) = ground
    .post(
      "/reference/selected",
      json!({
        "roomId": ROOM,
        "lines": ["Someone (id 5): hello"],
        "speakerIds": [5],
        "situation": { "agentName": "u8", "roomKind": "group", "events": [], "nowAt": 1 },
        "peopleSpoke": true,
        "records": true,
      }),
    )
    .await;

  assert_eq!(status, StatusCode::OK, "{body}");

  let read = ground.brain.read.lock().unwrap().clone();

  assert!(!read.is_empty() && read.iter().all(|key| *key == BrainKey::owned("u8", 8)), "{read:?}");
}

#[tokio::test]
async fn a_turn_with_no_room_is_read_from_the_named_supervisors_own_brain_alone() {
  let ground = ground("whose-roomless", |_| None).await;

  furnished(&ground);
  promised(&ground);

  for (agent, key) in [
    ("u7", BrainKey::owned("u7", 7)),
    ("u8", BrainKey::owned("u8", 8)),
    ("the-chat-agent", BrainKey::by_agent("the-chat-agent")),
  ] {
    ground.brain.read.lock().unwrap().clear();

    let (status, body) = ground.post("/reference/selected", roomless(json!(agent))).await;

    assert_eq!(status, StatusCode::OK, "{body}");

    let texts: Vec<&str> = body["entries"]
      .as_array()
      .unwrap()
      .iter()
      .map(|entry| entry["text"].as_str().unwrap())
      .collect();

    assert_eq!(texts.len(), 1, "{body}");
    assert!(texts[0].contains(&format!("{agent} keeps its promise.")), "{body}");

    let read = ground.brain.read.lock().unwrap().clone();

    assert!(!read.is_empty() && read.iter().all(|read| *read == key), "{agent}: {read:?}");
  }

  let (status, body) = ground.post("/reference/selected", roomless(json!("u9"))).await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["entries"], json!([]), "an agent keeping no brain is handed nothing");
}

#[tokio::test]
async fn a_turn_naming_nobody_or_two_agents_is_refused_and_never_read_for_the_chat_agent() {
  let ground = ground("whose-naming", |_| None).await;

  furnished(&ground);

  let mut two = roomless(json!("u7"));

  two["roomId"] = json!(ROOM);
  two["situation"] = json!({ "agentName": "u8", "roomKind": "group", "events": [], "nowAt": 1 });

  for envelope in [roomless(Value::Null), roomless(json!(" ")), two] {
    let (status, body) = ground.post("/reference/selected", envelope.clone()).await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "{envelope}: {body}");
  }
  assert!(ground.brain.read.lock().unwrap().is_empty(), "no brain is read for an envelope refused");
}
