//! The stages' tests: the translator, a document's translation and the records they read, each carried against a
//! stand-in agency on a scratch database of the test's own.

mod document_translation;
mod markdown;
mod markdown_shape;
mod records;
mod translator;

use std::sync::Arc;

use gate_stages::{Reading, Stages};

use crate::support::fake_agency::FakeAgency;
use crate::support::scratch::Scratch;

/// A migrated store, a stand-in for the agency, and the stages on them.
pub struct Ground {
  pub scratch: Scratch,
  pub agency: Arc<FakeAgency>,
  pub stages: Arc<Stages>,
}

pub async fn ground(test: &str, reading: Reading) -> Ground {
  let _ = test;
  let scratch = Scratch::new().await;
  let agency = Arc::new(FakeAgency::default());
  let stages = Arc::new(Stages::new(scratch.db().clone(), agency.clone(), reading));

  Ground {
    scratch,
    agency,
    stages,
  }
}
