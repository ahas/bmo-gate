//! What a partner shares (`docs/reference-selection.md`, 「What a partner shares」): the speakers' sheets and the
//! index's `shared` group come from the partners the agency names alone, and a partner that cannot be read takes
//! nothing else with it.

use gate_ports::agency::Partner;
use gate_ports::audience::Audience;
use gate_ports::brain::{BrainKey, SharedRow, Sheet};
use gate_reference::Reading;
use gate_reference::index::{entries, piece, search};
use gate_reference::road::{Turn, handed};

use super::{Ground, ground};
use crate::support::fake_agency::CHAT_AGENT_OWNER;

fn turn() -> Turn {
  Turn {
    chat_id: 7,
    message_id: None,
    speaker_ids: vec![5],
    agent: "the-chat-agent".into(),
    audience: Audience::Internal,
    situation: None,
  }
}

// Three other agents' brains holding the same sort of thing, `partner-a` and `partner-b` named by the agency
// where `paired`, and `stranger` never.
fn furnish(ground: &Ground, paired: bool) {
  for name in ["partner-a", "partner-b", "stranger"] {
    let key = BrainKey::owned(name, CHAT_AGENT_OWNER);
    let line = format!("- [#9 since 2026-01-02] Known by {name}.");

    ground.brain.shared_sheets.lock().unwrap().insert((key.clone(), 5), line);
    ground.brain.shared_rows.lock().unwrap().insert(
      key,
      vec![SharedRow {
        id: if name == "partner-a" { 1 } else { 2 },
        text: format!("How {name} deploys."),
        condition: None,
        changed_at: 0,
      }],
    );
  }

  ground.brain.sheets.lock().unwrap().push(Sheet {
    person: 5,
    path: "rooms/7/people/5/sheet.md".into(),
    text: "- [#1 since 2026-01-02] Known by itself.".into(),
  });

  if paired {
    let partners = ["partner-a", "partner-b"].map(|name| Partner {
      name: name.into(),
      owner_account: CHAT_AGENT_OWNER,
    });

    ground.agency.shares.lock().unwrap().insert("the-chat-agent".into(), partners.to_vec());
  }
}

async fn sheet_paths(ground: &Ground) -> Vec<String> {
  handed(&ground.reference, &turn()).await.into_iter().map(|entry| entry.path).collect()
}

async fn shared_group(ground: &Ground) -> Vec<String> {
  let reading: Reading = ground.reference.reading("the-chat-agent").await.unwrap();
  let group = entries(&ground.reference, &reading, 7, "shared", None).await.unwrap();

  group.into_iter().map(|entry| entry.path).collect()
}

#[tokio::test]
async fn an_agent_paired_with_nobody_is_handed_nothing_of_another() {
  let ground = ground("shared-none", |_| None).await;

  furnish(&ground, false);

  assert_eq!(sheet_paths(&ground).await, ["rooms/7/people/5/sheet.md"]);
  assert!(shared_group(&ground).await.is_empty());
}

#[tokio::test]
async fn the_named_partners_alone_are_read_and_one_that_fails_takes_nothing_else_with_it() {
  let ground = ground("shared-named", |_| None).await;

  furnish(&ground, true);

  assert_eq!(
    sheet_paths(&ground).await,
    [
      "rooms/7/people/5/sheet.md",
      "rooms/7/people/5/shared/partner-a.md",
      "rooms/7/people/5/shared/partner-b.md",
    ]
  );
  assert_eq!(shared_group(&ground).await, ["shared/partner-a/1", "shared/partner-b/2"]);

  let reading = ground.reference.reading("the-chat-agent").await.unwrap();
  let read = piece(&ground.reference, &reading, 7, "shared", "shared-1", None, None).await.unwrap();

  assert!(read.text.ends_with("How partner-a deploys."), "{}", read.text);

  ground
    .brain
    .shared_down
    .lock()
    .unwrap()
    .push(BrainKey::owned("partner-a", CHAT_AGENT_OWNER));

  assert_eq!(
    sheet_paths(&ground).await,
    ["rooms/7/people/5/sheet.md", "rooms/7/people/5/shared/partner-b.md"]
  );
  assert_eq!(shared_group(&ground).await, ["shared/partner-b/2"]);
}

#[tokio::test]
async fn a_read_of_another_room_asks_partners_for_nothing_of_any_room() {
  let ground = ground("shared-elsewhere", |_| None).await;

  furnish(&ground, true);

  let mut reading = ground.reference.reading("the-chat-agent").await.unwrap();

  reading.elsewhere = true;
  entries(&ground.reference, &reading, 7, "shared", None).await.unwrap();
  piece(&ground.reference, &reading, 7, "shared", "shared-1", None, None).await.unwrap();
  search(&ground.reference, &reading, 7, "deploys", 8, None).await.unwrap();

  let asked = ground.brain.shared_rooms_asked.lock().unwrap().clone();

  assert!(!asked.is_empty() && asked.iter().all(Option::is_none), "{asked:?}");
}

#[tokio::test]
async fn shares_the_agency_cannot_answer_leave_the_agents_own_reference_whole() {
  let ground = ground("shared-agency-down", |_| None).await;

  furnish(&ground, true);
  *ground.agency.shares_down.lock().unwrap() = true;

  assert_eq!(sheet_paths(&ground).await, ["rooms/7/people/5/sheet.md"]);
  assert!(shared_group(&ground).await.is_empty());
}
