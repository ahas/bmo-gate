//! The index's titles split into what an entry holds and when it is read (`docs/reference-selection.md`, 「The index
//! an agent reads」).

use gate_ports::brain::HeldRow;
use gate_reference::index::{piece, search, split_title};

use super::ground;
use crate::reference::fakes::held_row;

#[test]
fn a_title_is_split_where_it_says_when_it_is_needed() {
  assert_eq!(
    split_title("how a deploy goes; needed when a deploy is asked about"),
    ("how a deploy goes".to_owned(), Some("needed when a deploy is asked about".to_owned()))
  );
  assert_eq!(
    split_title("the office cat; consulted only when the cat comes up"),
    ("the office cat".to_owned(), Some("consulted only when the cat comes up".to_owned()))
  );
  assert_eq!(split_title("the office cat"), ("the office cat".to_owned(), None));
  assert_eq!(split_title("a list; of things"), ("a list; of things".to_owned(), None));
}

#[tokio::test]
async fn a_group_of_held_rows_is_read_as_one_piece_and_found_by_a_search() {
  let ground = ground("index-instructions").await;
  let rows: Vec<HeldRow> = vec![
    held_row(950, "holder-a", "projects", "The projects written in these rows."),
    held_row(951, "holder-a", "projects.one", "One: the first project."),
    held_row(960, "holder-b", "projects", "The second holder's projects."),
  ];

  ground.brain.held_rows.lock().unwrap().extend(rows);

  let reading = ground.reference.reading("the-chat-agent").await.unwrap();
  let read =
    |slug: &'static str| piece(&ground.reference, &reading, 7, "service-instructions", slug, None, None);

  assert_eq!(
    read("holder-a:projects").await.unwrap().text,
    "- [holder-a #950] The projects written in these rows.\n- [holder-a #951] One: the first project."
  );
  assert_eq!(
    read("holder-b:projects").await.unwrap().text,
    "- [holder-b #960] The second holder's projects."
  );

  let found = search(&ground.reference, &reading, 7, "written rows", 8, None).await.unwrap();

  assert_eq!(
    found.iter().map(|(group, entry)| (*group, entry.slug.as_str())).collect::<Vec<_>>(),
    [("service-instructions", "holder-a:projects")]
  );
}
