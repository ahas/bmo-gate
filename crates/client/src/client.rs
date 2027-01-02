//! The client: the calls made on the gate's routes, through the contract's own types.

use reqwest::header::AUTHORIZATION;
use reqwest::{Method, RequestBuilder, Response};
use serde::de::DeserializeOwned;
use url::Url;

use crate::types::*;

/// The header a call names the account of the person it acts for in.
pub const ACTING_HEADER: &str = "Acting-Account";

/// The header an answer says in that the gate took the key the call came under.
const KEY_TAKEN: &str = "key-taken";

/// What a call came to short of the route's answer.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ClientFailure {
  /// Nothing answered at the gate's address.
  #[error("the gate could not be reached: {0}")]
  Unreachable(String),
  /// The gate answered with a status other than the route's, and the error body where it sent one.
  #[error("the gate answered {status}: {}", answer.as_ref().map_or(body.as_str(), |answer| answer.error.as_str()))]
  Answered {
    status: u16,
    answer: Option<ErrorBody>,
    body: String,
    /// Whether the answer says the gate took the key, so a refusal is not the key's.
    key_taken: bool,
  },
  /// The answer was not of the route's shape.
  #[error("the gate's answer could not be read: {0}")]
  Unreadable(String),
}

impl ClientFailure {
  /// The status the gate refused the key with: 401, or a 403 that does not say the key was taken. A call so
  /// refused is made again under the old token.
  pub fn refused_key(&self) -> Option<u16> {
    match self {
      Self::Answered { status: 401, .. } => Some(401),
      Self::Answered {
        status: 403,
        key_taken: false,
        ..
      } => Some(403),
      _ => None,
    }
  }

  /// The status the gate answered with, where it answered.
  pub fn status(&self) -> Option<u16> {
    match self {
      Self::Answered { status, .. } => Some(*status),
      _ => None,
    }
  }
}

/// A client of one gate service, at its address and with its token.
#[derive(Debug, Clone)]
pub struct GateClient {
  base: Url,
  token: String,
  acting: Option<String>,
  http: reqwest::Client,
}

impl GateClient {
  /// A client of the gate whose routes stand at `base`, sending `token` as its bearer token.
  pub fn new(base: &str, token: impl Into<String>) -> Result<Self, ClientFailure> {
    let mut base =
      Url::parse(base).map_err(|error| ClientFailure::Unreachable(format!("{base}: {error}")))?;
    if base.cannot_be_a_base() {
      return Err(ClientFailure::Unreachable(format!("{base} cannot carry paths")));
    }
    if !base.path().ends_with('/') {
      let path = format!("{}/", base.path());
      base.set_path(&path);
    }
    // The road is the base's: the gate's socket where one answers beside the port of its address on
    // this machine, the address itself everywhere else.
    let http = bmo_app_transport::apply(reqwest::Client::builder(), base.as_str())
      .build()
      .map_err(|error| ClientFailure::Unreachable(error.to_string()))?;

    Ok(Self {
      base,
      token: token.into(),
      acting: None,
      http,
    })
  }

  /// The same client, every call naming the account of the person it acts for in `Acting-Account`; a blank name
  /// is none.
  #[must_use]
  pub fn acting_for(mut self, account: Option<&str>) -> Self {
    self.acting = account.map(str::trim).filter(|account| !account.is_empty()).map(str::to_owned);
    self
  }

  fn url(&self, segments: &[&str]) -> Url {
    let mut url = self.base.clone();
    {
      let mut path = url.path_segments_mut().expect("the base carries paths");
      path.pop_if_empty();
      path.extend(segments);
    }
    url
  }

  fn request(&self, method: Method, segments: &[&str]) -> RequestBuilder {
    let request = self
      .http
      .request(method, self.url(segments))
      .header(AUTHORIZATION, format!("Bearer {}", self.token));

    match &self.acting {
      Some(account) => request.header(ACTING_HEADER, account),
      None => request,
    }
  }

  fn get(&self, segments: &[&str]) -> RequestBuilder {
    self.request(Method::GET, segments)
  }

  fn post(&self, segments: &[&str]) -> RequestBuilder {
    self.request(Method::POST, segments)
  }

  /// Readiness and version.
  pub async fn health(&self) -> Result<Health, ClientFailure> {
    answer(self.get(&["health"])).await
  }

  /// The gate order.
  pub async fn gates(&self) -> Result<Page<Gate>, ClientFailure> {
    answer(self.get(&["gates"])).await
  }

  /// The pieces a turn is handed.
  pub async fn reference(&self, ask: &ReferenceAsk) -> Result<ReferenceAnswer, ClientFailure> {
    answer(self.post(&["reference", "selected"]).json(ask)).await
  }

  /// The brain's index for an agent in a room.
  pub async fn reference_index(
    &self,
    query: &ReferenceIndexQuery,
  ) -> Result<ReferenceIndex, ClientFailure> {
    answer(self.get(&["reference", "index"]).query(query)).await
  }

  /// One piece of the index read whole.
  pub async fn reference_piece(
    &self,
    slug: &str,
    query: &ReferencePieceQuery,
  ) -> Result<ReferencePiece, ClientFailure> {
    answer(self.get(&["reference", "pieces", slug]).query(query)).await
  }

  /// The index's entries whose words match a query.
  pub async fn reference_search(
    &self,
    query: &ReferenceSearchQuery,
  ) -> Result<ReferenceSearch, ClientFailure> {
    answer(self.get(&["reference", "search"]).query(query)).await
  }

  /// Translate originals into one language.
  pub async fn translate(&self, ask: &TranslationAsk) -> Result<Readings, ClientFailure> {
    answer(self.post(&["translations"]).json(ask)).await
  }
}

async fn checked(response: Response) -> Result<Response, ClientFailure> {
  let status = response.status();
  if status.is_success() {
    return Ok(response);
  }

  let key_taken = response.headers().contains_key(KEY_TAKEN);
  let body = response.text().await.unwrap_or_default();
  let answer = serde_json::from_str::<ErrorBody>(&body).ok();
  Err(ClientFailure::Answered {
    status: status.as_u16(),
    answer,
    body,
    key_taken,
  })
}

async fn answer<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, ClientFailure> {
  let response = request.send().await.map_err(|error| ClientFailure::Unreachable(error.to_string()))?;
  let response = checked(response).await?;
  response.json::<T>().await.map_err(|error| ClientFailure::Unreadable(error.to_string()))
}
