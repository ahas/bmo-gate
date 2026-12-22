//! The agency port: a translation run asked until the agency answers it, and the roads walked, read on from a
//! number.

use std::time::Duration;

use axum::http::Method;
use futures_util::StreamExt;
use gate_ports::agency::{Agency, HttpAgency, RoadEvent, TranslationAsk};
use gate_ports::http::Patience;
use gate_ports::{Peer, PortError};
use serde_json::json;

use super::peer;
use crate::support::stub::Stub;
use crate::support::turns::{Step, Turns};

#[tokio::test]
async fn the_roads_walked_are_read_off_the_event_stream_with_their_numbers_and_nothing_else_is() {
  let stub = Stub::start().await;
  let agency = HttpAgency::new(peer(&stub, "t"));
  let road = json!({
    "stage": "chat", "chatId": 7, "run": "turn:1", "provider": "claude-code", "model": "a-model", "outcome": "answered",
    "ms": 1500, "inputTokens": 10, "outputTokens": 20, "cacheReadTokens": null, "cacheWriteTokens": null, "contextRatio": 0.4
  });
  let walked = json!({ "id": 42, "kind": "road-walked", "at": 1, "data": road });
  let missed = json!({ "kind": "events.missed", "at": 1, "data": { "after": 12, "keptFrom": 30 } });
  let body = format!(
    "event: events.missed\ndata: {missed}\n\nid: 41\nevent: turn.ended\ndata: {{\"id\":41,\"data\":{{}}}}\n\nid: 42\nevent: road-walked\ndata: {walked}\n\n"
  );

  stub.canned(Method::GET, "/events", 200, "text/event-stream", body);

  let told: Vec<_> = agency.roads_walked(Some(12)).await.unwrap().collect().await;
  let told: Vec<RoadEvent> = told.into_iter().map(Result::unwrap).collect();

  assert_eq!(told.len(), 2, "{told:?}");
  assert_eq!(
    told[0],
    RoadEvent::Missed {
      after: 12,
      kept_from: Some(30)
    }
  );
  let RoadEvent::Walked { event, road } = &told[1] else { panic!("{told:?}") };
  assert_eq!(*event, 42);
  assert_eq!(road.stage, "chat");
  assert_eq!(road.chat_id, Some(7));
  assert_eq!(road.context_ratio, Some(0.4));

  let asked = stub.one("/events");
  assert_eq!(asked.query.as_deref(), Some("kinds=road-walked"));
  assert_eq!(asked.header("last-event-id").as_deref(), Some("12"));
}

#[tokio::test]
async fn the_roads_walked_with_no_number_are_opened_from_now_on() {
  let stub = Stub::start().await;
  let agency = HttpAgency::new(peer(&stub, "t"));

  stub.canned(Method::GET, "/events", 200, "text/event-stream", String::new());

  let told: Vec<_> = agency.roads_walked(None).await.unwrap().collect().await;

  assert!(told.is_empty(), "{told:?}");
  assert_eq!(stub.one("/events").header("last-event-id"), None);
}

#[tokio::test]
async fn a_road_frame_with_no_number_does_not_read() {
  let stub = Stub::start().await;
  let agency = HttpAgency::new(peer(&stub, "t"));

  stub.canned(
    Method::GET,
    "/events",
    200,
    "text/event-stream",
    "event: road-walked\ndata: {\"data\":{}}\n\n".to_owned(),
  );

  let told: Vec<_> = agency.roads_walked(None).await.unwrap().collect().await;

  assert!(matches!(told.as_slice(), [Err(PortError::Malformed { .. })]), "{told:?}");
}

// The agency `turns` stands in for, a call it gives no answer asked again at once.
fn patient(turns: &Turns) -> HttpAgency {
  let patience = Patience {
    first: Duration::ZERO,
    most: Duration::ZERO,
  };

  HttpAgency::new(Peer::new(&turns.address, Some("t".to_owned())).unwrap()).with_patience(patience)
}

fn ask() -> TranslationAsk {
  TranslationAsk {
    purpose: "worker".into(),
    language: "English".into(),
    text: "a text".into(),
    note: None,
  }
}

#[tokio::test]
async fn a_translation_run_is_asked_again_through_closed_and_reset_connections_and_503_until_the_agency_answers()
 {
  let answered =
    json!({ "text": "the translation", "provider": "a-provider", "model": "a-model" }).to_string();
  let turns = Turns::start(vec![
    Step::Close,
    Step::Answer(503, json!({ "code": "starting", "error": "the agency is starting" }).to_string()),
    Step::Reset,
    Step::Answer(200, answered),
  ])
  .await;

  let run = patient(&turns).translation_run(&ask()).await.unwrap();

  assert_eq!(run.text, "the translation");
  assert_eq!(turns.taken(), 4);
}

#[tokio::test]
async fn a_translation_run_the_agency_refuses_otherwise_is_asked_once() {
  for (status, code) in [(413, "too-large"), (500, "internal")] {
    let turns = Turns::start(vec![
      Step::Answer(status, json!({ "code": code, "error": "refused" }).to_string()),
      Step::Answer(200, json!({ "text": "never asked" }).to_string()),
    ])
    .await;

    let failed = patient(&turns).translation_run(&ask()).await.unwrap_err();

    assert_eq!(failed.refused_with(), Some(code));
    assert_eq!(turns.taken(), 1, "{code}");
  }
}

#[tokio::test]
async fn whose_memory_is_read_is_the_agencys_answer_and_nobodys_where_it_holds_no_such_route() {
  let stub = Stub::start().await;
  let agency = HttpAgency::new(peer(&stub, "t"));

  stub.answer(
    Method::GET,
    "/supervisors/writer-a/memory-shares",
    200,
    json!({ "with": ["writer-b", "writer-c"], "reads": [{ "name": "writer-b", "label": "B", "ownerAccount": 4 }] }),
  );

  let read = agency.memory_shares("writer-a").await.unwrap();

  assert_eq!(
    read.iter().map(|one| (one.name.as_str(), one.owner_account)).collect::<Vec<_>>(),
    [("writer-b", 4)]
  );
  assert!(agency.memory_shares("writer-z").await.unwrap().is_empty());
}
