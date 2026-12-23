//! The brain over HTTP (`docs/boundary-api.md`, 「bmo-brain」): the brain port carried out against the brain's
//! API.

use std::collections::BTreeMap;

use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::PortError;
use crate::audience::Audience;
use crate::brain::{
  Brain, BrainKey, Condition, Document, Event, Fragment, HeldRow, Instruction, InstructionAsk, MemoryRow,
  OrgMemory, OrgTopic, Reply, SharedRow, Sheet,
};
use crate::brain_rows::{
  BrainMember, FACT_TYPE, LORE_TYPE, Layer, Memory, NAME_TYPE, Page, STANDING_TYPES, Subject, Tally,
  TopicItem, brain_type, conditions, fragment_row, held_row, in_room, instruction, label, lore_rows,
  lore_slug, memory_row, org_memory, path_of, person_row, room_of, shared_row, sheet_path, sheet_text,
  slug_of, standing, woken_by,
};
use crate::http::{Answer, Caller, Peer};

/// The rows one page of the brain's memories may hold, which is the ceiling its route takes.
const PAGE_ROWS: usize = 500;

// A subject as a brain finds it: the brain, the subject's type and its key.
type SubjectKey = (i64, String, String);

// The key of the node of what stands before every turn.
const ALWAYS_KEY: &str = "node:always";

// The type of the subject a room is.
const ROOM_TYPE: &str = "room";

/// The brain over HTTP: the agent's brain found by its account and its key and remembered once found, its
/// memories read by type and mapped to the reference road's rows (the brain's `docs/boundary-api.md`, 「Brains」).
#[derive(Clone, Debug)]
pub struct HttpBrain {
  caller: Caller,
  brains: std::sync::Arc<std::sync::Mutex<BTreeMap<BrainKey, i64>>>,
  org_brains: std::sync::Arc<std::sync::Mutex<BTreeMap<(i64, i64), i64>>>,
  base: std::sync::Arc<std::sync::Mutex<Option<i64>>>,
  subjects: std::sync::Arc<std::sync::Mutex<BTreeMap<SubjectKey, i64>>>,
  standing: std::sync::Arc<Standing>,
}

/// How long a brain's event stream that dropped, or could not be opened, waits before it is opened again.
const WATCH_REOPEN: std::time::Duration = std::time::Duration::from_secs(5);

/// The standing rows of each brain the gate reads, kept between turns while a watch on the brain's events follows
/// it: every event of the brain moves its generation on, so the rows a scan read stand only while nothing of the
/// brain has moved since, and a brain no watch follows now is read again on every turn (the brain's
/// `docs/boundary-api.md`, 「Events」).
#[derive(Debug, Default)]
struct Standing {
  brains: std::sync::Mutex<BTreeMap<i64, Kept>>,
}

/// One brain's standing rows as kept, and what its watch has heard.
#[derive(Debug, Default)]
struct Kept {
  /// Moved on by every event of the brain heard, and as the watch takes its stream up or loses it.
  generation: u64,
  /// Whether the watch follows the brain's events now.
  following: bool,
  /// Whether a watch was started for the brain.
  watched: bool,
  /// The standing rows a scan read, and the generation it read them at.
  rows: Option<(u64, Vec<Memory>)>,
}

impl Standing {
  // A brain's generation moved on, its watch following its events or not.
  fn moved(&self, brain: i64, following: bool) {
    let mut held = self.brains.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = held.entry(brain).or_default();

    kept.generation += 1;
    kept.following = following;
  }
}

/// The account key and the agent key the base is filed under.
const BASE_KEY: &str = "platform";

impl HttpBrain {
  /// A read of org brains as it came back, every org brain remembered let go where the brain answers that one it
  /// was asked of does not stand, so a unit whose org brain was removed and made again is found afresh.
  fn forgetting_gone<T>(&self, read: Answer<T>) -> Answer<T> {
    if matches!(read, Err(PortError::Refused { status: 404, .. })) {
      if let Ok(mut held) = self.org_brains.lock() {
        held.clear();
      }
      if let Ok(mut held) = self.base.lock() {
        *held = None;
      }
    }

    read
  }

  pub fn new(peer: Peer) -> Self {
    Self {
      caller: Caller::new("bmo-brain", peer),
      brains: std::sync::Arc::new(std::sync::Mutex::new(BTreeMap::new())),
      org_brains: std::sync::Arc::new(std::sync::Mutex::new(BTreeMap::new())),
      base: std::sync::Arc::new(std::sync::Mutex::new(None)),
      subjects: std::sync::Arc::new(std::sync::Mutex::new(BTreeMap::new())),
      standing: std::sync::Arc::new(Standing::default()),
    }
  }

  // Every standing row of a brain: those a scan read while nothing of the brain has moved since and its watch
  // follows it, else read again, as a scan rather than a use. The brain's watch is started with its first read.
  async fn standing_rows(&self, brain: i64) -> Answer<Vec<Memory>> {
    let generation = {
      let mut held = self.standing.brains.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
      let kept = held.entry(brain).or_default();

      if !kept.watched {
        kept.watched = true;
        self.watch(brain);
      }

      if let Some((at, rows)) = &kept.rows
        && kept.following
        && *at == kept.generation
      {
        return Ok(rows.clone());
      }

      kept.generation
    };
    // The brain records a use of each row an explicit read by type answers, and this read answers every standing
    // row of the brain to keep a room's few, so only the rows a turn carries are recorded, as handed out
    // (`Brain::handed_out`).
    let kinds = STANDING_TYPES.join(",");
    let rows = self.memories(brain, &[("type", kinds.as_str()), ("record", "false")]).await?;
    let mut held = self.standing.brains.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = held.entry(brain).or_default();

    // Rows read while an event came, or while no watch followed the brain, may already stand behind it.
    if kept.following && kept.generation == generation {
      kept.rows = Some((generation, rows.clone()));
    }

    Ok(rows)
  }

  // Follows a brain's events for as long as the gate runs, every event moving the brain's generation on; a stream
  // that drops, or cannot be opened, leaves the brain unfollowed, so its rows are read on every turn until the
  // stream is opened again `WATCH_REOPEN` later.
  fn watch(&self, brain: i64) {
    let caller = self.caller.clone();
    let standing = std::sync::Arc::clone(&self.standing);

    tokio::spawn(async move {
      let scope = format!("brain:{brain}");

      loop {
        match caller.events("brain events", &["events"], &[("scope", scope.as_str())], None).await {
          Ok(events) => {
            let mut events = std::pin::pin!(events);

            standing.moved(brain, true);

            while let Some(event) = events.next().await {
              if event.is_err() {
                break;
              }

              standing.moved(brain, true);
            }
          }
          Err(why) => eprintln!("gate: the events of brain {brain} could not be followed: {why}"),
        }

        standing.moved(brain, false);
        tokio::time::sleep(WATCH_REOPEN).await;
      }
    });
  }
}

// Who the brain is told handed its rows out.
const HANDED_BY: &str = "gate";

// A hand-out as the brain's hits route takes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hits<'a> {
  memory_ids: &'a [i64],
  actor_name: &'static str,
}

// A turn as the brain's recall route takes it, asked for its instructions alone and recording nothing.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecallBody<'a> {
  room: Named<'a>,
  speakers: Vec<Named<'a>>,
  words: &'a str,
  budget_tokens: usize,
  record: bool,
  only: &'static str,
}

// A subject as a recall names it.
#[derive(Serialize)]
struct Named<'a> {
  #[serde(rename = "type")]
  kind: &'a str,
  key: String,
}

// The rows a recall chose.
#[derive(Deserialize)]
struct Recalled {
  chosen: Vec<Chosen>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chosen {
  memory_id: i64,
}

impl HttpBrain {
  async fn get<T: DeserializeOwned>(
    &self,
    call: &'static str,
    path: &str,
    query: &[(&str, &str)],
  ) -> Answer<T> {
    let segments: Vec<&str> = path.split('/').collect();

    self.caller.get(call, &segments, query).await
  }

  // The agent's brain, remembered once found: the brain of its account and its key, or, where the key names no
  // account, the one brain of its key; none where the brain lists none, or more than one for a key naming no
  // account.
  async fn brain(&self, key: &BrainKey) -> Answer<Option<i64>> {
    if let Some(id) = self.brains.lock().ok().and_then(|held| held.get(key).copied()) {
      return Ok(Some(id));
    }

    let mut query: Vec<(&str, &str)> =
      vec![("kind", "agent"), ("agentKey", key.agent.as_str()), ("limit", "2")];

    if let Some(account) = key.account.as_deref() {
      query.push(("accountKey", account));
    }

    let page: Page<BrainMember> = self.get("the agent's brain", "brains", &query).await?;
    let found: Vec<i64> = page
      .items
      .iter()
      .filter(|brain| brain.agent_key == key.agent)
      .filter(|brain| key.account.as_ref().is_none_or(|account| &brain.account_key == account))
      .map(|brain| brain.id)
      .collect();
    let alone = found.len() == 1 && (key.account.is_some() || !page.more);
    let Some(id) = found.first().copied().filter(|_| alone) else {
      return Ok(None);
    };

    if let Ok(mut held) = self.brains.lock() {
      held.insert(key.clone(), id);
    }

    Ok(Some(id))
  }

  // The active memories of one type in a brain, read whole.
  async fn active(&self, brain: i64, kind: &str) -> Answer<Vec<Memory>> {
    self.memories(brain, &[("type", kind)]).await
  }

  // The active memories of a brain the filters name, read in pages of the size the route takes, each after the
  // last id read, so a read holding more than one page is read whole.
  async fn memories(&self, brain: i64, filters: &[(&str, &str)]) -> Answer<Vec<Memory>> {
    self.paged(&format!("brains/{brain}/memories"), filters).await
  }

  async fn paged(&self, path: &str, filters: &[(&str, &str)]) -> Answer<Vec<Memory>> {
    let mut all: Vec<Memory> = Vec::new();
    let limit = PAGE_ROWS.to_string();
    let mut after: Option<i64> = None;

    loop {
      let after_text = after.map(|id| id.to_string());
      let mut query: Vec<(&str, &str)> = filters.to_vec();

      query.extend([("status", "active"), ("limit", limit.as_str())]);

      if let Some(after) = after_text.as_deref() {
        query.push(("after", after));
      }

      let page: Page<Memory> = self.get("memories read", path, &query).await?;
      let last = page.items.last().map(|row| row.id);
      let more = page.more;

      all.extend(page.items);

      match (more, last) {
        (true, Some(id)) => after = Some(id),
        _ => break,
      }
    }

    Ok(all)
  }

  // A brain's layers, read in pages of the size the route takes, each after the largest id read, and set in the
  // order the brain lists them by.
  async fn layers(&self, brain: i64) -> Answer<Vec<Layer>> {
    let mut all: Vec<Layer> = Vec::new();
    let path = format!("brains/{brain}/layers");
    let limit = PAGE_ROWS.to_string();
    let mut after: Option<i64> = None;

    loop {
      let after_text = after.map(|id| id.to_string());
      let mut query: Vec<(&str, &str)> = vec![("limit", &limit)];

      if let Some(after) = after_text.as_deref() {
        query.push(("after", after));
      }

      let page: Page<Layer> = self.get("layers read", &path, &query).await?;
      let last = page.items.iter().map(|layer| layer.id).max();
      let more = page.more;

      all.extend(page.items);

      match (more, last) {
        (true, Some(id)) => after = Some(id),
        _ => break,
      }
    }

    all.sort_by_key(|layer| (layer.position, layer.id));

    Ok(all)
  }

  // The memories the standing rows and the conditions are read from: every active row of the standing
  // types read in the room.
  async fn held(&self, key: &BrainKey, chat: i64) -> Answer<Vec<Memory>> {
    let Some(brain) = self.brain(key).await? else {
      return Ok(Vec::new());
    };
    let mut all: Vec<Memory> = self
      .standing_rows(brain)
      .await?
      .into_iter()
      .filter(|memory| in_room(memory, chat))
      .collect();

    all.sort_by_key(|memory| memory.id);
    all.dedup_by_key(|memory| memory.id);

    Ok(all)
  }

  // A subject of a brain by its type and key, remembered once found; none where the brain holds none.
  async fn subject(&self, brain: i64, kind: &str, key: &str) -> Answer<Option<i64>> {
    let held = (brain, kind.to_owned(), key.to_owned());

    if let Some(id) = self.subjects.lock().ok().and_then(|subjects| subjects.get(&held).copied()) {
      return Ok(Some(id));
    }

    let page: Page<Subject> = self
      .get(
        "a subject found",
        &format!("brains/{brain}/subjects"),
        &[("type", kind), ("key", key), ("limit", "1")],
      )
      .await?;
    let found = page.items.into_iter().find(|subject| subject.kind == kind && subject.key == key);

    if let (Some(subject), Ok(mut subjects)) = (&found, self.subjects.lock()) {
      subjects.insert(held, subject.id);
    }

    Ok(found.map(|subject| subject.id))
  }

  // The people the brain's live facts are about, each as the person-book search's candidate in the room.
  async fn people_rows(&self, key: &BrainKey, chat: i64) -> Answer<Vec<Fragment>> {
    let Some(brain) = self.brain(key).await? else {
      return Ok(Vec::new());
    };
    let tallies: Vec<Tally> = self
      .get(
        "people offered",
        &format!("brains/{brain}/tallies"),
        &[("type", FACT_TYPE), ("status", "active"), ("by", "subject")],
      )
      .await?;
    let ids: Vec<String> = tallies.into_iter().filter_map(|tally| tally.group).collect();
    let limit = PAGE_ROWS.to_string();
    let mut people: Vec<(i64, Option<String>)> = Vec::new();

    for ids in ids.chunks(PAGE_ROWS) {
      let ids = ids.join(",");
      let page: Page<Subject> = self
        .get("people named", &format!("brains/{brain}/subjects"), &[("ids", &ids), ("limit", &limit)])
        .await?;

      people.extend(
        page
          .items
          .into_iter()
          .filter(|subject| subject.kind == "person")
          .filter_map(|subject| subject.key.parse().ok().map(|person| (person, subject.name))),
      );
    }

    people.sort_by_key(|(person, _)| *person);
    people.dedup_by_key(|(person, _)| *person);

    Ok(people.iter().map(|(person, name)| person_row(chat, *person, name.as_deref())).collect())
  }

  // The active rows of a reference kind read in the room, as the gate's fragment rows.
  async fn rows_of(&self, key: &BrainKey, chat: i64, kind: &str) -> Answer<Vec<Fragment>> {
    let Some((brain_type, old_kind)) = brain_type(kind) else {
      return Ok(Vec::new());
    };

    if brain_type == FACT_TYPE {
      return self.people_rows(key, chat).await;
    }

    let Some(brain) = self.brain(key).await? else {
      return Ok(Vec::new());
    };
    let rows = self.active(brain, brain_type).await?;

    if brain_type == LORE_TYPE {
      let layers = self.layers(brain).await?;
      let read: Vec<Memory> = rows.into_iter().filter(|memory| in_room(memory, chat)).collect();

      return Ok(lore_rows(&read, &layers));
    }

    Ok(
      rows
        .iter()
        .filter(|memory| in_room(memory, chat))
        .map(|memory| fragment_row(old_kind, memory))
        .collect(),
    )
  }
}

impl Brain for HttpBrain {
  fn kept<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<bool>> {
    Box::pin(async move { Ok(self.brain(key).await?.is_some()) })
  }

  fn handed_out<'a>(&'a self, key: &'a BrainKey, ids: &'a [i64]) -> BoxFuture<'a, Answer<()>> {
    Box::pin(async move {
      if ids.is_empty() {
        return Ok(());
      }

      let Some(brain) = self.brain(key).await? else {
        return Ok(());
      };
      let brain = brain.to_string();
      let _: Value = self
        .caller
        .post(
          "the handed rows recorded",
          &["brains", brain.as_str(), "hits"],
          &Hits {
            memory_ids: ids,
            actor_name: HANDED_BY,
          },
        )
        .await?;

      Ok(())
    })
  }

  fn own<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Option<i64>>> {
    Box::pin(async move { self.brain(key).await })
  }

  fn base(&self) -> BoxFuture<'_, Answer<Option<i64>>> {
    Box::pin(async move {
      if let Some(id) = self.base.lock().ok().and_then(|held| *held) {
        return Ok(Some(id));
      }

      let page: Page<BrainMember> = self
        .get(
          "the base",
          "brains",
          &[("kind", "org"), ("accountKey", BASE_KEY), ("agentKey", BASE_KEY), ("limit", "1")],
        )
        .await?;
      let Some(id) = page
        .items
        .iter()
        .find(|brain| brain.account_key == BASE_KEY && brain.agent_key == BASE_KEY)
        .map(|brain| brain.id)
      else {
        return Ok(None);
      };

      if let Ok(mut held) = self.base.lock() {
        *held = Some(id);
      }

      Ok(Some(id))
    })
  }

  fn standing<'a>(&'a self, key: &'a BrainKey, chat: i64) -> BoxFuture<'a, Answer<Vec<MemoryRow>>> {
    Box::pin(async move {
      let rows = self.held(key, chat).await?;

      Ok(rows.iter().filter(|memory| standing(memory)).map(memory_row).collect())
    })
  }

  fn conditions<'a>(&'a self, key: &'a BrainKey, chat: i64) -> BoxFuture<'a, Answer<Vec<Condition>>> {
    Box::pin(async move {
      let rows = self.held(key, chat).await?;

      Ok(conditions(&rows))
    })
  }

  fn woken<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    events: &'a [Event],
  ) -> BoxFuture<'a, Answer<Vec<MemoryRow>>> {
    Box::pin(async move {
      let rows = self.held(key, chat).await?;

      Ok(rows.iter().filter(|memory| woken_by(memory, events)).map(memory_row).collect())
    })
  }

  fn held_rows<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Vec<HeldRow>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(Vec::new());
      };

      // The live rows of the brain, of the kind a holder left: a row the holder withdrew or rewrote is out of
      // the sheet with the rest of its status, which this read names for every brain it reads.
      let rows = self.memories(brain, &[("held", "true")]).await?;

      Ok(rows.iter().filter_map(held_row).collect())
    })
  }

  fn always_node<'a>(&'a self, key: &'a BrainKey) -> BoxFuture<'a, Answer<Option<i64>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(None);
      };
      let rows = self
        .memories(brain, &[("node", "true"), ("key", ALWAYS_KEY), ("record", "false")])
        .await?;

      Ok(rows.iter().find(|row| row.key.as_deref() == Some(ALWAYS_KEY)).map(|row| row.id))
    })
  }

  fn instructions<'a>(
    &'a self,
    key: &'a BrainKey,
    ask: &'a InstructionAsk,
  ) -> BoxFuture<'a, Answer<Vec<Instruction>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(Vec::new());
      };
      let id = brain.to_string();
      let recalled: Recalled = self
        .caller
        .post(
          "a turn's instructions",
          &["brains", id.as_str(), "recall"],
          &RecallBody {
            room: Named {
              kind: ROOM_TYPE,
              key: ask.chat.to_string(),
            },
            speakers: ask
              .speakers
              .iter()
              .map(|speaker| Named {
                kind: "person",
                key: speaker.to_string(),
              })
              .collect(),
            words: &ask.words,
            budget_tokens: ask.budget_tokens,
            record: false,
            only: "instructions",
          },
        )
        .await?;

      if recalled.chosen.is_empty() {
        return Ok(Vec::new());
      }

      // A chosen row is named by its number alone; its words are read by it.
      let ids = recalled
        .chosen
        .iter()
        .map(|row| row.memory_id.to_string())
        .collect::<Vec<_>>()
        .join(",");
      let mut rows: BTreeMap<i64, Memory> = self
        .memories(brain, &[("ids", &ids), ("record", "false")])
        .await?
        .into_iter()
        .map(|memory| (memory.id, memory))
        .collect();

      Ok(
        recalled
          .chosen
          .iter()
          .filter_map(|row| rows.remove(&row.memory_id))
          .map(|memory| instruction(&memory))
          .collect(),
      )
    })
  }

  fn offered<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    kinds: &'a [String],
  ) -> BoxFuture<'a, Answer<Vec<Fragment>>> {
    Box::pin(async move {
      let mut all: Vec<Fragment> = Vec::new();
      let mut read: Vec<&str> = Vec::new();

      for kind in kinds {
        let Some((brain_type, _)) = brain_type(kind) else { continue };

        if read.contains(&brain_type) {
          continue;
        }

        read.push(brain_type);
        all.extend(self.rows_of(key, chat, kind).await?);
      }

      Ok(all)
    })
  }

  fn knowledge<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    slugs: &'a [String],
  ) -> BoxFuture<'a, Answer<Reply<Vec<Document>>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(Reply::Answered(Vec::new()));
      };
      let rows = self.active(brain, "knowledge").await?;
      let documents = rows
        .iter()
        .filter(|memory| in_room(memory, chat) && slugs.iter().any(|one| one == &slug_of(memory)))
        .map(|memory| Document {
          slug: slug_of(memory),
          path: label(&memory.labels, "path").unwrap_or_else(|| format!("memories/{}", memory.id)),
          text: memory.text.clone(),
          version: memory.id.to_string(),
        })
        .collect();

      Ok(Reply::Answered(documents))
    })
  }

  fn lore<'a>(&'a self, key: &'a BrainKey, slugs: &'a [String]) -> BoxFuture<'a, Answer<Vec<Document>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(Vec::new());
      };
      let rows = self.active(brain, LORE_TYPE).await?;

      Ok(
        rows
          .iter()
          .filter(|memory| slugs.iter().any(|one| one == &lore_slug(memory)))
          .map(|memory| Document {
            slug: lore_slug(memory),
            path: path_of(memory),
            text: memory.text.clone(),
            version: memory.id.to_string(),
          })
          .collect(),
      )
    })
  }

  fn sheets<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    people: &'a [i64],
    lines: Option<usize>,
  ) -> BoxFuture<'a, Answer<Vec<Sheet>>> {
    Box::pin(async move {
      if people.is_empty() {
        return Ok(Vec::new());
      }

      let Some(brain) = self.brain(key).await? else {
        return Ok(Vec::new());
      };
      let room = self.subject(brain, ROOM_TYPE, &chat.to_string()).await?.map(|room| room.to_string());
      let limit = lines.map(|lines| lines.to_string());
      let query: Vec<(&str, &str)> = [("roomId", room.as_deref()), ("limit", limit.as_deref())]
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key, value)))
        .collect();
      let mut sheets: Vec<Sheet> = Vec::new();

      for &person in people {
        let Some(subject) = self.subject(brain, "person", &person.to_string()).await? else {
          continue;
        };
        let path = format!("brains/{brain}/subjects/{subject}/sheet");
        let segments: Vec<&str> = path.split('/').collect();
        let text = self.caller.get_text("a person's sheet", &segments, &query).await?;

        if text.trim().is_empty() {
          continue;
        }

        sheets.push(Sheet {
          person,
          path: sheet_path(chat, person),
          text,
        });
      }

      Ok(sheets)
    })
  }

  fn shared_sheet<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: i64,
    person: i64,
    lines: usize,
  ) -> BoxFuture<'a, Answer<String>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(String::new());
      };
      let Some(subject) = self.subject(brain, "person", &person.to_string()).await? else {
        return Ok(String::new());
      };
      let path = format!("brains/{brain}/shared/memories");
      let (subject, room, limit) = (subject.to_string(), chat.to_string(), lines.to_string());
      let about = [("subjectId", subject.as_str()), ("room", room.as_str())];
      let mut names = self.paged(&path, &[("type", NAME_TYPE), about[0], about[1]]).await?;
      let mut query = vec![("type", FACT_TYPE), ("order", "-importance"), ("limit", limit.as_str())];

      query.extend(about);

      let facts: Page<Memory> = self.get("shared facts read", &path, &query).await?;

      // A name about this room stands ahead of those about no room, as on the brain's own sheet.
      names.sort_by_key(|name| room_of(name).is_none());

      Ok(sheet_text(&names, &facts.items))
    })
  }

  fn shared_rows<'a>(
    &'a self,
    key: &'a BrainKey,
    chat: Option<i64>,
    kinds: &'a [&'a str],
  ) -> BoxFuture<'a, Answer<Vec<SharedRow>>> {
    Box::pin(async move {
      let Some(brain) = self.brain(key).await? else {
        return Ok(Vec::new());
      };
      let (kinds, room) = (kinds.join(","), chat.map(|chat| chat.to_string()));
      let mut filters = vec![("type", kinds.as_str())];

      filters.extend(room.as_deref().map(|room| ("room", room)));

      let rows = self.paged(&format!("brains/{brain}/shared/memories"), &filters).await?;

      Ok(rows.iter().map(shared_row).collect())
    })
  }

  fn org_brain(&self, company: i64, unit: i64) -> BoxFuture<'_, Answer<Option<i64>>> {
    Box::pin(async move {
      if let Some(id) = self.org_brains.lock().ok().and_then(|held| held.get(&(company, unit)).copied()) {
        return Ok(Some(id));
      }

      let (account, agent) = (company.to_string(), unit.to_string());
      let page: Page<BrainMember> = self
        .get(
          "a unit's org brain",
          "brains",
          &[("kind", "org"), ("accountKey", &account), ("agentKey", &agent), ("limit", "1")],
        )
        .await?;
      let Some(id) = page
        .items
        .iter()
        .find(|brain| brain.account_key == account && brain.agent_key == agent)
        .map(|brain| brain.id)
      else {
        return Ok(None);
      };

      if let Ok(mut held) = self.org_brains.lock() {
        held.insert((company, unit), id);
      }

      Ok(Some(id))
    })
  }

  fn org_topics<'a>(
    &'a self,
    brains: &'a [i64],
    audience: Audience,
  ) -> BoxFuture<'a, Answer<Vec<OrgTopic>>> {
    Box::pin(async move {
      if brains.is_empty() {
        return Ok(Vec::new());
      }

      let named = brains.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
      let items: Vec<TopicItem> = self.forgetting_gone(
        self
          .get(
            "what stands for a person",
            "org-topics",
            &[("brainIds", &named), ("audience", audience.as_str())],
          )
          .await,
      )?;

      Ok(
        items
          .into_iter()
          .map(|item| OrgTopic {
            topic: item.topic,
            brain: item.brain_id,
            locked: item.locked,
            memories: item.memories.iter().map(org_memory).collect(),
          })
          .collect(),
      )
    })
  }

  fn org_memories(&self, brain: i64) -> BoxFuture<'_, Answer<Vec<OrgMemory>>> {
    Box::pin(async move {
      let rows = self.forgetting_gone(self.memories(brain, &[("excludeTypes", "rumor,episode")]).await)?;

      Ok(rows.iter().map(org_memory).collect())
    })
  }

  fn forget_rooms(&self, rooms: &[i64]) {
    if let Ok(mut subjects) = self.subjects.lock() {
      subjects.retain(|(_, kind, key), _| {
        kind != ROOM_TYPE || !rooms.iter().any(|room| room.to_string() == *key)
      });
    }
  }
}
