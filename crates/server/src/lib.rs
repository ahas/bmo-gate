//! The gate's service (`docs/boundary-api.md`): every route the boundary states, behind the gate's token or a unit's key,
//! and the watches the service keeps going beside them — the agency's road events written into the road records,
//! and the receiver's draft rows written as the `draft` stage — until it is stopped and drained.

pub mod answer;
pub mod callers;
pub mod designed;
pub mod drafts;
pub mod routes;
pub mod settings;
pub mod stop;
pub mod watches;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use gate_codes::Code;
use gate_ports::Peer;
use gate_ports::accounts::{HttpAccounts, Judged, PlatformMode};
use gate_ports::agency::HttpAgency;
use gate_ports::brain::HttpBrain;
use gate_ports::gateway::HttpGateway;
use gate_ports::receiver::HttpReceiver;
use gate_reference::Reference;
use gate_runs::Runs;
use gate_stages::document_translation::Queue;
use gate_stages::translator::Intake;
use gate_stages::{Reading, Stages};
use sea_orm::DatabaseConnection;

use crate::answer::Refused;
use crate::callers::Callers;
use crate::settings::{Settings, Unit, Unread, platform_mode};
use crate::stop::Stop;

/// Everything a route stands on: the gates and the reference road, the document translations' queue, the
/// translations' intake, the token the callers present or the account service that judges their keys, the data
/// root, and whether the service is stopping.
pub struct App {
  pub stages: Arc<Stages>,
  pub reference: Arc<Reference>,
  pub queue: Queue,
  pub translations: Intake,
  pub token: String,
  pub callers: Callers,
  pub data_root: PathBuf,
  pub stop: Stop,
}

/// Whether an `Authorization` header admits a caller holding the configured token: a bearer of exactly that token.
/// An empty configured token admits no one, an empty bearer least of all.
pub fn admitted(token: &str, authorization: Option<&str>) -> bool {
  let presented = authorization.and_then(|value| value.strip_prefix("Bearer "));

  !token.is_empty() && presented == Some(token)
}

/// Lets a request through with the gate's token, or with the key of a unit the account service says holds what the
/// route needs and acts for whoever the call names. A bearer that is neither is refused 403 where the account service judges keys, and a request with
/// no bearer at all, or none the gate can judge, 401.
async fn bearer(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
  let authorization = request.headers().get(AUTHORIZATION).and_then(|value| value.to_str().ok());

  if admitted(&app.token, authorization) {
    return next.run(request).await;
  }

  let given = authorization.and_then(|value| value.strip_prefix("Bearer ")).unwrap_or_default();

  if given.is_empty() || !app.callers.judges() {
    return Refused::new(Code::Unauthorized, "the token is missing or wrong").into_response();
  }

  let people = callers::people(request.headers());

  match app.callers.admit(given, request.method(), request.uri().path(), &people).await {
    Ok(()) => next.run(request).await,
    Err(refused) => refused.into_response(),
  }
}

async fn absent() -> Refused {
  Refused::new(Code::NoRoute, "no route answers this method and path")
}

/// Every route, behind the bearer check.
pub fn router(app: Arc<App>) -> Router {
  routes::all()
    .fallback(absent)
    .method_not_allowed_fallback(absent)
    .layer(middleware::from_fn_with_state(app.clone(), bearer))
    .with_state(app)
}

fn peer(address: &str, token: Option<String>) -> Result<Peer, Unread> {
  Peer::new(address, token).map_err(|why| Unread(why.to_string()))
}

/// The gate's database as its settings name it, holding so many connections, neither migrated nor checked.
pub async fn database(settings: &Settings, connections: u32) -> Result<DatabaseConnection, Unread> {
  gate_store::connect(&settings.database, connections)
    .await
    .map_err(|why| Unread(format!("the database: {why}")))
}

/// The unit the gate calls at its address: under the gate's own `key` where it holds one, which a unit of the platform
/// judges through the account service, asked again under the token the settings name for the unit where it refuses
/// the key; on that token alone where the gate holds no key.
pub fn callee(settings: &Settings, unit: &Unit, key: Option<&str>) -> Result<Peer, Unread> {
  let token = settings.unit_token(unit)?;

  match key {
    Some(key) => Ok(peer(&unit.address, Some(key.to_owned()))?.or_under(token)),
    None => peer(&unit.address, token),
  }
}

/// The stages as the settings make them over `db`: the runs on the agency and its gateway, and the readings the
/// translator's checks stand on. The agency is called under the gate's `key` where it holds one.
pub fn stages(
  settings: &Settings,
  db: DatabaseConnection,
  key: Option<&str>,
) -> Result<Arc<Stages>, Unread> {
  let agency = Arc::new(HttpAgency::new(callee(settings, &settings.agency, key)?));
  let gateway =
    HttpGateway::new(peer(&settings.gateway.address, None)?, settings.env_file(&settings.gateway.key_file));
  let gateway = Arc::new(gateway.keyed(key.filter(|_| settings.gateway.takes_key()).map(str::to_owned)));
  let mut runs = Runs::new(
    db.clone(),
    agency,
    gateway,
    settings.chat_agent.clone(),
    settings.session_folder.clone(),
  );

  runs.run_agent = settings.run_agent.clone();
  let reading = Reading {
    set_aside: settings.reading.set_aside.clone(),
    wording: settings.reading.wording.clone(),
  };

  Ok(Arc::new(Stages::new(runs, reading)))
}

/// The account service as the settings name it, called with its token and, where the gate holds one, under the
/// gate's `key`; none where the settings name none.
pub fn accounts(settings: &Settings, key: Option<&str>) -> Result<Option<HttpAccounts>, Unread> {
  match &settings.accounts {
    Some(unit) => Ok(Some(HttpAccounts::new(peer(&unit.address, settings.unit_token(unit)?)?.keyed(key)))),
    None => Ok(None),
  }
}

/// The reference road as the settings make it over the gates: the brain, the account service judged by the platform
/// mode and the receiver it reads, and the folder the shipped pieces' bodies are read under. Settings naming no
/// account service place no subject in a unit. The brain and the receiver are called under the gate's `key` where it
/// holds one.
pub fn reference(
  settings: &Settings,
  stages: Arc<Stages>,
  mode: PlatformMode,
  service: Option<HttpAccounts>,
  key: Option<&str>,
) -> Result<Arc<Reference>, Unread> {
  let accounts = Arc::new(Judged::new(mode, service));

  Ok(Arc::new(Reference {
    stages,
    brain: Arc::new(HttpBrain::new(callee(settings, &settings.brain, key)?)),
    accounts,
    receiver: Arc::new(HttpReceiver::new(callee(settings, &settings.receiver, key)?)),
    shipped: settings.shipped.as_ref().map(|shipped| shipped.folder.clone()),
  }))
}

/// The gate's own key, read where the gate judges permissions and names an account service: the file the deployment
/// makes under the data root. A key not read is said in one line and leaves every call on the token as before.
fn own_key(settings: &Settings, mode: PlatformMode) -> Option<String> {
  if mode == PlatformMode::Standalone || settings.accounts.is_none() {
    return None;
  }

  match designed::identity_key(&settings.data_root) {
    Ok(key) => Some(key),
    Err(why) => {
      eprintln!("gate-server: {why}, so no relation is declared and every unit is called on its token");
      None
    }
  }
}

/// The service as its settings make it, judging permissions as `mode` says: the store connected and migrated, every
/// port, the gates and the road, and the account service that judges the keys the callers present, where the gate
/// judges permissions and names one.
pub async fn stand(settings: &Settings, mode: PlatformMode) -> Result<Arc<App>, Unread> {
  let db = database(settings, 16).await?;

  gate_store::migration::up(&db)
    .await
    .map_err(|why| Unread(format!("the migration: {why}")))?;

  let key = own_key(settings, mode);
  let service = accounts(settings, key.as_deref())?;
  let stages = stages(settings, db, key.as_deref())?;
  let reference = reference(settings, stages.clone(), mode, service.clone(), key.as_deref())?;
  let token = settings
    .token(&settings.token_file)?
    .ok_or_else(|| Unread("the gate's token file is empty".into()))?;
  let callers = service
    .filter(|_| mode == PlatformMode::Console)
    .map_or_else(Callers::none, Callers::judged_by);

  Ok(Arc::new(App {
    stages,
    reference,
    queue: Queue::default(),
    translations: Intake::of_policy(),
    token,
    callers,
    data_root: settings.data_root.clone(),
    stop: Stop::default(),
  }))
}

/// The account service the gate's relations are declared to, called under the gate's key: none where the gate
/// judges no permissions, names no account service or holds no key.
pub fn declaration(settings: &Settings, mode: PlatformMode) -> Result<Option<HttpAccounts>, Unread> {
  let key = (mode == PlatformMode::Console && settings.accounts.is_some())
    .then(|| designed::identity_key(&settings.data_root).ok())
    .flatten();

  match key {
    Some(key) => accounts(settings, Some(&key)),
    None => Ok(None),
  }
}

/// The service answering at its listen address, its watches going beside it, until SIGTERM or an interrupt stops
/// it and its calls in hand are drained (`docs/boundary-api.md`, 「Stopping」).
pub async fn serve(settings: Settings) -> Result<(), Unread> {
  let mode = platform_mode(&settings.data_root);
  let app = stand(&settings, mode).await?;
  let declaring = declaration(&settings, mode)?;
  let listener = tokio::net::TcpListener::bind(&settings.listen)
    .await
    .map_err(|why| Unread(format!("{}: {why}", settings.listen)))?;
  let stop = app.stop.clone();

  tokio::spawn(stop.clone().on_signal());
  watches::start(app.clone(), watches::REOPEN);

  if let Some(accounts) = declaring {
    tokio::spawn(designed::keep_declared(accounts, designed::PAUSE));
  }

  println!("gate-server: answering at {}", settings.listen);

  stop::drain(listener, router(app), stop, stop::DRAIN)
    .await
    .map_err(|why| Unread(why.to_string()))
}
