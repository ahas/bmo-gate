//! A record put into the owner's language (bmo-job's `docs/worker-language.md`, 「What a worker writes onto an
//! item」): an agent writes English and the owner reads the item in Korean, so each English part of what bmo-job
//! hands over is rendered by the agency's translation line under its `record` purpose and checked before it stands.
//! A rendering whose numbered or bulleted lines ran together, which handed a paragraph back in English, changed a
//! fenced block or used a term the owner banned is asked for again; one still wrong after the last ask leaves the
//! part in its original, and a banned term that stays is said in the log. A rendering that passed every check is
//! kept under the English part and read back before the line is asked, so the same English is rendered once.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use bmo_text::dashes::without_dashes;
use bmo_text::wording::{BannedTerm, banned_terms_in, banned_terms_line};
use gate_markup::english::EnglishTest;
use gate_markup::text::fenced_blocks;
use gate_policy::translation::TRANSLATION;
use regex::Regex;

use crate::Stages;
use crate::document_translation::{Kept, Outcome, translate_part};
use crate::markdown_shape::{list_shape, prose_blocks};
use crate::translator::{Ask, Purpose, keep_under, recalled_under};

// The documents a part's rendering is kept under.
const KEPT_KOREAN: &str = "record-ko:text";

// What is wrong with a part's rendering: numbered or bulleted lines run together, a paragraph of the English handed
// back as it came, a fenced block not handed back byte for byte in its place, or a term the owner bans.
struct PartFaults {
  lists_lost: bool,
  left_english: Vec<String>,
  fences_changed: bool,
  banned: Vec<BannedTerm>,
}

static PLAIN_WORD: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r#"^[("'\[]*[a-z]+[)"'\].,;:!?]*$"#).expect("an ordinary word"));

/// The ordinary lowercase words of a paragraph, punctuation around them read past. Names, versions, figures, paths
/// and flags are not among them: a line made of those reads the same in Korean, and the gate handing it back as it
/// came is a rendering of it, not English left behind.
pub fn plain_words(block: &str) -> usize {
  block.split_whitespace().filter(|token| PLAIN_WORD.is_match(token)).count()
}

// The note a part is asked for again under: the last answer, and each thing wrong with it.
fn correction(korean: &str, faults: &PartFaults) -> String {
  let mut lines = vec![
    "Your last translation of this part was:".to_owned(),
    String::new(),
    korean.to_owned(),
    String::new(),
  ];

  if faults.lists_lost {
    lines.push("It did not keep the lists: every numbered or bulleted item of the source stays an item of its own, on its own line, with its own number or marker.".to_owned());
  }

  if !faults.left_english.is_empty() {
    lines.push("It left these in English; translate them too:".to_owned());
    lines.extend(faults.left_english.iter().map(|block| format!("- {block}")));
  }

  if faults.fences_changed {
    lines.push("It changed a fenced block. Every fenced block of the source stays exactly as written, byte for byte, its opening and closing lines included, in the same order, and no fenced block is added.".to_owned());
  }

  if !faults.banned.is_empty() {
    lines.push(format!(
      "It used words the owner has set aside: {}. Write each as its replacement says.",
      banned_terms_line(&faults.banned)
    ));
  }

  lines.push("Translate the part again, whole.".to_owned());
  lines.join("\n")
}

/// One record's reading under way: the glossary the rendering is held to, the English test, what each part is asked
/// of, and what the log says of it — which part stayed in its original and why, and a banned term a rendering kept.
pub struct Record<'a> {
  stages: &'a Stages,
  glossary: Vec<BannedTerm>,
  english: &'a EnglishTest,
  ask: Ask,
  pub log: Vec<String>,
}

impl<'a> Record<'a> {
  pub fn new(stages: &'a Stages, glossary: Vec<BannedTerm>, english: &'a EnglishTest, ask: Ask) -> Self {
    Self {
      stages,
      glossary,
      english,
      ask,
      log: vec![],
    }
  }

  fn faults_of(&self, part: &str, korean: &str) -> PartFaults {
    let kept: HashSet<String> = prose_blocks(korean).into_iter().collect();

    PartFaults {
      lists_lost: list_shape(korean) != list_shape(part),
      left_english: prose_blocks(part)
        .into_iter()
        .filter(|block| kept.contains(block) && self.english.written(block) && plain_words(block) >= 6)
        .collect(),
      fences_changed: fenced_blocks(korean) != fenced_blocks(part),
      banned: banned_terms_in(korean, &self.glossary),
    }
  }

  /// One part into the owner's language, or what kept it from coming back. A dash the line left between words is
  /// set right as every notice's is.
  pub async fn korean_part(&mut self, part: &str) -> Result<String, String> {
    let stages = self.stages;

    if let Some(kept) = recalled_under(stages, KEPT_KOREAN, &TRANSLATION.owner_language, part).await
      && banned_terms_in(&kept, &self.glossary).is_empty()
    {
      return Ok(kept);
    }

    let attempts = TRANSLATION.record_attempts.max(1);
    let ask = Arc::clone(&self.ask);
    let mut note = None;
    let mut attempt = 1;

    loop {
      let outcome = translate_part(
        part,
        &TRANSLATION.owner_language,
        Purpose::Record,
        Kept::Headings,
        note.as_deref(),
        &ask,
      )
      .await;
      let korean = match outcome {
        Outcome::Translated(text) => without_dashes(&text, false),
        Outcome::Mismatch(lost) => return Err(lost.to_string()),
        Outcome::Unanswered => return Err("the translation line did not answer".to_owned()),
      };
      let faults = self.faults_of(part, &korean);
      let whole = !faults.lists_lost && faults.left_english.is_empty() && !faults.fences_changed;

      if whole && faults.banned.is_empty() {
        if let Err(why) = keep_under(stages, KEPT_KOREAN, &TRANSLATION.owner_language, part, &korean).await
        {
          self.log.push(format!("a part's rendering could not be kept: {why}"));
        }

        return Ok(korean);
      }

      if attempt >= attempts {
        if faults.lists_lost {
          return Err(format!("its numbered or bulleted lines ran together {attempts} times"));
        }

        if let Some(left) = faults.left_english.first() {
          let opening: String = left.chars().take(80).collect();

          return Err(format!("a paragraph came back in English {attempts} times: {opening}"));
        }

        if faults.fences_changed {
          return Err(format!("a fenced block came back changed {attempts} times"));
        }

        return Err(format!(
          "a banned term came back {attempts} times: {}",
          banned_terms_line(&faults.banned)
        ));
      }

      note = Some(correction(&korean, &faults));
      attempt += 1;
    }
  }
}
