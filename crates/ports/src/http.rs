//! How every port reaches its unit (`docs/boundary-api.md`, 「Calls the gate makes」): the unit's base address and
//! token, a path built out of segments, a call waited for until it is answered or its connection is refused or
//! broken, a call asked again for as long as the unit gives it no answer, and an answer read as the call's shape or
//! as the unit's refusal. A call refused 401 or 403 under the gate's key is asked once more under the unit's old
//! token where one is named; a unit that takes the key in `Caller-Key` beside its token is asked once more under the
//! token alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use gate_codes::Code;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The header a call names the key of the unit making it in.
pub const CALLER_KEY: &str = "Caller-Key";

/// Whether an answer of `status` refuses the credential the call was made under.
fn refuses_credential(status: StatusCode) -> bool {
  matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
}

/// One unit as a port reaches it.
#[derive(Clone)]
pub struct Peer {
  base: Url,
  token: Option<String>,
  key: Option<String>,
  old_token: Option<String>,
  retried: Arc<AtomicBool>,
}

impl std::fmt::Debug for Peer {
  /// The address alone: no credential the peer holds is shown.
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Peer").field("base", &self.base.as_str()).finish_non_exhaustive()
  }
}

impl Peer {
  /// The unit at a plain `http:` address, presenting `token` where one is given; an empty token is none.
  pub fn new(address: &str, token: Option<String>) -> Result<Self, PortError> {
    let base = Url::parse(address).map_err(|_| PortError::NotAnAddress {
      address: address.to_owned(),
    })?;

    if base.scheme() != "http" || base.cannot_be_a_base() {
      return Err(PortError::NotAnAddress {
        address: address.to_owned(),
      });
    }

    Ok(Self {
      base,
      token: token.filter(|token| !token.is_empty()),
      key: None,
      old_token: None,
      retried: Arc::default(),
    })
  }

  /// The same peer, a call the unit refuses 401 or 403 under the token the peer presents asked once more under
  /// `old_token`, whose answer then stands: the unit may still be on a release that knows only its old token. An
  /// empty token is none.
  #[must_use]
  pub fn or_under(self, old_token: Option<String>) -> Self {
    Self {
      old_token: old_token.filter(|token| !token.is_empty()),
      ..self
    }
  }

  /// The same peer, every call also naming the gate's own key in `Caller-Key`, so the unit knows which unit calls
  /// it where the bearer is another's, as the account service's is. A call the unit refuses 401 or 403 with the key
  /// is asked once more without it, under the token alone. An empty key is none.
  #[must_use]
  pub fn keyed(self, key: Option<&str>) -> Self {
    Self {
      key: key.filter(|key| !key.is_empty()).map(str::to_owned),
      ..self
    }
  }

  /// The peer's base address as text, for what fixes the road under the calls.
  pub(crate) fn address(&self) -> &str {
    self.base.as_str()
  }
}

/// Why a call came to no answer of its shape. A refusal the unit answered is one of these too, with its
/// status, its code and its sentence as the unit gave them.
#[derive(Clone, Debug, PartialEq)]
pub enum PortError {
  /// The address given is no plain `http:` address a path can be added to.
  NotAnAddress { address: String },
  /// The call did not reach the unit, its connection refused or broken, or no answer came back.
  Unreachable {
    unit: &'static str,
    call: &'static str,
    why: String,
  },
  /// The unit refused the call.
  Refused {
    unit: &'static str,
    call: &'static str,
    status: u16,
    code: String,
    error: String,
  },
  /// The unit answered with a body that reads as neither the call's answer nor a refusal.
  Malformed {
    unit: &'static str,
    call: &'static str,
    status: u16,
    why: String,
  },
}

impl PortError {
  /// The gate's own code for the failure, as its routes hand it on.
  pub fn code(&self) -> Code {
    match self {
      PortError::NotAnAddress { .. } => Code::NotReady,
      _ => Code::UpstreamFailed,
    }
  }

  /// The unit's own code, where it refused.
  pub fn refused_with(&self) -> Option<&str> {
    match self {
      PortError::Refused { code, .. } => Some(code),
      _ => None,
    }
  }

  /// Whether the unit gave the call no answer: its connection refused, reset or closed before the answer came,
  /// or a 503 saying it cannot take the call now. Such a failure says nothing of the call, only of the moment.
  pub fn unanswered(&self) -> bool {
    matches!(self, PortError::Unreachable { .. } | PortError::Refused { status: 503, .. })
  }
}

/// How long a call the unit gave no answer waits before it is asked again: `first` after the first time, each
/// pause after it twice the one before, up to `most`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
  pub first: Duration,
  pub most: Duration,
}

impl Default for Patience {
  /// One second, doubling to thirty (`docs/boundary-api.md`, 「The translation line」).
  fn default() -> Self {
    Self {
      first: Duration::from_secs(1),
      most: Duration::from_secs(30),
    }
  }
}

/// One frame of a server-sent event stream: its id where it carries one, its name, and its data read as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
  pub id: Option<String>,
  pub name: String,
  pub data: Value,
}

impl std::fmt::Display for PortError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      PortError::NotAnAddress { address } => {
        write!(f, "{address} is not an http address a unit can be reached at")
      }
      PortError::Unreachable { unit, call, why } => write!(f, "{call}: {unit} did not answer: {why}"),
      PortError::Refused {
        unit,
        call,
        status,
        code,
        error,
      } => {
        write!(f, "{call}: {unit} refused with {status} {code}: {error}")
      }
      PortError::Malformed {
        unit,
        call,
        status,
        why,
      } => {
        write!(f, "{call}: {unit} answered {status} with a body that does not read: {why}")
      }
    }
  }
}

impl std::error::Error for PortError {}

/// What a call comes back with.
pub type Answer<T> = Result<T, PortError>;

/// The calls of one unit, made over HTTP.
#[derive(Clone, Debug)]
pub struct Caller {
  client: Client,
  peer: Peer,
  unit: &'static str,
  key_only: bool,
}

impl Caller {
  pub fn new(unit: &'static str, peer: Peer) -> Self {
    // The road is the base's: the unit's socket where one answers beside the port of its address on
    // this machine, the address itself everywhere else. The URL the calls carry does not change.
    let client = bmo_app_transport::apply(Client::builder(), peer.base.as_str())
      .build()
      .expect("a client with no TLS always builds");
    Self {
      client,
      peer,
      unit,
      key_only: false,
    }
  }

  /// The same calls, none asked once more without the key `Caller-Key` carries: for a call that means nothing
  /// without the key, whose refusal is the one to hand on.
  #[must_use]
  pub fn key_only(&self) -> Self {
    Self {
      key_only: true,
      ..self.clone()
    }
  }

  /// The address of a path of the unit's, built from its segments, each encoded as a segment.
  pub fn url(&self, segments: &[&str]) -> Url {
    let mut url = self.peer.base.clone();

    url
      .path_segments_mut()
      .expect("a peer's base is checked to take segments")
      .pop_if_empty()
      .extend(segments);
    url
  }

  /// Whether the calls present a credential: a bearer, or the gate's key in `Caller-Key`.
  pub fn holds_credential(&self) -> bool {
    self.peer.token.is_some() || self.peer.key.is_some()
  }

  fn request(&self, method: Method, segments: &[&str]) -> RequestBuilder {
    self.client.request(method, self.url(segments))
  }

  /// A request sent under the peer's credentials and waited for until the unit answers or the connection is refused
  /// or broken. Where the unit refuses them and an old token is named, the same request once more under the old
  /// token; where it refuses a key named in `Caller-Key`, once more under the token alone. The second answer stands;
  /// said once for the unit, with no credential in it.
  async fn send(&self, call: &'static str, request: RequestBuilder) -> Answer<Response> {
    // The copy sent again carries no key in `Caller-Key`, so a unit that refuses the key judges the token alone.
    let again = request.try_clone();
    let request = match &self.peer.key {
      Some(key) => request.header(CALLER_KEY, key),
      None => request,
    };
    let beside_key = self.peer.token.as_ref().filter(|_| self.peer.key.is_some() && !self.key_only);
    let request = match &self.peer.token {
      Some(token) => request.bearer_auth(token),
      None => request,
    };
    let response = request.send().await.map_err(|why| self.unreachable(call, why))?;

    match (again, self.peer.old_token.as_ref().or(beside_key)) {
      (Some(again), Some(old)) if refuses_credential(response.status()) => {
        if !self.peer.retried.swap(true, Ordering::Relaxed) {
          eprintln!("{} refused the gate's key and was asked again under the old token", self.unit);
        }

        again.bearer_auth(old).send().await.map_err(|why| self.unreachable(call, why))
      }
      _ => Ok(response),
    }
  }

  /// The refusal a non-2xx answer carries, its sentence under `error` and its code under `code`.
  async fn refused(&self, call: &'static str, response: Response) -> PortError {
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    let said: Option<Value> = serde_json::from_str(&body).ok();
    let field = |name: &str| said.as_ref().and_then(|said| said.get(name)).and_then(Value::as_str);

    PortError::Refused {
      unit: self.unit,
      call,
      status,
      code: field("code").unwrap_or_default().to_owned(),
      error: field("error").map_or(body.clone(), str::to_owned),
    }
  }

  async fn read<T: DeserializeOwned>(&self, call: &'static str, response: Response) -> Answer<T> {
    let status = response.status();

    if !status.is_success() {
      return Err(self.refused(call, response).await);
    }

    let body = response.bytes().await.map_err(|why| self.unreachable(call, why))?;

    serde_json::from_slice(&body).map_err(|why| PortError::Malformed {
      unit: self.unit,
      call,
      status: status.as_u16(),
      why: why.to_string(),
    })
  }

  fn unreachable(&self, call: &'static str, why: reqwest::Error) -> PortError {
    PortError::Unreachable {
      unit: self.unit,
      call,
      why: why.to_string(),
    }
  }

  /// A read answered as `T`.
  pub async fn get<T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    query: &[(&str, &str)],
  ) -> Answer<T> {
    self.get_with(call, segments, query, &[]).await
  }

  /// A read answered as `T`, sent with the headers named beside the token.
  pub async fn get_with<T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    query: &[(&str, &str)],
    headers: &[(&str, &str)],
  ) -> Answer<T> {
    let request = headers
      .iter()
      .fold(self.request(Method::GET, segments).query(query), |request, (name, value)| {
        request.header(*name, *value)
      });
    let response = self.send(call, request).await?;

    self.read(call, response).await
  }

  /// A read answered as `T`, or none where the unit holds nothing there: a 404, whatever its code.
  pub async fn get_or_nothing<T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    query: &[(&str, &str)],
  ) -> Answer<Option<T>> {
    match self.get(call, segments, query).await {
      Ok(answer) => Ok(Some(answer)),
      Err(PortError::Refused { status: 404, .. }) => Ok(None),
      Err(failure) => Err(failure),
    }
  }

  /// A read answered as plain text.
  pub async fn get_text(
    &self,
    call: &'static str,
    segments: &[&str],
    query: &[(&str, &str)],
  ) -> Answer<String> {
    let response = self.send(call, self.request(Method::GET, segments).query(query)).await?;

    if !response.status().is_success() {
      return Err(self.refused(call, response).await);
    }

    response.text().await.map_err(|why| self.unreachable(call, why))
  }

  /// A body sent with `method` and answered as `T`.
  pub async fn send_json<B: Serialize + ?Sized, T: DeserializeOwned>(
    &self,
    call: &'static str,
    method: Method,
    segments: &[&str],
    body: &B,
  ) -> Answer<T> {
    let response = self.send(call, self.request(method, segments).json(body)).await?;

    self.read(call, response).await
  }

  /// A body posted and answered as `T`.
  pub async fn post<B: Serialize + ?Sized, T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    body: &B,
  ) -> Answer<T> {
    self.send_json(call, Method::POST, segments, body).await
  }

  /// A body posted and answered as `T`, asked again after each pause `patience` gives for as long as the unit
  /// gives it no answer (`PortError::unanswered`); any other end is the call's.
  pub async fn post_until_answered<B: Serialize + ?Sized, T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    body: &B,
    patience: Patience,
  ) -> Answer<T> {
    let mut pause = patience.first;

    loop {
      match self.post(call, segments, body).await {
        Err(why) if why.unanswered() => {
          eprintln!("{why}; asked again in {}ms", pause.as_millis());
          tokio::time::sleep(pause).await;
          pause = (pause * 2).min(patience.most);
        }
        answer => return answer,
      }
    }
  }

  /// A body posted and answered as `T`, or none where the unit holds nothing there: a 404 with `code`.
  pub async fn post_or_nothing<B: Serialize + ?Sized, T: DeserializeOwned>(
    &self,
    call: &'static str,
    segments: &[&str],
    body: &B,
    nothing: &str,
  ) -> Answer<Option<T>> {
    match self.post(call, segments, body).await {
      Ok(answer) => Ok(Some(answer)),
      Err(PortError::Refused {
        status: 404, code, ..
      }) if code == nothing => Ok(None),
      Err(failure) => Err(failure),
    }
  }

  /// A body sent with `method` whose answer is only its success, whatever body comes with it.
  pub async fn done<B: Serialize + ?Sized>(
    &self,
    call: &'static str,
    method: Method,
    segments: &[&str],
    body: &B,
  ) -> Answer<()> {
    let response = self.send(call, self.request(method, segments).json(body)).await?;

    if response.status().is_success() {
      Ok(())
    } else {
      Err(self.refused(call, response).await)
    }
  }

  /// A call sent with `method` and no body, whose answer is only its success.
  pub async fn without(&self, call: &'static str, method: Method, segments: &[&str]) -> Answer<()> {
    let response = self.send(call, self.request(method, segments)).await?;

    if response.status().is_success() {
      Ok(())
    } else {
      Err(self.refused(call, response).await)
    }
  }

  /// A body posted and its answer read whole as text, whatever its status, with the status beside it.
  pub async fn post_text<B: Serialize + ?Sized>(
    &self,
    call: &'static str,
    segments: &[&str],
    body: &B,
  ) -> Answer<(StatusCode, String)> {
    let response = self.send(call, self.request(Method::POST, segments).json(body)).await?;
    let status = response.status();
    let text = response.text().await.map_err(|why| self.unreachable(call, why))?;

    Ok((status, text))
  }

  /// A stream of server-sent events, each frame its id, its name and its data read as JSON, opened after the
  /// event `after` names where one is named, as `Last-Event-ID` carries it.
  pub async fn events(
    &self,
    call: &'static str,
    segments: &[&str],
    query: &[(&str, &str)],
    after: Option<&str>,
  ) -> Answer<impl Stream<Item = Answer<Frame>> + use<>> {
    let request = self.request(Method::GET, segments).query(query);
    let request = match after {
      Some(after) => request.header("Last-Event-ID", after),
      None => request,
    };
    let response = self.send(call, request).await?;

    if !response.status().is_success() {
      return Err(self.refused(call, response).await);
    }

    let unit = self.unit;
    let stream = sse_stream::SseStream::from_bytes_stream(response.bytes_stream()).filter_map(
      move |event| async move {
        match event {
          Ok(event) => {
            let data = event.data?;
            let name = event.event.unwrap_or_else(|| "message".to_owned());
            let id = event.id;

            Some(serde_json::from_str(&data).map(|data| Frame { id, name, data }).map_err(|why| {
              PortError::Malformed {
                unit,
                call,
                status: 200,
                why: why.to_string(),
              }
            }))
          }
          Err(why) => Some(Err(PortError::Unreachable {
            unit,
            call,
            why: why.to_string(),
          })),
        }
      },
    );

    Ok(stream)
  }
}
