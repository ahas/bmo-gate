//! An in-process stand-in of the agency port: it answers as it is set to and keeps what it was asked.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use futures_util::future::BoxFuture;
use futures_util::stream::BoxStream;
use gate_ports::PortError;
use gate_ports::agency::{Agency, Partner, RoadEvent, Supervisor, TranslationAsk, TranslationRun};
use gate_ports::brain::Load;
use gate_ports::http::Answer;

/// The account the grounds file the deployment's own supervisor under.
pub const CHAT_AGENT_OWNER: i64 = 1;

/// A supervisor the stand-in agency files under the account named, every supervisor it holds standing under an
/// account or a unit.
pub fn filed_under_account(account: i64) -> Supervisor {
  Supervisor {
    owner_account: Some(account),
    owner_unit: None,
  }
}

#[derive(Default)]
pub struct FakeAgency {
  /// The supervisors it holds, by name.
  pub supervisors: Mutex<HashMap<String, Supervisor>>,
  pub loads: Mutex<HashMap<String, Vec<Load>>>,
  /// What the translation line answers, one text an ask, in order; none left is no answer.
  pub translated: Mutex<VecDeque<String>>,
  /// A text longer than so many characters is refused as past the line's window.
  pub window_chars: Mutex<Option<usize>>,
  pub translations: Mutex<Vec<TranslationAsk>>,
  /// Whose memory each supervisor reads; a supervisor it holds none of reads nobody's.
  pub shares: Mutex<HashMap<String, Vec<Partner>>>,
  /// Whether asking whose memory is read fails.
  pub shares_down: Mutex<bool>,
}

impl FakeAgency {
  /// The translation line's answers, one an ask, in order.
  pub fn translates(&self, answers: &[&str]) {
    self
      .translated
      .lock()
      .unwrap()
      .extend(answers.iter().map(|answer| (*answer).to_owned()));
  }
}

fn unanswered<T>(call: &'static str) -> Answer<T> {
  Err(PortError::Unreachable {
    unit: "bmo-agency",
    call,
    why: "not offered by the stand-in".to_owned(),
  })
}

impl Agency for FakeAgency {
  fn translation_run<'a>(&'a self, ask: &'a TranslationAsk) -> BoxFuture<'a, Answer<TranslationRun>> {
    Box::pin(async move {
      self.translations.lock().unwrap().push(ask.clone());

      if self.window_chars.lock().unwrap().is_some_and(|most| ask.text.chars().count() > most) {
        return Err(PortError::Refused {
          unit: "bmo-agency",
          call: "translation run",
          status: 413,
          code: "too-large".to_owned(),
          error: "the part is longer than the model's window takes".to_owned(),
        });
      }

      match self.translated.lock().unwrap().pop_front() {
        Some(text) => Ok(TranslationRun {
          text,
          provider: "registry".to_owned(),
          model: "translation-model".to_owned(),
        }),
        None => unanswered("translation run"),
      }
    })
  }

  fn memory_shares<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Answer<Vec<Partner>>> {
    Box::pin(async move {
      if *self.shares_down.lock().unwrap() {
        return unanswered("memory shares");
      }

      Ok(self.shares.lock().unwrap().get(name).cloned().unwrap_or_default())
    })
  }

  fn supervisor<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Answer<Option<Supervisor>>> {
    Box::pin(async move { Ok(self.supervisors.lock().unwrap().get(name).cloned()) })
  }

  fn session_loads<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Answer<Vec<Load>>> {
    Box::pin(async move { Ok(self.loads.lock().unwrap().get(session).cloned().unwrap_or_default()) })
  }

  fn keep_loads<'a>(&'a self, session: &'a str, loads: &'a [Load]) -> BoxFuture<'a, Answer<()>> {
    Box::pin(async move {
      self.loads.lock().unwrap().insert(session.to_owned(), loads.to_vec());

      Ok(())
    })
  }

  fn roads_walked(
    &self,
    _after: Option<i64>,
  ) -> BoxFuture<'_, Answer<BoxStream<'static, Answer<RoadEvent>>>> {
    Box::pin(async move { unanswered("road-walked") })
  }
}
