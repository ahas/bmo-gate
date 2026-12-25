//! A text read for whether it is written in English, by the test its caller declares: the words it reads past
//! and how many Latin letters a Hangul syllable is weighed against. The words read past are the caller's own,
//! from its settings, since they are names of people and agents no tracked file holds.

use bmo_text::english;

use crate::text::prose;

/// `bmo-text`'s English test, reading past a list of words.
pub struct EnglishTest(english::EnglishTest);

impl EnglishTest {
  /// A test reading past each of `set_aside`, matched as written, and weighing a Hangul syllable against
  /// `latin_per_hangul` Latin letters; with none, any Hangul left fails it.
  pub fn new(set_aside: &[String], latin_per_hangul: usize) -> Self {
    let mut words: Vec<&str> =
      set_aside.iter().map(String::as_str).filter(|word| !word.is_empty()).collect();

    // The longest first, so a word another one opens is read past whole.
    words.sort_by_key(|word| std::cmp::Reverse(word.len()));

    let pattern: Vec<String> = words.into_iter().map(regex::escape).collect();

    Self(english::EnglishTest::new(&pattern.join("|"), latin_per_hangul))
  }

  /// Whether a text is English: with no Latin letters per Hangul syllable, none left at all; otherwise some
  /// Latin letters, and fewer Hangul syllables than one to every so many of them.
  pub fn passes(&self, text: &str) -> bool {
    self.0.passes(text)
  }

  /// Whether a markdown text's prose is English, its code and its links read past.
  pub fn written(&self, text: &str) -> bool {
    self.passes(&prose(text))
  }
}
