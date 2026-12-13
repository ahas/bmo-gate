//! The account service port: a person's home path and the paths of their posts read with the service's token and
//! the person as the login, a unit's own standing read from its route, a subject the service holds none of read as
//! none, the chain asked of the subject by the kind it is, a layer judged by the platform mode, and the units named
//! the farthest first.

use axum::http::Method;
use gate_ports::accounts::{Accounts, HttpAccounts, Judged, OrgUnit, Placement, PlatformMode, Subject};
use gate_ports::{Peer, PortError};
use serde_json::json;

use super::peer;
use crate::support::stub::Stub;

fn unit(id: i64, name: &str) -> OrgUnit {
  OrgUnit {
    id,
    name: name.into(),
  }
}

#[tokio::test]
async fn a_persons_placement_is_their_home_path_and_their_posts_paths() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "accounts-token"));

  stub.answer(
    Method::GET,
    "/users/31/unit",
    200,
    json!({
      "user": "31", "unit": { "id": 3, "name": "Team" }, "company": { "id": 1, "name": "Company" },
      "path": [{ "id": 1, "name": "Company" }, { "id": 3, "name": "Team" }]
    }),
  );
  stub.answer(
    Method::GET,
    "/users/31/posts",
    200,
    json!({ "posts": [{
      "unit": { "id": 4, "name": "Post team" }, "path": [{ "id": 1, "name": "Company" }, { "id": 4, "name": "Post team" }],
      "role": null, "head": false, "since": 1, "by": null
    }] }),
  );

  let placement = accounts.placement(&Subject::Person(31)).await.unwrap().expect("a placement");

  assert_eq!(placement.company, unit(1, "Company"));
  assert_eq!(placement.path, [unit(1, "Company"), unit(3, "Team")]);
  assert_eq!(placement.posts, [vec![unit(1, "Company"), unit(4, "Post team")]]);

  let posts = stub.one("/users/31/posts");

  assert_eq!(posts.bearer().as_deref(), Some("accounts-token"));
  assert_eq!(posts.header("Owner-Key").as_deref(), Some("31"));
}

#[tokio::test]
async fn a_person_placed_in_no_unit_has_no_placement() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "t"));

  stub.answer(
    Method::GET,
    "/users/32/unit",
    404,
    json!({ "code": "not-found", "error": "no user 32" }),
  );

  assert_eq!(accounts.placement(&Subject::Person(32)).await.unwrap(), None);
  assert!(stub.seen().iter().all(|seen| seen.path != "/users/32/posts"));
}

#[tokio::test]
async fn a_units_standing_is_the_path_from_its_company_and_holds_no_posts() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "accounts-token"));

  stub.answer(
    Method::GET,
    "/units/3",
    200,
    json!({
      "id": "3", "name": "Team", "company": { "id": 1, "name": "Company" },
      "path": [{ "id": 1, "name": "Company" }, { "id": 3, "name": "Team" }],
      "children": [], "heads": [], "members": [], "left": []
    }),
  );

  let placement = accounts.placement(&Subject::Unit(3)).await.unwrap().expect("a standing");

  assert_eq!(placement.company, unit(1, "Company"));
  assert_eq!(placement.path, [unit(1, "Company"), unit(3, "Team")]);
  assert!(placement.posts.is_empty(), "a unit holds no posts");
  assert_eq!(placement.farthest_first(), [unit(1, "Company"), unit(3, "Team")]);

  let asked = stub.one("/units/3");

  assert_eq!(asked.bearer().as_deref(), Some("accounts-token"));
  assert!(stub.seen().iter().all(|seen| !seen.path.starts_with("/users/")), "a unit is no person");
}

#[tokio::test]
async fn a_unit_the_service_holds_none_of_has_no_standing() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "t"));

  stub.answer(Method::GET, "/units/9", 404, json!({ "code": "not-found", "error": "no unit 9" }));

  assert_eq!(accounts.placement(&Subject::Unit(9)).await.unwrap(), None);
}

#[tokio::test]
async fn the_chain_is_asked_of_the_subject_by_the_kind_it_is() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "t"));

  stub.answer(
    Method::GET,
    "/chain/kinds/brain.organisation/resolve",
    200,
    json!({ "kind": "brain.organisation", "subject": "person:31", "value": true, "layers": [] }),
  );
  stub.answer(
    Method::GET,
    "/chain/kinds/brain.global/resolve",
    200,
    json!({ "kind": "brain.global", "subject": "unit:3", "value": false, "layers": [] }),
  );

  assert!(accounts.reads(&Subject::Person(31), "brain.organisation").await.unwrap());
  assert!(!accounts.reads(&Subject::Unit(3), "brain.global").await.unwrap());
  // A kind the service declares none of stands unanswered, and the layer reads not.
  assert!(!accounts.reads(&Subject::Unit(4), "brain.undeclared").await.unwrap());

  let seen = stub.seen();
  let asked: Vec<(&str, Option<&str>)> =
    seen.iter().map(|one| (one.path.as_str(), one.query.as_deref())).collect();

  assert_eq!(
    asked,
    [
      ("/chain/kinds/brain.organisation/resolve", Some("person=31")),
      ("/chain/kinds/brain.global/resolve", Some("unit=3")),
      ("/chain/kinds/brain.undeclared/resolve", Some("unit=4")),
    ]
  );
}

#[tokio::test]
async fn standalone_reads_every_layer_without_asking_the_service() {
  let stub = Stub::start().await;
  let named = Judged::new(PlatformMode::Standalone, Some(HttpAccounts::new(peer(&stub, "t"))));
  let unnamed = Judged::new(PlatformMode::Standalone, None);

  stub.answer(
    Method::GET,
    "/chain/kinds/brain.global/resolve",
    200,
    json!({ "kind": "brain.global", "subject": "person:31", "value": false, "layers": [] }),
  );

  assert!(named.reads(&Subject::Person(31), "brain.global").await.unwrap());
  assert!(unnamed.reads(&Subject::Unit(3), "brain.organisation").await.unwrap());
  assert!(stub.seen().is_empty());
}

#[tokio::test]
async fn console_reads_a_layer_only_where_the_service_with_its_token_says_so() {
  let stub = Stub::start().await;
  let answered = Judged::new(PlatformMode::Console, Some(HttpAccounts::new(peer(&stub, "t"))));
  let tokenless = Judged::new(PlatformMode::Console, Some(HttpAccounts::new(peer(&stub, ""))));
  let unnamed = Judged::new(PlatformMode::Console, None);

  stub.answer(
    Method::GET,
    "/chain/kinds/brain.global/resolve",
    200,
    json!({ "kind": "brain.global", "subject": "person:31", "value": true, "layers": [] }),
  );

  assert!(answered.reads(&Subject::Person(31), "brain.global").await.unwrap());
  assert!(!tokenless.reads(&Subject::Person(31), "brain.global").await.unwrap());
  assert!(!unnamed.reads(&Subject::Person(31), "brain.global").await.unwrap());
  // Only the call carrying the token reached the service.
  assert_eq!(stub.seen().len(), 1);
}

#[tokio::test]
async fn console_reads_no_layer_where_the_service_fails_to_answer() {
  let stub = Stub::start().await;
  let refusing = Judged::new(PlatformMode::Console, Some(HttpAccounts::new(peer(&stub, "t"))));
  let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = format!("http://{}", closed.local_addr().unwrap());

  drop(closed);

  let silent = Judged::new(
    PlatformMode::Console,
    Some(HttpAccounts::new(Peer::new(&address, Some("t".into())).unwrap())),
  );

  stub.answer(
    Method::GET,
    "/chain/kinds/brain.global/resolve",
    500,
    json!({ "code": "internal", "error": "down" }),
  );
  stub.answer(
    Method::GET,
    "/chain/kinds/brain.organisation/resolve",
    200,
    json!({ "kind": "brain.organisation" }),
  );
  stub.canned(Method::GET, "/chain/kinds/brain.unread/resolve", 200, "text/plain", "not json".into());

  assert!(refusing.reads(&Subject::Person(31), "brain.global").await.is_err());
  assert!(!refusing.reads(&Subject::Person(31), "brain.organisation").await.unwrap());
  assert!(refusing.reads(&Subject::Person(31), "brain.unread").await.is_err());
  assert!(silent.reads(&Subject::Person(31), "brain.global").await.is_err());
}

#[test]
fn the_units_go_the_farthest_first_posts_off_the_home_path_ahead_of_it() {
  let placement = Placement {
    company: unit(1, "Company"),
    path: vec![unit(1, "Company"), unit(2, "Division"), unit(3, "Team")],
    posts: vec![
      vec![unit(1, "Company"), unit(5, "Other division"), unit(6, "Post team")],
      vec![unit(1, "Company"), unit(5, "Other division"), unit(7, "Second post")],
      vec![unit(1, "Company"), unit(2, "Division")],
    ],
  };
  let ids: Vec<i64> = placement.farthest_first().iter().map(|unit| unit.id).collect();

  assert_eq!(ids, [5, 6, 7, 1, 2, 3]);
}

#[tokio::test]
async fn a_call_names_the_gate_s_key_beside_the_service_s_token_where_the_gate_holds_one() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "accounts-token").keyed(Some("the-gate-key")));

  stub.answer(Method::POST, "/callers/check", 200, json!({ "caller": "unit-a", "holds": true }));

  let verdict = accounts.check_caller("a-units-key", "viewer", "gate/option:*").await.unwrap();
  let asked = stub.one("/callers/check");

  assert_eq!((verdict.caller.as_deref(), verdict.holds), (Some("unit-a"), true));
  assert_eq!(asked.bearer().as_deref(), Some("accounts-token"));
  assert_eq!(asked.header("Caller-Key").as_deref(), Some("the-gate-key"));
  assert_eq!(
    asked.json(),
    json!({ "key": "a-units-key", "relation": "viewer", "object": "gate/option:*" })
  );

  let unkeyed = HttpAccounts::new(peer(&stub, "accounts-token"));

  stub.answer(Method::GET, "/users/9/unit", 404, json!({ "code": "not-found", "error": "no user 9" }));
  unkeyed.placement(&Subject::Person(9)).await.unwrap();
  assert_eq!(stub.one("/users/9/unit").header("Caller-Key"), None, "no key, no header");
}

#[tokio::test]
async fn a_key_the_service_refuses_is_left_off_and_the_token_alone_is_asked() {
  for refusal in [401, 403] {
    let stub = Stub::start().await;
    let accounts = HttpAccounts::new(peer(&stub, "accounts-token").keyed(Some("the-gate-key")));

    stub.refuse_carrying("Caller-Key", refusal);
    stub.answer(Method::GET, "/chain/kinds/brain.global/resolve", 200, json!({ "value": true }));

    assert!(accounts.reads(&Subject::Person(31), "brain.global").await.unwrap());

    let keys: Vec<Option<String>> = stub.seen().iter().map(|seen| seen.header("Caller-Key")).collect();

    assert_eq!(keys, [Some("the-gate-key".to_owned()), None], "{refusal}");
    assert_eq!(stub.bearers(), [Some("accounts-token".to_owned()), Some("accounts-token".to_owned())]);
  }
}

#[tokio::test]
async fn the_declaration_is_not_asked_again_without_the_key() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "accounts-token").keyed(Some("the-gate-key")));

  stub.refuse_carrying("Caller-Key", 403);

  let refused = accounts.declare(&[]).await.unwrap_err();

  assert!(matches!(refused, PortError::Refused { status: 403, .. }), "{refused:?}");
  assert_eq!(stub.seen().len(), 1, "a declaration means nothing without the key");
}

#[tokio::test]
async fn console_reads_a_layer_under_the_gate_s_key_where_no_token_is_named() {
  let stub = Stub::start().await;
  let accounts = HttpAccounts::new(peer(&stub, "").keyed(Some("the-gate-key")));
  let judged = Judged::new(PlatformMode::Console, Some(accounts));

  stub.answer(Method::GET, "/chain/kinds/brain.global/resolve", 200, json!({ "value": true }));

  assert!(judged.reads(&Subject::Person(31), "brain.global").await.unwrap());
  assert_eq!(stub.bearers(), [None]);
}
