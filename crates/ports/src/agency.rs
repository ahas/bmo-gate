//! The agency port (`docs/boundary-api.md`, 「bmo-agency」): a supervisor's filing, a session's loads, a
//! translation run asked until the agency answers it, and the roads a turn walked, read on from the last one read.
//! Bodies are camelCase.

use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use futures_util::stream::BoxStream;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::brain::Load;
use crate::http::{Answer, Caller, Frame, Patience, Peer, PortError};

/// The road a conversational turn walked, as `road-walked` carries it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadWalked {
  pub stage: String,
  pub chat_id: Option<i64>,
  pub run: Option<String>,
  pub provider: String,
  pub model: String,
  pub outcome: String,
  pub ms: i64,
  pub input_tokens: Option<i64>,
  pub output_tokens: Option<i64>,
  pub cache_read_tokens: Option<i64>,
  pub cache_write_tokens: Option<i64>,
  pub context_ratio: Option<f64>,
}

/// What the agency's event stream tells of the roads walked (`docs/boundary-api.md`, 「The roads walked」).
#[derive(Clone, Debug, PartialEq)]
pub enum RoadEvent {
  /// A road, with the number the agency gave its event.
  Walked { event: i64, road: Box<RoadWalked> },
  /// The events after `after` are no longer kept, the oldest kept being `kept_from` where any is.
  Missed { after: i64, kept_from: Option<i64> },
}

/// The data of an `events.missed` frame.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Missed {
  after: i64,
  #[serde(default)]
  kept_from: Option<i64>,
}

impl RoadEvent {
  /// The road event a frame of the agency's stream tells, none for a frame of another kind. A frame's data is the
  /// agency's event, the member it tells of under its own `data`.
  fn of(frame: Frame) -> Option<Answer<Self>> {
    let malformed = |why: String| PortError::Malformed {
      unit: "bmo-agency",
      call: "roads walked",
      status: 200,
      why,
    };
    let member = frame.data.get("data").cloned().unwrap_or(Value::Null);
    let read = match frame.name.as_str() {
      "road-walked" => frame
        .id
        .as_deref()
        .and_then(|id| id.parse::<i64>().ok())
        .ok_or_else(|| malformed(format!("a road-walked frame carries no number: {:?}", frame.id)))
        .and_then(|event| {
          serde_json::from_value(member)
            .map(|road| RoadEvent::Walked {
              event,
              road: Box::new(road),
            })
            .map_err(|why| malformed(why.to_string()))
        }),
      "events.missed" => serde_json::from_value::<Missed>(member)
        .map(|missed| RoadEvent::Missed {
          after: missed.after,
          kept_from: missed.kept_from,
        })
        .map_err(|why| malformed(why.to_string())),
      _ => return None,
    };

    Some(read)
  }
}

/// One part asked of the agency's translation line: what it is for, the target language's name and the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationAsk {
  /// `document`, `worker` or `record`.
  pub purpose: String,
  pub language: String,
  pub text: String,
  /// The gate's word on this one part, carried into the run untranslated.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
}

/// A part translated whole by the agency's translation line, with the road it went out on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationRun {
  pub text: String,
  #[serde(default)]
  pub provider: String,
  #[serde(default)]
  pub model: String,
}

/// A supervisor as the gate reads it: whom the agency files it under, the account of the user that owns it, by
/// their id, or the organisation unit it stands under (the agency's `docs/api.md`, 「supervisors」). A row holds one
/// of the two; a row holding neither is nobody's, and the gate reads no brain for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Supervisor {
  #[serde(default)]
  pub owner_account: Option<i64>,
  #[serde(default)]
  pub owner_unit: Option<i64>,
}

/// One supervisor whose memory another reads: its name, and the account its brain is filed under.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Partner {
  pub name: String,
  pub owner_account: i64,
}

#[derive(Deserialize)]
struct MemoryShares {
  #[serde(default)]
  reads: Vec<Partner>,
}

/// Every call the gate makes on the agency.
pub trait Agency: Send + Sync {
  /// One supervisor, or none where the agency holds no supervisor of the name.
  fn supervisor<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Answer<Option<Supervisor>>>;

  /// The supervisors whose memory the named one reads now; none where the agency holds no such route.
  fn memory_shares<'a>(&'a self, _name: &'a str) -> BoxFuture<'a, Answer<Vec<Partner>>> {
    Box::pin(async { Ok(vec![]) })
  }

  /// The roads conversational turns walk: every one the agency keeps after the event `after` numbers, then the
  /// live ones; from the moment the stream opens where `after` is none.
  fn roads_walked(
    &self,
    after: Option<i64>,
  ) -> BoxFuture<'_, Answer<BoxStream<'static, Answer<RoadEvent>>>>;

  /// What a session was handed in full, each document by its path and version; none where it holds none.
  fn session_loads<'a>(&'a self, _session: &'a str) -> BoxFuture<'a, Answer<Vec<Load>>> {
    Box::pin(async { Ok(vec![]) })
  }

  /// A session's loads kept: every load it now holds, in place of those it held.
  fn keep_loads<'a>(&'a self, _session: &'a str, _loads: &'a [Load]) -> BoxFuture<'a, Answer<()>> {
    Box::pin(async { Ok(()) })
  }

  /// One part translated by the agency's translation line, asked until the agency answers it; an agency that
  /// serves none refuses it.
  fn translation_run<'a>(&'a self, _ask: &'a TranslationAsk) -> BoxFuture<'a, Answer<TranslationRun>> {
    Box::pin(async {
      Err(PortError::Unreachable {
        unit: "bmo-agency",
        call: "translation run",
        why: "this agency serves no translation line".to_owned(),
      })
    })
  }
}

/// A session's loads as the agency answers and takes them.
#[derive(Serialize, Deserialize)]
struct Loads {
  #[serde(default)]
  documents: Vec<Load>,
}

/// The agency over HTTP.
#[derive(Clone, Debug)]
pub struct HttpAgency {
  caller: Caller,
  patience: Patience,
}

impl HttpAgency {
  pub fn new(peer: Peer) -> Self {
    Self {
      caller: Caller::new("bmo-agency", peer),
      patience: Patience::default(),
    }
  }

  /// The same agency, a call it gives no answer asked again after the pauses `patience` gives.
  pub fn with_patience(self, patience: Patience) -> Self {
    Self { patience, ..self }
  }
}
/// The code the agency answers a read of nothing held with.
const NOTHING_HELD: &str = "not-found";

impl Agency for HttpAgency {
  fn translation_run<'a>(&'a self, ask: &'a TranslationAsk) -> BoxFuture<'a, Answer<TranslationRun>> {
    Box::pin(async move {
      self
        .caller
        .post_until_answered("translation run", &["translation-runs"], ask, self.patience)
        .await
    })
  }

  fn memory_shares<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Answer<Vec<Partner>>> {
    Box::pin(async move {
      let shares: Option<MemoryShares> = self
        .caller
        .get_or_nothing("memory shares", &["supervisors", name, "memory-shares"], &[])
        .await?;

      Ok(shares.map(|shares| shares.reads).unwrap_or_default())
    })
  }

  fn supervisor<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Answer<Option<Supervisor>>> {
    Box::pin(async move {
      match self.caller.get::<Supervisor>("supervisor", &["supervisors", name], &[]).await {
        Ok(supervisor) => Ok(Some(supervisor)),
        Err(PortError::Refused { code, .. }) if code == NOTHING_HELD => Ok(None),
        Err(why) => Err(why),
      }
    })
  }

  fn session_loads<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Answer<Vec<Load>>> {
    Box::pin(async move {
      let loads: Loads = self.caller.get("session loads", &["session-loads", session], &[]).await?;

      Ok(loads.documents)
    })
  }

  fn keep_loads<'a>(&'a self, session: &'a str, loads: &'a [Load]) -> BoxFuture<'a, Answer<()>> {
    Box::pin(async move {
      let body = Loads {
        documents: loads.to_vec(),
      };
      let _: Value = self
        .caller
        .send_json("session loads kept", Method::PUT, &["session-loads", session], &body)
        .await?;

      Ok(())
    })
  }

  fn roads_walked(
    &self,
    after: Option<i64>,
  ) -> BoxFuture<'_, Answer<BoxStream<'static, Answer<RoadEvent>>>> {
    Box::pin(async move {
      let after = after.map(|after| after.to_string());
      let events = self
        .caller
        .events("roads walked", &["events"], &[("kinds", "road-walked")], after.as_deref())
        .await?;
      let roads = events.filter_map(|frame| {
        futures_util::future::ready(frame.map_or_else(|why| Some(Err(why)), RoadEvent::of))
      });

      Ok(roads.boxed())
    })
  }
}
