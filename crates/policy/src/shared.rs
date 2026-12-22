//! What the agents a supervisor shares memory with hand it (docs/reference-selection.md, 「What a partner shares」):
//! the head line of a partner's sheet and the words of the index's shared group.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetWords {
  pub head: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexWords {
  pub holds: String,
  pub piece: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shared {
  pub sheet: SheetWords,
  pub index: IndexWords,
}

crate::part!(pub SHARED: Shared = "shared.toml");
