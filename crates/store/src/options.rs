//! The gate options rows (`docs/api.md`, 「Gates」): each agent's switches, a companion's copied from another's.

use sea_orm::{
  ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, NotSet,
  QueryFilter, TransactionTrait,
};

use crate::entity::gate_options;

/// A companion's gate options made from another agent's, every row copied as it stands under the companion's
/// name in place of any it held; an agent with no rows copies nothing.
pub async fn copy(db: &DatabaseConnection, agent: &str, from: &str, at: i64) -> Result<(), DbErr> {
  let rows = gate_options::Entity::find()
    .filter(gate_options::Column::Agent.eq(from))
    .all(db)
    .await?;

  if rows.is_empty() {
    return Ok(());
  }

  let written = db.begin().await?;

  gate_options::Entity::delete_many()
    .filter(gate_options::Column::Agent.eq(agent))
    .exec(&written)
    .await?;

  for row in rows {
    gate_options::ActiveModel {
      key: Set(row.key),
      agent: Set(agent.to_owned()),
      thinking: Set(row.thinking),
      answer_tokens: Set(row.answer_tokens),
      set_at: Set(at),
      enabled: Set(row.enabled),
      rowid: NotSet,
    }
    .insert(&written)
    .await?;
  }

  written.commit().await
}
