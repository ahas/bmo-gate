//! The gate's index cut to a size one call can be read in: long lines clipped, each group held to its share and told
//! what is left of it and how that is read on.

use bmo_gate_client::{IndexGroup, ReferenceIndex};
use serde_json::{Value, json};

// The most characters the answer's JSON holds: what a shell still shows whole once `bmo use` has indented it.
const MOST: usize = 18_000;

// The most characters of what an entry holds or when it is read.
const LINE: usize = 200;

fn clip(text: &mut String) {
  if let Some((end, _)) = text.char_indices().nth(LINE) {
    text.truncate(end);
    text.push('…');
  }
}

fn length(value: &Value) -> usize {
  value.to_string().chars().count()
}

struct Listed {
  group: IndexGroup,
  entries: Vec<Value>,
  skipped: usize,
}

impl Listed {
  fn new(mut group: IndexGroup, from: usize) -> Self {
    for entry in &mut group.entries {
      clip(&mut entry.holds);

      if let Some(when) = &mut entry.read_when {
        clip(when);
      }
    }

    let skipped = from.min(group.entries.len());
    let entries = group.entries[skipped..]
      .iter()
      .map(|entry| serde_json::to_value(entry).unwrap_or_default())
      .collect();

    Self {
      group,
      entries,
      skipped,
    }
  }

  // The group carrying the first `taken` of its entries, `left` of them after those, read on from `from`.
  fn carrying(&self, taken: usize, left: usize, from: usize, room: Option<i64>) -> Value {
    let more = (left > 0).then(|| {
      let mut read_on = json!({ "group": self.group.group, "from": from });

      if let Some(room) = room {
        read_on["room"] = json!(room);
      }

      json!({ "left": left, "readOn": read_on })
    });

    json!({
      "group": self.group.group,
      "unread": self.group.unread,
      "hint": self.group.hint,
      "total": self.group.entries.len(),
      "more": more,
      "entries": &self.entries[..taken],
    })
  }

  // The group at its longest with no entry in it.
  fn frame(&self, room: Option<i64>) -> Value {
    let total = self.group.entries.len();

    self.carrying(0, total, total, room)
  }

  // How many of its entries stand within `share` characters, and what they take, a comma each.
  fn within(&self, share: usize, at_least_one: bool) -> (usize, usize) {
    let mut used = 0;

    for (taken, entry) in self.entries.iter().enumerate() {
      let cost = length(entry) + 1;

      if used + cost > share && !(at_least_one && taken == 0) {
        return (taken, used);
      }

      used += cost;
    }

    (self.entries.len(), used)
  }
}

/// The index as the tool answers it. A `chosen` group is read on from `from` and always moves on by an entry; with
/// none chosen every group stands, the shortest given room first, so only the long ones are cut. `room` is the one the
/// call named, kept in what reads on.
pub(crate) fn fitted(index: ReferenceIndex, from: usize, chosen: bool, room: Option<i64>) -> Value {
  let listed: Vec<Listed> = index.groups.into_iter().map(|group| Listed::new(group, from)).collect();
  let frames: Vec<Value> = listed.iter().map(|group| group.frame(room)).collect();
  let mut free = MOST.saturating_sub(length(&json!({ "groups": frames })));
  let mut taken = vec![0; listed.len()];
  let mut shortest: Vec<usize> = (0..listed.len()).collect();

  shortest.sort_by_cached_key(|&at| listed[at].within(usize::MAX, false).1);

  for (done, &at) in shortest.iter().enumerate() {
    let (count, used) = listed[at].within(free / (listed.len() - done), chosen);

    taken[at] = count;
    free = free.saturating_sub(used);
  }

  let groups: Vec<Value> = listed
    .iter()
    .zip(taken)
    .map(|(group, taken)| {
      let next = group.skipped + taken;

      group.carrying(taken, group.group.entries.len() - next, next, room)
    })
    .collect();

  json!({ "groups": groups })
}
