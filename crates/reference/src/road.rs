//! The road a turn's reference is composed on (`docs/reference-selection.md`, 「What a turn is given」): the head of
//! the sheet of everyone who spoke, as the brain renders it from their names and facts, the room's due memories,
//! the rows the turn's events wake and the holders' sheet of what a holder left in the agent's brain. The memories
//! and the woken rows are held to the turn's total; the sheets, the org sheet and the holders' sheet stand on the
//! turn whatever it says, each held to a ceiling of its own. No model is asked.

use std::collections::HashSet;
use std::time::Instant;

use gate_markup::js;
use gate_policy::reference::REFERENCE;
use gate_ports::audience::Audience;
use gate_ports::brain::{BrainKey, MemoryRow};

use crate::{Entry, Reference, SituationTurn, Source, holders, memories, organisation, shared, situation};

/// The brain's kinds the index lists: the shipped reference documents and the lore of the agent's brain, the
/// knowledge and the person book.
pub const SYSTEM_DOCUMENT: &str = "system-document";
pub const LORE: &str = "lore";
pub const KNOWLEDGE: &str = "library-knowledge";
pub const PERSON_BOOK: &str = "person-book";

/// What a turn is handed to compose its reference by: the room, the message it is about, who spoke, the agent whose
/// turn it is, the audience its org brains are read for, and the situation road where the turn has one.
pub struct Turn {
  pub chat_id: i64,
  pub message_id: Option<i64>,
  /// The room's recent messages, the words the turn's instructions are recalled by.
  pub lines: Vec<String>,
  pub speaker_ids: Vec<i64>,
  /// The supervisor whose brain alone the turn is read from (`docs/reference-selection.md`, 「Whose reference it
  /// is」).
  pub agent: String,
  /// Whom the org brains are read for (`docs/reference-selection.md`, 「What an organisation hands its members」).
  pub audience: Audience,
  pub situation: Option<SituationTurn>,
}

/// A person's sheet held to the reference's ceiling for one: its lines from the top, every name line and then the
/// most important facts, as many as fit; empty where not even the first does.
pub fn held_sheet(text: &str) -> String {
  let ceiling = REFERENCE.sheet_chars;
  let mut kept: Vec<&str> = vec![];
  let mut used = 0;

  for line in js::trim(text).split('\n') {
    let cost = js::units(line) + usize::from(!kept.is_empty());

    if used + cost > ceiling {
      break;
    }

    used += cost;
    kept.push(line);
  }

  kept.join("\n")
}

/// The head of the standing sheet of everyone who spoke this turn: each one's sheet in the room as the agent's own
/// brain, `key`, renders it, every name line and then as many fact lines as the policy names, held to its ceiling.
/// An agent keeping no brain is given none.
pub async fn standing_entries(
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

  match reference.brain.sheets(key, chat_id, &senders, Some(REFERENCE.sheet_lines)).await {
    Ok(sheets) => sheets
      .into_iter()
      .map(|sheet| Entry {
        path: sheet.path,
        text: held_sheet(&sheet.text),
        source: Source::Person,
      })
      .filter(|entry| !entry.text.is_empty())
      .collect(),
    Err(why) => {
      eprintln!("reference: chat {chat_id} sheets could not be read: {why}");
      vec![]
    }
  }
}

// What a turn carries together: within its total the turn keeps everything; over it, the largest piece goes
// first, the path breaking a tie.
fn within_turn_budget(chat_id: i64, taken: Vec<Entry>) -> Vec<Entry> {
  let budget = REFERENCE.turn_budget_chars;
  let mut total: usize = taken.iter().map(|entry| js::units(&entry.text)).sum();

  if total <= budget {
    return taken;
  }

  let mut order: Vec<usize> = (0..taken.len()).collect();

  order.sort_by(|left, right| {
    let (left, right) = (&taken[*left], &taken[*right]);

    js::units(&right.text).cmp(&js::units(&left.text)).then(left.path.cmp(&right.path))
  });

  let mut dropped = HashSet::new();

  for at in order {
    if total <= budget {
      break;
    }

    let entry = &taken[at];

    dropped.insert(at);
    total -= js::units(&entry.text);
    eprintln!(
      "reference: chat {chat_id} passes over {} at {} characters — the turn is over the {budget} it may carry",
      entry.path,
      js::units(&entry.text)
    );
  }

  taken
    .into_iter()
    .enumerate()
    .filter(|(at, _)| !dropped.contains(at))
    .map(|(_, entry)| entry)
    .collect()
}

/// What a turn is handed (`docs/api.md`, 「Reference」): the head of each speaker's sheet, what the agents it
/// shares memory with know of them, the org sheet of the
/// subject the agent stands under, the instructions recalled for the turn's words or the holders' sheet of what a
/// holder left in the agent's brain, the room's due
/// memories and the rows the turn's events wake, the memories and the woken rows held to the turn's total and the
/// sheets each to a ceiling of its own, all from the turn's agent's own brain, its subject's org brains and what
/// its partners' brains share.
/// Nothing is handed where whose brain it is cannot be told, or where the agency files the supervisor under nobody.
pub async fn handed(reference: &Reference, turn: &Turn) -> Vec<Entry> {
  let started = Instant::now();
  let reading = match reference.reading(&turn.agent).await {
    Ok(reading) => reading,
    Err(why) => {
      eprintln!(
        "reference: chat {} hands nothing, whose brain it is could not be told: {why}",
        turn.chat_id
      );
      return vec![];
    }
  };
  let key = &reading.key;
  let filing_ms = started.elapsed().as_millis();
  let woken = async {
    match &turn.situation {
      Some(situation) => situation::event_entries(reference, situation, key).await,
      None => vec![],
    }
  };
  let (
    (woken, woken_ms),
    (standing, standing_ms),
    (sheets, sheets_ms),
    (org_sheet, org_ms),
    ((instructions, holders_sheet), holders_ms),
    (partner_sheets, partners_ms),
  ) = tokio::join!(
    timed(woken),
    timed(memories::standing(reference, turn.chat_id, key)),
    timed(standing_entries(reference, turn.chat_id, &turn.speaker_ids, key)),
    timed(organisation::sheet_entry(reference, turn.chat_id, &reading, turn.audience)),
    timed(holders::entries(reference, turn, key)),
    timed(shared::sheet_entries(reference, turn.chat_id, &turn.speaker_ids, key))
  );

  // Each selection says how long its reads took, so a turn the gate held names the read that held it.
  println!(
    "reference: chat {}: the supervisor's filing {filing_ms} ms, then its events {woken_ms} ms, memories {standing_ms} ms, people {sheets_ms} ms, organisation {org_ms} ms, holders {holders_ms} ms, partners {partners_ms} ms, in all {} ms",
    turn.chat_id,
    started.elapsed().as_millis()
  );
  let (due, _) = memories::due_first(&standing);
  let carried: Vec<&MemoryRow> = due.iter().collect();
  let memory = memories::memories_entry(turn.chat_id, standing.len(), &carried);
  // A rule an event already woke is not handed a second time among the instructions.
  let woken_ids: HashSet<i64> = woken.iter().map(|(id, _)| *id).collect();
  let instructions: Vec<(i64, Entry)> =
    instructions.into_iter().filter(|(id, _)| !woken_ids.contains(id)).collect();
  let woken = woken.into_iter().map(|(_, entry)| entry);
  let kept = within_turn_budget(turn.chat_id, memory.clone().into_iter().chain(woken).collect());
  let mut entries: Vec<Entry> =
    kept.iter().filter(|entry| memory.as_ref() == Some(*entry)).cloned().collect();

  // The rows the turn carries are recorded as handed out, behind the turn, which waits on nothing of it.
  let mut ids: Vec<i64> = Vec::new();

  if !entries.is_empty() {
    ids.extend(carried.iter().map(|row| row.id));
  }

  ids.extend(instructions.iter().map(|(id, _)| *id));

  if !ids.is_empty() {
    let brain = reference.brain.clone();
    let key = key.clone();
    let chat_id = turn.chat_id;

    tokio::spawn(async move {
      if let Err(why) = brain.handed_out(&key, &ids).await {
        eprintln!("reference: chat {chat_id}: the rows it carried were not recorded as handed out: {why}");
      }
    });
  }
  let mut seen: HashSet<String> = entries.iter().map(|entry| entry.path.clone()).collect();

  for entry in sheets
    .into_iter()
    .chain(partner_sheets)
    .chain(org_sheet)
    .chain(holders_sheet)
    .chain(instructions.into_iter().map(|(_, entry)| entry))
    .chain(kept.into_iter().filter(|entry| memory.as_ref() != Some(entry)))
  {
    if seen.insert(entry.path.clone()) {
      entries.push(entry);
    }
  }

  entries
}

// A read with how long it took, in milliseconds.
async fn timed<T>(read: impl std::future::Future<Output = T>) -> (T, u128) {
  let started = Instant::now();
  let answer = read.await;

  (answer, started.elapsed().as_millis())
}
