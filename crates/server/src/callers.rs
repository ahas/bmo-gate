//! A unit that calls the gate under a key of its own (`docs/api.md`, 「Common rules」): a bearer that is not the gate's
//! token is asked of the account service as a key, with the relation the route needs and the object that route's
//! class stands for, and `act_for` on each person the call names. A key the service does not know, or of a unit
//! that holds less, is refused; one the service cannot be asked about is not allowed.

use axum::http::{HeaderMap, Method};
use gate_codes::Code;
use gate_ports::accounts::{HttpAccounts, Verdict};

use crate::answer::Refused;
use crate::designed::NAMESPACE;

const VIEWER: &str = "viewer";
const EDITOR: &str = "editor";
const ACT_FOR: &str = "act_for";

fn unknown() -> Refused {
  Refused::new(
    Code::Forbidden,
    "the bearer is neither the gate's token nor the key of a unit the account service knows",
  )
}

/// The headers a call names the person it acts for in.
const NAMING: [&str; 2] = ["acting-account", "owner-key"];

/// The relation a route needs and the object of its class: `viewer` to read and `editor` to change, on every object
/// of the kind the route's resource stands for, and on the one object of the health and the event stream.
pub fn needs(method: &Method, path: &str) -> (&'static str, &'static str) {
  let relation = if matches!(*method, Method::GET | Method::HEAD) { VIEWER } else { EDITOR };
  let first = path.trim_start_matches('/').split('/').next().unwrap_or_default();

  match first {
    "health" => (VIEWER, "gate/health:root"),
    "events" => (VIEWER, "gate/stream:events"),
    "gates" | "options" => (relation, "gate/option:*"),
    "judgements" => (relation, "gate/judgement:*"),
    "room-moves" => (relation, "gate/room:*"),
    "reference" => (relation, "gate/reference:*"),
    "translations" => (relation, "gate/translation:*"),
    "stages" => (relation, "gate/run:*"),
    "trials" => (relation, "gate/trial:*"),
    "documents" => (relation, "gate/document:*"),
    _ => (relation, "gate/service:root"),
  }
}

/// The people a call names, each as its header writes it; a blank header names no one.
pub fn people(headers: &HeaderMap) -> Vec<String> {
  NAMING
    .iter()
    .flat_map(|name| headers.get_all(*name))
    .map(|value| String::from_utf8_lossy(value.as_bytes()).trim().to_owned())
    .filter(|person| !person.is_empty())
    .collect()
}

/// Who judges the keys: the account service, where the gate names one and judges permissions; none otherwise, and
/// then no bearer but the gate's token is taken.
#[derive(Default)]
pub struct Callers {
  accounts: Option<HttpAccounts>,
}

impl Callers {
  /// No unit's key is judged.
  pub fn none() -> Self {
    Self::default()
  }

  /// The keys judged by `accounts`.
  pub fn judged_by(accounts: HttpAccounts) -> Self {
    Self {
      accounts: Some(accounts),
    }
  }

  /// Whether a bearer that is no token can be asked of the account service as a key.
  pub fn judges(&self) -> bool {
    self.accounts.is_some()
  }

  /// Lets the call of `method` on `path` through where the unit `key` belongs to holds what the route needs and
  /// `act_for` on every one of `people`; a key the account service does not know, one holding less or a person who
  /// is no id is refused as forbidden, and a service that does not answer as not ready.
  pub async fn admit(
    &self,
    key: &str,
    method: &Method,
    path: &str,
    people: &[String],
  ) -> Result<(), Refused> {
    let (relation, object) = needs(method, path);

    self.holds(key, relation, object).await?;

    for person in people {
      if !person.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Refused::new(Code::Forbidden, format!("`{person}` is no person's id")));
      }

      self.holds(key, ACT_FOR, &format!("{NAMESPACE}/user:{person}")).await?;
    }

    Ok(())
  }

  /// Lets `key` through where the account service knows its unit, whatever the unit holds: for a call on a path no
  /// route serves, whose `method` and `path` only say what the service is asked.
  pub async fn known(&self, key: &str, method: &Method, path: &str) -> Result<(), Refused> {
    let (relation, object) = needs(method, path);

    match self.asked(key, relation, object).await?.caller {
      Some(_) => Ok(()),
      None => Err(unknown()),
    }
  }

  async fn holds(&self, key: &str, relation: &str, object: &str) -> Result<(), Refused> {
    let verdict = self.asked(key, relation, object).await?;

    match (verdict.caller, verdict.holds) {
      (Some(_), true) => Ok(()),
      (Some(caller), false) => Err(Refused::new(
        Code::Forbidden,
        format!("the unit {caller} does not hold {relation} on {object}"),
      )),
      (None, _) => Err(unknown()),
    }
  }

  async fn asked(&self, key: &str, relation: &str, object: &str) -> Result<Verdict, Refused> {
    let Some(accounts) = &self.accounts else {
      return Err(Refused::new(Code::Unauthorized, "the token is missing or wrong"));
    };

    accounts.check_caller(key, relation, object).await.map_err(|why| {
      Refused::new(
        Code::NotReady,
        format!(
          "the account service could not be asked whether the key holds {relation} on {object}: {why}"
        ),
      )
    })
  }
}
