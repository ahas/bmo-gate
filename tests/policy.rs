//! The gate's policy: every part reads as its type, and each line names the marks it is filled with.

use gate_policy::fill_marks;
use gate_policy::memories::MEMORIES;
use gate_policy::reference::REFERENCE;
use gate_policy::translation::TRANSLATION;

#[test]
fn the_reference_and_translation_parts_read() {
  assert!(
    REFERENCE.due > 0 && REFERENCE.sheet_lines > 0 && REFERENCE.sheet_chars < REFERENCE.turn_budget_chars
  );

  for mark in ["{id}", "{type}", "{written}", "{moved}", "{for}", "{from}", "{action}"] {
    assert!(MEMORIES.entry.line.contains(mark), "{mark}");
  }

  assert_ne!(TRANSLATION.worker_language, TRANSLATION.owner_language);

  for language in [&TRANSLATION.worker_language, &TRANSLATION.owner_language] {
    assert!(
      TRANSLATION.language_name(language).is_some(),
      "{language} has no name the translator is asked for it by"
    );
  }

  assert_eq!(TRANSLATION.language_name("xx"), None);

  for language in ["ja", "zh-CN"] {
    let scripts = TRANSLATION
      .language_scripts(language)
      .expect("a language a person reads the console in");

    assert!(
      gate_stages::markdown::Scripts::of(scripts).is_some(),
      "{language} names a script the reading does not know"
    );
  }

  for language in TRANSLATION.language_scripts.keys() {
    assert!(
      TRANSLATION.language_name(language).is_some(),
      "{language} has scripts and no name the translator is asked for it by"
    );
  }
}

#[test]
fn marks_are_filled_at_once_and_an_unnamed_one_stays() {
  assert_eq!(fill_marks("<{tag}>", &[("tag", "b")]), "<b>");
  assert_eq!(fill_marks("{a} {b} {c}", &[("a", "{b}"), ("b", "2")]), "{b} 2 {c}");
  assert_eq!(fill_marks("{ x} {", &[("x", "y")]), "{ x} {");
}
