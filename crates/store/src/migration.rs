//! The migrations that make the store's tables, from the 1.0.0 baseline (docs/boundary-api.md, 「Its tables」).
//! The record of what ran is a table of the store's own, so the store may share a database with another
//! service's tables without either's record standing in the other's way.

mod m20261124_000001_baseline;

use bmo_app_store::adopt;
use sea_orm::DatabaseConnection;
use sea_orm_migration::prelude::*;

/// The table the store's migrations keep the record of what ran in.
pub const MIGRATIONS_TABLE: &str = "gate_migrations";

/// The migration that makes every table.
pub const TABLES: &str = m20261124_000001_baseline::NAME;

/// Every table the store's migrations make, beside the record of what ran.
pub const OWN_TABLES: [&str; 7] = [
  "document_translations",
  "gate_options",
  "gate_roads",
  "judgements",
  "reference_offers",
  "reference_verdicts",
  "web_gate_chats",
];

/// The record an install from before 1.0.0 holds once every migration of its last release ran. Its schema
/// is the baseline's.
pub const BEFORE: [&str; 8] = [
  "m20261019_000001_tables",
  "m20261023_000001_translation_failures",
  "m20261024_000001_offer_rules",
  "m20261026_000001_judgement_lines",
  "m20261026_000002_sanitised_texts",
  "m20261029_000001_retired_tables",
  "m20261102_000001_option_wait",
  "m20261112_000001_road_event",
];

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
  fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![Box::new(m20261124_000001_baseline::Migration)]
  }

  fn migration_table_name() -> DynIden {
    Alias::new(MIGRATIONS_TABLE).into_iden()
  }
}

/// The migrations run, the baseline first. A database whose record names every migration of the last
/// release before 1.0.0, and nothing else, has that record rewritten to name the baseline alone, touching no
/// table and no row; one whose record names only part of them is refused.
pub async fn up(db: &DatabaseConnection) -> Result<(), DbErr> {
  adopt(db, MIGRATIONS_TABLE, &BEFORE, TABLES).await?;
  Migrator::up(db, None).await
}
