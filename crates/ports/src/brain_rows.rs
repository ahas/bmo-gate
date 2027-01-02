//! The brain's members and layers as its API answers them (the brain's `docs/boundary-api.md`, 「Brains」), and
//! the reading of them into what the reference road reads: a memory of the brain's new shape — a row of a type,
//! about subjects, in a version — mapped to the gate's memory rows and fragment rows, the old fields a moved
//! row kept in its `labels` read where they stand and the subjects read where they do not; and a person the
//! brain knows facts of as the person-book search's candidate.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::brain::{
  Condition, Event, Fragment, HeldRow, Instruction, MemoryRow, OrgMemory, SharedRow, Situation,
};

/// A brain, as the brain lists it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrainMember {
  #[serde(default)]
  pub id: i64,
  #[serde(default)]
  pub account_key: String,
  #[serde(default)]
  pub agent_key: String,
}

/// A subject a memory is about.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectRef {
  #[serde(default)]
  pub id: i64,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub key: String,
}

/// A node a memory is tied to (the brain's `docs/design.md`, 「Nodes」).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NodeTie {
  #[serde(default)]
  pub id: i64,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub text: String,
  #[serde(default)]
  pub relation: String,
  /// Whether a holder declared the tie; a brain that does not say has declared none.
  #[serde(default)]
  pub declared: bool,
}

/// One memory in one version, as the brain answers it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
  #[serde(default)]
  pub id: i64,
  #[serde(default)]
  pub key: Option<String>,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub text: String,
  #[serde(default)]
  pub layer_id: Option<i64>,
  #[serde(default)]
  pub position: i64,
  #[serde(default)]
  pub subjects: Vec<SubjectRef>,
  #[serde(default)]
  pub status: String,
  #[serde(default)]
  pub valid_from: i64,
  #[serde(default)]
  pub valid_to: Option<i64>,
  #[serde(default)]
  pub importance: i64,
  #[serde(default)]
  pub hits: i64,
  #[serde(default)]
  pub last_hit_at: Option<i64>,
  #[serde(default)]
  pub labels: BTreeMap<String, String>,
  #[serde(default)]
  pub created_at: i64,
  /// In an org brain, whether no lower unit overrides its topic.
  #[serde(default)]
  pub locked: bool,
  /// In an org brain, whether it is kept from a room where someone outside the company sits; none where the brain
  /// does not say.
  #[serde(default)]
  pub internal_only: Option<bool>,
  /// The key of the holder that left the row (the brain's `docs/design.md`, 「What a holder leaves」); none for a
  /// row the brain's own writers wrote.
  #[serde(default)]
  pub held_by: Option<String>,
  /// The nodes the row is tied to.
  #[serde(default)]
  pub nodes: Vec<NodeTie>,
}

/// One topic as it stands for a member of an organisation, as `GET /org-topics` answers it: the brain whose word
/// on it holds, whether that word is locked, and its memories.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicItem {
  #[serde(default)]
  pub topic: String,
  #[serde(default)]
  pub brain_id: i64,
  #[serde(default)]
  pub locked: bool,
  #[serde(default)]
  pub memories: Vec<Memory>,
}

/// The subject type an org memory names its topic by (the brain's `docs/design.md`, 「Org brains」).
pub const TOPIC_TYPE: &str = "topic";

/// An org memory as the reference reads it: its words, its marks, its topics and the situations that call it; a
/// memory the brain does not say is internal-only or not is read as internal-only.
pub fn org_memory(memory: &Memory) -> OrgMemory {
  OrgMemory {
    id: memory.id,
    text: memory.text.clone(),
    importance: memory.importance,
    locked: memory.locked,
    internal_only: memory.internal_only.unwrap_or(true),
    read_when: situations_of(memory),
    topics: memory
      .subjects
      .iter()
      .filter(|subject| subject.kind == TOPIC_TYPE)
      .map(|subject| subject.key.clone())
      .collect(),
    changed_at: memory.valid_from.max(memory.created_at),
    source_brain: memory.labels.get(SOURCE_BRAIN_LABEL).and_then(|source| source.parse().ok()),
  }
}

/// The label naming the brain a memory of the base was raised from (the brain's `docs/design.md`, 「Raising a memory
/// to the base」).
pub const SOURCE_BRAIN_LABEL: &str = "sourceBrainId";

/// A subject as the brain lists it: a person or a room by the caller's key, and the name the brain knows it by.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
  #[serde(default)]
  pub id: i64,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub key: String,
  #[serde(default)]
  pub name: Option<String>,
}

/// One group of a tally: a subject's id in decimal, null for the rows about no subject.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Tally {
  #[serde(default)]
  pub group: Option<String>,
}

/// A heading of the brain's table of contents: where it stands among the others.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
  #[serde(default)]
  pub id: i64,
  #[serde(default)]
  pub position: i64,
}

/// A page of the brain's.
#[derive(Deserialize)]
pub struct Page<T> {
  #[serde(default)]
  pub items: Vec<T>,
  #[serde(default)]
  pub more: bool,
}

/// The brain's type that stands for one of the gate's reference kinds, and the fragment kind it reads back as.
/// The person book is the brain's facts, offered one person a candidate (`person_row`).
pub fn brain_type(kind: &str) -> Option<(&'static str, &'static str)> {
  match kind {
    "person-book" | "person" => Some((FACT_TYPE, PERSON_BOOK)),
    "library-knowledge" | "knowledge" => Some(("knowledge", "library-knowledge")),
    "lore" => Some((LORE_TYPE, "lore")),
    _ => None,
  }
}

/// The brain's type of what is known about a person, one row a fact, which their sheet is rendered from.
pub const FACT_TYPE: &str = "fact";

/// The brain's type of a name a person is called by, which their sheet renders ahead of their facts.
pub const NAME_TYPE: &str = "name";

/// The fragment kind of a person the person-book search is offered.
pub const PERSON_BOOK: &str = "person-book";

// What a person candidate's slug opens with before the person's number.
const PERSON_SLUG: &str = "person-";

/// The brain's type of the agent's lore, whose rows stand in the layers of its table of contents.
pub const LORE_TYPE: &str = "lore";

// What a lore row's key opens with before its slug.
const LORE_KEY: &str = "lore/";

/// The memory types the standing rows and the room's conditions are read from: what an agent holds of
/// its own doing in a room.
pub const STANDING_TYPES: [&str; 6] = ["promise", "check", "followup", "situation", "state", "rule"];

// Whether a row is one of its room's rules, which is read when its situation comes and never stands as open.
fn is_rule(kind: &str) -> bool {
  matches!(kind, "rule" | "situation")
}

// The words of the situations that call a rule to mind; none where it is tied to none.
fn called_when(memory: &Memory) -> Option<String> {
  situations_of(memory).filter(|_| is_rule(&memory.kind))
}

// The words of the situations that call a memory to mind; none where it is tied to none, or to the node of every
// turn alone.
fn situations_of(memory: &Memory) -> Option<String> {
  let when = memory
    .nodes
    .iter()
    .filter(|node| node.kind == "situation" && node.relation == "calls")
    .map(|node| node.text.trim())
    .collect::<Vec<_>>()
    .join("; ");

  Some(when).filter(|when| !when.is_empty())
}

pub fn label(labels: &BTreeMap<String, String>, key: &str) -> Option<String> {
  labels.get(key).filter(|value| !value.is_empty()).cloned()
}

pub fn label_i64(labels: &BTreeMap<String, String>, key: &str) -> Option<i64> {
  label(labels, key).and_then(|value| value.parse().ok())
}

fn label_json<T: serde::de::DeserializeOwned>(labels: &BTreeMap<String, String>, key: &str) -> Option<T> {
  label(labels, key).and_then(|value| serde_json::from_str(&value).ok())
}

/// The room a memory is about: the old `chat_id` label, else its `room` subject.
pub fn room_of(memory: &Memory) -> Option<i64> {
  label_i64(&memory.labels, "chat_id")
    .or_else(|| memory.subjects.iter().find(|s| s.kind == "room").and_then(|s| s.key.parse().ok()))
}

/// Whether a memory is read in a room: it is about that room, or about no room at all.
pub fn in_room(memory: &Memory, chat: i64) -> bool {
  match room_of(memory) {
    Some(room) => room == chat,
    None => true,
  }
}

/// The person a memory is about: the old `owner` label, else its first `person` subject.
pub fn person_of(memory: &Memory) -> Option<i64> {
  label_i64(&memory.labels, "owner")
    .or_else(|| label_i64(&memory.labels, "for_user"))
    .or_else(|| memory.subjects.iter().find(|s| s.kind == "person").and_then(|s| s.key.parse().ok()))
}

/// The slug a gate names a memory by: the old `slug` label, else its key, else its id.
pub fn slug_of(memory: &Memory) -> String {
  label(&memory.labels, "slug")
    .or_else(|| memory.key.clone())
    .unwrap_or_else(|| format!("memory-{}", memory.id))
}

/// The slug a gate names a lore piece by: its key after `lore/`, else the slug any other row is named by.
pub fn lore_slug(memory: &Memory) -> String {
  memory
    .key
    .as_deref()
    .and_then(|key| key.strip_prefix(LORE_KEY))
    .filter(|slug| !slug.is_empty())
    .map_or_else(|| slug_of(memory), str::to_owned)
}

/// The path a piece read through the brain is handed under: the old `path` label, else the memory's own.
pub fn path_of(memory: &Memory) -> String {
  label(&memory.labels, "path").unwrap_or_else(|| format!("memories/{}", memory.id))
}

/// The old conditions a moved row kept, as objects.
fn conditions_of(memory: &Memory) -> Vec<BTreeMap<String, Value>> {
  label_json(&memory.labels, "conditions").unwrap_or_default()
}

fn event_of(said: &str) -> Option<Event> {
  if said.is_empty() {
    return None;
  }
  Some(match said.split_once(':') {
    Some((kind, item)) => Event {
      kind: kind.to_owned(),
      item: item.parse().ok(),
    },
    None => Event {
      kind: said.to_owned(),
      item: None,
    },
  })
}

/// A person's sheet lines in the shape the brain renders them (its `docs/design.md`, 「A person is a subject」),
/// for rows read another way than its sheet route.
pub fn sheet_text(names: &[Memory], facts: &[Memory]) -> String {
  let day = |at: i64| {
    chrono::DateTime::from_timestamp_millis(at)
      .map(|at| at.format("%Y-%m-%d").to_string())
      .unwrap_or_default()
  };
  let names = names.iter().map(|row| format!("- [#{} {NAME_TYPE}] {}", row.id, row.text.trim()));
  let facts = facts
    .iter()
    .map(|row| format!("- [#{} since {}] {}", row.id, day(row.valid_from), row.text.trim()));

  names.chain(facts).collect::<Vec<_>>().join("\n")
}

/// A memory another agent's brain shares, its words and its condition read as a memory row's.
pub fn shared_row(memory: &Memory) -> SharedRow {
  let row = memory_row(memory);

  SharedRow {
    id: memory.id,
    text: row.action,
    condition: situations_of(memory).or(Some(row.condition)).filter(|when| !when.trim().is_empty()),
    changed_at: memory.valid_from.max(memory.created_at),
  }
}

/// A memory of the brain as the reference road's memory row.
pub fn memory_row(memory: &Memory) -> MemoryRow {
  let labels = &memory.labels;
  let conditions = conditions_of(memory);
  let first = conditions.first();
  let said = |name: &str| -> String {
    first
      .and_then(|one| one.get(name))
      .and_then(Value::as_str)
      .unwrap_or_default()
      .to_owned()
  };
  let (condition, action) = match (said("condition"), said("action")) {
    (condition, action) if !condition.is_empty() || !action.is_empty() => (condition, action),
    _ if memory.kind == "situation" => {
      (called_when(memory).unwrap_or_else(|| memory.text.clone()), memory.text.clone())
    }
    _ => (String::new(), memory.text.clone()),
  };
  let event = label(labels, "event").or_else(|| Some(said("event")).filter(|e| !e.is_empty()));
  MemoryRow {
    id: memory.id,
    slug: slug_of(memory),
    kind: memory.kind.clone(),
    condition,
    action,
    for_user: person_of(memory),
    todo_id: label_i64(labels, "todo_id"),
    set_at: label_i64(labels, "set_at").unwrap_or(memory.valid_from),
    event: event.as_deref().and_then(event_of),
    event_met_at: label_i64(labels, "event_met_at"),
    moved_at: label_i64(labels, "moved_at"),
  }
}

/// A memory of the brain as the row a holder left it: its number, the holder's key, the key the holder gave it and
/// its words. A row the brain says no holder left is the brain's own and answers nothing.
pub fn held_row(memory: &Memory) -> Option<HeldRow> {
  memory.held_by.clone().map(|holder| HeldRow {
    id: memory.id,
    holder,
    key: memory.key.clone(),
    text: memory.text.clone(),
    nodes: declared_on(memory),
    situations: declared_situations(memory),
  })
}

fn declared_situations(memory: &Memory) -> Vec<Situation> {
  memory
    .nodes
    .iter()
    .filter(|node| node.relation == "calls" && node.declared)
    .map(|node| Situation {
      node: node.id,
      text: node.text.clone(),
    })
    .collect()
}

// The nodes that call a held row its holder declared on nodes, by the brain's reading of one: a declared tie
// among them; none for any other row, a tie a move gave being no way to an instruction.
fn declared_on(memory: &Memory) -> Vec<i64> {
  let calls = || memory.nodes.iter().filter(|node| node.relation == "calls");

  if !calls().any(|node| node.declared) {
    return Vec::new();
  }

  calls().map(|node| node.id).collect()
}

/// A memory of the brain as the instruction a turn is handed.
pub fn instruction(memory: &Memory) -> Instruction {
  Instruction {
    id: memory.id,
    kind: memory.kind.clone(),
    holder: memory.held_by.clone(),
    key: memory.key.clone(),
    text: memory.text.clone(),
    situations: declared_situations(memory),
  }
}

/// The conditions these memories carry: every rule and situation row, read when the situations it is tied to
/// come, else by the old condition a moved row kept, a situation's own text where it has none; and each old
/// condition another moved row kept.
pub fn conditions(memories: &[Memory]) -> Vec<Condition> {
  let mut found = Vec::new();
  for memory in memories {
    let slug = slug_of(memory);
    let kept = conditions_of(memory);
    let linked = called_when(memory);
    if is_rule(&memory.kind) && (kept.is_empty() || memory.kind == "rule") {
      let condition = linked
        .unwrap_or_else(|| if memory.kind == "situation" { memory.text.clone() } else { String::new() });

      found.push(Condition {
        slug,
        condition,
        action: memory.text.clone(),
      });
      continue;
    }
    for one in &kept {
      let condition = one.get("condition").and_then(Value::as_str).unwrap_or_default();
      let event = one.get("event").and_then(Value::as_str).unwrap_or_default();
      let said = if condition.is_empty() { event } else { condition };
      let said = linked.as_deref().unwrap_or(said);
      if said.is_empty() {
        continue;
      }
      found.push(Condition {
        slug: slug.clone(),
        condition: said.to_owned(),
        action: one.get("action").and_then(Value::as_str).unwrap_or_default().to_owned(),
      });
    }
  }
  found
}

/// Whether a memory waits on one of these events.
pub fn woken_by(memory: &Memory, events: &[Event]) -> bool {
  let wanted: Vec<String> = events
    .iter()
    .map(|event| match event.item {
      Some(item) => format!("{}:{}", event.kind, item),
      None => event.kind.clone(),
    })
    .collect();
  label(&memory.labels, "event").is_some_and(|said| wanted.iter().any(|one| one == &said))
    || conditions_of(memory).iter().any(|one| {
      let said = one.get("event").and_then(Value::as_str).unwrap_or_default();
      !said.is_empty() && wanted.iter().any(|one| one == said)
    })
}

/// Whether a memory's event has come: an errand the event it waited on has met.
pub fn event_come(memory: &Memory) -> bool {
  label(&memory.labels, "event_met_at").is_some()
}

/// Whether a memory stands in its room: it carries no condition, and it waits on no event or its event has
/// come.
pub fn standing(memory: &Memory) -> bool {
  let said = |one: &BTreeMap<String, Value>, name: &str| {
    !one.get(name).and_then(Value::as_str).unwrap_or_default().is_empty()
  };
  let conditions = conditions_of(memory);
  let waits = label(&memory.labels, "event").is_some() || conditions.iter().any(|one| said(one, "event"));

  !is_rule(&memory.kind)
    && !conditions.iter().any(|one| said(one, "condition"))
    && (!waits || event_come(memory))
}

/// A memory of the brain as the fragment row a gate is offered.
pub fn fragment_row(old_kind: &str, memory: &Memory) -> Fragment {
  let labels = &memory.labels;
  Fragment {
    kind: label(labels, "kind").unwrap_or_else(|| old_kind.to_owned()),
    owner: person_of(memory),
    slug: slug_of(memory),
    title: label(labels, "title").unwrap_or_default(),
    path: path_of(memory),
    written_on: label(labels, "written_on"),
    confirmed_on: label(labels, "confirmed_on"),
  }
}

/// The agent's lore as the fragment rows a gate is offered, in its table of contents' order: each row in its
/// layer's position, then in its own, its slug its key after `lore/`, its index line its `title` label.
pub fn lore_rows(memories: &[Memory], layers: &[Layer]) -> Vec<Fragment> {
  let layer_of =
    |memory: &Memory| memory.layer_id.and_then(|id| layers.iter().find(|layer| layer.id == id));
  let mut placed: Vec<(i64, &Memory)> = memories
    .iter()
    .map(|memory| (layer_of(memory).map_or(i64::MAX, |layer| layer.position), memory))
    .collect();

  placed.sort_by_key(|(layer, memory)| (*layer, memory.layer_id, memory.position, memory.id));

  placed
    .into_iter()
    .map(|(_, memory)| Fragment {
      slug: lore_slug(memory),
      ..fragment_row("lore", memory)
    })
    .collect()
}

/// A person the brain knows facts of as the candidate the person-book search is offered in a room: its slug
/// `person-<number>`, its index line the name the brain knows them by, else their number, its owner the person,
/// and its path their sheet's in the room.
pub fn person_row(chat: i64, person: i64, name: Option<&str>) -> Fragment {
  Fragment {
    kind: PERSON_BOOK.to_owned(),
    owner: Some(person),
    slug: format!("{PERSON_SLUG}{person}"),
    title: name
      .filter(|name| !name.trim().is_empty())
      .map_or_else(|| person.to_string(), str::to_owned),
    path: sheet_path(chat, person),
    written_on: None,
    confirmed_on: None,
  }
}

/// The path a person's sheet in a room is handed under.
pub fn sheet_path(chat: i64, person: i64) -> String {
  format!("rooms/{chat}/people/{person}/sheet.md")
}
