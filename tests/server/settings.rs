//! What the service reads of a settings file: a table it does not know is passed over, any other gap or extra stops
//! the read.

use gate_server::settings::Settings;

const KEYS: &str = r#"listen = "[::1]:0"
address = "http://[::1]:0"
token_file = "gate.token"
database = "sqlite::memory:"
data_root = "/nowhere"
"#;

const UNITS: &str = r#"[agency]
address = "http://[::1]:1"
[brain]
address = "http://[::1]:2"
[receiver]
address = "http://[::1]:3"
"#;

fn read(text: &str) -> Result<Settings, String> {
  let folder = tempfile::tempdir().unwrap();
  let at = folder.path().join("settings.toml");
  std::fs::write(&at, text).unwrap();

  Settings::read(&at).map_err(|why| why.0)
}

#[test]
fn an_unknown_table_is_passed_over() {
  let settings = read(&format!("{KEYS}{UNITS}[unit-a]\naddress = \"http://[::1]:4\"\n")).unwrap();

  assert_eq!(settings.unread.keys().collect::<Vec<_>>(), ["unit-a"]);
}

#[test]
fn an_unknown_key_that_is_no_table_stops_the_read() {
  let why = read(&format!("{KEYS}listne = \"[::1]:4\"\n{UNITS}")).unwrap_err();

  assert!(why.contains("listne"), "{why}");
}

#[test]
fn a_missing_key_stops_the_read() {
  let why = read(&format!("{}{UNITS}", KEYS.replace("database = \"sqlite::memory:\"\n", ""))).unwrap_err();

  assert!(why.contains("database"), "{why}");
}
