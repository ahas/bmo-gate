//! Trials (`docs/api.md`, 「Trials」): the trials kept, read back oldest first. No gate stands, so none is added
//! and none is read by a gate's name.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use bmo_gate_client::{NewTrial, Page, Trial, TrialQuery};
use gate_store::entity::web_gate_chats;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::App;
use crate::answer::{Answered, Body, Query, Refused};
use crate::routes::gates::no_gate;
use crate::routes::judgements::page;

fn trial_of(row: web_gate_chats::Model) -> Trial {
  Trial {
    id: row.id,
    gate_name: row.stage,
    user_name: row.user_name,
    prompt: row.prompt,
    answer: row.answer,
    ms: row.ms,
    created_at: row.created_at,
  }
}

pub async fn add(Body(asked): Body<NewTrial>) -> Refused {
  no_gate(&asked.gate_name)
}

pub async fn list(
  State(app): State<Arc<App>>,
  Query(asked): Query<TrialQuery>,
) -> Answered<Json<Page<Trial>>> {
  if let Some(gate_name) = &asked.gate_name {
    return Err(no_gate(gate_name));
  }

  let limit = page(asked.limit);
  let mut found = web_gate_chats::Entity::find();

  if let Some(after) = asked.after {
    found = found.filter(web_gate_chats::Column::Id.gt(after));
  }
  if let Some(before) = asked.before {
    found = found.filter(web_gate_chats::Column::Id.lt(before));
  }

  let mut rows = found
    .order_by_asc(web_gate_chats::Column::Id)
    .limit(limit + 1)
    .all(&app.stages.db)
    .await
    .map_err(Refused::database)?;
  let more = rows.len() as u64 > limit;

  rows.truncate(limit as usize);

  Ok(Json(Page::of(rows.into_iter().map(trial_of).collect(), more)))
}
