//! The banned words' document read, and its terms found in a text outside quotes and their own sense.

use gate_markup::wording::*;

// The Korean words below are written by their escapes: a bridge (\u{b2e4}\u{b9ac}), banned for a road
// (\u{acbd}\u{b85c}), and kept in "under a bridge" (\u{b2e4}\u{b9ac} \u{bc11}).
#[test]
fn a_banned_word_is_found_outside_quotes_where_it_stands_alone_and_not_in_its_own_sense() {
  let glossary = parse_glossary(
    "# Wording\n\n## Banned terms\n\n- ko · \u{b2e4}\u{b9ac} → \u{acbd}\u{b85c}\n- en · utilise → use — always\n\n## Uses in the word's own sense\n\n- ko · \u{b2e4}\u{b9ac} · \u{b2e4}\u{b9ac} \u{bc11} — under a bridge\n",
  )
  .unwrap();
  let found =
    |text: &str| banned_terms_in(text, &glossary).into_iter().map(|term| term.term).collect::<Vec<_>>();

  assert_eq!(found("\u{c774} \u{b2e4}\u{b9ac}\u{b85c} \u{ac00}"), vec!["\u{b2e4}\u{b9ac}"]);
  assert!(found("`\u{b2e4}\u{b9ac}`\u{b77c}\u{ace0} \u{c4f0}\u{c9c0} \u{b9c8}").is_empty());
  assert!(found("\u{b2e4}\u{b9ac} \u{bc11}\u{c5d0} \u{c788}\u{c5b4}").is_empty());
  assert!(found("\u{c0ac}\u{b2e4}\u{b9ac}\u{b97c} \u{c62c}\u{b77c}").is_empty());
  assert_eq!(found("we utilise it"), vec!["utilise"]);
  assert_eq!(
    banned_terms_line(&banned_terms_in("\u{c774} \u{b2e4}\u{b9ac}", &glossary)),
    "\"\u{b2e4}\u{b9ac}\" → \u{acbd}\u{b85c}"
  );
  assert!(parse_glossary("## Banned terms\n- xx · a → b\n").is_err());
}

const SAMPLE: &str = "# Wording\n\n## Banned terms\n\n- Each line is `<language code> · <banned term> → <what to write>`.\n- en · tool strip → toolbar\n- en · fixing → editing — when it means editing\n- en · slot → position\n\n## Uses in the word's own sense\n\n- Each line is `<language code> · <banned term> · <a phrase holding the term>`.\n- en · slot · slot machine — a machine\n- en · slot · coin slot — an opening\n";

fn term(term: &str, instead: &str, when: Option<&str>) -> BannedTerm {
  BannedTerm {
    lang: "en".to_owned(),
    term: term.to_owned(),
    instead: instead.to_owned(),
    when: when.map(str::to_owned),
    keeps: vec![],
  }
}

#[test]
fn the_list_is_read_from_its_own_sections_and_the_explanation_bullets_are_not() {
  let glossary = parse_glossary(SAMPLE).unwrap();
  let mut slot = term("slot", "position", None);

  slot.keeps = vec!["slot machine".to_owned(), "coin slot".to_owned()];

  assert_eq!(
    glossary,
    [
      term("tool strip", "toolbar", None),
      term("fixing", "editing", Some("when it means editing")),
      slot
    ]
  );
}

#[test]
fn a_term_is_found_on_lines_of_its_own_language_and_not_in_its_own_sense() {
  let banned = parse_glossary(SAMPLE).unwrap();
  // A Korean word, written by its escapes, makes its line a Korean one.
  let korean_line = "\u{c704}\u{c5d0} tool strip";
  let found =
    |text: &str| banned_terms_in(text, &banned).into_iter().map(|term| term.term).collect::<Vec<_>>();

  assert_eq!(line_language(korean_line), "ko");
  assert_eq!(line_language("\u{30c4}\u{30fc}\u{30eb}"), "ja");
  assert!(found(korean_line).is_empty());
  assert!(found("a slot machine").is_empty());
  assert_eq!(found("the tool strip above\nan empty slot"), ["tool strip", "slot"]);
}
