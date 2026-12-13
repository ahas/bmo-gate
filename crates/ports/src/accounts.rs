//! The account service port (`docs/boundary-api.md`, 「The account service」): where a person or an organisation
//! unit stands in its organisation, and whether the delegation chain lets that subject read a shared layer of
//! brains, read from bmo-web's server in its conventions: camelCase bodies, the gate's key in `Caller-Key` beside the
//! server's token, a user named by the digits of their id and a unit by the digits of its number.

use futures_util::future::BoxFuture;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::http::{Answer, Caller, Peer};

/// One relation the gate's own design holds, and why (`docs/boundary-api.md`, 「The relations the gate declares」).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Designed {
  pub subject: String,
  pub relation: String,
  pub object: String,
  pub why: String,
}

/// What the account service answers of a key: the unit it belongs to, none for a key it does not know, and whether
/// that unit holds the relation asked about.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Verdict {
  pub caller: Option<String>,
  pub holds: bool,
}

/// One organisation unit as the account service names it: its number and its name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct OrgUnit {
  pub id: i64,
  pub name: String,
}

/// Whose organisation a reading takes: the person a supervisor is filed under as an account, or the unit it is
/// filed under (`docs/reference-selection.md`, 「What an organisation hands its members」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
  Person(i64),
  Unit(i64),
}

impl Subject {
  /// The pair the service's routes name this subject by: the query key of its kind, and its number.
  fn asked(&self) -> (&'static str, String) {
    match self {
      Self::Person(user) => ("person", user.to_string()),
      Self::Unit(unit) => ("unit", unit.to_string()),
    }
  }
}

/// Where a subject stands: its company, the units from it down to the subject's own unit, and the path of each unit
/// a person holds a post in, from the company down to it, in the order the service answers them. A unit holds no
/// posts, so its own standing names none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
  pub company: OrgUnit,
  pub path: Vec<OrgUnit>,
  pub posts: Vec<Vec<OrgUnit>>,
}

impl Placement {
  /// The subject's units in the order an org brain read names them, the farthest first
  /// (`docs/reference-selection.md`, 「What an organisation hands its members」): the units of the posts' paths
  /// standing on no other path named, then the company down to the subject's own unit; each unit once.
  pub fn farthest_first(&self) -> Vec<OrgUnit> {
    let on_home = |unit: &OrgUnit| self.path.iter().any(|home| home.id == unit.id);
    let mut units: Vec<OrgUnit> = Vec::new();

    for unit in self.posts.iter().flatten().filter(|unit| !on_home(unit)) {
      if !units.iter().any(|named| named.id == unit.id) {
        units.push(unit.clone());
      }
    }

    units.extend(self.path.iter().cloned());
    units
  }
}

/// The chain's kind saying whether the org brains are read for a subject (the brain's `docs/design.md`, 「The
/// layers a reading takes」).
pub const ORGANISATION_LAYER: &str = "brain.organisation";

/// The chain's kind saying whether the platform's base is read for a subject.
pub const BASE_LAYER: &str = "brain.global";

/// Every call the gate makes on the account service.
pub trait Accounts: Send + Sync {
  /// Where the subject stands, or none where the service holds no such subject or places the person in no unit.
  fn placement<'a>(&'a self, subject: &'a Subject) -> BoxFuture<'a, Answer<Option<Placement>>>;

  /// Whether the layer the chain's kind names is read for the subject.
  fn reads<'a>(&'a self, subject: &'a Subject, layer: &'a str) -> BoxFuture<'a, Answer<bool>>;
}

/// How the gate judges which layers a subject reads, the platform mode it read as it started
/// (`docs/reference-selection.md`, 「What an organisation hands its members」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformMode {
  /// No console stands: no layer is judged, and every layer is read.
  Standalone,
  /// The console stands: a layer is read only where the account service answers that it is.
  Console,
}

/// The account service as the platform mode judges by it, the one place a layer's reading is decided. In standalone
/// mode every layer is read and the service is not asked; in console mode a layer is read only where the service is
/// named with a credential and answers that it is, and every other case reads it not. A subject's placement is the
/// service's where one is named, and none where none is.
pub struct Judged {
  mode: PlatformMode,
  service: Option<HttpAccounts>,
}

impl Judged {
  pub fn new(mode: PlatformMode, service: Option<HttpAccounts>) -> Self {
    Self { mode, service }
  }
}

impl Accounts for Judged {
  fn placement<'a>(&'a self, subject: &'a Subject) -> BoxFuture<'a, Answer<Option<Placement>>> {
    Box::pin(async move {
      match &self.service {
        Some(service) => service.placement(subject).await,
        None => Ok(None),
      }
    })
  }

  fn reads<'a>(&'a self, subject: &'a Subject, layer: &'a str) -> BoxFuture<'a, Answer<bool>> {
    Box::pin(async move {
      match (self.mode, &self.service) {
        (PlatformMode::Standalone, _) => Ok(true),
        (PlatformMode::Console, Some(service)) if service.caller.holds_credential() => {
          service.reads(subject, layer).await
        }
        (PlatformMode::Console, _) => Ok(false),
      }
    })
  }
}

#[derive(Deserialize)]
struct Resolved {
  #[serde(default)]
  value: Option<serde_json::Value>,
}

/// The company and the path down to the subject, as both the person's and the unit's route answer them.
#[derive(Deserialize)]
struct Standing {
  company: OrgUnit,
  path: Vec<OrgUnit>,
}

#[derive(Deserialize)]
struct Post {
  path: Vec<OrgUnit>,
}

#[derive(Deserialize)]
struct Posts {
  posts: Vec<Post>,
}

/// The account service over HTTP. A layer reads only where the service resolves its kind for the subject to true:
/// a kind or a subject the service does not hold, or an answer carrying no flag, reads it not.
#[derive(Clone, Debug)]
pub struct HttpAccounts {
  caller: Caller,
}

impl HttpAccounts {
  pub fn new(peer: Peer) -> Self {
    Self {
      caller: Caller::new("the account service", peer),
    }
  }
}

impl HttpAccounts {
  /// Whether the unit `key` belongs to holds `relation` on `object` (`POST /callers/check`), and which unit it is.
  pub async fn check_caller(&self, key: &str, relation: &str, object: &str) -> Answer<Verdict> {
    self
      .caller
      .post(
        "whether a caller holds a relation",
        &["callers", "check"],
        &json!({ "key": key, "relation": relation, "object": object }),
      )
      .await
  }

  /// The whole list of relations the gate's design holds, declared under the gate's key (`PUT
  /// /relations/designed`), replacing what it declared before.
  pub async fn declare(&self, lines: &[Designed]) -> Answer<()> {
    self
      .caller
      .key_only()
      .done(
        "the gate's declared relations",
        Method::PUT,
        &["relations", "designed"],
        &json!({ "relations": lines }),
      )
      .await
  }
}

impl Accounts for HttpAccounts {
  fn placement<'a>(&'a self, subject: &'a Subject) -> BoxFuture<'a, Answer<Option<Placement>>> {
    Box::pin(async move {
      Ok(match subject {
        Subject::Person(user) => {
          let user = user.to_string();
          let Some(standing) = self
            .caller
            .get_or_nothing::<Standing>("a person's unit", &["users", &user, "unit"], &[])
            .await?
          else {
            return Ok(None);
          };
          let posts: Posts = self
            .caller
            .get_with("a person's posts", &["users", &user, "posts"], &[], &[("Owner-Key", &user)])
            .await?;

          Some(Placement {
            company: standing.company,
            path: standing.path,
            posts: posts.posts.into_iter().map(|post| post.path).collect(),
          })
        }
        // A unit holds no posts: its own standing is the path from its company down to it.
        Subject::Unit(unit) => {
          let unit = unit.to_string();
          self
            .caller
            .get_or_nothing::<Standing>("a unit's standing", &["units", &unit], &[])
            .await?
            .map(|standing| Placement {
              company: standing.company,
              path: standing.path,
              posts: vec![],
            })
        }
      })
    })
  }

  fn reads<'a>(&'a self, subject: &'a Subject, layer: &'a str) -> BoxFuture<'a, Answer<bool>> {
    Box::pin(async move {
      let (key, number) = subject.asked();
      let resolved = self
        .caller
        .get_or_nothing::<Resolved>(
          "whether a layer is read",
          &["chain", "kinds", layer, "resolve"],
          &[(key, &number)],
        )
        .await?;

      Ok(
        resolved
          .and_then(|resolved| resolved.value)
          .and_then(|value| value.as_bool())
          .unwrap_or(false),
      )
    })
  }
}
