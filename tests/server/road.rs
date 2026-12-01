//! The drained serve answers its router on both roads (`docs/boundary-api.md`, 「The gate's boundary」):
//! the address it was given and the machine's socket standing beside its port, the socket taken away
//! again when the stop ends it.

use std::time::Duration;

use axum::Router;
use axum::routing::get;
use gate_server::stop::{Stop, drain};

/// A router answering on which of its roads a call came by.
fn road() -> Router {
  Router::new().route("/road", get(|| async { "answered" }))
}

#[tokio::test(start_paused = true)]
async fn the_drained_serve_stands_a_socket_beside_its_address_and_ends_it_on_the_stop() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = format!("http://{}", listener.local_addr().unwrap());
  let path = bmo_app_transport::path_for(&address).expect("the machine has a socket folder");
  let stop = Stop::default();
  let served = tokio::spawn(drain(listener, road(), stop.clone(), Duration::from_secs(5)));

  // The socket beside the port answers: a client built through the base's transport takes it, and the
  // call is answered whole over it.
  let mut stood = false;
  for _ in 0..1000 {
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
      stood = true;
      break;
    }
    tokio::time::sleep(Duration::from_millis(1)).await;
  }
  assert!(stood, "the drained serve stood the socket beside its port");
  let client = bmo_app_transport::client(&address).expect("a client for the address always builds");
  let answer = client.get(format!("{address}/road")).send().await.expect("the road answered");
  assert_eq!(answer.status(), 200, "the socket road answered");
  assert_eq!(answer.text().await.unwrap(), "answered");

  // The address alone still answers too: a plain client reaches the same router.
  let plain = reqwest::Client::new();
  let answer = plain.get(format!("{address}/road")).send().await.expect("the address answered");
  assert_eq!(answer.status(), 200, "the address road answers beside the socket");

  stop.stop();
  served.await.expect("the drained serve ended as a serve").expect("both roads served");
  assert!(!std::path::Path::new(&path).exists(), "the stop took the socket path away");
}
