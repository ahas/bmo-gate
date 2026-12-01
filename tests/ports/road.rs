//! The road the ports' calls take (`docs/boundary-api.md`, 「Calls the gate makes」): the unit's socket
//! where one answers beside its port on this machine, its address everywhere else.

use axum::Router;
use axum::routing::get;
use gate_ports::Peer;
use gate_ports::http::Caller;
use serde_json::{Value, json};

/// A stand-in answering which road took the call.
fn road(said: &'static str) -> Router {
  Router::new().route("/road", get(move || async move { axum::Json(json!({ "by": said })) }))
}

async fn answered_by(caller: &Caller) -> String {
  let answered: Value = caller.get("road", &["road"], &[]).await.expect("the unit answered");

  answered["by"].as_str().expect("the answer named its road").to_owned()
}

#[tokio::test]
async fn a_call_to_a_unit_with_a_socket_beside_its_port_is_answered_on_that_socket() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  let standing = bmo_app_transport::beside(&listener)
    .into_iter()
    .next()
    .expect("the socket beside the port");
  let (on_socket, held) = standing.into_parts();
  let over_address = tokio::spawn(async move { axum::serve(listener, road("address")).await });
  let over_socket = tokio::spawn(async move { axum::serve(on_socket, road("socket")).await });

  let caller = Caller::new("a unit", Peer::new(&base, None).unwrap());
  assert_eq!(answered_by(&caller).await, "socket", "the port's call reached the unit by its socket");

  over_address.abort();
  over_socket.abort();
  drop(held);
}

#[tokio::test]
async fn a_call_to_a_unit_with_no_socket_beside_its_port_is_answered_on_its_address() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  if let Some(standing) = bmo_app_transport::path_for(&base) {
    let _ = std::fs::remove_file(standing);
  }
  let over_address = tokio::spawn(async move { axum::serve(listener, road("address")).await });

  let caller = Caller::new("a unit", Peer::new(&base, None).unwrap());
  assert_eq!(answered_by(&caller).await, "address", "with no socket the address carries the call");

  over_address.abort();
}
