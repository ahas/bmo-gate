//! A store of a test's own as a database of its own (`docs/layout.md`, 「The rules the layout keeps」): the store
//! migrated once per harness process into a template database, and each test handed a copy of it, through
//! `bmo-app-testing`'s scratch databases. A copy is dropped when its test is done, and the test fails if it cannot
//! be.

use bmo_app_testing::postgres::{Databases, address_of, drop_apart};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, SqlxPostgresConnector, Statement, Value};
use sqlx::postgres::PgPoolOptions;

/// The harness's templates and copies, the former prefixes those a checkout behind this module still makes them
/// under, which the sweep drops as it drops its own.
static DATABASES: Databases = Databases::new("bmo_gate_test_tmpl_", "bmo_gate_test_copy_")
  .formerly(&["gate_rs_tmpl_", "gate_rs_copy_"]);
/// The database an unread scratch names, which is never made.
const UNREAD: &str = "bmo_gate_test_unread";

/// A connection to a database of the test server.
pub async fn connect(database: &str) -> DatabaseConnection {
  gate_store::connect(&address_of(database), 4).await.expect("the database answers")
}

/// A database of the test's own, dropped when the guard goes.
pub struct Scratch {
  database: String,
  db: DatabaseConnection,
}

impl Scratch {
  /// A migrated, empty store.
  pub async fn new() -> Scratch {
    let database = DATABASES
      .copy(|template| async move {
        let db = connect(&template).await;

        gate_store::migration::up(&db).await.expect("the template migrates");
        db.close().await.expect("the template's connection closes");
      })
      .await;

    Self::over(database).await
  }

  /// A database no migration has run in.
  pub async fn blank() -> Scratch {
    Self::over(DATABASES.blank().await).await
  }

  /// No database at all: a connection that would open at its first statement, to a database nobody makes, for a
  /// test whose every answer comes before the store is read.
  pub fn unread() -> Scratch {
    let pool = PgPoolOptions::new()
      .connect_lazy(&address_of(UNREAD))
      .expect("the test server's address reads");

    Scratch {
      database: String::new(),
      db: SqlxPostgresConnector::from_sqlx_postgres_pool(pool),
    }
  }

  async fn over(database: String) -> Scratch {
    let db = connect(&database).await;

    Scratch { database, db }
  }

  pub fn db(&self) -> &DatabaseConnection {
    &self.db
  }

  /// The database's address, as a reader handed one opens it.
  pub fn address(&self) -> String {
    address_of(&self.database)
  }
}

impl Scratch {
  /// A statement run as written, answering whether it ran.
  pub async fn run(&self, sql: &str, values: Vec<Value>) -> Result<(), sea_orm::DbErr> {
    self
      .db
      .execute(Statement::from_sql_and_values(DbBackend::Postgres, sql, values))
      .await
      .map(|_| ())
  }

  /// A count a statement answers.
  pub async fn count(&self, sql: &str, values: Vec<Value>) -> i64 {
    let row = self
      .db
      .query_one(Statement::from_sql_and_values(DbBackend::Postgres, sql, values))
      .await
      .unwrap()
      .expect("a count answers a row");

    row.try_get_by_index::<i64>(0).unwrap()
  }

  /// The text column a statement answers in every row, in order.
  pub async fn texts(&self, sql: &str, values: Vec<Value>) -> Vec<String> {
    let rows = self
      .db
      .query_all(Statement::from_sql_and_values(DbBackend::Postgres, sql, values))
      .await
      .unwrap();

    rows.iter().map(|row| row.try_get_by_index::<String>(0).unwrap()).collect()
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let database = std::mem::take(&mut self.database);

    if database.is_empty() {
      return;
    }

    if let Err(error) = drop_apart(database, None)
      && !std::thread::panicking()
    {
      panic!("the scratch database is dropped: {error}");
    }
  }
}
