//! What the gate writes into its records (`docs/gates.md`, 「What a turn records」): a row for each road the
//! agency tells was walked, with the tokens the road reported, and a judgement written into a room's log.

use std::time::SystemTime;

use sea_orm::sea_query::Expr;
use sea_orm::{
  ActiveModelTrait, ActiveValue::Set, DatabaseConnection, DbErr, EntityTrait, NotSet, QuerySelect,
};

use crate::entity::{gate_roads, judgements};

/// The tokens a road reported; none where it reported none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spent {
  pub input_tokens: Option<i64>,
  pub output_tokens: Option<i64>,
  pub cache_read_tokens: Option<i64>,
  pub cache_write_tokens: Option<i64>,
}

/// Now, in epoch milliseconds.
pub fn now() -> i64 {
  SystemTime::now()
    .duration_since(SystemTime::UNIX_EPOCH)
    .map_or(0, |since| since.as_millis() as i64)
}

/// One road a run walked: the stage, what it was for, the provider and model, how it ended, how long it held the
/// run, what it spent, and the round and the run it belongs to.
pub struct Road<'a> {
  pub stage: &'a str,
  pub chat_id: Option<i64>,
  pub message_id: Option<i64>,
  pub provider: &'a str,
  pub model: &'a str,
  pub outcome: &'a str,
  pub ms: i64,
  pub spent: &'a Spent,
  pub round: Option<&'a str>,
  pub run: Option<&'a str>,
  /// How full the session's context window stood once the run ended, where a session reported it.
  pub context_ratio: Option<f64>,
  /// The number of the agency's event the road came in.
  pub event: Option<i64>,
}

/// The road written, or why the database would not take it.
pub async fn write_road(db: &DatabaseConnection, road: &Road<'_>) -> Result<(), DbErr> {
  let row = gate_roads::ActiveModel {
    id: NotSet,
    stage: Set(road.stage.to_owned()),
    chat_id: Set(road.chat_id),
    message_id: Set(road.message_id),
    provider: Set(road.provider.to_owned()),
    model: Set(road.model.to_owned()),
    outcome: Set(road.outcome.to_owned()),
    ms: Set(road.ms),
    created_at: Set(now()),
    input_tokens: Set(road.spent.input_tokens),
    output_tokens: Set(road.spent.output_tokens),
    cache_read_tokens: Set(road.spent.cache_read_tokens),
    cache_write_tokens: Set(road.spent.cache_write_tokens),
    round: Set(road.round.map(str::to_owned)),
    run: Set(road.run.map(str::to_owned)),
    rowid: NotSet,
    context_ratio: Set(road.context_ratio),
    event: Set(road.event),
  };

  row.insert(db).await.map(|_| ())
}

/// The newest number of the agency's events a road was written with, none where no road came in one.
pub async fn newest_event(db: &DatabaseConnection) -> Result<Option<i64>, DbErr> {
  let newest: Option<Option<i64>> = gate_roads::Entity::find()
    .select_only()
    .column_as(Expr::col(gate_roads::Column::Event).max(), "newest")
    .into_tuple()
    .one(db)
    .await?;

  Ok(newest.flatten())
}

/// One line a model was asked of a candidate, exactly as the model read it, and what it answered of that line;
/// none where its answer was not read.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AskedLine {
  pub line: String,
  pub answer: Option<String>,
}

/// What was decided about a room's message, as the room's log shows it: the verdict line, the whole of what was
/// answered or why nothing was, how long it took, the round it belongs to, and the lines a model was asked of its
/// candidates.
pub struct Judgement<'a> {
  pub chat_id: i64,
  pub message_id: Option<i64>,
  pub stage: &'a str,
  pub verdict: &'a str,
  pub detail: Option<&'a str>,
  pub ms: Option<i64>,
  pub round: Option<&'a str>,
  pub lines: &'a [AskedLine],
}

/// The lines a judgement row keeps, as written; none where it keeps none or they cannot be read.
pub fn lines_of(row: &judgements::Model) -> Vec<AskedLine> {
  row
    .lines
    .as_deref()
    .and_then(|lines| serde_json::from_str(lines).ok())
    .unwrap_or_default()
}

/// A decision written into the room's log, answering the row as written; one the database would not take is
/// said and lost.
pub async fn judgement(db: &DatabaseConnection, judgement: &Judgement<'_>) -> Option<judgements::Model> {
  let row = judgements::ActiveModel {
    id: NotSet,
    chat_id: Set(judgement.chat_id),
    message_id: Set(judgement.message_id),
    stage: Set(judgement.stage.to_owned()),
    verdict: Set(judgement.verdict.to_owned()),
    detail: Set(judgement.detail.map(str::to_owned)),
    created_at: Set(now()),
    ms: Set(judgement.ms),
    round: Set(judgement.round.map(str::to_owned)),
    rowid: NotSet,
    lines: Set(
      (!judgement.lines.is_empty()).then(|| serde_json::to_string(judgement.lines).unwrap_or_default()),
    ),
  };

  match row.insert(db).await {
    Ok(written) => Some(written),
    Err(why) => {
      eprintln!("{}: a judgement could not be recorded: {why}", judgement.stage);
      None
    }
  }
}
