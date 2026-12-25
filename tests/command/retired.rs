//! A table a release no longer reads taken out of a deployed settings file.

use gate_command::retired::drop_settings;

#[test]
fn the_named_table_leaves_the_file_and_every_other_line_stands() {
  let folder = tempfile::tempdir().unwrap();
  let at = folder.path().join("settings.toml");
  let kept = "listen = \"[::1]:9\" # ours\n\n[agency]\naddress = \"http://[::1]:7\"\n";
  std::fs::write(&at, format!("{kept}\n[retired]\naddress = \"http://[::1]:8\"\n")).unwrap();

  drop_settings(&at, &["retired".to_owned()]).unwrap();

  assert_eq!(std::fs::read_to_string(&at).unwrap(), kept);
  assert_eq!(drop_settings(&at, &["retired".to_owned()]), Ok(vec![]), "nothing left to drop");
}
