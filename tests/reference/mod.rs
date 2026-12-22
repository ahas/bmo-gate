//! The reference road's tests: a turn's reference composed against a stand-in brain and receiver on a scratch
//! database of the test's own; the memories entry; the woken rows; and the brain's index.

pub(crate) mod fakes;

mod index;
mod memories;
mod organisation;
mod road;
mod shared;
mod situation;

use std::sync::Arc;

use gate_reference::Reference;
use gate_stages::{Reading, Stages};

use crate::reference::fakes::{FakeAccounts, FakeBrain, FakeReceiver};
use crate::support::fake_agency::{CHAT_AGENT_OWNER, FakeAgency, filed_under_account};
use crate::support::scratch::Scratch;

/// A migrated store, the stand-ins, a folder of the test's own for the shipped pieces, and the reference road over
/// them.
pub struct Ground {
  _scratch: Scratch,
  pub brain: Arc<FakeBrain>,
  pub accounts: Arc<FakeAccounts>,
  pub receiver: Arc<FakeReceiver>,
  pub agency: Arc<FakeAgency>,
  pub reference: Reference,
}

pub async fn ground(test: &str) -> Ground {
  let scratch = Scratch::new().await;
  let agency = Arc::new(FakeAgency::default());
  agency
    .supervisors
    .lock()
    .unwrap()
    .insert("the-chat-agent".to_owned(), filed_under_account(CHAT_AGENT_OWNER));

  let shipped = std::env::temp_dir().join(format!("gate-reference-{}-{test}", std::process::id()));

  std::fs::create_dir_all(&shipped).unwrap();

  let stages = Arc::new(Stages::new(scratch.db().clone(), agency.clone(), Reading::default()));
  let brain = Arc::new(FakeBrain::default());
  let receiver = Arc::new(FakeReceiver::default());
  let accounts = Arc::new(FakeAccounts::default());
  let reference = Reference {
    stages,
    brain: brain.clone(),
    accounts: accounts.clone(),
    receiver: receiver.clone(),
    shipped: Some(shipped),
  };

  Ground {
    _scratch: scratch,
    brain,
    accounts,
    receiver,
    agency,
    reference,
  }
}
