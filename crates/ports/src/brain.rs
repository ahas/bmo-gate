//! The brain port (`docs/boundary-api.md`, 「bmo-brain」): the raw material a turn's reference is picked from
//! and the facts the gate hands back, in the brain's conventions — camelCase bodies, every call a `POST`, and a
//! refusal answered as an answer.

use futures_util::future::BoxFuture;
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::audience::Audience;
use crate::http::Answer;

/// A request the brain understood and did not carry out: its code, its English sentence and the code's own
/// fields.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Refusal {
  pub code: String,
  pub message: String,
  #[serde(flatten)]
  pub fields: Map<String, Value>,
}

/// What a call the brain may refuse comes back with.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply<T> {
  Answered(T),
  Refused(Refusal),
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Reply<T> {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let body = Value::deserialize(deserializer)?;

    if body.get("answered") == Some(&Value::Bool(false)) {
      let refusal = body.get("refusal").cloned().ok_or_else(|| D::Error::missing_field("refusal"))?;

      return serde_json::from_value(refusal).map(Reply::Refused).map_err(D::Error::custom);
    }

    serde_json::from_value(body).map(Reply::Answered).map_err(D::Error::custom)
  }
}

/// An event a turn carries, and the item it is about where it is about one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
  pub kind: String,
  pub item: Option<i64>,
}

/// One memory row as the reference reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRow {
  pub id: i64,
  pub slug: String,
  #[serde(rename = "type")]
  pub kind: String,
  pub condition: String,
  pub action: String,
  pub for_user: Option<i64>,
  pub todo_id: Option<i64>,
  pub set_at: i64,
  pub event: Option<Event>,
  pub event_met_at: Option<i64>,
  pub moved_at: Option<i64>,
}

/// One row a holder left in an agent's brain and that stands there now: the brain's number, the holder's key, the
/// key the holder gave the row, and its words (the brain's `docs/design.md`, 「What a holder leaves」).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldRow {
  pub id: i64,
  pub holder: String,
  pub key: Option<String>,
  pub text: String,
  /// The nodes that bring the row to mind where its holder declared it on nodes; none for any other row.
  pub nodes: Vec<i64>,
  /// The situations its holder declared the row on.
  pub situations: Vec<Situation>,
}

/// A situation a holder declared a row on: its node and the node's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Situation {
  pub node: i64,
  pub text: String,
}

/// What a room turn asks the brain's recall for the instructions of: the room, everyone who spoke, the turn's
/// words and the tokens the brain may choose within.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstructionAsk {
  pub chat: i64,
  pub speakers: Vec<i64>,
  pub words: String,
  pub budget_tokens: usize,
}

/// One instruction the brain's recall picked for a turn: what a holder left, a rule or a situation row. `holder`
/// is none for a row the brain's own writers wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction {
  pub id: i64,
  pub kind: String,
  pub holder: Option<String>,
  /// The key its holder gave the row and the situations it declared it on, as a held row's.
  pub key: Option<String>,
  pub text: String,
  pub situations: Vec<Situation>,
}

/// A row with a condition, as the brain's index lists it among the room's rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
  pub slug: String,
  pub condition: String,
  pub action: String,
}

/// One fragment row as a gate is offered it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fragment {
  pub kind: String,
  pub owner: Option<i64>,
  pub slug: String,
  pub title: String,
  pub path: String,
  pub written_on: Option<String>,
  pub confirmed_on: Option<String>,
}

/// A knowledge chunk read, by its slug, path, text and version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
  pub slug: String,
  pub path: String,
  pub text: String,
  pub version: String,
}

/// One person's sheet in a room, as the brain renders it from the facts about them: the person, the path it is
/// handed under and its lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
  pub person: i64,
  pub path: String,
  pub text: String,
}

/// One memory of another agent's brain as its shared reading answers it: its number, its words, when it is needed
/// and when it last changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedRow {
  pub id: i64,
  pub text: String,
  pub condition: Option<String>,
  pub changed_at: i64,
}

/// One document a session holds, by its path and version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
  pub path: String,
  pub version: String,
}

/// One live memory of an org brain: its number, its words, its importance, whether it is locked, whether it is
/// kept from a room where someone outside the company sits, its recall condition, the topics it stands for and when
/// it last changed (the brain's `docs/design.md`, 「Org brains」).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgMemory {
  pub id: i64,
  pub text: String,
  pub importance: i64,
  pub locked: bool,
  pub internal_only: bool,
  /// The situations that call it to mind, in words.
  pub read_when: Option<String>,
  pub topics: Vec<String>,
  pub changed_at: i64,
  /// The brain a memory of the base was raised from, as its `sourceBrainId` label names it; none for any other.
  pub source_brain: Option<i64>,
}

/// One topic as it stands for a member of an organisation: the org brain whose word on it holds, whether that word is
/// locked, and its memories, the most important first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgTopic {
  pub topic: String,
  pub brain: i64,
  pub locked: bool,
  pub memories: Vec<OrgMemory>,
}

/// Whose brain a read is of: the agent's key and the key of the account its brain is filed under, none where the
/// gate has no account to name and the agent's key alone stands for the brain (the brain's `docs/design.md`,
/// 「Whose a brain is」; `docs/reference-selection.md`, 「Whose reference
/// it is」).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrainKey {
  pub account: Option<String>,
  pub agent: String,
}

impl BrainKey {
  /// The brain of an agent whose account the gate does not name, a supervisor filed under an organisation unit:
  /// the one brain of its key, whichever account files it, and none where the key stands under two or more.
  pub fn by_agent(agent: impl Into<String>) -> Self {
    Self {
      account: None,
      agent: agent.into(),
    }
  }

  /// The brain of an agent an account owns, filed under the owning user's id.
  pub fn owned(agent: impl Into<String>, user: i64) -> Self {
    Self {
      account: Some(user.to_string()),
      agent: agent.into(),
    }
  }
}

/// Every call the gate makes on the brain, each of one agent's brain alone; an agent keeping no brain is answered
/// nothing.
pub trait Brain: Send + Sync {
  /// Whether the agent keeps a brain: none where the brain lists no brain of the key, and none where a key naming no
  /// account stands on brains of more than one account.
  fn kept<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<bool>>;

  /// The agent's own brain, none where it keeps none.
  fn own<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Option<i64>>>;

  /// The platform's base, the org brain keyed by the platform (the brain's `docs/design.md`, 「The base」); none
  /// where the brain keeps none.
  fn base(&self) -> BoxFuture<'_, Answer<Option<i64>>>;

  /// The room's open rows that wait on nothing, and the errands whose event has come.
  fn standing<'a>(&'a self, key: &'a BrainKey, chat: i64) -> BoxFuture<'a, Answer<Vec<MemoryRow>>>;

  /// The rows a turn's reference carried, recorded in the agent's brain as handed out, a use of each (the brain's
  /// `docs/design.md`, 「Use」); a brain that keeps no record of uses is told nothing.
  fn handed_out<'a>(&'a self, key: &'a BrainKey, ids: &'a [i64]) -> BoxFuture<'a, Answer<()>> {
    let _ = (key, ids);

    Box::pin(async { Ok(()) })
  }

  /// The rows with a condition that reach the room.
  fn conditions<'a>(&'a self, key: &'a BrainKey, chat: i64) -> BoxFuture<'a, Answer<Vec<Condition>>>;

  /// The rows the turn's events wake.
  fn woken<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    events: &'a [Event],
  ) -> BoxFuture<'a, Answer<Vec<MemoryRow>>>;

  /// The rows a holder left in the agent's brain that stand there now, as the brain lists them; none where the
  /// agent keeps no brain (the brain's `docs/design.md`, 「What a holder leaves」).
  fn held_rows<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Vec<HeldRow>>>;

  /// The node of what stands before every turn (the brain's `docs/design.md`, 「Nodes」); none where no row was
  /// tied to it yet, or the agent keeps no brain.
  fn always_node<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Option<i64>>>;

  /// The instructions the brain's recall picks for a room turn, in the order chosen, recorded as no use; none
  /// where the agent keeps no brain (the brain's `docs/design.md`, 「Recall」).
  fn instructions<'a>(
    &'a self,
    key: &'a BrainKey,
    ask: &'a InstructionAsk,
  ) -> BoxFuture<'a, Answer<Vec<Instruction>>>;

  /// The active fragment rows of the kinds named the turn's agent may be offered in the room.
  fn offered<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    kinds: &'a [String],
  ) -> BoxFuture<'a, Answer<Vec<Fragment>>>;

  /// The knowledge chunks asked for, in the order asked, or the brain's refusal of a slug outside the room.
  fn knowledge<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    slugs: &'a [String],
  ) -> BoxFuture<'a, Answer<Reply<Vec<Document>>>>;

  /// The lore pieces asked for, by their slugs.
  fn lore<'a>(&'a self, key: &'a BrainKey, slugs: &'a [String]) -> BoxFuture<'a, Answer<Vec<Document>>>;

  /// Each of these people's sheets in the room, in the order asked: what the brain renders from their facts
  /// about no room and their facts about the room, its first `lines` lines alone where a count is given. A person
  /// the brain knows no fact of there has none.
  fn sheets<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    people: &'a [i64],
    lines: Option<usize>,
  ) -> BoxFuture<'a, Answer<Vec<Sheet>>>;

  /// The lines of one person's sheet as another agent's brain shares it in the room: every name, then the first
  /// `lines` facts, the most important first; empty where it shares nothing of them (the brain's
  /// `docs/design.md`, 「Shared reading」).
  fn shared_sheet<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    person: i64,
    lines: usize,
  ) -> BoxFuture<'a, Answer<String>>;

  /// The memories of these types another agent's brain shares in the room, or of no room where none is given.
  fn shared_rows<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: Option<i64>,
    kinds: &'a [&'a str],
  ) -> BoxFuture<'a, Answer<Vec<SharedRow>>>;

  /// The org brain of a unit of a company, by their numbers; none where the brain keeps none.
  fn org_brain(&self, company: i64, unit: i64) -> BoxFuture<'_, Answer<Option<i64>>>;

  /// What stands for a member of the units whose org brains are named, the farthest first: for each topic, the
  /// memories of the one brain whose word on it holds, read for the audience named.
  fn org_topics<'a>(
    &'a self,
    brains: &'a [i64],
    audience: Audience,
  ) -> BoxFuture<'a, Answer<Vec<OrgTopic>>>;

  /// Every live memory of an org brain that is neither a proposal nor an episode, in the brain's order.
  fn org_memories(&self, brain: i64) -> BoxFuture<'_, Answer<Vec<OrgMemory>>>;

  /// What is remembered of these rooms let go, so each is found anew.
  fn forget_rooms(&self, rooms: &[i64]);
}
