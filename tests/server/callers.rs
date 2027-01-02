//! A unit calls the gate under a key of its own (`docs/boundary-api.md`, 「The relations the gate declares」): the
//! account service names the unit the key belongs to and says whether it holds what the route needs, a key it does
//! not know or one holding less is refused, the gate's token is taken as before, the gate's relations are declared
//! under its key, and `relations.toml` stands in the gate's own namespace.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::routing::{post, put};
use gate_ports::Peer;
use gate_ports::accounts::HttpAccounts;
use gate_ports::http::Caller;
use gate_server::callers::{Callers, needs};
use gate_server::designed::{self, NAMESPACE};
use serde_json::{Value, json};

use super::{Ground, ground_over, refused};
use crate::support::scratch::Scratch;
use crate::support::stub::Stub;

/// The token the account service takes of the gate.
const ACCOUNTS_TOKEN: &str = "accounts-token";

/// The key the gate calls under, and the keys of the units that call it.
const OWN_KEY: &str = "gate-own-key";
const RECEIVER_KEY: &str = "receiver-key";
const WEB_KEY: &str = "web-key";
const AGENCY_KEY: &str = "agency-key";
const EYE_KEY: &str = "eye-key";
const SONG_KEY: &str = "song-key";
const RESEARCH_KEY: &str = "research-key";
const VOICE_KEY: &str = "voice-key";
const PAINT_KEY: &str = "paint-key";
const NOBODY_KEY: &str = "nobody-key";

/// A declaration the account service was handed, with the key it came under.
type Declaration = (Option<String>, Value);

/// What the account service stood in for knows: each key's unit, the relations given as `(subject, relation,
/// object)`, what it was asked, and the declarations it was handed with the key each came under.
#[derive(Clone, Default)]
struct Accounts {
  keys: Arc<Mutex<BTreeMap<String, String>>>,
  tuples: Arc<Mutex<BTreeSet<(String, String, String)>>>,
  declared: Arc<Mutex<Vec<Declaration>>>,
  declaring: Arc<Mutex<Vec<u16>>>,
  down: Arc<Mutex<bool>>,
}

impl Accounts {
  /// The service on the loopback, and its address.
  async fn start() -> (Self, String) {
    async fn check(
      State(accounts): State<Accounts>,
      headers: HeaderMap,
      Json(ask): Json<Value>,
    ) -> Result<Json<Value>, StatusCode> {
      if *accounts.down.lock().unwrap() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
      }
      if headers.get("authorization").and_then(|value| value.to_str().ok())
        != Some(&format!("Bearer {ACCOUNTS_TOKEN}"))
      {
        return Err(StatusCode::UNAUTHORIZED);
      }

      let key = ask["key"].as_str().unwrap_or_default();
      let Some(caller) = accounts.keys.lock().unwrap().get(key).cloned() else {
        return Ok(Json(json!({ "caller": null, "holds": false })));
      };
      let (relation, object) = (ask["relation"].as_str().unwrap(), ask["object"].as_str().unwrap());
      let reaching: &[&str] = match relation {
        "viewer" => &["viewer", "editor"],
        "editor" => &["editor"],
        _ => &["act_for"],
      };
      let kind_wide = object.split_once(':').map(|(kind, _)| format!("{kind}:*")).unwrap_or_default();
      let holds = reaching.iter().any(|reaching| {
        let tuples = accounts.tuples.lock().unwrap();

        [object, kind_wide.as_str()].iter().any(|object| {
          tuples.contains(&(format!("service:{caller}"), (*reaching).to_owned(), (*object).to_owned()))
        })
      });

      Ok(Json(json!({ "caller": caller, "holds": holds })))
    }

    async fn declare(
      State(accounts): State<Accounts>,
      headers: HeaderMap,
      Json(body): Json<Value>,
    ) -> StatusCode {
      let key = headers.get("caller-key").and_then(|value| value.to_str().ok()).map(str::to_owned);

      accounts.declared.lock().unwrap().push((key, body));

      let mut answers = accounts.declaring.lock().unwrap();

      if answers.is_empty() {
        StatusCode::NO_CONTENT
      } else {
        StatusCode::from_u16(answers.remove(0)).unwrap()
      }
    }

    let accounts = Self::default();
    let app = Router::new()
      .route("/callers/check", post(check))
      .route("/relations/designed", put(declare))
      .with_state(accounts.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());

    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    for (key, namespace) in [
      (OWN_KEY, "gate"),
      (RECEIVER_KEY, "receiver"),
      (WEB_KEY, "web"),
      (AGENCY_KEY, "agency"),
      (EYE_KEY, "eye"),
      (SONG_KEY, "song"),
      (RESEARCH_KEY, "research"),
      (VOICE_KEY, "voice"),
      (PAINT_KEY, "paint"),
      (NOBODY_KEY, "unit-a"),
    ] {
      accounts.keys.lock().unwrap().insert(key.to_owned(), namespace.to_owned());
    }

    // An open line holds for a unit that asks it, as each of these attached units does.
    for line in designed::designed().unwrap() {
      let subjects = match line.subject.as_str() {
        "service:?" => ["eye", "song", "research", "voice", "paint"]
          .map(|unit| format!("service:{unit}"))
          .to_vec(),
        named => vec![named.to_owned()],
      };

      for subject in subjects {
        accounts
          .tuples
          .lock()
          .unwrap()
          .insert((subject, line.relation.clone(), line.object.clone()));
      }
    }

    (accounts, address)
  }

  fn client(address: &str, key: Option<&str>) -> HttpAccounts {
    HttpAccounts::new(Peer::new(address, Some(ACCOUNTS_TOKEN.to_owned())).unwrap().keyed(key))
  }
}

/// The ground whose callers present the gate's token or a key the stood-in account service judges.
async fn judged(test: &str) -> (Ground, Accounts, String) {
  judged_over(Scratch::new().await, test).await
}

/// The same ground on the store given.
async fn judged_over(scratch: Scratch, test: &str) -> (Ground, Accounts, String) {
  let (accounts, address) = Accounts::start().await;
  let callers = Callers::judged_by(Accounts::client(&address, Some(OWN_KEY)));

  (ground_over(scratch, test, super::TOKEN, callers).await, accounts, address)
}

#[tokio::test]
async fn a_key_the_account_service_does_not_know_is_refused_and_a_bearer_of_none_is_unauthorized() {
  let (ground, _accounts, _) = judged_over(Scratch::unread(), "callers-unknown").await;

  let (status, body) = ground.call_with(Some("no-key-of_a_unit"), Method::GET, "/gates", None).await;

  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  refused(&body, "forbidden");

  for bearer in [None, Some("")] {
    let (status, body) = ground.call_with(bearer, Method::GET, "/gates", None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    refused(&body, "unauthorized");
  }

  let (status, _) = ground.get("/gates").await;

  assert_eq!(status, StatusCode::OK, "the gate's token is taken as before");
}

#[tokio::test]
async fn a_key_holding_nothing_is_refused_on_every_class_of_route() {
  let (ground, _accounts, _) = judged_over(Scratch::unread(), "callers-nothing").await;

  for (method, path) in [
    (Method::GET, "/health"),
    (Method::GET, "/events"),
    (Method::GET, "/gates"),
    (Method::POST, "/options/copied"),
    (Method::GET, "/judgements"),
    (Method::POST, "/room-moves"),
    (Method::POST, "/reference/selected"),
    (Method::POST, "/translations"),
    (Method::GET, "/translations/kept"),
    (Method::POST, "/stages/any/runs"),
    (Method::GET, "/trials"),
    (Method::POST, "/documents/translations"),
  ] {
    let (status, body) = ground.call_with(Some(NOBODY_KEY), method.clone(), path, Some(json!({}))).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}: {body}");
    refused(&body, "forbidden");
  }
}

#[tokio::test]
async fn a_path_no_route_serves_is_not_found_to_a_known_key_and_refused_to_an_unknown_one() {
  let (ground, _accounts, _) = judged_over(Scratch::unread(), "callers-nowhere").await;

  let (status, body) = ground.call_with(Some(NOBODY_KEY), Method::GET, "/nowhere", None).await;

  assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
  refused(&body, "no-route");

  let (status, body) = ground.call_with(Some("no-key-of_a_unit"), Method::GET, "/nowhere", None).await;

  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  refused(&body, "forbidden");
}

// The calls the console makes of the gate, as the console's own test lists them (bmo-web,
// client/tests/server/utils/gate-calls.test.ts): change that list, this one and `relations.toml` together.
fn console_calls() -> [(Method, &'static str); 7] {
  [
    (Method::GET, "/gates"),
    (Method::GET, "/judgements?roomId=1"),
    (Method::GET, "/events"),
    (Method::GET, "/documents/translations/parts?document=a&version=b&target=ko"),
    (Method::GET, "/documents/translations/state?document=a&target=ko"),
    (Method::POST, "/translations"),
    (Method::POST, "/documents/translations"),
  ]
}

#[tokio::test]
async fn every_call_the_console_makes_passes_on_the_declared_relations_alone() {
  let (ground, _accounts, _) = judged("callers-console").await;
  let send = |key: &'static str, method: Method, path: &'static str| {
    let request = ground
      .client
      .request(method, format!("{}{path}", ground.address))
      .bearer_auth(key)
      .header("Owner-Key", "7")
      .json(&json!({}));

    async move { request.send().await.unwrap() }
  };

  for (method, path) in console_calls() {
    let answer = send(WEB_KEY, method.clone(), path).await;
    let status = answer.status();

    assert!(
      ![StatusCode::FORBIDDEN, StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND].contains(&status),
      "{method} {path}: {status}"
    );
    assert!(answer.headers().contains_key("key-taken"), "{method} {path}");
  }

  // The console asks every unit for a screen bundle, and the gate has none.
  let answer = send(WEB_KEY, Method::GET, "/console-manifest").await;

  assert_eq!(answer.status(), StatusCode::NOT_FOUND);
  assert!(answer.headers().contains_key("key-taken"));

  let answer = send(RECEIVER_KEY, Method::GET, "/gates").await;

  assert_eq!(answer.status(), StatusCode::FORBIDDEN);
  assert!(!answer.headers().contains_key("key-taken"), "a key holding too little is not taken");
}

#[tokio::test]
async fn a_unit_reaches_what_its_declared_relations_cover_and_no_more() {
  let (ground, _accounts, _) = judged("callers-declared").await;
  let call = |key: &'static str, method: Method, path: &'static str| {
    let ground = &ground;

    async move { ground.call_with(Some(key), method, path, Some(json!({}))).await.0 }
  };

  assert_eq!(call(OWN_KEY, Method::GET, "/health").await, StatusCode::OK);
  assert_eq!(
    call(OWN_KEY, Method::GET, "/gates").await,
    StatusCode::FORBIDDEN,
    "the gate's own commands reach health and the translator"
  );

  for key in [OWN_KEY, EYE_KEY, SONG_KEY, RESEARCH_KEY, VOICE_KEY, PAINT_KEY] {
    let status = call(key, Method::POST, "/translations").await;

    assert!(![StatusCode::FORBIDDEN, StatusCode::UNAUTHORIZED].contains(&status), "{key}: {status}");
    assert_eq!(call(key, Method::GET, "/judgements?roomId=1").await, StatusCode::FORBIDDEN, "{key}");
  }

  assert_eq!(call(AGENCY_KEY, Method::POST, "/room-moves").await, StatusCode::FORBIDDEN);

  assert_eq!(
    call(WEB_KEY, Method::GET, "/gates").await,
    StatusCode::OK,
    "viewer reads the gate order"
  );
  assert_eq!(call(WEB_KEY, Method::GET, "/judgements?roomId=1").await, StatusCode::OK);
  assert_eq!(
    call(WEB_KEY, Method::POST, "/options/copied").await,
    StatusCode::FORBIDDEN,
    "a viewer changes nothing"
  );
  assert_eq!(call(WEB_KEY, Method::POST, "/room-moves").await, StatusCode::FORBIDDEN);

  assert_ne!(
    call(RECEIVER_KEY, Method::POST, "/judgements/attached").await,
    StatusCode::FORBIDDEN,
    "an editor of the judgements reaches the route, whatever its body is"
  );
  assert_eq!(call(RECEIVER_KEY, Method::GET, "/translations/kept").await, StatusCode::FORBIDDEN);

  for (key, path) in [(WEB_KEY, "/reference/index"), (AGENCY_KEY, "/gates")] {
    let status = call(key, Method::GET, path).await;

    assert!(
      ![StatusCode::FORBIDDEN, StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND].contains(&status),
      "{path}: {status}"
    );
  }
}

#[tokio::test]
async fn a_key_naming_a_person_is_judged_to_act_for_them_and_the_token_is_not() {
  let (ground, _accounts, _) = judged("callers-acting").await;
  let call = |bearer: &'static str, header: &'static str, person: &'static str| {
    let request = ground
      .client
      .get(format!("{}/translations/kept?language=en&digests=", ground.address))
      .bearer_auth(bearer)
      .header(header, person);

    async move { request.send().await.unwrap().status() }
  };

  assert_eq!(call(AGENCY_KEY, "Acting-Account", "7").await, StatusCode::OK);
  assert_eq!(call(WEB_KEY, "Owner-Key", "7").await, StatusCode::OK);
  assert_eq!(call(WEB_KEY, "Owner-Key", " ").await, StatusCode::OK, "a blank header names no one");
  assert_eq!(call(AGENCY_KEY, "Acting-Account", "someone").await, StatusCode::FORBIDDEN);

  for header in ["Acting-Account", "Owner-Key"] {
    let request = ground
      .client
      .get(format!("{}/judgements?roomId=1", ground.address))
      .bearer_auth(RECEIVER_KEY)
      .header(header, "7");
    let response = request.send().await.unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN, "{header}: the receiver acts for nobody");
    refused(&response.json().await.unwrap(), "forbidden");
  }

  assert_eq!(call(super::TOKEN, "Acting-Account", "7").await, StatusCode::OK);
}

#[tokio::test]
async fn a_key_is_not_allowed_while_the_account_service_cannot_be_asked_and_the_token_still_passes() {
  let (ground, accounts, _) = judged_over(Scratch::unread(), "callers-down").await;

  *accounts.down.lock().unwrap() = true;

  let (status, body) = ground.call_with(Some(WEB_KEY), Method::GET, "/gates", None).await;

  assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
  refused(&body, "not-ready");

  let (status, _) = ground.get("/gates").await;

  assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn where_no_account_service_judges_keys_a_bearer_that_is_no_token_is_unauthorized() {
  let ground = ground_over(Scratch::unread(), "callers-none", super::TOKEN, Callers::none()).await;
  let (status, body) = ground.call_with(Some(WEB_KEY), Method::GET, "/gates", None).await;

  assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
  refused(&body, "unauthorized");
}

#[test]
fn a_route_needs_viewer_to_read_and_editor_to_change_on_the_kind_its_resource_stands_for() {
  for (method, path, relation, object) in [
    (Method::GET, "/health", "viewer", "gate/health:root"),
    (Method::GET, "/events", "viewer", "gate/stream:events"),
    (Method::GET, "/gates", "viewer", "gate/option:*"),
    (Method::POST, "/options/copied", "editor", "gate/option:*"),
    (Method::POST, "/options/a/agents/b", "editor", "gate/option:*"),
    (Method::GET, "/judgements", "viewer", "gate/judgement:*"),
    (Method::POST, "/judgements/attached", "editor", "gate/judgement:*"),
    (Method::POST, "/room-moves", "editor", "gate/room:*"),
    (Method::POST, "/reference/selected", "editor", "gate/reference:*"),
    (Method::GET, "/reference/index", "viewer", "gate/reference:*"),
    (Method::PUT, "/translations/kept", "editor", "gate/translation:*"),
    (Method::GET, "/translations/kept", "viewer", "gate/translation:*"),
    (Method::POST, "/stages/a/runs", "editor", "gate/run:*"),
    (Method::GET, "/trials", "viewer", "gate/trial:*"),
    (Method::GET, "/documents/translations/state", "viewer", "gate/document:*"),
    (Method::GET, "/nowhere", "viewer", "gate/service:root"),
  ] {
    assert_eq!(needs(&method, path), (relation, object), "{method} {path}");
  }
}

#[tokio::test]
async fn the_relations_are_declared_under_the_gate_s_key_and_a_refusal_is_asked_once() {
  let (accounts, address) = Accounts::start().await;

  designed::keep_declared(Accounts::client(&address, Some(OWN_KEY)), Duration::from_millis(1)).await;

  let sent = accounts.declared.lock().unwrap().clone();

  assert_eq!(sent.len(), 1);
  assert_eq!(sent[0].0.as_deref(), Some(OWN_KEY));
  assert_eq!(sent[0].1["relations"].as_array().unwrap().len(), designed::designed().unwrap().len());

  accounts.declared.lock().unwrap().clear();
  *accounts.declaring.lock().unwrap() = vec![400];
  designed::keep_declared(Accounts::client(&address, Some(OWN_KEY)), Duration::from_millis(1)).await;

  assert_eq!(accounts.declared.lock().unwrap().len(), 1, "a refusal is not asked again");
}

#[tokio::test]
async fn a_service_that_does_not_answer_is_asked_again_until_it_does() {
  let (accounts, address) = Accounts::start().await;

  accounts.declared.lock().unwrap().clear();
  *accounts.declaring.lock().unwrap() = vec![503, 502];
  designed::keep_declared(Accounts::client(&address, Some(OWN_KEY)), Duration::from_millis(1)).await;

  assert_eq!(accounts.declared.lock().unwrap().len(), 3, "two failures and the answer");
}

#[test]
fn every_line_of_the_relations_reads_and_stands_in_the_gate_s_own_namespace() {
  let lines = designed::designed().unwrap();
  let named = |name: &str| {
    !name.is_empty()
      && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c))
  };

  assert!(!lines.is_empty());

  for line in &lines {
    let (namespace, kept) = line.object.split_once('/').unwrap_or_default();
    let (kind, id) = kept.split_once(':').unwrap_or_default();
    let subject_is_a_service =
      line.subject == "service:?" || line.subject.strip_prefix("service:").is_some_and(named);
    let subject_is_an_object = line.subject.split_once('/').is_some_and(|(_, kept)| kept.contains(':'));

    assert!(!line.why.trim().is_empty(), "{line:?} says no why");
    assert_eq!(namespace, NAMESPACE, "{line:?} is no object of the gate");
    assert!(named(kind) && (id == "*" || named(id)), "{line:?} names its object badly");
    assert!(
      subject_is_a_service
        || subject_is_an_object
        || ["public:anyone", "user:*", "system:root"].contains(&line.subject.as_str()),
      "{line:?} names a subject a declaration never takes"
    );
    assert!(
      ["owner", "editor", "viewer", "member", "admin", "act_for"].contains(&line.relation.as_str()),
      "{line:?} names no relation"
    );

    if line.object.ends_with(":*") {
      assert!(["viewer", "editor", "member", "act_for"].contains(&line.relation.as_str()), "{line:?}");
    }
  }
}

#[test]
fn a_line_with_a_field_beyond_the_four_or_missing_one_is_refused() {
  assert!(
    designed::read_designed(
      "[[relation]]\nsubject = \"a\"\nrelation = \"viewer\"\nobject = \"gate/x:y\"\n"
    )
    .is_err()
  );
  assert!(
    designed::read_designed(
      "[[relation]]\nsubject = \"a\"\nrelation = \"viewer\"\nobject = \"gate/x:y\"\nwhy = \"w\"\nmore = 1\n"
    )
    .is_err()
  );
}

#[test]
fn the_key_is_the_file_the_deployment_makes_under_the_data_root() {
  let root = tempfile::tempdir().unwrap();

  assert!(designed::identity_key(root.path()).is_err(), "no file stands");

  std::fs::create_dir_all(root.path().join("env/identity")).unwrap();
  std::fs::write(root.path().join("env/identity/gate.token"), "  \n").unwrap();
  assert!(designed::identity_key(root.path()).is_err(), "an empty file is no key");

  std::fs::write(root.path().join("env/identity/gate.token"), "the-key\n").unwrap();
  assert_eq!(designed::identity_key(root.path()).unwrap(), "the-key");
}

#[tokio::test]
async fn a_unit_is_called_under_the_gate_s_key_then_its_token_where_it_holds_one_and_on_its_token_otherwise()
 {
  let root = tempfile::tempdir().unwrap();
  let old = Stub::start().await;
  let tokenless = Stub::start().await;

  std::fs::create_dir_all(root.path().join("env")).unwrap();
  std::fs::write(root.path().join("env/agency.token"), "the-agency-token\n").unwrap();
  old.admit_only("the-agency-token", 401);
  old.answer(Method::GET, "/x", 200, json!({}));
  tokenless.answer(Method::GET, "/x", 200, json!({}));

  let settings: gate_server::settings::Settings = toml::from_str(&format!(
    r#"
      listen = "127.0.0.1:1"
      address = "http://127.0.0.1:1"
      token_file = "gate.token"
      database = "postgres:///x"
      data_root = "{}"
      [agency]
      address = "{}"
      token_file = "agency.token"
      [brain]
      address = "{}"
      [receiver]
      address = "http://127.0.0.1:4"
    "#,
    root.path().display(),
    old.address,
    tokenless.address
  ))
  .unwrap();
  let keyed = Caller::new(
    "agency",
    gate_server::callee(&settings, &settings.agency, Some("the-gate-key")).unwrap(),
  );
  let unkeyed = Caller::new("agency", gate_server::callee(&settings, &settings.agency, None).unwrap());
  let bare =
    Caller::new("brain", gate_server::callee(&settings, &settings.brain, Some("the-gate-key")).unwrap());

  keyed.get::<Value>("a read", &["x"], &[]).await.unwrap();
  assert_eq!(old.bearers(), [Some("the-gate-key".to_owned()), Some("the-agency-token".to_owned())]);

  unkeyed.get::<Value>("a read", &["x"], &[]).await.unwrap();
  assert_eq!(old.bearers().len(), 3, "no key, one try");
  assert_eq!(old.bearers()[2].as_deref(), Some("the-agency-token"));

  bare.get::<Value>("a read", &["x"], &[]).await.unwrap();
  assert_eq!(tokenless.bearers(), [Some("the-gate-key".to_owned())]);
}

// One line missing stops every attached service that asks for it at once.
#[test]
fn every_right_an_attached_service_may_ask_for_is_open() {
  let lines = designed::designed().unwrap();

  let (relation, object) = ("editor", "gate/translation:*");
  assert!(
    lines
      .iter()
      .any(|line| line.subject == "service:?" && line.relation == relation && line.object == object),
    "{relation} {object} is not open"
  );
}
