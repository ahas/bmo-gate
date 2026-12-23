//! A turn's reference on the road: the room's due memories, the heads of the speakers' sheets, the holders' sheet of
//! what a holder left in the agent's brain and the rows the turn's events wake, held to the turn's total, with no
//! model asked.

use gate_policy::reference::REFERENCE;
use gate_ports::audience::Audience;
use gate_ports::brain::{Event, HeldRow, Instruction, InstructionAsk, Sheet};
use gate_reference::holders::SHEET_PATH;
use gate_reference::road::{Turn, handed, held_sheet};
use gate_reference::{Entry, SituationTurn, Source};

use super::{Ground, ground};
use crate::reference::fakes::{held_row, memory};

fn turn() -> Turn {
  Turn {
    chat_id: 7,
    message_id: Some(9),
    lines: vec![],
    speaker_ids: vec![5, 5],
    agent: "the-chat-agent".into(),
    audience: Audience::Internal,
    situation: None,
  }
}

// A room's memories: errands whose event came at different moments, one more of them than the due count, and rows
// waiting on nothing.
fn furnish_memories(ground: &Ground) {
  let mut rows: Vec<_> = (0..=REFERENCE.due as i64)
    .map(|at| {
      let mut row = memory(40 + at, "promise", "", "Tell them once the job ends.");

      row.event_met_at = Some(100 + at);
      row
    })
    .collect();

  rows.extend((51..=54).map(|id| memory(id, "followup", "", &format!("Follow up on matter {id}."))));
  *ground.brain.standing.lock().unwrap() = rows;
}

// The numbers of the rows an entry carries, in its order.
fn carried(entry: &Entry) -> Vec<i64> {
  entry
    .text
    .lines()
    .filter_map(|line| line.strip_prefix("- #"))
    .filter_map(|line| line.split_whitespace().next())
    .filter_map(|id| id.parse().ok())
    .collect()
}

fn memories_of(entries: &[Entry]) -> Option<&Entry> {
  entries.iter().find(|entry| entry.path == "memories/7")
}

// The holders' sheet a turn was handed.
fn holders_sheet(entries: &[Entry]) -> &Entry {
  entries
    .iter()
    .find(|entry| entry.path == SHEET_PATH)
    .expect("a turn is handed the holders' sheet")
}

// The holder and row number each line of a sheet names, in the order they stand.
fn held_marks(text: &str) -> Vec<String> {
  text
    .lines()
    .skip(1)
    .filter_map(|line| line.strip_prefix("- ["))
    .filter_map(|line| line.split_once("] ").map(|(mark, _)| mark.to_owned()))
    .collect()
}

#[tokio::test]
async fn a_turn_carries_its_due_memories_the_speakers_sheet_head_and_the_woken_rows_and_asks_no_model() {
  let ground = ground("core").await;

  furnish_memories(&ground);
  ground.brain.sheets.lock().unwrap().push(long_sheet(5, 30));
  ground
    .brain
    .woken
    .lock()
    .unwrap()
    .push(memory(1, "situation", "on-deploy", "watch the deploy"));

  let woken = Turn {
    situation: Some(SituationTurn {
      chat_id: 7,
      agent: "the-chat-agent".into(),
      events: vec![Event {
        kind: "job-done".into(),
        item: Some(3),
      }],
    }),
    ..turn()
  };
  let entries = handed(&ground.reference, &woken).await;
  let due = REFERENCE.due as i64;

  assert_eq!(
    entries.iter().map(|entry| (entry.path.as_str(), entry.source)).collect::<Vec<_>>(),
    [
      ("memories/7", Source::Memory),
      ("rooms/7/people/5/sheet.md", Source::Person),
      ("situation-rule/on-deploy", Source::Situation),
    ]
  );

  let memories = memories_of(&entries).unwrap();

  assert_eq!(carried(memories), (1..=due).rev().map(|at| 40 + at).collect::<Vec<_>>());
  assert!(
    memories
      .text
      .contains(&format!("{} open items, due now or bearing on this turn", due + 5))
  );
  assert!(
    memories
      .text
      .ends_with("- … 5 more open here, not carried this turn: brain_list with chat 7")
  );

  let head = entries.iter().find(|entry| entry.path == "rooms/7/people/5/sheet.md").unwrap();

  assert_eq!(head.text.lines().count(), REFERENCE.sheet_lines);
  assert_eq!(head.text.lines().next(), Some("- [#1 since 2026-01-02] Fact 1."));
}

#[tokio::test]
async fn nothing_due_carries_no_memories_entry() {
  let quiet = ground("memories-none").await;

  quiet.brain.standing.lock().unwrap().push(memory(51, "followup", "", "Follow up."));

  assert!(memories_of(&handed(&quiet.reference, &turn()).await).is_none());
}

#[test]
fn a_sheet_over_its_ceiling_keeps_its_lines_from_the_top() {
  let line = |at: usize| format!("- [#{at} since 2026-01-02] {}", "x".repeat(990));
  let text = (1..=40).map(line).collect::<Vec<_>>().join("\n");
  let held = held_sheet(&text);
  let lines: Vec<&str> = held.split('\n').collect();

  assert!(held.chars().count() <= REFERENCE.sheet_chars);
  assert_eq!(lines[0], line(1));
  assert_eq!(*lines.last().unwrap(), line(lines.len()));
  assert!(held.chars().count() + line(lines.len() + 1).chars().count() + 1 > REFERENCE.sheet_chars);
  assert_eq!(held_sheet("- [#1 since 2026-01-02] Short.\n"), "- [#1 since 2026-01-02] Short.");
  assert_eq!(held_sheet(&"x".repeat(REFERENCE.sheet_chars + 1)), "");
}

#[tokio::test]
async fn a_turn_is_handed_a_held_row_whose_words_say_nothing_of_the_turn() {
  let ground = ground("holders-beside-sheets").await;

  furnish_memories(&ground);
  ground.brain.sheets.lock().unwrap().push(long_sheet(5, 30));
  ground.brain.held_rows.lock().unwrap().push(held_row(
    900,
    "holder-a",
    "rule-1",
    "Say nothing of a deploy before its notice.",
  ));

  let entries = handed(&ground.reference, &turn()).await;

  assert_eq!(
    entries.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(),
    ["memories/7", "rooms/7/people/5/sheet.md", SHEET_PATH]
  );

  let held = holders_sheet(&entries);

  assert_eq!(held.source, Source::Memory);
  assert_eq!(
    held.text.lines().skip(1).collect::<Vec<_>>(),
    ["- [holder-a #900] Say nothing of a deploy before its notice."]
  );
}

// The rows recorded as handed out once the record made behind the turn has landed, waited for a bounded while.
async fn recorded_hand_out(ground: &Ground) -> Vec<i64> {
  for _ in 0..200 {
    let recorded = ground.brain.handed_out.lock().unwrap().first().cloned();

    if let Some((_, ids)) = recorded {
      return ids;
    }

    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
  }

  panic!("no hand-out was recorded behind the turn");
}

#[tokio::test]
async fn the_rows_a_turn_carries_are_recorded_as_handed_out_and_no_others() {
  let ground = ground("handed-out").await;

  furnish_memories(&ground);

  let entries = handed(&ground.reference, &turn()).await;
  let carried_rows = carried(memories_of(&entries).expect("the turn carries the room's memories"));

  assert_eq!(recorded_hand_out(&ground).await, carried_rows);
  assert_eq!(ground.brain.handed_out.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn held_rows_stand_on_a_turn_that_holds_nothing_else() {
  let quiet = ground("holders-alone").await;

  quiet.brain.held_rows.lock().unwrap().push(held_row(
    901,
    "holder-a",
    "rule-1",
    "Answer in the room's own language.",
  ));

  let entries = handed(&quiet.reference, &turn()).await;

  assert_eq!(entries.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(), [SHEET_PATH]);
}

#[tokio::test]
async fn the_holders_sheet_leaves_out_a_row_that_does_not_fit_whole() {
  let ground = ground("holders-ceiling").await;
  let over = format!("{}ends.", "longw".repeat(REFERENCE.holder_chars / 2));

  ground.brain.held_rows.lock().unwrap().extend([
    held_row(910, "holder-a", "rule-1", "One short standing rule."),
    held_row(911, "holder-b", "rule-1", &over),
  ]);

  let handed = handed(&ground.reference, &turn()).await;
  let held = holders_sheet(&handed);
  let lines: Vec<&str> = held.text.lines().collect();

  assert_eq!(lines.len(), 2, "only the row that fits stands, and stands whole");
  assert_eq!(lines[1], "- [holder-a #910] One short standing rule.");
  assert!(!held.text.contains("longw"), "a row over the ceiling is not cut in half");
  assert!(held.text.chars().count() <= REFERENCE.holder_chars);
}

#[tokio::test]
async fn the_holders_sheet_takes_a_row_of_every_holder_before_one_holders_further_rows() {
  let ground = ground("holders-rounds").await;
  let long = "w".repeat(REFERENCE.holder_chars / 10);

  ground
    .brain
    .held_rows
    .lock()
    .unwrap()
    .extend((940..960).map(|id| held_row(id, "holder-a", "rule", &long)));
  ground.brain.held_rows.lock().unwrap().push(held_row(990, "holder-z", "rule", &long));

  let handed = handed(&ground.reference, &turn()).await;
  let held = holders_sheet(&handed);
  let mut expected: Vec<String> = (940..948).map(|id| format!("holder-a #{id}")).collect();

  expected.push("holder-z #990".into());

  assert_eq!(held_marks(&held.text), expected);
  assert!(held.text.chars().count() <= REFERENCE.holder_chars);
}

#[tokio::test]
async fn the_holders_sheet_orders_its_rows_by_holder_then_key_then_number() {
  let ground = ground("holders-order").await;

  ground.brain.held_rows.lock().unwrap().extend([
    held_row(930, "holder-b", "alpha", "The second holder's rule."),
    held_row(921, "holder-a", "beta", "The first holder's other rule."),
    held_row(920, "holder-a", "alpha", "The first holder's rule."),
    held_row(911, "holder-a", "alpha", "The first holder's first rule."),
  ]);

  assert_eq!(
    held_marks(&holders_sheet(&handed(&ground.reference, &turn()).await).text),
    ["holder-a #911", "holder-a #920", "holder-a #921", "holder-b #930"]
  );
}

// A room turn that says something, with a row a holder left and one recall picks from those it holds.
fn spoken(ground: &Ground) -> Turn {
  ground.brain.held_rows.lock().unwrap().extend([
    held_row(960, "holder-a", "deploy", "Say nothing of a deploy before its notice."),
    held_row(961, "holder-a", "mail", "Send mail from the shared box."),
  ]);

  Turn {
    lines: vec!["When is it out?".into(), "Deploy it today.".into()],
    ..turn()
  }
}

fn instruction(id: i64, kind: &str, holder: Option<&str>, text: &str) -> Instruction {
  Instruction {
    id,
    kind: kind.into(),
    holder: holder.map(str::to_owned),
    text: text.into(),
  }
}

#[tokio::test]
async fn a_room_turn_is_handed_the_instructions_recall_picks_for_its_words_and_no_others() {
  let ground = ground("instructions").await;
  let turn = spoken(&ground);

  ground.brain.instructions.lock().unwrap().extend([
    instruction(970, "rule", None, "Deploys wait for the evening."),
    instruction(960, "fact", Some("holder-a"), "Say nothing of a deploy before its notice."),
  ]);

  let entries = handed(&ground.reference, &turn).await;

  assert_eq!(
    entries
      .iter()
      .map(|entry| (entry.path.as_str(), entry.text.as_str(), entry.source))
      .collect::<Vec<_>>(),
    [
      (
        "holders/960.md",
        "- [holder-a #960] Say nothing of a deploy before its notice.",
        Source::Memory
      ),
      ("holders/970.md", "- [rule #970] Deploys wait for the evening.", Source::Situation),
    ]
  );
  assert_eq!(
    *ground.brain.recalls.lock().unwrap(),
    [InstructionAsk {
      chat: 7,
      speakers: vec![5],
      words: "When is it out?\nDeploy it today.".into(),
      budget_tokens: REFERENCE.holder_chars,
    }]
  );
  assert_eq!(recorded_hand_out(&ground).await, [960, 970]);
}

#[tokio::test]
async fn a_turn_whose_recall_fails_is_handed_every_held_row() {
  let ground = ground("instructions-down").await;
  let turn = spoken(&ground);

  *ground.brain.recall_down.lock().unwrap() = true;

  let entries = handed(&ground.reference, &turn).await;

  assert_eq!(held_marks(&holders_sheet(&entries).text), ["holder-a #960", "holder-a #961"]);
}

#[tokio::test]
async fn the_rules_of_a_room_push_no_held_instruction_over_the_ceiling() {
  let ground = ground("instructions-ceiling").await;
  let turn = spoken(&ground);
  let long = "w".repeat(REFERENCE.holder_chars / 3);

  ground.brain.instructions.lock().unwrap().extend([
    instruction(980, "situation", None, &long),
    instruction(981, "situation", None, &long),
    instruction(982, "fact", Some("holder-a"), &long),
  ]);

  let paths: Vec<String> =
    handed(&ground.reference, &turn).await.into_iter().map(|entry| entry.path).collect();

  assert_eq!(paths, ["holders/982.md", "holders/980.md"]);
}

// A held row its holder declared on these nodes.
fn declared(id: i64, nodes: &[i64]) -> HeldRow {
  HeldRow {
    nodes: nodes.to_vec(),
    ..held_row(id, "holder-a", "rule", "A rule.")
  }
}

#[tokio::test]
async fn a_session_s_launch_leaves_out_the_declared_rows_that_need_not_always_stand() {
  let ground = ground("launch").await;
  let launch = Turn {
    chat_id: 0,
    speaker_ids: vec![],
    ..turn()
  };

  *ground.brain.always.lock().unwrap() = Some(1);
  ground.brain.held_rows.lock().unwrap().extend([
    declared(990, &[]),
    declared(991, &[2]),
    declared(992, &[2, 1]),
  ]);

  let marks = held_marks(&holders_sheet(&handed(&ground.reference, &launch).await).text);

  assert_eq!(marks, ["holder-a #990", "holder-a #992"]);

  // A job's launch says its instruction's lines, and a room turn's sheet is left whole.
  let job = Turn {
    lines: vec!["Do the work.".into()],
    ..launch
  };

  assert_eq!(held_marks(&holders_sheet(&handed(&ground.reference, &job).await).text).len(), 3);
  assert_eq!(held_marks(&holders_sheet(&handed(&ground.reference, &turn()).await).text).len(), 3);

  *ground.brain.always_down.lock().unwrap() = true;

  let launch = Turn {
    lines: vec![],
    ..job
  };

  assert_eq!(held_marks(&holders_sheet(&handed(&ground.reference, &launch).await).text).len(), 3);
}

// A speaker's sheet of so many facts, one line each.
fn long_sheet(person: i64, facts: usize) -> Sheet {
  Sheet {
    person,
    path: format!("rooms/7/people/{person}/sheet.md"),
    text: (1..=facts)
      .map(|at| format!("- [#{at} since 2026-01-02] Fact {at}."))
      .collect::<Vec<_>>()
      .join("\n"),
  }
}
