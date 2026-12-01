//! What an organisation hands its members (`docs/reference-selection.md`, 「What an organisation hands its
//! members」): the org sheet a turn carries, held to its ceiling, and the index's `organisation` group, read for the
//! supervisor's subject alone and for the room's audience, with the platform's base the farthest unit, and each
//! shared layer read where that subject's delegation chain lets them read it; and nothing at all read for a
//! supervisor filed under nobody.

use gate_policy::reference::REFERENCE;
use gate_ports::accounts::{BASE_LAYER, OrgUnit, Placement, Subject};
use gate_ports::agency::Supervisor;
use gate_ports::audience::Audience;
use gate_ports::brain::{OrgMemory, OrgTopic};
use gate_reference::Reading;
use gate_reference::index::{Unanswered, entries, piece};
use gate_reference::organisation::SHEET_PATH;
use gate_reference::road::{Turn, handed};
use gate_reference::{Entry, Source, Untold};

use super::{Ground, ground};

const OWNER: i64 = 31;
const COMPANY: i64 = 1;
const TEAM: i64 = 3;
const POST: i64 = 4;

fn unit(id: i64, name: &str) -> OrgUnit {
  OrgUnit {
    id,
    name: name.into(),
  }
}

fn org_memory(id: i64, text: &str, importance: i64, topics: &[&str]) -> OrgMemory {
  OrgMemory {
    id,
    text: text.into(),
    importance,
    locked: false,
    internal_only: false,
    recall_condition: None,
    topics: topics.iter().map(|topic| (*topic).to_owned()).collect(),
    changed_at: 0,
    source_brain: None,
  }
}

fn topic(topic: &str, brain: i64, locked: bool, memories: Vec<OrgMemory>) -> OrgTopic {
  OrgTopic {
    topic: topic.into(),
    brain,
    locked,
    memories,
  }
}

// The owner's supervisor, its owner placed in a team under the company with a post in another team, each unit
// keeping an org brain numbered ten times its own: the company's word on the industry, its locked rule on
// photographs, the team's working hours standing in place of the company's, and a memory of no topic in the team.
fn furnish(ground: &Ground) {
  ground.agency.supervisors.lock().unwrap().insert(
    "the-chat-agent".into(),
    Supervisor {
      owner_account: Some(OWNER),
      owner_unit: None,
    },
  );
  ground.accounts.placements.lock().unwrap().insert(
    Subject::Person(OWNER),
    Placement {
      company: unit(COMPANY, "Company"),
      path: vec![unit(COMPANY, "Company"), unit(TEAM, "Team")],
      posts: vec![vec![unit(COMPANY, "Company"), unit(POST, "Post team")]],
    },
  );

  let mut brains = ground.brain.org_brains.lock().unwrap();

  for id in [COMPANY, TEAM, POST] {
    brains.insert((COMPANY, id), id * 10);
  }

  let mut photographs =
    org_memory(12, "Site photographs go to the company drive only.", 9, &["photographs"]);

  photographs.locked = true;
  *ground.brain.org_topics.lock().unwrap() = vec![
    topic("industry", 10, false, vec![org_memory(11, "The company builds.", 5, &["industry"])]),
    topic("photographs", 10, true, vec![photographs.clone()]),
    topic(
      "working-hours",
      30,
      false,
      vec![org_memory(31, "The team works 07:00 to 16:00.", 6, &["working-hours"])],
    ),
  ];

  let mut memories = ground.brain.org_memories.lock().unwrap();

  memories.insert(
    10,
    vec![
      org_memory(11, "The company builds.", 5, &["industry"]),
      photographs,
      org_memory(13, "The company works 08:30 to 17:30.", 6, &["working-hours"]),
    ],
  );

  let mut weekly = org_memory(32, "The weekly report is due on Friday.\nAt three.", 4, &[]);

  weekly.recall_condition = Some("a weekly report comes up".into());
  memories.insert(
    30,
    vec![org_memory(31, "The team works 07:00 to 16:00.", 6, &["working-hours"]), weekly],
  );
}

fn turn() -> Turn {
  Turn {
    chat_id: 7,
    message_id: None,
    speaker_ids: vec![],
    agent: "the-chat-agent".into(),
    audience: Audience::Internal,
    situation: None,
  }
}

// The unit's own supervisor: filed under the team and no account, so its organisation is the team and the company
// above it, and a unit holds no posts.
fn file_under_the_unit(ground: &Ground) {
  ground.agency.supervisors.lock().unwrap().insert(
    "the-unit-agent".into(),
    Supervisor {
      owner_account: None,
      owner_unit: Some(TEAM),
    },
  );
  ground.accounts.placements.lock().unwrap().insert(
    Subject::Unit(TEAM),
    Placement {
      company: unit(COMPANY, "Company"),
      path: vec![unit(COMPANY, "Company"), unit(TEAM, "Team")],
      posts: vec![],
    },
  );
}

// The reading of the named supervisor, whose brain and whose organisation the gate is to read.
async fn reading(ground: &Ground, agent: &str) -> Reading {
  ground.reference.reading(agent).await.expect("a filed supervisor")
}

fn unit_turn() -> Turn {
  Turn {
    agent: "the-unit-agent".into(),
    ..turn()
  }
}

fn org_sheet(entries: &[Entry]) -> Option<&Entry> {
  entries.iter().find(|entry| entry.path == SHEET_PATH)
}

#[tokio::test]
async fn a_turn_carries_the_org_sheet_of_the_owners_units_the_farthest_first() {
  let ground = ground("org-sheet", |_| None).await;

  furnish(&ground);

  let entries = handed(&ground.reference, &turn()).await;
  let sheet = org_sheet(&entries).expect("the org sheet");
  let lines: Vec<&str> = sheet.text.lines().collect();

  assert_eq!(sheet.source, Source::Memory);
  assert_eq!(
    &lines[1..],
    [
      "- [#11 Company · industry] The company builds.",
      "- [#12 Company · photographs · locked] Site photographs go to the company drive only.",
      "- [#31 Team · working-hours] The team works 07:00 to 16:00.",
    ]
  );
  // The post's unit off the home path is named first, then the company down to the home unit.
  assert_eq!(*ground.brain.org_topics_asked.lock().unwrap(), [(vec![40, 10, 30], Audience::Internal)]);
}

#[tokio::test]
async fn the_org_sheet_keeps_the_locked_and_the_nearer_lines_within_its_ceiling() {
  let ground = ground("org-ceiling", |_| None).await;

  furnish(&ground);

  let long = "word ".repeat(REFERENCE.organisation_chars / 10);
  {
    let mut topics = ground.brain.org_topics.lock().unwrap();

    topics[0].memories[0].text = long.clone();
    topics[2].memories[0].text = long;
  }

  let entries = handed(&ground.reference, &turn()).await;
  let sheet = org_sheet(&entries).expect("the org sheet");
  let ids: Vec<&str> =
    sheet.text.lines().skip(1).filter_map(|line| line.split_whitespace().nth(1)).collect();

  assert!(sheet.text.chars().count() <= REFERENCE.organisation_chars, "{}", sheet.text.len());
  // The company's long line gives way to the locked rule and the team's nearer one.
  assert_eq!(ids, ["[#12", "[#31"]);
}

#[tokio::test]
async fn the_organisation_group_lists_what_the_sheet_did_not_carry_less_what_another_unit_overrides() {
  let ground = ground("org-group", |_| None).await;

  furnish(&ground);

  let reading = reading(&ground, "the-chat-agent").await;
  let listed = entries(&ground.reference, &reading, 7, "organisation", Some(Audience::Internal))
    .await
    .unwrap();
  let slugs: Vec<&str> = listed.iter().map(|entry| entry.slug.as_str()).collect();

  // The company's working hours stand for nobody, the team's standing in their place; the sheet carried the rest.
  assert_eq!(slugs, ["org-32"]);
  assert_eq!(listed[0].holds, "Team: The weekly report is due on Friday.");
  assert_eq!(listed[0].read_when.as_deref(), Some("a weekly report comes up"));
  assert_eq!(listed[0].path, "organisation/3/32");

  let read =
    piece(&ground.reference, &reading, 7, "organisation", "org-32", None, Some(Audience::Internal))
      .await
      .unwrap();

  assert_eq!(read.text, "From Team:\n\nThe weekly report is due on Friday.\nAt three.");
}

#[tokio::test]
async fn a_supervisor_filed_under_a_unit_reads_that_unit_and_the_units_above_it() {
  let ground = ground("org-unit", |_| None).await;

  furnish(&ground);
  file_under_the_unit(&ground);

  let handed = handed(&ground.reference, &unit_turn()).await;
  let sheet = org_sheet(&handed).expect("the org sheet");

  assert_eq!(
    sheet.text.lines().skip(1).collect::<Vec<_>>(),
    [
      "- [#11 Company · industry] The company builds.",
      "- [#12 Company · photographs · locked] Site photographs go to the company drive only.",
      "- [#31 Team · working-hours] The team works 07:00 to 16:00.",
    ]
  );
  // The unit's own path, the company first: no post of any person's stands among its brains.
  assert_eq!(*ground.brain.org_topics_asked.lock().unwrap(), [(vec![10, 30], Audience::Internal)]);

  let unit_reading = reading(&ground, "the-unit-agent").await;
  let listed = entries(&ground.reference, &unit_reading, 7, "organisation", Some(Audience::Internal))
    .await
    .unwrap();

  assert_eq!(
    listed.iter().map(|entry| entry.slug.as_str()).collect::<Vec<_>>(),
    ["org-32"],
    "the team's untitled memory stands in its group"
  );
  assert_eq!(listed[0].path, "organisation/3/32");
}

#[tokio::test]
async fn a_supervisor_filed_under_nobody_is_read_from_no_brain_at_all() {
  let ground = ground("org-nobody", |_| None).await;

  furnish(&ground);
  ground.agency.supervisors.lock().unwrap().clear();

  assert!(matches!(ground.reference.reading("the-chat-agent").await, Err(Untold::Nobody)));

  let handed = handed(&ground.reference, &turn()).await;

  assert!(handed.is_empty(), "{handed:?}");
  assert!(ground.brain.read.lock().unwrap().is_empty(), "no brain is asked for it");
  assert!(ground.brain.org_topics_asked.lock().unwrap().is_empty());
  // Nothing is read, so whom the room calls for is never asked either.
  assert!(ground.receiver.audience_asked.lock().unwrap().is_empty());
}

// The company's locked rule on photographs and the team's weekly report marked internal-only.
fn keep_internal(ground: &Ground) {
  ground.brain.org_topics.lock().unwrap()[1].memories[0].internal_only = true;
  ground.brain.org_memories.lock().unwrap().get_mut(&30).unwrap()[1].internal_only = true;
}

#[tokio::test]
async fn an_external_turn_reads_what_stands_for_the_external_audience_less_the_internal_only() {
  let ground = ground("org-external-sheet", |_| None).await;

  furnish(&ground);
  keep_internal(&ground);

  let external = Turn {
    audience: Audience::External,
    ..turn()
  };
  let entries = handed(&ground.reference, &external).await;
  let sheet = org_sheet(&entries).expect("the org sheet");

  assert!(!sheet.text.contains("[#12 "), "{}", sheet.text);
  assert!(sheet.text.contains("[#11 "), "{}", sheet.text);
  assert_eq!(*ground.brain.org_topics_asked.lock().unwrap(), [(vec![40, 10, 30], Audience::External)]);
}

#[tokio::test]
async fn an_external_read_leaves_the_internal_only_org_memories_out_of_the_group_and_its_pieces() {
  let ground = ground("org-external-group", |_| None).await;

  furnish(&ground);
  keep_internal(&ground);

  let reading = reading(&ground, "the-chat-agent").await;
  let external = Some(Audience::External);

  assert!(
    entries(&ground.reference, &reading, 7, "organisation", external)
      .await
      .unwrap()
      .is_empty()
  );
  assert!(matches!(
    piece(&ground.reference, &reading, 7, "organisation", "org-32", None, external).await,
    Err(Unanswered::NoPiece)
  ));
}

#[tokio::test]
async fn a_read_naming_no_audience_asks_the_receiver_and_reads_external_where_it_cannot_say() {
  let ground = ground("org-room-audience", |_| None).await;

  furnish(&ground);
  keep_internal(&ground);
  ground.receiver.audiences.lock().unwrap().insert(7, Audience::Internal);

  let reading = reading(&ground, "the-chat-agent").await;
  let held = entries(&ground.reference, &reading, 7, "organisation", None).await.unwrap();

  assert_eq!(held.iter().map(|entry| entry.slug.as_str()).collect::<Vec<_>>(), ["org-32"]);

  // The receiver holds no room 8, so the read there is external.
  assert!(entries(&ground.reference, &reading, 8, "organisation", None).await.unwrap().is_empty());
  assert_eq!(
    *ground.receiver.audience_asked.lock().unwrap(),
    [(7, "the-chat-agent".to_owned()), (8, "the-chat-agent".to_owned())]
  );
  assert_eq!(
    ground
      .brain
      .org_topics_asked
      .lock()
      .unwrap()
      .iter()
      .map(|(_, audience)| *audience)
      .collect::<Vec<_>>(),
    [Audience::Internal, Audience::External]
  );
}

const BASE: i64 = 90;
const OWN_BRAIN: i64 = 5;

// The base beside the owner's units: its word on formatting, and a tip it raised from the supervisor's own brain.
fn furnish_base(ground: &Ground) {
  *ground.brain.base.lock().unwrap() = Some(BASE);
  ground.brain.org_topics.lock().unwrap().push(topic(
    "formatting",
    BASE,
    false,
    vec![org_memory(91, "Run the formatter before the linter.", 5, &["formatting"])],
  ));

  let mut raised = org_memory(92, "Read the whole log before retrying.", 5, &[]);

  raised.source_brain = Some(OWN_BRAIN);
  ground.brain.org_memories.lock().unwrap().insert(
    BASE,
    vec![
      org_memory(91, "Run the formatter before the linter.", 5, &["formatting"]),
      raised,
      org_memory(93, "Pin a library's exact version where its minor releases break.", 4, &[]),
    ],
  );
}

#[tokio::test]
async fn the_base_is_read_as_the_farthest_unit_less_what_it_raised_from_the_supervisors_own_brain() {
  let ground = ground("org-base", |_| None).await;

  furnish(&ground);
  furnish_base(&ground);

  let reading = reading(&ground, "the-chat-agent").await;

  ground.brain.ids.lock().unwrap().insert(reading.key.clone(), OWN_BRAIN);

  let entries_handed = handed(&ground.reference, &turn()).await;
  let sheet = org_sheet(&entries_handed).expect("the org sheet");

  assert!(
    sheet
      .text
      .lines()
      .any(|line| line
        == "- [#91 The platform's shared base · formatting] Run the formatter before the linter."),
    "{}",
    sheet.text
  );
  assert_eq!(
    ground.brain.org_topics_asked.lock().unwrap()[0],
    (vec![BASE, 40, 10, 30], Audience::Internal)
  );

  let listed = entries(&ground.reference, &reading, 7, "organisation", Some(Audience::Internal))
    .await
    .unwrap();
  let slugs: Vec<&str> = listed.iter().map(|entry| entry.slug.as_str()).collect();

  assert_eq!(slugs, ["org-93", "org-32"]);
  assert_eq!(listed[0].path, "organisation/platform/93");
  assert_eq!(
    listed[0].holds,
    "The platform's shared base: Pin a library's exact version where its minor releases break."
  );
}

#[tokio::test]
async fn the_subjects_chain_turns_the_base_or_the_org_brains_off() {
  let ground = ground("org-layers-off", |_| None).await;

  furnish(&ground);
  furnish_base(&ground);
  ground
    .accounts
    .layers_off
    .lock()
    .unwrap()
    .push((Subject::Person(OWNER), BASE_LAYER.into()));
  handed(&ground.reference, &turn()).await;
  assert_eq!(
    ground.brain.org_topics_asked.lock().unwrap().pop(),
    Some((vec![40, 10, 30], Audience::Internal))
  );

  *ground.accounts.layers_off.lock().unwrap() = vec![(Subject::Person(OWNER), "brain.organisation".into())];
  handed(&ground.reference, &turn()).await;
  assert_eq!(
    ground.brain.org_topics_asked.lock().unwrap().pop(),
    Some((vec![BASE], Audience::Internal))
  );
}

#[tokio::test]
async fn a_supervisor_filed_under_a_unit_reads_the_base_where_its_own_chain_leaves_it() {
  let ground = ground("org-unit-base", |_| None).await;

  furnish(&ground);
  furnish_base(&ground);
  file_under_the_unit(&ground);

  let entries_handed = handed(&ground.reference, &unit_turn()).await;

  assert!(org_sheet(&entries_handed).is_some(), "{entries_handed:?}");
  assert_eq!(
    ground.brain.org_topics_asked.lock().unwrap().as_slice(),
    [(vec![BASE, 10, 30], Audience::Internal)]
  );

  // The unit's own link of the kind, not the person's, decides whether the base stands.
  ground
    .accounts
    .layers_off
    .lock()
    .unwrap()
    .push((Subject::Unit(TEAM), BASE_LAYER.into()));
  ground.brain.org_topics_asked.lock().unwrap().clear();
  handed(&ground.reference, &unit_turn()).await;
  assert_eq!(
    ground.brain.org_topics_asked.lock().unwrap().as_slice(),
    [(vec![10, 30], Audience::Internal)]
  );
}
