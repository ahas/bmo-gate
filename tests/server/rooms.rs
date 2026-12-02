//! A room whose number changed (`docs/api.md`, 「Rooms」): its rows and their messages are put under the new numbers,
//! a second call changes nothing, the call turned round puts everything back, and a verdict never stands twice.

use reqwest::StatusCode;
use serde_json::{Value, json};

use super::{Ground, ROOM, ground, refused};

/// The number the room changes to.
const NEW: i64 = -90;

/// The tables a move changes.
const TABLES: [&str; 4] = ["judgements", "gate_roads", "reference_offers", "reference_verdicts"];

/// One row of every table in a room, under a message or under none; a verdict's slug names a person by the number.
async fn write(ground: &Ground, room: i64, message: Option<i64>) {
  for sql in [
    r#"INSERT INTO judgements (chat_id, message_id, stage, verdict, round, created_at)
       VALUES ($1, $2, 'chat', 'SKIP', 'round:7:1:1', 1)"#,
    r#"INSERT INTO gate_roads (chat_id, message_id, stage, provider, model, outcome, ms, created_at)
       VALUES ($1, $2, 'chat', 'p', 'm', 'answered', 1, 1)"#,
    r#"INSERT INTO reference_offers (chat_id, message_id, stage, held, asked, by_item, by_keyword, by_person, capped, slugs, created_at)
       VALUES ($1, $2, 'chat', 1, 1, 0, 0, 0, 0, '["person-7"]', 1)"#,
    r#"INSERT INTO reference_verdicts (chat_id, message_id, stage, slug, created_at) VALUES ($1, $2, 'chat', 'person-7', 1)"#,
  ] {
    ground.scratch.run(sql, vec![room.into(), message.into()]).await.unwrap();
  }
}

/// Every row of the tables a move changes, whole.
async fn held(ground: &Ground) -> Vec<Vec<String>> {
  let mut all = vec![];

  for table in TABLES {
    let sql = format!("SELECT to_jsonb(held)::text FROM {table} held ORDER BY id");

    all.push(ground.scratch.texts(&sql, vec![]).await);
  }

  all
}

/// Where a table's rows stand, in the order they were written.
async fn places(ground: &Ground, table: &str) -> Vec<String> {
  let sql = format!("SELECT concat(chat_id, '/', message_id) FROM {table} ORDER BY id");

  ground.scratch.texts(&sql, vec![]).await
}

async fn moved(ground: &Ground, from: i64, to: i64, messages: Value) -> Value {
  let (status, body) = ground
    .post("/room-moves", json!({ "fromRoomId": from, "toRoomId": to, "messages": messages }))
    .await;

  assert_eq!(status, StatusCode::OK, "{body}");

  body["moved"].clone()
}

fn rows(each: u64) -> Value {
  json!({ "judgements": each, "gateRoads": each, "referenceOffers": each, "referenceVerdicts": each })
}

#[tokio::test]
async fn a_room_moves_with_its_messages_and_back() {
  let ground = ground("room-move", |_| None).await;

  for (room, message) in [(ROOM, Some(10)), (ROOM, Some(11)), (ROOM, Some(30)), (ROOM, None), (8, Some(10))]
  {
    write(&ground, room, message).await;
  }

  ground
    .scratch
    .run(
      "INSERT INTO gate_roads (stage, provider, model, outcome, ms, created_at) VALUES ('chat', 'p', 'm', 'answered', 1, 1)",
      vec![],
    )
    .await
    .unwrap();

  let before = held(&ground).await;
  // A message's new number is another's old one.
  let there = json!([{ "from": 10, "to": 11 }, { "from": 11, "to": 12 }]);

  assert_eq!(moved(&ground, ROOM, NEW, there.clone()).await, rows(4));

  for table in TABLES {
    assert_eq!(
      places(&ground, table).await[..5],
      ["-90/11", "-90/12", "-90/30", "-90/", "8/10"],
      "{table}"
    );
  }

  assert_eq!(*ground.brain.forgotten_rooms.lock().unwrap(), [ROOM, NEW]);

  let after = held(&ground).await;

  assert_eq!(moved(&ground, ROOM, NEW, there).await, rows(0));
  assert_eq!(held(&ground).await, after);

  let back = json!([{ "from": 11, "to": 10 }, { "from": 12, "to": 11 }]);

  assert_eq!(moved(&ground, NEW, ROOM, back).await, rows(4));
  assert_eq!(held(&ground).await, before);
}

#[tokio::test]
async fn a_verdict_that_would_stand_twice_goes() {
  let ground = ground("room-verdicts", |_| None).await;

  for (room, message) in [
    (ROOM, None),
    (ROOM, Some(1)),
    (ROOM, Some(2)),
    (ROOM, Some(3)),
    (NEW, None),
    (NEW, Some(5)),
  ] {
    write(&ground, room, message).await;
  }

  // One meets the new room's own, one another of the old room's, and one under no message the new room's.
  let messages = json!([{ "from": 1, "to": 5 }, { "from": 2, "to": 3 }]);

  assert_eq!(moved(&ground, ROOM, NEW, messages).await, rows(4));
  assert_eq!(places(&ground, "reference_verdicts").await, ["-90/3", "-90/", "-90/5"]);
  assert_eq!(places(&ground, "judgements").await.len(), 6);
}

#[tokio::test]
async fn a_move_that_names_one_room_or_one_message_twice_is_refused_and_a_long_one_is_taken() {
  let ground = ground("room-refused", |_| None).await;
  let twice = json!([{ "from": 1, "to": 2 }, { "from": 1, "to": 3 }]);

  for body in [
    json!({ "fromRoomId": ROOM, "toRoomId": ROOM, "messages": [] }),
    json!({ "fromRoomId": ROOM, "toRoomId": NEW, "messages": twice }),
  ] {
    let (status, body) = ground.post("/room-moves", body).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    refused(&body, "bad-request");
  }

  // Some three megabytes, past what a route takes by default.
  let first = 1_000_000_000_000_000_i64;
  let long: Vec<Value> = (first..first + 60_000)
    .map(|number| json!({ "from": number, "to": number + 1 }))
    .collect();

  write(&ground, ROOM, Some(first + 59_999)).await;

  assert_eq!(moved(&ground, ROOM, NEW, long.into()).await, rows(1));
  assert_eq!(places(&ground, "judgements").await, ["-90/1000000000060000"]);
}
