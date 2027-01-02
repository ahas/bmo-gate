//! A call whose key the unit refuses, 401 or a 403 carrying no `Key-Taken`, is asked once more under the unit's old
//! token, and the second answer stands: against a unit on its old release, a unit that takes the key, a unit refusing both and a peer with
//! no old token, on a request with a body, on a read and on a stream of events.

use axum::http::Method;
use futures_util::StreamExt;
use gate_ports::Peer;
use gate_ports::PortError;
use gate_ports::http::Caller;
use serde_json::{Value, json};

use crate::support::stub::Stub;

const KEY: &str = "the-gate-key";
const OLD: &str = "the-old-token";

fn caller(stub: &Stub, old: Option<&str>) -> Caller {
  let peer = Peer::new(&stub.address, Some(KEY.to_owned())).unwrap().or_under(old.map(str::to_owned));

  Caller::new("a unit", peer)
}

#[tokio::test]
async fn a_unit_on_its_old_release_is_asked_again_under_the_old_token_and_its_answer_stands() {
  for refusal in [401, 403] {
    let stub = Stub::start().await;

    stub.admit_only(OLD, refusal);
    stub.answer(Method::GET, "/reads", 200, json!({ "read": true }));
    stub.answer(Method::POST, "/writes", 200, json!({ "written": true }));

    let caller = caller(&stub, Some(OLD));
    let read: Value = caller.get("a read", &["reads"], &[]).await.unwrap();
    let written: Value = caller.post("a write", &["writes"], &json!({ "n": 7 })).await.unwrap();

    assert_eq!((read, written), (json!({ "read": true }), json!({ "written": true })));
    assert_eq!(
      stub.bearers(),
      [KEY, OLD, KEY, OLD].map(|bearer| Some(bearer.to_owned())),
      "each call: the key once, then the old token once"
    );
    assert!(
      stub.seen().iter().skip(2).all(|seen| seen.json() == json!({ "n": 7 })),
      "the body is sent again"
    );
  }
}

#[tokio::test]
async fn a_unit_that_takes_the_key_is_asked_once_and_never_under_the_old_token() {
  let stub = Stub::start().await;

  stub.admit_only(KEY, 403);
  stub.answer(Method::GET, "/reads", 200, json!({}));

  caller(&stub, Some(OLD)).get::<Value>("a read", &["reads"], &[]).await.unwrap();

  assert_eq!(stub.bearers(), [Some(KEY.to_owned())]);
}

#[tokio::test]
async fn a_unit_refusing_both_credentials_is_asked_twice_at_most_and_its_refusal_is_handed_on() {
  let stub = Stub::start().await;

  stub.admit_only("another-token", 403);

  let refused = caller(&stub, Some(OLD)).get::<Value>("a read", &["reads"], &[]).await.unwrap_err();

  assert!(matches!(refused, PortError::Refused { status: 403, .. }), "{refused:?}");
  assert_eq!(stub.bearers(), [KEY, OLD].map(|bearer| Some(bearer.to_owned())));
}

#[tokio::test]
async fn a_peer_with_no_old_token_is_asked_once_and_its_refusal_is_handed_on() {
  let stub = Stub::start().await;

  stub.admit_only(OLD, 401);

  for old in [None, Some("")] {
    let refused = caller(&stub, old).get::<Value>("a read", &["reads"], &[]).await.unwrap_err();

    assert!(matches!(refused, PortError::Refused { status: 401, .. }), "{refused:?}");
  }
  assert_eq!(stub.bearers(), [Some(KEY.to_owned()), Some(KEY.to_owned())]);
}

#[tokio::test]
async fn a_refusal_that_says_the_key_was_taken_is_handed_on_and_not_asked_again() {
  let stub = Stub::start().await;

  stub.refuse_person(Method::GET, "/reads");

  let refused = caller(&stub, Some(OLD)).get::<Value>("a read", &["reads"], &[]).await.unwrap_err();

  assert!(matches!(refused, PortError::Refused { status: 403, .. }), "{refused:?}");
  assert_eq!(stub.bearers(), [Some(KEY.to_owned())]);
}

#[tokio::test]
async fn any_other_refusal_is_not_asked_again() {
  let stub = Stub::start().await;

  stub.answer(Method::GET, "/reads", 404, json!({ "code": "not-found", "error": "none" }));

  caller(&stub, Some(OLD)).get::<Value>("a read", &["reads"], &[]).await.unwrap_err();

  assert_eq!(stub.bearers(), [Some(KEY.to_owned())]);
}

#[tokio::test]
async fn a_stream_is_opened_again_under_the_old_token_when_the_key_is_refused() {
  let stub = Stub::start().await;

  stub.admit_only(OLD, 401);
  stub.canned(
    Method::GET,
    "/events",
    200,
    "text/event-stream",
    "event: tick\ndata: {\"n\":1}\n\n".to_owned(),
  );

  let frames = caller(&stub, Some(OLD)).events("a stream", &["events"], &[], None).await.unwrap();
  let frames: Vec<_> = frames.collect().await;

  assert_eq!(frames.len(), 1);
  assert_eq!(stub.bearers(), [KEY, OLD].map(|bearer| Some(bearer.to_owned())));
}

#[tokio::test]
async fn neither_credential_is_written_to_the_output_or_the_refusal() {
  let stub = Stub::start().await;

  stub.admit_only("another-token", 401);

  let refused = caller(&stub, Some(OLD)).get::<Value>("a read", &["reads"], &[]).await.unwrap_err();
  let peer = Peer::new(&stub.address, Some(KEY.to_owned())).unwrap().or_under(Some(OLD.to_owned()));
  let shown = format!("{refused} {refused:?} {peer:?}");

  assert!(!shown.contains(KEY) && !shown.contains(OLD), "{shown}");
}
