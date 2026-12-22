//! The nouns the command declares, and how it reads its words: the mouth group's `translate`, and the words it
//! does not carry end with two.

use clap::Parser;
use gate_command::{Cli, NOUNS, dispatch};

fn parsed(words: &[&str]) -> Result<Cli, clap::Error> {
  Cli::try_parse_from(std::iter::once("bmo-gate").chain(words.iter().copied()))
}

#[tokio::test]
async fn translate_is_the_one_noun_declared() {
  let lines = dispatch(parsed(&["nouns"]).unwrap().noun).await.unwrap();

  assert_eq!(lines, ["translate\thome"]);
  assert_eq!(NOUNS, ["translate\thome"]);
}

#[test]
fn words_no_noun_carries_end_with_two() {
  for words in [&["gate", "eval"][..], &["reference", "nowhere"], &["nowhere"]] {
    assert_eq!(parsed(words).unwrap_err().exit_code(), 2, "{words:?}");
  }
}
