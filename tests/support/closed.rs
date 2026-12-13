//! A loopback port held bound and never listened on: a connection to it is refused, and while it is held no other
//! test is given the port.

use std::net::SocketAddr;

use tokio::net::TcpSocket;

/// The socket holding a port at `at` (a loopback address with port 0) and the `http://` address it refuses on.
pub fn closed(at: &str) -> (TcpSocket, String) {
  let at: SocketAddr = at.parse().unwrap();
  let socket = if at.is_ipv4() { TcpSocket::new_v4() } else { TcpSocket::new_v6() }.unwrap();

  socket.bind(at).unwrap();

  let address = format!("http://{}", socket.local_addr().unwrap());

  (socket, address)
}
