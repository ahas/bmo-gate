//! What the agents a supervisor shares memory with hand it (`docs/reference-selection.md`, 「What a partner
//! shares」): on a turn the head of each speaker's sheet as each partner knows them, and in the index the `shared`
//! group. Whom it reads is the agency's answer, asked on every read; what may cross is the brain's shared
//! reading's. A read that fails or gives no answer in time hands nothing and leaves the rest of the reading
//! whole. No model is asked.

use std::collections::HashSet;
use std::future::Future;
use std::time::Duration;

use futures_util::future::join_all;
use gate_policy::fill_marks;
use gate_policy::reference::REFERENCE;
use gate_policy::shared::SHARED;
use gate_ports::PortError;
use gate_ports::brain::{BrainKey, SharedRow};

use crate::road::held_sheet;
use crate::{Entry, Reference, Source, memories};

/// The types the index's group lists; facts and tips stand in no index and are recalled instead.
pub const INDEXED: [&str; 4] = ["knowledge", "situation", "check", "state"];

/// How long one read of what is shared is waited for.
const WAIT: Duration = Duration::from_secs(2);

/// One memory a partner shares, as the index's `shared` group lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartnerMemory {
  pub from: String,
  pub memory: SharedRow,
}

impl PartnerMemory {
  /// The entry's slug.
  pub fn slug(&self) -> String {
    format!("shared-{}", self.memory.id)
  }

  /// The path a piece read of it is recorded under.
  pub fn path(&self) -> String {
    format!("shared/{}/{}", self.from, self.memory.id)
  }

  /// What the entry holds: whose memory it is and the first line of its words.
  pub fn holds(&self) -> String {
    fill_marks(
      &SHARED.index.holds,
      &[("from", &self.from), ("text", &memories::first_line(&self.memory.text, ""))],
    )
  }

  /// Its piece: its whole words under whose they are.
  pub fn piece(&self) -> String {
    fill_marks(&SHARED.index.piece, &[("from", &self.from), ("text", self.memory.text.trim())])
  }
}

// A read waited for no longer than `WAIT`; its failure is said and answers nothing.
async fn within<T: Default>(what: &str, read: impl Future<Output = Result<T, PortError>>) -> T {
  match tokio::time::timeout(WAIT, read).await {
    Ok(Ok(answer)) => answer,
    Ok(Err(why)) => {
      eprintln!("reference: {what} could not be read: {why}");
      T::default()
    }
    Err(_) => {
      eprintln!("reference: {what} gave no answer in {WAIT:?}");
      T::default()
    }
  }
}

// The brains the agent of `key` reads beside its own, each under its agent's name; none where the agent keeps no
// brain of its own.
async fn partners(reference: &Reference, key: &BrainKey) -> Vec<(String, BrainKey)> {
  let partners =
    within("whom memory is shared with", reference.stages.runs.agency.memory_shares(&key.agent)).await;

  if partners.is_empty() || !within("the agent's own brain", reference.brain.kept(key)).await {
    return vec![];
  }

  partners
    .into_iter()
    .map(|partner| {
      let key = BrainKey::owned(&partner.name, partner.owner_account);

      (partner.name, key)
    })
    .collect()
}

/// The head of what each partner knows of everyone who spoke this turn, held to the ceiling of a speaker's own.
pub async fn sheet_entries(
  reference: &Reference,
  chat_id: i64,
  speakers: &[i64],
  key: &BrainKey,
) -> Vec<Entry> {
  let mut seen = HashSet::new();
  let senders: Vec<i64> = speakers.iter().copied().filter(|id| seen.insert(*id)).collect();

  if senders.is_empty() {
    return vec![];
  }

  let partners = partners(reference, key).await;
  let reads = senders.iter().flat_map(|&person| {
    partners.iter().map(move |(from, partner)| async move {
      let lines = within(
        "a partner's sheet",
        reference.brain.shared_sheet(partner, chat_id, person, REFERENCE.sheet_lines),
      )
      .await;

      if lines.is_empty() {
        return None;
      }

      let head = fill_marks(&SHARED.sheet.head, &[("from", from)]);
      let text = held_sheet(&format!("{head}\n{lines}"));

      text.contains('\n').then(|| Entry {
        path: format!("rooms/{chat_id}/people/{person}/shared/{from}.md"),
        text,
        source: Source::Person,
        fragment: None,
      })
    })
  });

  join_all(reads).await.into_iter().flatten().collect()
}

/// The memories of the indexed types each partner shares in the room, or of no room where none is given, partner by
/// partner.
pub async fn rows(reference: &Reference, key: &BrainKey, room: Option<i64>) -> Vec<PartnerMemory> {
  let partners = partners(reference, key).await;
  let reads = partners.iter().map(|(from, partner)| async move {
    within("a partner's memories", reference.brain.shared_rows(partner, room, &INDEXED))
      .await
      .into_iter()
      .map(|memory| PartnerMemory {
        from: from.clone(),
        memory,
      })
      .collect::<Vec<_>>()
  });

  join_all(reads).await.into_iter().flatten().collect()
}
