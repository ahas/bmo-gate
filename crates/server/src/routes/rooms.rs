//! A room whose number changed (`docs/api.md`, 「Rooms」): every row the gate keeps of it put under the new number,
//! and under its messages' new numbers, in one transaction.

use std::collections::HashSet;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use bmo_gate_client::{RoomMove, RoomMoved, RoomRows};
use gate_codes::Code;
use gate_stages::sql;
use sea_orm::{DbErr, TransactionTrait, Value};

use crate::App;
use crate::answer::{Answered, Body, Refused};

/// The most bytes a move takes, so a room of many messages is moved in one call.
pub const MOST_BYTES: usize = 16 * 1024 * 1024;

/// The statement putting one table's rows of the room `$1` under `$2` and each message under its new number in
/// `$3`, read off the rows as they stood.
fn moved(table: &str) -> String {
  format!(
    r#"UPDATE "{table}" SET "chat_id" = $2, "message_id" = placed."message_id" FROM (
         SELECT held."id", COALESCE(message."to", held."message_id") AS "message_id" FROM "{table}" held
         LEFT JOIN jsonb_to_recordset($3::jsonb) AS message("from" bigint, "to" bigint)
           ON message."from" = held."message_id"
         WHERE held."chat_id" = $1
       ) placed WHERE "{table}"."id" = placed."id""#
  )
}

/// The room's verdicts that would stand beside an equal one once moved, let go: one verdict stands for a gate, a
/// message and a candidate, the new room's own first, then the oldest.
const DOUBLED: &str = r#"DELETE FROM "reference_verdicts" WHERE "id" IN (
  SELECT "id" FROM (
    SELECT held."id", row_number() OVER (
      PARTITION BY held."stage", held."slug", COALESCE(message."to", held."message_id", -1)
      ORDER BY held."chat_id" = $2 DESC, held."id"
    ) AS "place"
    FROM "reference_verdicts" held
    LEFT JOIN jsonb_to_recordset($3::jsonb) AS message("from" bigint, "to" bigint)
      ON held."chat_id" = $1 AND message."from" = held."message_id"
    WHERE held."chat_id" IN ($1, $2)
  ) placed WHERE "place" > 1
)"#;

async fn carry(app: &App, moving: &RoomMove, messages: &str) -> Result<RoomRows, DbErr> {
  let values =
    || -> Vec<Value> { vec![moving.from_room_id.into(), moving.to_room_id.into(), messages.into()] };
  let unit = app.stages.runs.db.begin().await?;
  let doubled = sql::run(&unit, DOUBLED, values()).await?;
  let rows = RoomRows {
    judgements: sql::run(&unit, &moved("judgements"), values()).await?,
    gate_roads: sql::run(&unit, &moved("gate_roads"), values()).await?,
    reference_offers: sql::run(&unit, &moved("reference_offers"), values()).await?,
    reference_verdicts: doubled + sql::run(&unit, &moved("reference_verdicts"), values()).await?,
  };

  unit.commit().await?;

  Ok(rows)
}

pub async fn move_room(
  State(app): State<Arc<App>>,
  Body(moving): Body<RoomMove>,
) -> Answered<Json<RoomMoved>> {
  if moving.from_room_id == moving.to_room_id {
    return Err(Refused::new(Code::BadRequest, "fromRoomId and toRoomId are one room"));
  }

  let mut seen = HashSet::new();

  if let Some(twice) = moving.messages.iter().find(|message| !seen.insert(message.from)) {
    return Err(Refused::new(Code::BadRequest, format!("messages gives message {} twice", twice.from)));
  }

  let messages = serde_json::to_string(&moving.messages).map_err(Refused::failed)?;
  let moved = carry(&app, &moving, &messages).await.map_err(Refused::database)?;

  app.reference.brain.forget_rooms(&[moving.from_room_id, moving.to_room_id]);

  Ok(Json(RoomMoved { moved }))
}
