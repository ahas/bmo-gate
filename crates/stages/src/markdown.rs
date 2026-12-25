//! What the gate reads of a markdown text beyond `bmo-text`'s document viewer readings: the count of its headings
//! a translation is told to have kept its structure by, its inline code, which of its parts are Korean or stand
//! in another language's scripts, and the `Scripts` that language writes.

use std::sync::LazyLock;

use bmo_text::markdown_structure::markdown_headings;
use regex::Regex;

static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})").expect("a fence"));
static HANGUL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{AC00}-\x{D7A3}]").expect("a syllable"));
static LATIN: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Za-z]").expect("a letter"));
static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{L}").expect("any letter"));
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`").expect("inline code"));
static CODE_SPAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]+`").expect("a code span"));

// The fence a line opens or closes a block with, as far as the line alone can say.
fn fence_of(line: &str) -> Option<&str> {
  FENCE.captures(line).and_then(|found| found.get(1)).map(|fence| fence.as_str())
}

// Whether a line closes the block a fence opened.
fn closes(line: &str, fence: &str) -> bool {
  fence_of(line).is_some_and(|marker| {
    marker.as_bytes()[0] == fence.as_bytes()[0] && marker.len() >= fence.len() && line.trim() == marker
  })
}

/// How many headings a text has at each depth, as one string two texts of the same structure share.
pub fn heading_shape(source: &str) -> String {
  let mut counts = [0_usize; 6];

  for heading in markdown_headings(source) {
    counts[heading.depth - 1] += 1;
  }

  counts
    .iter()
    .enumerate()
    .filter(|(_, count)| **count > 0)
    .map(|(depth, count)| format!("{}:{count}", depth + 1))
    .collect::<Vec<_>>()
    .join(",")
}

// Each line of a text with whether it stands in a fenced code block, the fence lines included.
fn fenced_lines(source: &str) -> Vec<(String, bool)> {
  let normal = source.replace("\r\n", "\n").replace('\r', "\n");
  let mut fence: Option<String> = None;

  normal
    .split('\n')
    .map(|line| {
      if let Some(open) = &fence {
        if closes(line, open) {
          fence = None;
        }

        return (line.to_owned(), true);
      }

      fence = fence_of(line).map(str::to_owned);
      (line.to_owned(), fence.is_some())
    })
    .collect()
}

/// Every inline code span of a text outside its fenced blocks, marks and all, in order.
pub fn inline_code(source: &str) -> Vec<String> {
  fenced_lines(source)
    .into_iter()
    .filter(|(_, fenced)| !fenced)
    .flat_map(|(line, _)| {
      CODE_SPAN.find_iter(&line).map(|span| span.as_str().to_owned()).collect::<Vec<_>>()
    })
    .collect()
}

// The text with its fenced blocks taken out, as a block reads from its opening line to the line that closes
// it with the same fence; a block nothing closes is no block and stays.
fn without_fences(text: &str) -> String {
  let mut kept = vec![];
  let mut open: Option<(String, Vec<&str>)> = None;

  for line in text.split('\n') {
    match &mut open {
      Some((fence, held)) => {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();

        if indent <= 3 && trimmed.trim_end_matches([' ', '\t']) == fence {
          open = None;
        } else {
          held.push(line);
        }
      }
      None => match fence_of(line) {
        Some(fence) => open = Some((fence.to_owned(), vec![line])),
        None => kept.push(line),
      },
    }
  }

  if let Some((_, held)) = open {
    kept.extend(held);
  }

  kept.join("\n")
}

// A text's letters outside code, as its Hangul syllables and its Latin letters.
fn letters(text: &str) -> (usize, usize) {
  let prose = without_fences(text);
  let prose = INLINE_CODE.replace_all(&prose, "");

  (HANGUL.find_iter(&prose).count(), LATIN.find_iter(&prose).count())
}

// Whether so many Hangul syllables against so many Latin letters make a text Korean: it takes some Hangul, and
// Latin letters that do not outnumber it fourfold.
fn korean_by_letters(hangul: usize, latin: usize) -> bool {
  hangul > 0 && hangul * 4 >= latin
}

/// Whether a text is written in Korean, by its letters outside code: it holds some Hangul syllable, and its Latin
/// letters do not outnumber its syllables fourfold.
pub fn is_korean(text: &str) -> bool {
  let (hangul, latin) = letters(text);

  korean_by_letters(hangul, latin)
}

/// Which of a text's parts, as `translation_parts` cut it, are Korean: each by its own letters outside code, and
/// one with none there to count by the whole text's, so a fenced quote cut into a part of its own is read as the
/// text it stands in. A blank part is none.
pub fn korean_parts(text: &str, parts: &[String]) -> Vec<bool> {
  let whole = is_korean(text);

  parts
    .iter()
    .map(|part| match letters(part) {
      _ if part.trim().is_empty() => false,
      (0, 0) => whole,
      (hangul, latin) => korean_by_letters(hangul, latin),
    })
    .collect()
}

/// The letters of a language other than Korean and English, by the Unicode scripts the translation policy names
/// for it (`docs/api.md`, 「Translations」).
pub struct Scripts(Regex);

impl Scripts {
  /// The letters of `scripts`, each a Unicode script's name; none where the list is empty or names something that
  /// is no script.
  pub fn of(scripts: &[String]) -> Option<Self> {
    if scripts.is_empty()
      || scripts
        .iter()
        .any(|name| name.is_empty() || !name.chars().all(|char| char.is_ascii_alphabetic() || char == '_'))
    {
      return None;
    }

    let class: String = scripts.iter().map(|name| format!(r"\p{{{name}}}")).collect();

    Regex::new(&format!("[{class}]")).ok().map(Self)
  }

  // A text's letters outside code: those of these scripts, its Latin letters, and every other.
  fn letters(&self, text: &str) -> (usize, usize, usize) {
    let prose = without_fences(text);
    let prose = INLINE_CODE.replace_all(&prose, "");
    let own = self.0.find_iter(&prose).count();
    let latin = LATIN.find_iter(&prose).count();
    let every = LETTER.find_iter(&prose).count();

    (own, latin, every.saturating_sub(own + latin))
  }

  /// Whether a text stands in these scripts, by its letters outside code: they weigh at least as much as every
  /// other letter it holds, a Latin letter weighing a quarter of any other. A text with no letters stands in them.
  pub fn hold(&self, text: &str) -> bool {
    let (own, latin, other) = self.letters(text);

    own * 4 >= latin + other * 4
  }

  /// Whether a text is written in these scripts: it holds some of their letters outside code, and they weigh as
  /// `hold` weighs them.
  pub fn written(&self, text: &str) -> bool {
    let (own, latin, other) = self.letters(text);

    own > 0 && own * 4 >= latin + other * 4
  }

  /// Which of a text's parts, as `translation_parts` cut it, are written in these scripts: each by its own letters
  /// outside code, and one with none there to count by the whole text's, as `korean_parts` reads them. A blank part
  /// is none.
  pub fn written_parts(&self, text: &str, parts: &[String]) -> Vec<bool> {
    let whole = self.written(text);

    parts
      .iter()
      .map(|part| match self.letters(part) {
        _ if part.trim().is_empty() => false,
        (0, 0, 0) => whole,
        _ => self.written(part),
      })
      .collect()
  }

  /// Which of a text's parts, as `translation_parts` cut it, stand in another language than these scripts write:
  /// each by its own letters outside code, and one with none there to count by the whole text's, as
  /// `korean_parts` reads them. A blank part is none.
  pub fn foreign_parts(&self, text: &str, parts: &[String]) -> Vec<bool> {
    let whole = !self.hold(text);

    parts
      .iter()
      .map(|part| match self.letters(part) {
        _ if part.trim().is_empty() => false,
        (0, 0, 0) => whole,
        _ => !self.hold(part),
      })
      .collect()
  }
}
