//! The brain's index as the tool host places it (`docs/api.md`, 「The tools a tool host places」): a call of
//! `gate/reference_index`, `gate/reference_piece` or `gate/reference_search` read from what the tool host hands it,
//! put to the gate's reference routes at the address the record carries, under agency's key and once more under the
//! token the record carries where the key is refused, for the agent, room and session of the send the call is made in,
//! and answered as a tool result. A call that names no agent is refused, so an answer is only ever the calling agent's
//! own brain's. The gate's index is answered whole; the tool cuts it to a size one call can be read in.

mod fit;

use bmo_gate_client::{ClientFailure, ReferenceIndexQuery, ReferencePieceQuery, ReferenceSearchQuery};
use gate_tool_call::{failed, read, refusal, result};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub use gate_tool_call::{ADDRESS, DATA_ROOT, TOKEN, TOKEN_FILE};

/// The entries' full names.
pub const INDEX: &str = "gate/reference_index";
pub const PIECE: &str = "gate/reference_piece";
pub const SEARCH: &str = "gate/reference_search";

/// The variables naming the send's agent, room and session.
pub const AGENT: &str = "BMO_RUN_AGENT";
pub const ROOM: &str = "BMO_RUN_CHAT";
pub const SESSION: &str = "BMO_RUN_SESSION";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexArguments {
  #[serde(default)]
  room: Option<i64>,
  #[serde(default)]
  group: Option<String>,
  #[serde(default)]
  from: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceArguments {
  slug: String,
  group: String,
  #[serde(default)]
  room: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchArguments {
  query: String,
  #[serde(default)]
  room: Option<i64>,
  #[serde(default)]
  limit: Option<u32>,
}

fn arguments<T: DeserializeOwned>(arguments: Value) -> Result<T, Value> {
  gate_tool_call::arguments(if arguments.is_null() { json!({}) } else { arguments })
}

/// The tool result answering one call handed as `asked`, where `environment` reads the call's own environment. A
/// request that does not read, of another protocol, kind or entry, is answered `Err` with why.
pub async fn answer(asked: &str, environment: impl Fn(&str) -> Option<String>) -> Result<Value, String> {
  let call = read(asked)?;
  let (entry, given) = (call.entry, call.arguments);

  if ![INDEX, PIECE, SEARCH].contains(&entry.as_str()) {
    return Err(format!("the call names {entry}, and this tool answers {INDEX}, {PIECE} and {SEARCH}"));
  }

  let (address, gate) = match call.record.gate(&environment) {
    Ok(gate) => gate,
    Err(why) => return Ok(refusal(why)),
  };
  let variable = |name: &str| call.record.run_variable(name, &environment);
  let Some(agent) = variable(AGENT) else {
    return Ok(refusal(format!(
      "The record names no agent in {AGENT}, and the brain's index is read only for the agent whose turn it is."
    )));
  };
  let session = variable(SESSION);
  // A send made in no room records room 0.
  let room_of = |named: Option<i64>| {
    named.or_else(|| variable(ROOM).and_then(|room| room.trim().parse().ok()).filter(|room| *room != 0))
  };
  // Another room than the turn's own, or any room on a turn in none.
  let elsewhere = |named: Option<i64>| named.is_some() && named != room_of(None);
  let no_room = || refusal(format!("The call names no room, and the record names none in {ROOM}."));

  let answered: Result<Value, ClientFailure> = match entry.as_str() {
    INDEX => {
      let given: IndexArguments = match arguments(given) {
        Ok(given) => given,
        Err(refused) => return Ok(refused),
      };
      if given.from.is_some() && given.group.is_none() {
        return Ok(refusal("`from` counts the entries of one group: name that `group` too.".to_owned()));
      }
      let Some(room) = room_of(given.room) else { return Ok(no_room()) };

      let query = ReferenceIndexQuery {
        room,
        session,
        agent,
        audience: None,
        elsewhere: elsewhere(given.room),
        group: given.group,
      };
      let query = &query;

      gate
        .call("reference index", &address, |client| async move { client.reference_index(query).await })
        .await
        .map(|index| fit::fitted(index, given.from.unwrap_or(0), query.group.is_some(), given.room))
    }
    PIECE => {
      let given: PieceArguments = match arguments(given) {
        Ok(given) => given,
        Err(refused) => return Ok(refused),
      };
      let Some(room) = room_of(given.room) else { return Ok(no_room()) };

      let query = ReferencePieceQuery {
        room,
        group: given.group,
        session,
        agent,
        audience: None,
        elsewhere: elsewhere(given.room),
      };
      let (slug, query) = (given.slug.as_str(), &query);

      gate
        .call("reference piece", &address, |client| async move {
          client.reference_piece(slug, query).await
        })
        .await
        .map(|piece| serde_json::to_value(piece).unwrap_or_default())
    }
    _ => {
      let given: SearchArguments = match arguments(given) {
        Ok(given) => given,
        Err(refused) => return Ok(refused),
      };
      let Some(room) = room_of(given.room) else { return Ok(no_room()) };

      let query = ReferenceSearchQuery {
        q: given.query,
        room,
        limit: given.limit,
        agent,
        audience: None,
        elsewhere: elsewhere(given.room),
      };
      let query = &query;

      gate
        .call(
          "reference search",
          &address,
          |client| async move { client.reference_search(query).await },
        )
        .await
        .map(|found| serde_json::to_value(found).unwrap_or_default())
    }
  };

  Ok(match answered {
    Ok(structured) => result(structured),
    Err(failure) => failed(failure, "the call"),
  })
}
