//! The platform mode the service reads from its data root's `env/platform-mode` as it starts: the bare word, and
//! console mode for every file that names neither.

use std::path::Path;

use bmo_app_testing::platform_mode_step;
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

/// A deployment writes the mode the install input declares by default, `console`, where the data root holds no
/// word for it, so no unit starts on a value nobody wrote; a word written there is left as it stands.
#[test]
fn a_deployment_writes_the_declared_mode_where_none_stands_and_keeps_a_written_one() {
  platform_mode_step(
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/testbed.toml")),
    platform_mode,
    PlatformMode::Console,
    PlatformMode::Standalone,
  );
}
