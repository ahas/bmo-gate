//! The platform mode the service reads from its data root's `env/platform-mode` as it starts: the bare word, and
//! console mode for every file that names neither.

use gate_ports::accounts::PlatformMode;
use gate_server::settings::platform_mode;

/// A data root of the test's own, its `env/platform-mode` holding `word` where one is given.
fn data_root(test: &str, word: Option<&str>) -> tempfile::TempDir {
  let root = tempfile::Builder::new().prefix(&format!("gate-mode-{test}-")).tempdir().unwrap();

  std::fs::create_dir_all(root.path().join("env")).unwrap();
  if let Some(word) = word {
    std::fs::write(root.path().join("env/platform-mode"), word).unwrap();
  }
  root
}

#[test]
fn the_mode_is_the_bare_word_the_file_holds() {
  assert_eq!(
    platform_mode(data_root("standalone", Some("standalone\n")).path()),
    PlatformMode::Standalone
  );
  assert_eq!(platform_mode(data_root("console", Some(" console ")).path()), PlatformMode::Console);
}

#[test]
fn a_file_missing_empty_or_naming_another_word_is_console_mode() {
  for (test, word) in [
    ("missing", None),
    ("empty", Some("")),
    ("unknown", Some("personal")),
    ("cased", Some("Standalone")),
  ] {
    assert_eq!(platform_mode(data_root(test, word).path()), PlatformMode::Console, "{test}");
  }
}

/// The `platform-mode` step this repository's deployment runs before the flip, as its declaration carries it.
fn deploy_step() -> String {
  let declaration = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testbed.toml")).unwrap();
  let declared: toml::Value = toml::from_str(&declaration).unwrap();
  let steps = declared["deploy"]["step"].as_array().expect("the declaration's deploy steps");
  let step = steps
    .iter()
    .find(|step| step["id"].as_str() == Some("platform-mode"))
    .expect("the platform-mode step");
  assert_eq!(
    step["phase"].as_str(),
    Some("before-flip"),
    "written before any unit of the release starts"
  );
  step["command"].as_str().expect("the step's command").to_owned()
}

/// The step run over the data root `root`, as a deployment runs it.
fn deployed(root: &std::path::Path) {
  let ran = std::process::Command::new("sh")
    .arg("-c")
    .arg(deploy_step())
    .env("BMO_DATA_DIR", root)
    .stdin(std::process::Stdio::null())
    .status()
    .expect("the step runs");
  assert!(ran.success(), "the step ended {ran}");
}

/// A deployment writes the mode the install input declares by default, `console`, where the data root holds no
/// word for it, so no unit starts on a value nobody wrote; a word written there is left as it stands.
#[test]
fn a_deployment_writes_the_declared_mode_where_none_stands_and_keeps_a_written_one() {
  let scratch = tempfile::tempdir().unwrap();
  let root = scratch.path();
  let file = root.join("env/platform-mode");
  let _ = std::fs::remove_dir_all(root.join("env"));

  deployed(root);
  assert_eq!(std::fs::read_to_string(&file).unwrap(), "console\n", "a fresh data root");
  assert_eq!(platform_mode(root), PlatformMode::Console);

  std::fs::write(&file, " \n").unwrap();
  deployed(root);
  assert_eq!(std::fs::read_to_string(&file).unwrap(), "console\n", "a file holding no word");

  std::fs::write(&file, "standalone\n").unwrap();
  deployed(root);
  assert_eq!(std::fs::read_to_string(&file).unwrap(), "standalone\n", "a written word stands");
  assert_eq!(platform_mode(root), PlatformMode::Standalone);
  drop(scratch);
}
