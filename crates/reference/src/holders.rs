//! What a turn is told to keep to as it reads it (the brain's `docs/design.md`, 「What a holder leaves」 and
//! 「Recall」; `docs/reference-selection.md`, 「What a turn is given」): a room turn with words is handed the
//! instructions the brain's recall picks for them, one entry each. Any other turn, and one whose recall fails, is
//! handed the rows a holder left in the agent's brain in one sheet, a session's launch without those the recall of
//! its prompts brings. Both are held to the holders' ceiling. No model is asked here.

use std::time::Duration;

use gate_markup::js;
use gate_policy::fill_marks;
use gate_policy::holders::HOLDERS;
use gate_policy::reference::REFERENCE;
use gate_ports::brain::{BrainKey, HeldRow, Instruction, InstructionAsk};

use crate::road::Turn;
use crate::{Entry, Reference, Source};

/// How long a turn's recall is waited for before the sheet is handed in its place.
const WAIT: Duration = Duration::from_secs(2);

/// The path the holders' sheet is handed under.
pub const SHEET_PATH: &str = "holders/sheet.md";

// One row's line: whose it is, the row's number, and its words on one line.
fn line(whose: &str, id: i64, text: &str) -> String {
  let words = text.split_whitespace().collect::<Vec<_>>().join(" ");

  fill_marks(&HOLDERS.sheet.line, &[("holder", whose), ("id", &id.to_string()), ("text", &words)])
}

/// The lines that fit the holders' ceiling beside `used` characters, taken a round at a time, each group's next
/// line in each, so no group's later lines stand in the way of another's earlier ones; each stands whole or not at
/// all. Answered group by group, in the order each group stood.
fn within_ceiling<T>(groups: Vec<Vec<(T, String)>>, mut used: usize) -> Vec<(T, String)> {
  let rounds = groups.iter().map(Vec::len).max().unwrap_or(0);
  let mut groups: Vec<_> = groups.into_iter().map(Vec::into_iter).collect();
  let mut taken: Vec<Vec<(T, String)>> = groups.iter().map(|_| Vec::new()).collect();

  for _ in 0..rounds {
    for (group, lines) in groups.iter_mut().zip(&mut taken) {
      let Some((of, line)) = group.next() else {
        continue;
      };
      let cost = js::units(&line) + 1;

      if used + cost <= REFERENCE.holder_chars {
        used += cost;
        lines.push((of, line));
      }
    }
  }

  taken.into_iter().flatten().collect()
}

/// The holders' sheet: its head line, then one line a row, ordered by the holder's key, the key the holder gave the
/// row and the row's number, held to the holders' ceiling a holder's row at a time. None where no row stands or no
/// line fits.
fn sheet(rows: &[HeldRow]) -> Option<Entry> {
  let mut order: Vec<&HeldRow> = rows.iter().collect();

  order.sort_by(|left, right| {
    left
      .holder
      .cmp(&right.holder)
      .then_with(|| left.key.cmp(&right.key))
      .then(left.id.cmp(&right.id))
  });

  let head = &HOLDERS.sheet.head;
  let holders = order
    .chunk_by(|left, right| left.holder == right.holder)
    .map(|rows| rows.iter().map(|row| ((), line(&row.holder, row.id, &row.text))).collect())
    .collect();
  let kept = within_ceiling(holders, js::units(head));

  if kept.is_empty() {
    return None;
  }

  Some(Entry {
    path: SHEET_PATH.to_owned(),
    text: std::iter::once(head.clone())
      .chain(kept.into_iter().map(|(_, line)| line))
      .collect::<Vec<_>>()
      .join("\n"),
    source: Source::Memory,
  })
}

/// The path one instruction is handed under.
pub fn instruction_path(id: i64) -> String {
  format!("holders/{id}.md")
}

// The instructions recall picked as the turn's entries, each with its row's number: what holders left ahead of the
// rest, so a room's rules push none of them out, all held to the holders' ceiling.
fn picked(chat_id: i64, rows: &[Instruction]) -> Vec<(i64, Entry)> {
  let mut holders: Vec<&str> = rows.iter().filter_map(|row| row.holder.as_deref()).collect();

  holders.sort_unstable();
  holders.dedup();

  let lined = |row: &Instruction| {
    let whose = row.holder.as_deref().unwrap_or(&row.kind);

    ((row.id, row.holder.is_some()), line(whose, row.id, &row.text))
  };
  let held = holders
    .iter()
    .map(|holder| rows.iter().filter(|row| row.holder.as_deref() == Some(*holder)).map(lined).collect())
    .collect();
  let mut kept = within_ceiling(held, 0);
  let used = kept.iter().map(|(_, line)| js::units(line) + 1).sum();

  kept.extend(within_ceiling(
    vec![rows.iter().filter(|row| row.holder.is_none()).map(lined).collect()],
    used,
  ));

  for row in rows.iter().filter(|row| !kept.iter().any(|((id, _), _)| *id == row.id)) {
    eprintln!(
      "reference: chat {chat_id} passes over instruction #{}, the instructions being over the {} they may carry",
      row.id, REFERENCE.holder_chars
    );
  }

  kept
    .into_iter()
    .map(|((id, held), text)| {
      let source = if held { Source::Memory } else { Source::Situation };

      (
        id,
        Entry {
          path: instruction_path(id),
          text,
          source,
        },
      )
    })
    .collect()
}

/// The instructions a turn's recall picks, none where the turn names no room or says no words, or where the brain
/// gives no answer in time, so the sheet stands in its place.
async fn recalled(reference: &Reference, turn: &Turn, key: &BrainKey) -> Option<Vec<(i64, Entry)>> {
  let words = turn.lines.join("\n");

  if turn.chat_id == 0 || words.trim().is_empty() {
    return None;
  }

  let mut speakers = turn.speaker_ids.clone();

  speakers.sort_unstable();
  speakers.dedup();

  let ask = InstructionAsk {
    chat: turn.chat_id,
    speakers,
    words,
    // A token is some characters, so the brain's budget leaves the ceiling here to cut and to say what it cut.
    budget_tokens: REFERENCE.holder_chars,
  };

  match tokio::time::timeout(WAIT, reference.brain.instructions(key, &ask)).await {
    Ok(Ok(rows)) => Some(picked(turn.chat_id, &rows)),
    Ok(Err(why)) => {
      eprintln!("reference: chat {} instructions could not be recalled: {why}", turn.chat_id);
      None
    }
    Err(_) => {
      eprintln!("reference: chat {} recall gave no answer in {WAIT:?}", turn.chat_id);
      None
    }
  }
}

// The rows a session's launch sheet holds: those no holder declared on nodes and those that stand before every
// turn. A row declared on nodes reaches the session by the recall of its prompts; every row stays where the node of every turn cannot
// be read.
async fn at_launch(reference: &Reference, key: &BrainKey, mut rows: Vec<HeldRow>) -> Vec<HeldRow> {
  if rows.iter().all(|row| row.nodes.is_empty()) {
    return rows;
  }

  match reference.brain.always_node(key).await {
    Ok(always) => {
      rows.retain(|row| row.nodes.is_empty() || always.is_some_and(|id| row.nodes.contains(&id)))
    }
    Err(why) => {
      eprintln!("reference: the node of every turn could not be read, so the sheet stands whole: {why}")
    }
  }

  rows
}

/// The instructions a turn carries: the entries recall picked, each with its row's number, or the holders' sheet of
/// what the agent's own brain holds from a holder. Empty where the agent keeps no brain or nothing stands.
pub async fn entries(
  reference: &Reference,
  turn: &Turn,
  key: &BrainKey,
) -> (Vec<(i64, Entry)>, Option<Entry>) {
  if let Some(picked) = recalled(reference, turn, key).await {
    return (picked, None);
  }

  // A turn with no room and no words is a session's launch.
  let launch = turn.chat_id == 0 && turn.lines.join("").trim().is_empty();

  match reference.brain.held_rows(key).await {
    Ok(rows) if launch => (Vec::new(), sheet(&at_launch(reference, key, rows).await)),
    Ok(rows) => (Vec::new(), sheet(&rows)),
    Err(why) => {
      eprintln!("reference: chat {} what a holder left could not be read: {why}", turn.chat_id);
      (Vec::new(), None)
    }
  }
}
