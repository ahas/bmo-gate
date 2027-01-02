//! A turn's reference, a room's judgements written and a round's put under its answer, and a companion's options
//! copied.

use bmo_gate_client::ReferenceAsk;
use gate_ports::audience::Audience;
use gate_ports::brain::Condition;
use gate_server::routes::reference::turn_of;
use gate_store::records::now;
use reqwest::StatusCode;
use serde_json::{Value, json};

use super::{ROOM, ground};

#[tokio::test]
async fn a_turn_is_handed_only_what_no_gate_picks_and_no_model_is_asked() {
  let ground = ground("reference").await;

  ground.furnish();

  let (status, body) = ground
    .post(
      "/reference/selected",
      json!({
        "roomId": ROOM,
        "messageId": 9,
        "lines": ["Owner (id 5): how do deploys go?"],
        "speakerIds": [5],
        "agent": "the-chat-agent",
        "round": "round-1",
        "peopleSpoke": true,
        "records": true,
      }),
    )
    .await;

  assert_eq!(status, StatusCode::OK, "{body}");

  let entries = body["entries"].as_array().unwrap();

  assert!(
    entries.iter().all(|entry| entry["path"] != "knowledge/deploy-notes.md"),
    "no picked piece: {body}"
  );
  assert_eq!(ground.scratch.count("SELECT count(*) FROM reference_offers", vec![]).await, 0);
}

#[tokio::test]
async fn the_index_counts_what_the_session_read_a_piece_records_its_read_and_a_search_finds_it_by_its_words()
 {
  let ground = ground("index").await;

  ground.furnish();

  let (status, index) = ground
    .get(&format!("/reference/index?room={ROOM}&agent=the-chat-agent&session=session-a"))
    .await;

  assert_eq!(status, StatusCode::OK, "{index}");

  let groups: Vec<&str> = index["groups"]
    .as_array()
    .unwrap()
    .iter()
    .map(|group| group["group"].as_str().unwrap())
    .collect();

  assert_eq!(
    groups,
    [
      "system-documents",
      "situation-rules",
      "knowledge",
      "people",
      "room-memories",
      "organisation",
      "shared",
      "service-instructions"
    ]
  );

  let knowledge = &index["groups"][2];

  assert_eq!(knowledge["unread"], 2, "{index}");
  assert_eq!(knowledge["entries"][0]["slug"], "deploy-notes");
  assert_eq!(knowledge["entries"][0]["holds"], "how a deploy goes");

  let (status, chosen) = ground
    .get(&format!(
      "/reference/index?room={ROOM}&agent=the-chat-agent&session=session-a&group=knowledge"
    ))
    .await;

  assert_eq!(status, StatusCode::OK, "{chosen}");
  assert_eq!(chosen["groups"], json!([knowledge]));

  let (status, piece) = ground
    .get(&format!(
      "/reference/pieces/deploy-notes?room={ROOM}&agent=the-chat-agent&group=knowledge&session=session-a"
    ))
    .await;

  assert_eq!(status, StatusCode::OK, "{piece}");
  assert_eq!(piece["text"], "Deploys go through the testbed.");

  let (_, index) = ground
    .get(&format!("/reference/index?room={ROOM}&agent=the-chat-agent&session=session-a"))
    .await;

  assert_eq!(index["groups"][2]["unread"], 1, "the piece read is counted read");

  let (status, found) = ground
    .get(&format!("/reference/search?q=deploy&room={ROOM}&agent=the-chat-agent"))
    .await;

  assert_eq!(status, StatusCode::OK, "{found}");
  assert_eq!(found["entries"][0]["slug"], "deploy-notes");
  assert_eq!(found["entries"][0]["group"], "knowledge");

  for (asked, code) in [
    (
      format!("/reference/index?room={ROOM}&agent=the-chat-agent&group=no-group"),
      StatusCode::BAD_REQUEST,
    ),
    (
      format!("/reference/pieces/no-such?room={ROOM}&agent=the-chat-agent&group=knowledge"),
      StatusCode::NOT_FOUND,
    ),
    (
      format!("/reference/pieces/deploy-notes?room={ROOM}&agent=the-chat-agent&group=no-group"),
      StatusCode::BAD_REQUEST,
    ),
    (
      format!("/reference/search?q=deploy&room={ROOM}&agent=the-chat-agent&limit=25"),
      StatusCode::BAD_REQUEST,
    ),
  ] {
    assert_eq!(ground.get(&asked).await.0, code, "{asked}");
  }
}

#[tokio::test]
async fn the_situation_rules_group_is_the_rooms_condition_rows_and_each_reads_as_a_piece() {
  let ground = ground("situation-rules").await;

  ground.brain.conditions.lock().unwrap().push(Condition {
    slug: "late-question".to_owned(),
    condition: "someone asks after midnight".to_owned(),
    action: "answer in one line".to_owned(),
  });

  let (status, index) = ground.get(&format!("/reference/index?room={ROOM}&agent=the-chat-agent")).await;

  assert_eq!(status, StatusCode::OK, "{index}");

  let rules = &index["groups"][1];
  let slugs: Vec<&str> = rules["entries"]
    .as_array()
    .unwrap()
    .iter()
    .map(|entry| entry["slug"].as_str().unwrap())
    .collect();

  assert_eq!(
    (rules["group"].as_str(), slugs),
    (Some("situation-rules"), vec!["late-question"]),
    "{index}"
  );

  let (status, piece) = ground
    .get(&format!(
      "/reference/pieces/late-question?room={ROOM}&agent=the-chat-agent&group=situation-rules"
    ))
    .await;

  assert_eq!(status, StatusCode::OK, "{piece}");
  assert_eq!(piece["text"], "When someone asks after midnight: answer in one line");
  assert_eq!(piece["path"], format!("rooms/{ROOM}/situations/late-question"));
}

#[tokio::test]
async fn a_turn_with_a_situation_and_holds_is_read_with_them() {
  let ground = ground("situation").await;
  let (status, body) = ground
    .post(
      "/reference/selected",
      json!({
        "roomId": ROOM,
        "lines": ["Owner (id 5): good morning"],
        "speakerIds": [5],
        "situation": { "agentName": "the-chat-agent", "privateTo": 5, "events": [{ "kind": "morning" }, { "kind": "item-due", "itemId": 12 }], "nowAt": 1_700_000_000_000_i64 },
        "holds": ["quiet"],
        "peopleSpoke": true,
        "answered": "Good morning.",
        "records": false,
      }),
    )
    .await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert!(body["entries"].is_array());
  assert_eq!(ground.scratch.count("SELECT count(*) FROM reference_offers", vec![]).await, 0);
}

#[test]
fn an_envelope_naming_no_audience_is_read_external_in_a_room_and_internal_in_none() {
  let envelope = |situation: Option<Value>, audience: Option<&str>| {
    let mut envelope = json!({
      "roomId": ROOM, "lines": [], "speakerIds": [], "agent": "the-chat-agent", "peopleSpoke": false, "records": false,
    });

    if let Some(situation) = situation {
      envelope["situation"] = situation;
    }
    if let Some(audience) = audience {
      envelope["audience"] = json!(audience);
    }

    turn_of(serde_json::from_value::<ReferenceAsk>(envelope).unwrap()).unwrap().audience
  };
  let situation =
    || Some(json!({ "agentName": "the-chat-agent", "privateTo": null, "events": [], "nowAt": 1 }));

  assert_eq!(envelope(situation(), None), Audience::External);
  assert_eq!(envelope(None, None), Audience::Internal);
  assert_eq!(envelope(situation(), Some("internal")), Audience::Internal);
  assert_eq!(envelope(None, Some("external")), Audience::External);
}

#[tokio::test]
async fn an_audience_other_than_internal_or_external_is_refused() {
  let ground = ground("audience").await;
  let (status, body) = ground
    .post(
      "/reference/selected",
      json!({
        "roomId": ROOM, "lines": [], "speakerIds": [], "agent": "the-chat-agent", "audience": "everyone",
        "peopleSpoke": false, "records": false,
      }),
    )
    .await;

  assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

  for (audience, status) in [("everyone", StatusCode::BAD_REQUEST), ("external", StatusCode::OK)] {
    let asked = format!("/reference/index?room={ROOM}&agent=the-chat-agent&audience={audience}");

    assert_eq!(ground.get(&asked).await.0, status, "{asked}");
  }
}

#[tokio::test]
async fn a_judgement_is_written_as_it_comes_and_told_to_the_stream() {
  let ground = ground("judgement").await;
  let mut heard = ground.app.stages.events.subscribe();
  let (status, body) = ground
    .post(
      "/judgements",
      json!({ "roomId": ROOM, "messageId": 9, "gateName": "chat", "verdict": "SKIP", "detail": "nothing to say", "ms": 1200, "round": "round-1" }),
    )
    .await;

  assert_eq!(status, StatusCode::CREATED, "{body}");
  assert_eq!(body["roomId"], ROOM);
  assert_eq!(body["gateName"], "chat");

  let event = heard.recv().await.unwrap();

  assert_eq!(event.kind, "judgement.created");
  assert_eq!(
    (
      &event.data["roomId"],
      &event.data["gateName"],
      &event.data["verdict"],
      &event.data["round"]
    ),
    (&json!(ROOM), &json!("chat"), &json!("SKIP"), &json!("round-1"))
  );

  let (status, _) = ground
    .post("/judgements", json!({ "roomId": ROOM, "gateName": "chat", "verdict": "ANSWER" }))
    .await;

  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(
    ground.scratch.count("SELECT count(*) FROM judgements WHERE chat_id = 7", vec![]).await,
    2
  );
  assert_eq!(body.as_object().unwrap().get("roads"), Some(&Value::Array(vec![])));
  assert_eq!(body["lines"], json!([]));
}

#[tokio::test]
async fn the_attach_puts_a_rounds_judgements_under_the_message_that_answered_it() {
  let ground = ground("attach").await;

  ground
    .scratch
    .run(
      r#"INSERT INTO judgements (chat_id, stage, verdict, created_at) VALUES (7, 'chat', 'SKIP', 100), (8, 'chat', 'SKIP', $1)"#,
      vec![now().into()],
    )
    .await
    .unwrap();

  for verdict in ["RE-ASK", "ANSWER"] {
    let (status, _) = ground
      .post("/judgements", json!({ "roomId": ROOM, "gateName": "chat", "verdict": verdict }))
      .await;

    assert_eq!(status, StatusCode::CREATED);
  }

  let (status, body) = ground
    .post(
      "/judgements/attached",
      json!({ "roomId": ROOM, "messageId": 12, "since": now() - 60_000 }),
    )
    .await;

  assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
  assert_eq!(
    ground
      .scratch
      .count("SELECT count(*) FROM judgements WHERE message_id = 12", vec![])
      .await,
    2
  );
  assert_eq!(
    ground
      .scratch
      .count("SELECT count(*) FROM judgements WHERE message_id IS NULL", vec![])
      .await,
    2
  );
}

#[tokio::test]
async fn a_companion_is_handed_the_chat_agents_options() {
  let ground = ground("copied").await;

  for (key, enabled) in [("a-gate", 0_i64), ("another-gate", 1)] {
    ground
      .scratch
      .run(
        r#"INSERT INTO gate_options ("key", "agent", "enabled", "set_at") VALUES ($1, 'the-chat-agent', $2, 1)"#,
        vec![key.into(), enabled.into()],
      )
      .await
      .unwrap();
  }

  // An agent with no rows copies nothing, so the second call leaves what the first wrote.
  for from in ["the-chat-agent", "an-agent-with-no-rows"] {
    let (status, body) = ground
      .post("/options/copied", json!({ "agentName": "a-companion", "fromAgentName": from }))
      .await;

    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
  }

  assert_eq!(
    ground
      .scratch
      .texts(
        "SELECT key || ':' || enabled FROM gate_options WHERE agent = 'a-companion' ORDER BY key",
        vec![],
      )
      .await,
    ["a-gate:0", "another-gate:1"]
  );
}
