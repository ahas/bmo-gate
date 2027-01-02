//! The brain port: the agent's brain found by its key, every read a page of that brain's memories by type and
//! status, each memory read as the brain's own member and mapped to the reference road's rows, and every
//! hit posted by memory id.

use axum::http::Method;
use gate_ports::audience::Audience;
use gate_ports::brain::{Brain, BrainKey, Event, Instruction, InstructionAsk, Reply, Situation};
use gate_ports::http_brain::HttpBrain;
use serde_json::{Value, json};

use super::peer;
use crate::support::stub::Stub;

// The brain the reads are of: the chat agent's, named by its agent key alone.
fn chat_agent() -> BrainKey {
  BrainKey::by_agent("chat-agent")
}

fn brains() -> Value {
  json!({ "items": [{ "id": 9, "accountKey": "1", "agentKey": "chat-agent", "name": "chat-agent", "createdAt": 1 }], "more": false })
}

fn page(items: Vec<Value>) -> Value {
  json!({ "items": items, "more": false })
}

fn room(key: &str) -> Value {
  json!({ "id": 1, "type": "room", "key": key })
}

/// A moved state row, its old fields kept in its labels.
fn moved_state() -> Value {
  json!({
    "id": 4, "brainId": 9, "key": null, "type": "state", "text": "a row", "layerId": null, "position": 0,
    "subjects": [room("7")], "status": "active", "lineageId": 4, "supersededBy": null, "validFrom": 100,
    "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null, "lastConfirmedAt": null, "strength": 1.0,
    "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "move",
    "labels": {
      "slug": "c", "agent": "chat-agent", "chat_id": "7", "reach": "room", "event": "job-ended:12",
      "conditions": "[{\"type\":\"state\",\"event\":\"job-ended:12\",\"reach\":\"room\",\"condition\":\"when x\"}]"
    },
    "createdAt": 100
  })
}

/// A situation the agent wrote itself: no old labels, its condition its own text, about the room.
fn written_situation() -> Value {
  json!({
    "id": 5, "brainId": 9, "key": null, "type": "situation", "text": "When asked the time, answer in one line.",
    "layerId": null, "position": 0, "subjects": [room("7")], "status": "active", "lineageId": 5,
    "supersededBy": null, "validFrom": 200, "validTo": null, "importance": 6, "hits": 2, "lastHitAt": 150,
    "lastConfirmedAt": null, "strength": 1.0, "retrievalStrength": 0.3, "consolidatedAt": null,
    "actorName": "agent-session", "labels": {}, "createdAt": 200
  })
}

/// A promise about another room, which this room never reads.
fn elsewhere() -> Value {
  json!({
    "id": 6, "brainId": 9, "key": null, "type": "promise", "text": "elsewhere", "layerId": null, "position": 0,
    "subjects": [room("8")], "status": "active", "lineageId": 6, "supersededBy": null, "validFrom": 100,
    "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null, "lastConfirmedAt": null, "strength": 1.0,
    "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "move", "labels": {}, "createdAt": 100
  })
}

/// A promise the agent wrote itself, about the room: its words are its text.
fn written_promise() -> Value {
  json!({
    "id": 7, "brainId": 9, "key": null, "type": "promise", "text": "Call back tomorrow.", "layerId": null,
    "position": 0, "subjects": [room("7")], "status": "active", "lineageId": 7, "supersededBy": null,
    "validFrom": 300, "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null, "lastConfirmedAt": null,
    "strength": 1.0, "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "agent-session",
    "labels": {}, "createdAt": 300
  })
}

/// A moved errand waiting on an event, its event met or not.
fn errand(id: i64, met: bool) -> Value {
  let mut labels = json!({ "chat_id": "7", "event": "job-ended:12" });

  if met {
    labels["event_met_at"] = json!("400");
  }

  json!({
    "id": id, "brainId": 9, "key": null, "type": "promise", "text": "Tell them it ended.", "layerId": null,
    "position": 0, "subjects": [room("7")], "status": "active", "lineageId": id, "supersededBy": null,
    "validFrom": 100, "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null, "lastConfirmedAt": null,
    "strength": 1.0, "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "move", "labels": labels,
    "createdAt": 100
  })
}

fn chunk() -> Value {
  json!({
    "id": 3, "brainId": 9, "key": "bmo:rooms:7:knowledge:quiet", "type": "knowledge", "text": "quiet", "layerId": null,
    "position": 1, "subjects": [room("7")], "status": "active", "lineageId": 3, "supersededBy": null,
    "validFrom": 9, "validTo": null, "importance": 5, "hits": 3, "lastHitAt": null, "lastConfirmedAt": null,
    "strength": 1.0, "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "move",
    "labels": {
      "kind": "library-knowledge", "slug": "quiet", "agent": "chat-agent", "chat_id": "7", "position": "1",
      "keywords": "[\"quiet\"]", "items": "[12]", "status": "open", "written_on": "2026-10-01",
      "all_agents": "0", "title": "Quiet hours", "path": "knowledge/quiet.md"
    },
    "createdAt": 9
  })
}

/// A subject of the brain's, as its subjects route lists it.
fn subject(id: i64, kind: &str, key: &str, name: Option<&str>) -> Value {
  json!({ "id": id, "brainId": 9, "type": kind, "key": key, "description": "", "name": name, "createdAt": 9 })
}

fn knowledge_piece() -> Value {
  json!({
    "id": 40, "brainId": 9, "key": "bmo:knowledge:tomatoes", "type": "knowledge", "text": "Tomatoes like sun.",
    "layerId": 1, "position": 0, "subjects": [], "status": "active", "lineageId": 40, "supersededBy": null,
    "validFrom": 9, "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null, "lastConfirmedAt": null,
    "strength": 1.0, "retrievalStrength": 0.0, "consolidatedAt": null, "actorName": "move",
    "labels": { "slug": "tomatoes", "path": "knowledge/tomatoes.md" }, "createdAt": 9
  })
}

/// A lore piece in a layer, at a position, its labels as the persona's installer writes them.
fn lore_piece(id: i64, slug: &str, layer: i64, position: i64, labels: Value) -> Value {
  json!({
    "id": id, "brainId": 9, "key": format!("lore/{slug}"), "type": "lore", "text": format!("the piece {slug}"),
    "layerId": layer, "position": position, "subjects": [], "status": "active", "lineageId": id,
    "supersededBy": null, "validFrom": 9, "validTo": null, "importance": 5, "hits": 0, "lastHitAt": null,
    "lastConfirmedAt": null, "strength": 1.0, "retrievalStrength": 0.0, "consolidatedAt": null,
    "actorName": "installer", "labels": labels, "createdAt": 9
  })
}

fn layer(id: i64, name: &str, position: i64) -> Value {
  json!({ "id": id, "brainId": 9, "name": name, "description": name, "position": position, "createdAt": 9 })
}

fn served(stub: &Stub, items: Vec<Value>) {
  stub.answer(Method::GET, "/brains/9/memories", 200, page(items));
}

#[tokio::test]
async fn the_memory_reads_find_the_agents_brain_and_map_its_standing_types() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "brain-token"));

  stub.answer(Method::GET, "/brains", 200, brains());
  // Every standing type is asked for; the stub answers the same page for each.
  served(&stub, vec![moved_state(), written_situation(), elsewhere()]);

  let standing = brain.standing(&chat_agent(), 7).await.unwrap();
  let conditions = brain.conditions(&chat_agent(), 7).await.unwrap();
  let events = [Event {
    kind: "job-ended".into(),
    item: Some(12),
  }];
  let woken = brain.woken(&chat_agent(), 7, &events).await.unwrap();

  // The moved row waits on an event, so it is woken rather than standing; the room 8 promise is not read here.
  assert!(!standing.iter().any(|row| row.slug == "c" || row.slug == "memory-6"), "{standing:?}");
  assert_eq!(woken.len(), 1);
  assert_eq!(woken[0].slug, "c");
  assert_eq!(
    woken[0].event,
    Some(Event {
      kind: "job-ended".into(),
      item: Some(12)
    })
  );
  let slugs: Vec<&str> = conditions.iter().map(|c| c.slug.as_str()).collect();
  assert!(slugs.contains(&"c") && slugs.contains(&"memory-5"), "{slugs:?}");
  assert_eq!(conditions.iter().find(|c| c.slug == "c").unwrap().condition, "when x");
  assert_eq!(
    conditions.iter().find(|c| c.slug == "memory-5").unwrap().condition,
    "When asked the time, answer in one line."
  );

  let brains_asked = stub.one("/brains");
  assert!(brains_asked.query.as_deref().is_some_and(|q| q.contains("agentKey=chat-agent")));
  assert!(brains_asked.query.as_deref().is_some_and(|q| q.contains("kind=agent")));
  assert_eq!(brains_asked.bearer().as_deref(), Some("brain-token"));
  let asked: Vec<_> = stub.seen().into_iter().filter(|seen| seen.path == "/brains/9/memories").collect();
  assert!(
    asked
      .iter()
      .all(|seen| seen.query.as_deref().is_some_and(|q| q.contains("status=active")))
  );
}

// The standing rows are one listing of every standing type, read as a scan that records no use of the rows it
// answers; only the rows a turn carries are recorded, as handed out, by their numbers.
#[tokio::test]
async fn the_standing_rows_are_scanned_without_a_use_and_the_rows_carried_are_handed_out() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![written_promise()]);
  stub.answer(Method::POST, "/brains/9/hits", 201, json!({ "recordedCount": 2 }));

  brain.standing(&chat_agent(), 7).await.unwrap();
  brain.handed_out(&chat_agent(), &[]).await.unwrap();
  brain.handed_out(&chat_agent(), &[7, 9]).await.unwrap();

  let asked: Vec<String> = stub
    .seen()
    .into_iter()
    .filter(|seen| seen.path == "/brains/9/memories")
    .map(|seen| seen.query.unwrap_or_default().replace("%2C", ","))
    .collect();

  assert_eq!(asked.len(), 1, "{asked:?}");
  assert!(asked[0].contains("type=promise,check,followup,situation,state"), "{asked:?}");
  assert!(asked[0].contains("record=false"), "{asked:?}");

  let hits: Vec<Value> = stub
    .seen()
    .into_iter()
    .filter(|seen| seen.path == "/brains/9/hits")
    .map(|seen| serde_json::from_str(&seen.body).unwrap())
    .collect();

  assert_eq!(hits, [json!({ "memoryIds": [7, 9], "actorName": "gate" })]);
}

// A brain stand-in whose standing scans are counted and whose event stream the test feeds, the stream ending once
// the test lets its feed go and opened no second time.
async fn watched_brain(
  scans: std::sync::Arc<std::sync::atomic::AtomicUsize>,
) -> (String, tokio::sync::mpsc::UnboundedSender<Value>) {
  use axum::response::IntoResponse;
  use axum::response::sse::{Event as Sent, Sse};

  let (tell, heard) = tokio::sync::mpsc::unbounded_channel::<Value>();
  let heard = std::sync::Arc::new(std::sync::Mutex::new(Some(heard)));
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = format!("http://{}", listener.local_addr().unwrap());
  let app = axum::Router::new()
    .route("/brains", axum::routing::get(|| async { axum::Json(brains()) }))
    .route(
      "/brains/9/memories",
      axum::routing::get(move || {
        let scans = scans.clone();

        async move {
          scans.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
          axum::Json(page(vec![written_promise()]))
        }
      }),
    )
    .route(
      "/events",
      axum::routing::get(move || {
        let taken = heard.lock().unwrap().take();

        async move {
          match taken {
            Some(heard) => {
              let events = futures_util::stream::unfold(heard, |mut heard| async move {
                let told = heard.recv().await?;
                let sent = Sent::default().event("memory.written").id("1").data(told.to_string());

                Some((Ok::<_, std::convert::Infallible>(sent), heard))
              });

              Sse::new(events).into_response()
            }
            None => axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response(),
          }
        }
      }),
    );

  tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
  (address, tell)
}

// Reads the brain's standing rows until a read asks the brain no more, within a bound: the watch takes its stream up,
// or an event it heard is taken in, a moment after the read that set it going. Answers the scans counted then.
async fn settled(brain: &HttpBrain, scans: &std::sync::atomic::AtomicUsize) -> usize {
  let bound = std::time::Instant::now() + std::time::Duration::from_secs(10);

  loop {
    let before = scans.load(std::sync::atomic::Ordering::SeqCst);

    brain.standing(&chat_agent(), 7).await.unwrap();

    let after = scans.load(std::sync::atomic::Ordering::SeqCst);

    if after == before {
      return after;
    }

    assert!(std::time::Instant::now() < bound, "the brain was asked on every read: {after}");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
  }
}

// The standing rows a scan read stand between turns while the watch on the brain's events hears nothing of it: an
// event of the brain lets them go, so the next read asks the brain again, and a watch whose stream dropped leaves
// every read asking the brain.
#[tokio::test(flavor = "multi_thread")]
async fn the_standing_rows_stand_between_turns_until_an_event_of_the_brain_comes() {
  use std::sync::atomic::Ordering;

  let scans = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
  let (address, tell) = watched_brain(scans.clone()).await;
  let brain = HttpBrain::new(gate_ports::http::Peer::new(&address, Some("t".to_owned())).unwrap());

  // The first read asks the brain and sets the watch going; once it follows, a read asks the brain no more.
  let kept = settled(&brain, &scans).await;

  for _ in 0..3 {
    let rows = brain.standing(&chat_agent(), 7).await.unwrap();

    assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [7]);
  }
  assert_eq!(
    scans.load(Ordering::SeqCst),
    kept,
    "the kept rows answer while nothing of the brain moved"
  );

  // An event of the brain: the next reads ask it again, once, and keep what they read.
  tell.send(json!({ "id": 1, "kind": "memory.written", "at": 1, "data": {} })).unwrap();

  let bound = std::time::Instant::now() + std::time::Duration::from_secs(10);

  while scans.load(Ordering::SeqCst) == kept {
    assert!(std::time::Instant::now() < bound, "no read asked the brain after its event");
    brain.standing(&chat_agent(), 7).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
  }

  let kept = settled(&brain, &scans).await;

  // The stream drops and is not opened again: every read asks the brain.
  drop(tell);

  let bound = std::time::Instant::now() + std::time::Duration::from_secs(10);

  while scans.load(Ordering::SeqCst) == kept {
    assert!(std::time::Instant::now() < bound, "no read asked the brain after its stream dropped");
    brain.standing(&chat_agent(), 7).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
  }

  let before = scans.load(Ordering::SeqCst);

  brain.standing(&chat_agent(), 7).await.unwrap();
  brain.standing(&chat_agent(), 7).await.unwrap();
  assert_eq!(
    scans.load(Ordering::SeqCst),
    before + 2,
    "no watch follows the brain, so nothing is kept"
  );
}

#[tokio::test]
async fn a_row_the_agent_wrote_stands_by_its_text_and_an_errand_stands_once_its_event_has_come() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![written_promise(), errand(8, false), errand(9, true)]);

  let standing = brain.standing(&chat_agent(), 7).await.unwrap();
  let ids: Vec<i64> = standing.iter().map(|row| row.id).collect();

  // Every standing type is asked for and the stub answers the same page for each, so each row stands once a type.
  assert!(ids.iter().all(|id| *id == 7 || *id == 9), "{ids:?}");
  assert!(ids.contains(&7) && ids.contains(&9));

  let written = standing.iter().find(|row| row.id == 7).unwrap();
  let come = standing.iter().find(|row| row.id == 9).unwrap();

  assert_eq!(written.action, "Call back tomorrow.");
  assert_eq!((written.condition.as_str(), written.event_met_at), ("", None));
  assert_eq!(come.event_met_at, Some(400));
}

#[tokio::test]
async fn the_fragment_reads_ask_the_brain_by_type() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![chunk()]);

  let offered = brain.offered(&chat_agent(), 7, &["library-knowledge".to_owned()]).await.unwrap();

  assert_eq!(offered[0].slug, "quiet");
  assert_eq!(offered[0].kind, "library-knowledge");
  assert_eq!(offered[0].path, "knowledge/quiet.md");

  let asked = stub.one("/brains/9/memories");
  let query = asked.query.as_deref().unwrap_or_default();
  assert!(query.contains("type=knowledge"), "{query}");
}

#[tokio::test]
async fn what_a_holder_left_is_read_by_its_live_rows_alone() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let mut left = chunk();
  left["heldBy"] = json!("schedule-service");
  left["key"] = json!("routes");
  left["text"] = json!("A schedule goes to the schedule service, never the calendar.");
  left["nodes"] = json!([
    { "id": 2, "type": "situation", "text": "A schedule is asked.", "relation": "calls", "declared": true },
    { "id": 3, "type": "situation", "text": "A tie a move gave.", "relation": "calls", "declared": false },
    { "id": 4, "type": "topic", "text": "Schedules.", "relation": "about", "declared": true },
  ]);

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(Method::GET, "/brains/9/memories", 200, page(vec![left]));

  let rows = brain.held_rows(&chat_agent()).await.unwrap();

  assert_eq!(rows.len(), 1);
  assert_eq!(rows[0].holder, "schedule-service");
  assert_eq!(rows[0].key.as_deref(), Some("routes"));
  assert_eq!(rows[0].nodes, [2, 3]);
  assert_eq!(
    rows[0].situations,
    [Situation {
      node: 2,
      text: "A schedule is asked.".into()
    }]
  );

  // A row its holder withdrew or rewrote leaves the turn with the rest of its status: the read of a brain's
  // memories is the layer's live one, which names the standing status for every reader of it, once.
  let asked = stub.one("/brains/9/memories");
  let query = asked.query.as_deref().unwrap_or_default();
  assert!(query.contains("held=true"), "{query}");
  assert!(query.contains("status=active"), "{query}");
  assert!(!query.contains("active,pending"), "the status is named once: {query}");
}

#[tokio::test]
async fn the_document_read_filters_the_knowledge_by_its_slug() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![knowledge_piece()]);

  let read = brain.knowledge(&chat_agent(), 7, &["tomatoes".to_owned()]).await.unwrap();
  let Reply::Answered(documents) = read else { panic!("answered") };
  assert_eq!(documents.len(), 1);
  assert_eq!(documents[0].path, "knowledge/tomatoes.md");
  assert_eq!(documents[0].text, "Tomatoes like sun.");
  assert_eq!(documents[0].version, "40");

  let none = brain.knowledge(&chat_agent(), 7, &["none".to_owned()]).await.unwrap();
  let Reply::Answered(documents) = none else { panic!("answered") };
  assert!(documents.is_empty());
}

#[tokio::test]
async fn the_lore_stands_in_its_layers_order_and_a_piece_is_read_by_its_slug() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(
    Method::GET,
    "/brains/9/layers",
    200,
    page(vec![layer(11, "persona", 0), layer(13, "lore/The town", 2), layer(12, "lore", 1)]),
  );
  served(
    &stub,
    vec![
      lore_piece(
        50,
        "harbour",
        13,
        0,
        json!({ "source": "lore/chunks/harbour.md", "title": "the harbour" }),
      ),
      lore_piece(
        51,
        "founding",
        12,
        1,
        json!({ "source": "lore/chunks/founding.md", "title": "how the town began", "scope": "[old]" }),
      ),
      lore_piece(
        52,
        "weather",
        12,
        0,
        json!({ "source": "lore/chunks/weather.md", "title": "the weather" }),
      ),
    ],
  );

  let offered = brain.offered(&chat_agent(), 7, &["lore".to_owned()]).await.unwrap();
  let placed: Vec<(&str, &str)> =
    offered.iter().map(|row| (row.slug.as_str(), row.title.as_str())).collect();

  assert_eq!(
    placed,
    [
      ("weather", "the weather"),
      ("founding", "how the town began"),
      ("harbour", "the harbour"),
    ]
  );
  assert_eq!(offered[0].kind, "lore");
  assert_eq!(offered[0].path, "memories/52");

  let query = stub.one("/brains/9/memories").query.unwrap_or_default();
  assert!(query.contains("type=lore") && query.contains("status=active"), "{query}");

  let read = brain
    .lore(&chat_agent(), &["founding".to_owned(), "elsewhere".to_owned()])
    .await
    .unwrap();
  assert_eq!(read.len(), 1);
  assert_eq!(
    (
      read[0].slug.as_str(),
      read[0].path.as_str(),
      read[0].text.as_str(),
      read[0].version.as_str()
    ),
    ("founding", "memories/51", "the piece founding", "51")
  );
}

#[tokio::test]
async fn a_room_forgotten_is_found_anew_and_a_person_of_its_number_stays_remembered() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let held = |room: i64| page(vec![subject(room, "room", "7", None), subject(4, "person", "7", None)]);

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.canned(
    Method::GET,
    "/brains/9/subjects/4/sheet",
    200,
    "text/plain",
    "- [#21 name] Robin".into(),
  );
  stub.answer(Method::GET, "/brains/9/subjects", 200, held(3));
  brain.sheets(&chat_agent(), 7, &[7], None).await.unwrap();
  stub.answer(Method::GET, "/brains/9/subjects", 200, held(5));
  brain.sheets(&chat_agent(), 7, &[7], None).await.unwrap();
  brain.forget_rooms(&[7, 8]);
  brain.sheets(&chat_agent(), 7, &[7], None).await.unwrap();

  let seen = stub.seen();
  let asked = |path: &str| -> Vec<String> {
    seen
      .iter()
      .filter(|seen| seen.path == path)
      .filter_map(|seen| seen.query.clone())
      .collect()
  };

  assert_eq!(asked("/brains/9/subjects/4/sheet"), ["roomId=3", "roomId=3", "roomId=5"]);
  assert_eq!(
    asked("/brains/9/subjects"),
    ["type=room&key=7&limit=1", "type=person&key=7&limit=1", "type=room&key=7&limit=1"]
  );
}

#[tokio::test]
async fn a_persons_sheet_is_the_brains_rendering_of_their_facts_in_the_room() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(
    Method::GET,
    "/brains/9/subjects",
    200,
    page(vec![
      subject(3, "room", "7", None),
      subject(4, "person", "31", Some("Robin")),
      subject(5, "person", "32", None),
    ]),
  );
  stub.canned(
    Method::GET,
    "/brains/9/subjects/4/sheet",
    200,
    "text/plain",
    "- [#21 since 2026-01-02] Likes tea.\n- [#22 since 2026-02-03] Keeps a garden.".into(),
  );
  stub.canned(Method::GET, "/brains/9/subjects/5/sheet", 200, "text/plain", String::new());

  let sheets = brain.sheets(&chat_agent(), 7, &[31, 32, 33], None).await.unwrap();

  assert_eq!(sheets.len(), 1);
  assert_eq!((sheets[0].person, sheets[0].path.as_str()), (31, "rooms/7/people/31/sheet.md"));
  assert_eq!(
    sheets[0].text,
    "- [#21 since 2026-01-02] Likes tea.\n- [#22 since 2026-02-03] Keeps a garden."
  );
  assert_eq!(stub.one("/brains/9/subjects/4/sheet").query.as_deref(), Some("roomId=3"));

  // A head is asked for by its line count.
  brain.sheets(&chat_agent(), 7, &[31], Some(8)).await.unwrap();

  let heads: Vec<Option<String>> = stub
    .seen()
    .into_iter()
    .filter(|seen| seen.path == "/brains/9/subjects/4/sheet")
    .map(|seen| seen.query)
    .collect();

  assert_eq!(heads.last().unwrap().as_deref(), Some("roomId=3&limit=8"));
  assert!(
    stub
      .seen()
      .iter()
      .all(|seen| !seen.query.as_deref().unwrap_or_default().contains("type=sheet"))
  );
}

#[tokio::test]
async fn the_person_book_offers_one_candidate_for_each_person_the_facts_are_about() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(
    Method::GET,
    "/brains/9/tallies",
    200,
    json!([
      { "group": "4", "count": 12, "importance": 5.0, "strength": 1.0, "retrievalStrength": 0.0, "latestValidFrom": 9 },
      { "group": "3", "count": 7, "importance": 5.0, "strength": 1.0, "retrievalStrength": 0.0, "latestValidFrom": 9 },
      { "group": "5", "count": 2, "importance": 5.0, "strength": 1.0, "retrievalStrength": 0.0, "latestValidFrom": 9 },
    ]),
  );
  stub.answer(
    Method::GET,
    "/brains/9/subjects",
    200,
    page(vec![
      subject(3, "room", "7", None),
      subject(4, "person", "31", Some("Robin")),
      subject(5, "person", "32", None),
    ]),
  );

  let offered = brain.offered(&chat_agent(), 7, &["person-book".to_owned()]).await.unwrap();
  let read: Vec<(&str, &str, Option<i64>, &str, &str)> = offered
    .iter()
    .map(|row| (row.kind.as_str(), row.slug.as_str(), row.owner, row.title.as_str(), row.path.as_str()))
    .collect();

  assert_eq!(
    read,
    [
      ("person-book", "person-31", Some(31), "Robin", "rooms/7/people/31/sheet.md"),
      ("person-book", "person-32", Some(32), "32", "rooms/7/people/32/sheet.md"),
    ]
  );

  let tallies = stub.one("/brains/9/tallies").query.unwrap_or_default();

  assert!(tallies.contains("type=fact") && tallies.contains("by=subject"), "{tallies}");
  assert!(stub.seen().iter().all(|seen| seen.path != "/brains/9/memories"));
}

#[tokio::test]
async fn each_supervisor_is_read_from_its_own_accounts_brain_and_a_name_on_two_accounts_from_none() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let listed = |id: i64, account: &str, agent: &str| json!({ "id": id, "accountKey": account, "agentKey": agent, "name": agent, "createdAt": 1 });

  stub.answer(
    Method::GET,
    "/brains",
    200,
    page(vec![
      listed(22, "7", "u7"),
      listed(23, "8", "u8"),
      listed(30, "7", "helper"),
      listed(31, "8", "helper"),
    ]),
  );
  stub.answer(Method::GET, "/brains/22/memories", 200, page(vec![chunk()]));
  stub.answer(Method::GET, "/brains/23/memories", 200, page(vec![chunk()]));

  let chunks = ["library-knowledge".to_owned()];
  let first = brain.offered(&BrainKey::owned("u7", 7), 7, &chunks).await.unwrap();

  assert_eq!(first.len(), 1);

  let asked: Vec<String> = stub.seen().into_iter().map(|seen| seen.path).collect();

  assert!(
    asked.contains(&"/brains/22/memories".to_owned()) && !asked.contains(&"/brains/23/memories".to_owned())
  );
  assert!(stub.one("/brains").query.unwrap_or_default().contains("accountKey=7"));

  let second = brain.offered(&BrainKey::owned("u8", 8), 7, &chunks).await.unwrap();

  assert_eq!(second.len(), 1);
  assert!(stub.seen().iter().any(|seen| seen.path == "/brains/23/memories"));

  for (key, why) in [
    (BrainKey::owned("u7", 8), "a supervisor's name under another account"),
    (BrainKey::by_agent("helper"), "a key naming no account on two accounts' brains"),
    (BrainKey::by_agent("nobody"), "a name the brain keeps no brain of"),
  ] {
    let before = stub.seen().len();

    assert!(!brain.kept(&key).await.unwrap(), "{why}");
    assert!(brain.offered(&key, 7, &chunks).await.unwrap().is_empty(), "{why}");
    assert!(brain.standing(&key, 7).await.unwrap().is_empty(), "{why}");
    assert!(brain.sheets(&key, 7, &[31], None).await.unwrap().is_empty(), "{why}");
    assert!(
      stub.seen()[before..].iter().all(|seen| seen.path == "/brains"),
      "{why}: no brain's members are read"
    );
  }
}

#[tokio::test]
async fn an_org_brain_is_found_by_its_company_and_unit_and_read_by_topic_and_whole() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let topic = json!({ "id": 2, "type": "topic", "key": "working-hours" });

  stub.answer(
    Method::GET,
    "/brains",
    200,
    page(vec![
      json!({ "id": 40, "kind": "org", "accountKey": "1", "agentKey": "3", "name": "3", "createdAt": 1 }),
    ]),
  );
  stub.answer(
    Method::GET,
    "/org-topics",
    200,
    json!([{ "topic": "working-hours", "brainId": 40, "locked": true, "memories": [{
      "id": 5, "type": "fact", "text": "07:00 to 16:00", "subjects": [topic], "importance": 6, "locked": true,
      "validFrom": 100, "createdAt": 90, "status": "active"
    }] }]),
  );
  stub.answer(
    Method::GET,
    "/brains/40/memories",
    200,
    page(vec![json!({
      "id": 6, "type": "fact", "text": "Reports go out on Friday.", "subjects": [], "importance": 4,
      "nodes": [{ "id": 1, "type": "situation", "text": "a weekly report comes up", "relation": "calls" }], "validFrom": 200, "createdAt": 200, "status": "active",
      "internalOnly": false
    })]),
  );

  assert_eq!(brain.org_brain(1, 3).await.unwrap(), Some(40));
  assert_eq!(brain.org_brain(1, 3).await.unwrap(), Some(40));
  assert_eq!(brain.org_brain(1, 9).await.unwrap(), None);

  let found: Vec<String> = stub
    .seen()
    .into_iter()
    .filter(|seen| seen.path == "/brains")
    .filter_map(|seen| seen.query)
    .collect();

  assert_eq!(found.len(), 2, "a brain found is remembered: {found:?}");
  assert!(
    found[0].contains("kind=org") && found[0].contains("accountKey=1") && found[0].contains("agentKey=3")
  );

  let standing = brain.org_topics(&[10, 40], Audience::External).await.unwrap();

  assert_eq!(stub.one("/org-topics").query.as_deref(), Some("brainIds=10%2C40&audience=external"));
  assert_eq!(standing.len(), 1);
  assert_eq!((standing[0].brain, standing[0].locked), (40, true));
  assert_eq!(standing[0].memories[0].topics, ["working-hours"]);
  assert!(standing[0].memories[0].locked);
  assert!(
    standing[0].memories[0].internal_only,
    "a memory not marked either way is read as internal-only"
  );

  let memories = brain.org_memories(40).await.unwrap();
  let asked = stub.one("/brains/40/memories").query.unwrap_or_default();

  assert!(
    asked.contains("excludeTypes=rumor%2Cepisode") && asked.contains("status=active"),
    "{asked}"
  );
  assert!(!asked.contains("type="), "no type is named, so the read records no use: {asked}");
  assert_eq!(memories[0].read_when.as_deref(), Some("a weekly report comes up"));
  assert!(memories[0].topics.is_empty());
  assert!(!memories[0].internal_only);
}

#[tokio::test]
async fn an_org_brain_the_brain_no_longer_holds_is_let_go_and_found_afresh() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let found = |id: i64| {
    page(vec![
      json!({ "id": id, "kind": "org", "accountKey": "1", "agentKey": "3", "name": "3", "createdAt": 1 }),
    ])
  };

  stub.answer(Method::GET, "/brains", 200, found(40));
  assert_eq!(brain.org_brain(1, 3).await.unwrap(), Some(40));

  stub.answer(
    Method::GET,
    "/org-topics",
    404,
    json!({ "code": "not-found", "error": "There is no brain 40." }),
  );
  stub.answer(Method::GET, "/brains", 200, found(41));

  assert!(brain.org_topics(&[40], Audience::Internal).await.is_err());
  assert_eq!(brain.org_brain(1, 3).await.unwrap(), Some(41), "the unit's brain made again is found");
}

#[tokio::test]
async fn another_agents_memory_is_read_through_the_shared_route_in_the_room_alone() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(Method::GET, "/brains/9/subjects", 200, page(vec![subject(4, "person", "31", None)]));
  stub.answer(Method::GET, "/brains/9/shared/memories", 200, page(vec![written_promise()]));

  let lines = brain.shared_sheet(&chat_agent(), 7, 31, 8).await.unwrap();

  assert!(lines.contains("- [#7 since 1970-01-01] Call back tomorrow."), "{lines}");

  brain.shared_rows(&chat_agent(), Some(7), &["check", "state"]).await.unwrap();

  let seen = stub.seen();
  let asked: Vec<&str> = seen
    .iter()
    .filter(|seen| seen.path.starts_with("/brains/9/") && seen.path != "/brains/9/subjects")
    .map(|seen| {
      assert_eq!(seen.path, "/brains/9/shared/memories");
      seen.query.as_deref().unwrap_or_default()
    })
    .collect();

  assert_eq!(asked.len(), 3);
  assert!(asked.iter().all(|query| query.contains("room=7")), "{asked:?}");
  assert!(asked[..2].iter().all(|query| query.contains("subjectId=4")), "{asked:?}");

  brain.shared_rows(&chat_agent(), None, &["check"]).await.unwrap();

  let last = stub.seen().pop().unwrap().query.unwrap_or_default();

  assert!(!last.contains("room="), "{last}");
}

// A rule or a situation row of the room, as the brain answers it with the nodes it is tied to.
fn rule(id: i64, kind: &str, text: &str, more: Value) -> Value {
  let mut row = json!({
    "id": id, "brainId": 9, "type": kind, "text": text, "subjects": [room("7")], "status": "active",
    "validFrom": 100, "labels": {}, "createdAt": 100
  });

  for (key, value) in more.as_object().unwrap() {
    row[key] = value.clone();
  }

  row
}

#[tokio::test]
async fn a_room_s_rules_are_read_when_their_nodes_say_and_never_stand_as_open() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let tie = |relation: &str, text: &str| json!({ "id": 1, "type": "situation", "text": text, "relation": relation });
  let moved = rule(
    11,
    "rule",
    "Deploys wait for the evening.",
    json!({
      "nodes": [tie("calls", "something is deployed"), tie("ends", "the freeze lifts")],
      "labels": { "event": "job-ended:12" }
    }),
  );
  let unmoved =
    rule(12, "rule", "Answer in one line.", json!({ "nodes": [tie("calls", "asked the time")] }));
  let bare = rule(13, "rule", "Keep it short.", json!({ "labels": { "event": "job-ended:12" } }));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![moved, unmoved, bare]);

  let conditions = brain.conditions(&chat_agent(), 7).await.unwrap();
  let events = [Event {
    kind: "job-ended".into(),
    item: Some(12),
  }];
  let woken = brain.woken(&chat_agent(), 7, &events).await.unwrap();

  assert_eq!(
    conditions
      .iter()
      .map(|row| (row.condition.as_str(), row.action.as_str()))
      .collect::<Vec<_>>(),
    [
      ("something is deployed", "Deploys wait for the evening."),
      ("asked the time", "Answer in one line."),
      ("", "Keep it short."),
    ]
  );
  assert_eq!(woken.iter().map(|row| row.id).collect::<Vec<_>>(), [11, 13]);
  assert!(brain.standing(&chat_agent(), 7).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_instructions_are_recalled_recording_nothing_and_read_in_the_order_chosen() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  stub.answer(
    Method::POST,
    "/brains/9/recall",
    200,
    json!({ "block": "", "chosen": [{ "memoryId": 22 }, { "memoryId": 21 }] }),
  );
  served(
    &stub,
    vec![
      rule(21, "rule", "Second.", json!({})),
      rule(22, "fact", "First.", json!({ "heldBy": "holder-a" })),
    ],
  );

  let ask = InstructionAsk {
    chat: 7,
    speakers: vec![5],
    words: "Deploy it.".into(),
    budget_tokens: 900,
  };
  let picked = brain.instructions(&chat_agent(), &ask).await.unwrap();

  assert_eq!(
    picked,
    [
      Instruction {
        id: 22,
        kind: "fact".into(),
        holder: Some("holder-a".into()),
        key: None,
        text: "First.".into(),
        situations: vec![],
      },
      Instruction {
        id: 21,
        kind: "rule".into(),
        holder: None,
        key: None,
        text: "Second.".into(),
        situations: vec![],
      },
    ]
  );
  assert_eq!(
    stub.one("/brains/9/recall").json(),
    json!({
      "room": { "type": "room", "key": "7" }, "speakers": [{ "type": "person", "key": "5" }],
      "words": "Deploy it.", "budgetTokens": 900, "record": false, "only": "instructions"
    })
  );

  let read = stub.one("/brains/9/memories").query.unwrap_or_default();

  assert!(read.contains("ids=22%2C21") && read.contains("record=false"), "{read}");
}

#[tokio::test]
async fn a_held_row_names_the_nodes_its_holder_declared_and_the_node_of_every_turn_is_read_by_its_key() {
  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));
  let tie = |id: i64, kind: &str, relation: &str| json!({ "id": id, "type": kind, "text": "n", "relation": relation, "declared": true });
  let held =
    |id: i64, nodes: Value| rule(id, "fact", "A rule.", json!({ "heldBy": "holder-a", "nodes": nodes }));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(
    &stub,
    vec![
      held(31, json!([tie(2, "situation", "calls"), tie(3, "matter", "ends")])),
      held(32, json!([tie(4, "matter", "calls")])),
      held(33, json!([tie(3, "situation", "ends")])),
      held(34, json!([{ "id": 2, "type": "situation", "text": "n", "relation": "calls" }])),
    ],
  );

  let rows = brain.held_rows(&chat_agent()).await.unwrap();

  assert_eq!(
    rows.iter().map(|row| row.nodes.clone()).collect::<Vec<_>>(),
    [vec![2], vec![4], vec![], vec![]]
  );

  let stub = Stub::start().await;
  let brain = HttpBrain::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/brains", 200, brains());
  served(&stub, vec![rule(5, "situation", "Every turn.", json!({ "key": "node:always" }))]);

  assert_eq!(brain.always_node(&chat_agent()).await.unwrap(), Some(5));

  let read = stub.one("/brains/9/memories").query.unwrap_or_default();

  assert!(read.contains("node=true") && read.contains("key=node%3Aalways"), "{read}");
}
