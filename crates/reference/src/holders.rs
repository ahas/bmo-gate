//! What a turn is told to keep to as it reads it (the brain's `docs/design.md`, 「What a holder leaves」 and
//! 「Recall」; `docs/reference-selection.md`, 「What a turn is given」): a room turn with words is handed the
//! instructions the brain's recall picks for them, one entry each. Any other turn, and one whose recall fails, is
//! handed the rows a holder left in the agent's brain in one sheet, a session's launch without those the recall of
//! its prompts brings. A holder's rows under one key are a group, which stands whole or is named alone, all held to
//! the holders' ceiling. No model is asked here.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use bmo_text::js;
use gate_policy::fill_marks;
use gate_policy::holders::HOLDERS;
use gate_policy::reference::REFERENCE;
use gate_ports::brain::{BrainKey, HeldRow, Instruction, InstructionAsk};

use crate::road::Turn;
use crate::{Entry, Reference, Source, memories};

/// How long a turn's recall is waited for before the sheet is handed in its place.
const WAIT: Duration = Duration::from_secs(2);

/// The path the holders' sheet is handed under.
pub const SHEET_PATH: &str = "holders/sheet.md";

/// The path the names of a recalled turn's instructions that do not fit whole are handed under.
pub const REST_PATH: &str = "holders/rest.md";

// One row's line: whose it is, the row's number, and its words on one line.
fn line(whose: &str, id: i64, text: &str) -> String {
  let words = text.split_whitespace().collect::<Vec<_>>().join(" ");

  fill_marks(&HOLDERS.sheet.line, &[("holder", whose), ("id", &id.to_string()), ("text", &words)])
}

/// The rows of one holder that are read together: those under one key and under the keys that continue it after a
/// dot.
pub(crate) struct Group<'a> {
  pub holder: &'a str,
  /// The name the group is read by: its topmost key, its row's number where it has none, qualified by its holder
  /// where another holder's group bears the same.
  pub slug: String,
  pub rows: Vec<&'a HeldRow>,
}

impl Group<'_> {
  /// The words of the situations its rows declare, that of every turn left out.
  pub fn situations(&self, always: Option<i64>) -> String {
    let mut said: Vec<&str> = vec![];

    for situation in self.rows.iter().flat_map(|row| &row.situations) {
      if Some(situation.node) != always && !said.contains(&situation.text.as_str()) {
        said.push(&situation.text);
      }
    }

    said.join("; ")
  }

  /// The first line of its words, cut to an index line.
  pub fn title(&self) -> String {
    memories::first_line(self.rows.first().map_or("", |row| &row.text), &self.slug)
  }

  /// Every row's line.
  pub fn lines(&self) -> Vec<String> {
    self.rows.iter().map(|row| line(&row.holder, row.id, &row.text)).collect()
  }

  // What its lines cost, each with its line break.
  fn cost(&self) -> usize {
    self.lines().iter().map(|line| cost(line)).sum()
  }

  // The line naming it where it does not stand whole.
  fn name_line(&self, always: Option<i64>) -> String {
    let said = self.situations(always);
    let when = if said.is_empty() { self.title() } else { memories::first_line(&said, &self.slug) };

    fill_marks(&HOLDERS.names.line, &[("slug", &self.slug), ("holder", self.holder), ("when", &when)])
  }
}

// The topmost key of the holder's that `key` stands under, itself where none stands above it.
fn root<'a>(key: &'a str, keys: &HashSet<(&str, &str)>, holder: &str) -> &'a str {
  key
    .match_indices('.')
    .map(|(at, _)| &key[..at])
    .find(|above| keys.contains(&(holder, *above)))
    .unwrap_or(key)
}

/// The rows as groups, ordered by holder and then by topmost key, each group's rows by key and number.
pub(crate) fn groups(rows: &[HeldRow]) -> Vec<Group<'_>> {
  let mut order: Vec<&HeldRow> = rows.iter().collect();

  order.sort_by(|left, right| left.key.cmp(&right.key).then(left.id.cmp(&right.id)));

  let keys: HashSet<(&str, &str)> =
    rows.iter().filter_map(|row| Some((row.holder.as_str(), row.key.as_deref()?))).collect();
  let mut grouped = BTreeMap::new();

  for row in order {
    let top = row.key.as_deref().map(|key| root(key, &keys, &row.holder));
    let alone = top.is_none().then_some(row.id);

    grouped.entry((row.holder.as_str(), top, alone)).or_insert_with(Vec::new).push(row);
  }

  let named: Vec<(&str, String, Vec<&HeldRow>)> = grouped
    .into_iter()
    .map(|((holder, top, alone), rows)| {
      let name = top.map(str::to_owned).or_else(|| alone.map(|id| id.to_string()));

      (holder, name.unwrap_or_default(), rows)
    })
    .collect();
  let mut borne: BTreeMap<String, usize> = BTreeMap::new();

  for (_, name, _) in &named {
    *borne.entry(name.clone()).or_default() += 1;
  }

  named
    .into_iter()
    .map(|(holder, name, rows)| {
      let slug = if borne[&name] > 1 { format!("{holder}:{name}") } else { name };

      Group { holder, slug, rows }
    })
    .collect()
}

// What one line costs of the ceiling, its line break among it.
fn cost(line: &str) -> usize {
  js::units(line) + 1
}

fn closing(count: usize) -> String {
  fill_marks(&HOLDERS.closing, &[("count", &count.to_string())])
}

// Whether every group stands whole beside `used` characters and the line on `later` groups not carried.
fn all_fit(groups: &[Group], used: usize, later: usize) -> bool {
  let closed = if later > 0 { cost(&closing(later)) } else { 0 };

  used + closed + groups.iter().map(Group::cost).sum::<usize>() <= REFERENCE.holder_chars
}

/// What of the groups is carried: the lines of those standing whole, the lines naming those that do not, and the
/// closing line on those not even named.
struct Chosen {
  whole: Vec<(i64, String, String)>,
  names: Vec<String>,
  closing: Option<String>,
}

// The groups' places in the order they are given room: each holder's groups from the shortest up, every group
// standing at what its holder's come to with it, so a long group stands behind the shorter ones of every holder.
fn turns(groups: &[Group]) -> Vec<usize> {
  let mut short: Vec<usize> = (0..groups.len()).collect();

  short.sort_by_key(|at| (groups[*at].holder, groups[*at].cost(), groups[*at].slug.as_str()));

  let mut sum = 0;
  let mut holder = "";
  let mut order: Vec<(usize, &str, &str, usize)> = vec![];

  for at in short {
    let group = &groups[at];

    if group.holder != holder {
      (holder, sum) = (group.holder, 0);
    }

    sum += group.cost();
    order.push((sum, group.holder, &group.slug, at));
  }

  order.sort_unstable();
  order.into_iter().map(|(_, _, _, at)| at).collect()
}

// Which groups stand whole, and which are named: every group is first given the shorter of its two forms, then,
// in the same order, its whole form where that still fits. A group neither fits is counted.
fn choose(groups: &[Group], always: Option<i64>, used: usize, later: usize) -> Chosen {
  let mut whole = vec![false; groups.len()];
  let mut named: Vec<Option<String>> = vec![None; groups.len()];
  let mut unnamed = 0;

  if all_fit(groups, used, later) {
    whole.fill(true);
  } else {
    let order = turns(groups);
    let mut used = used + cost(&HOLDERS.names.head) + cost(&closing(groups.len() + later));

    for &at in &order {
      let (full, name) = (groups[at].cost(), groups[at].name_line(always));
      let short = full.min(cost(&name));

      if used + short > REFERENCE.holder_chars {
        unnamed += 1;
        continue;
      }

      used += short;

      if full == short {
        whole[at] = true;
      } else {
        named[at] = Some(name);
      }
    }

    for &at in &order {
      let Some(name) = &named[at] else {
        continue;
      };
      let more = groups[at].cost() - cost(name);

      if used + more <= REFERENCE.holder_chars {
        used += more;
        whole[at] = true;
        named[at] = None;
      }
    }
  }

  for (group, _) in groups.iter().zip(&whole).filter(|(_, whole)| !**whole) {
    eprintln!(
      "reference: instructions {} of {} do not stand whole, being over the {} they may carry",
      group.slug, group.holder, REFERENCE.holder_chars
    );
  }

  Chosen {
    whole: groups
      .iter()
      .zip(&whole)
      .filter(|(_, whole)| **whole)
      .flat_map(|(group, _)| {
        group
          .rows
          .iter()
          .zip(group.lines())
          .map(|(row, line)| (row.id, group.holder.to_owned(), line))
      })
      .collect(),
    names: named.into_iter().flatten().collect(),
    closing: (unnamed + later > 0).then(|| closing(unnamed + later)),
  }
}

// The lines naming what does not stand whole, under their head, and the closing line.
fn rest(chosen: &Chosen) -> Vec<String> {
  let head = (!chosen.names.is_empty()).then(|| HOLDERS.names.head.clone());

  head.into_iter().chain(chosen.names.clone()).chain(chosen.closing.clone()).collect()
}

/// The holders' sheet: its head line, the rows that stand whole ordered by holder, key and number, the lines naming
/// the groups that do not, and the line on those not named, `later` of them left to the recall that brings them.
/// None where no row stands.
fn sheet(groups: &[Group], always: Option<i64>, later: usize) -> Option<Entry> {
  if groups.is_empty() && later == 0 {
    return None;
  }

  let head = &HOLDERS.sheet.head;
  let chosen = choose(groups, always, js::units(head), later);
  let lines: Vec<String> = std::iter::once(head.clone())
    .chain(chosen.whole.iter().map(|(_, _, line)| line.clone()))
    .chain(rest(&chosen))
    .collect();

  Some(Entry {
    path: SHEET_PATH.to_owned(),
    text: lines.join("\n"),
    source: Source::Memory,
  })
}

/// The path one instruction is handed under.
pub fn instruction_path(id: i64) -> String {
  format!("holders/{id}.md")
}

/// The node of every turn, none where it cannot be read.
pub(crate) async fn every_turn(reference: &Reference, key: &BrainKey) -> Result<Option<i64>, ()> {
  match tokio::time::timeout(WAIT, reference.brain.always_node(key)).await {
    Ok(Ok(node)) => Ok(node),
    Ok(Err(why)) => {
      eprintln!("reference: the node of every turn could not be read: {why}");
      Err(())
    }
    Err(_) => {
      eprintln!("reference: the node of every turn was not answered in {WAIT:?}");
      Err(())
    }
  }
}

fn instruction_entry(id: i64, text: String, source: Source) -> (i64, Entry) {
  (
    id,
    Entry {
      path: instruction_path(id),
      text,
      source,
    },
  )
}

// The rows a turn's instructions are chosen among: every row a holder left, and any recalled one they lack.
fn with_recalled(mut held: Vec<HeldRow>, recalled: &[Instruction]) -> Vec<HeldRow> {
  let known: HashSet<i64> = held.iter().map(|row| row.id).collect();

  held.extend(recalled.iter().filter(|row| !known.contains(&row.id)).filter_map(|row| {
    Some(HeldRow {
      id: row.id,
      holder: row.holder.clone()?,
      key: row.key.clone(),
      text: row.text.clone(),
      nodes: vec![],
      situations: row.situations.clone(),
    })
  }));

  held
}

// The instructions recall picked as the turn's entries, each with its row's number, and the entry naming what does
// not stand whole: the whole group of every row a holder left ahead of the rest, so a room's rules push none of them
// out, all held to the holders' ceiling.
async fn picked(
  reference: &Reference,
  chat_id: i64,
  key: &BrainKey,
  recalled: Vec<Instruction>,
  held: Vec<HeldRow>,
) -> (Vec<(i64, Entry)>, Option<Entry>) {
  let rows = with_recalled(held, &recalled);
  let ids: HashSet<i64> = recalled.iter().map(|row| row.id).collect();
  let groups: Vec<Group> = groups(&rows)
    .into_iter()
    .filter(|group| group.rows.iter().any(|row| ids.contains(&row.id)))
    .collect();
  let always = if all_fit(&groups, 0, 0) {
    None
  } else {
    every_turn(reference, key).await.ok().flatten()
  };
  let chosen = choose(&groups, always, 0, 0);
  let named = rest(&chosen).join("\n");
  let mut used: usize = chosen.whole.iter().map(|(_, _, line)| cost(line)).sum();
  let named = (!named.is_empty()).then(|| {
    used += cost(&named);

    Entry {
      path: REST_PATH.to_owned(),
      text: named,
      source: Source::Memory,
    }
  });
  let mut entries: Vec<(i64, Entry)> = chosen
    .whole
    .into_iter()
    .map(|(id, _, text)| instruction_entry(id, text, Source::Memory))
    .collect();

  for row in recalled.iter().filter(|row| row.holder.is_none()) {
    let text = line(&row.kind, row.id, &row.text);

    if used + cost(&text) <= REFERENCE.holder_chars {
      used += cost(&text);
      entries.push(instruction_entry(row.id, text, Source::Situation));
    } else {
      eprintln!(
        "reference: chat {chat_id} passes over instruction #{}, the instructions being over the {} they may carry",
        row.id, REFERENCE.holder_chars
      );
    }
  }

  (entries, named)
}

/// The instructions a turn's recall picks, none where the turn names no room or says no words, or where the brain
/// gives no answer in time, so the sheet stands in its place.
async fn recalled(
  reference: &Reference,
  turn: &Turn,
  key: &BrainKey,
) -> Option<(Vec<(i64, Entry)>, Option<Entry>)> {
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
  let (rows, held) = tokio::join!(
    tokio::time::timeout(WAIT, reference.brain.instructions(key, &ask)),
    tokio::time::timeout(WAIT, reference.brain.held_rows(key))
  );
  let rows = match rows {
    Ok(Ok(rows)) => rows,
    Ok(Err(why)) => {
      eprintln!("reference: chat {} instructions could not be recalled: {why}", turn.chat_id);
      return None;
    }
    Err(_) => {
      eprintln!("reference: chat {} recall gave no answer in {WAIT:?}", turn.chat_id);
      return None;
    }
  };
  // Without the held rows the recalled ones are all that is known of their groups.
  let held = match held {
    Ok(Ok(held)) => held,
    Ok(Err(why)) => {
      eprintln!("reference: chat {} what a holder left could not be read: {why}", turn.chat_id);
      vec![]
    }
    Err(_) => {
      eprintln!("reference: chat {} what a holder left was not answered in {WAIT:?}", turn.chat_id);
      vec![]
    }
  };

  Some(picked(reference, turn.chat_id, key, rows, held).await)
}

// The sheet of these rows. A session's launch leaves to the recall of its prompts each group none of whose rows
// stands before every turn, every row standing where the node of every turn cannot be read.
async fn held_sheet(
  reference: &Reference,
  key: &BrainKey,
  rows: &[HeldRow],
  launch: bool,
) -> Option<Entry> {
  let mut groups = groups(rows);

  if rows.iter().all(|row| row.nodes.is_empty() && row.situations.is_empty()) {
    return sheet(&groups, None, 0);
  }

  let node = every_turn(reference, key).await;
  let always = node.ok().flatten();
  let all = groups.len();

  if launch && node.is_ok() {
    groups.retain(|group| {
      group
        .rows
        .iter()
        .any(|row| row.nodes.is_empty() || always.is_some_and(|id| row.nodes.contains(&id)))
    });
  }

  sheet(&groups, always, all - groups.len())
}

/// The instructions a turn carries: the entries recall picked, each with its row's number, and the entry naming
/// those that do not stand whole, or the holders' sheet of what the agent's own brain holds from a holder. Empty
/// where the agent keeps no brain or nothing stands.
pub async fn entries(
  reference: &Reference,
  turn: &Turn,
  key: &BrainKey,
) -> (Vec<(i64, Entry)>, Option<Entry>) {
  if let Some(picked) = recalled(reference, turn, key).await {
    return picked;
  }

  // A turn with no room and no words is a session's launch.
  let launch = turn.chat_id == 0 && turn.lines.join("").trim().is_empty();

  match reference.brain.held_rows(key).await {
    Ok(rows) => (Vec::new(), held_sheet(reference, key, &rows, launch).await),
    Err(why) => {
      eprintln!("reference: chat {} what a holder left could not be read: {why}", turn.chat_id);
      (Vec::new(), None)
    }
  }
}
