//! Checks of the repository's layout the testbed does not make: its one manifest at the root, no directory named
//! after its parent, and where tests stand. Its dependencies, its Korean and its personal data are held by the
//! testbed's own checks, which the declaration enables.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// File names that declare a package or a project to some other build tool.
const OTHER_MANIFESTS: [&str; 12] = [
  "package.json",
  "bun.lock",
  "bun.lockb",
  "deno.json",
  "pnpm-workspace.yaml",
  "pyproject.toml",
  "setup.py",
  "go.mod",
  "Gemfile",
  "pom.xml",
  "build.gradle",
  "Makefile",
];

/// Every file git tracks or would track: the committed ones and the new ones it does not ignore.
fn tracked_files() -> Vec<String> {
  let output = Command::new("git")
    .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
    .current_dir(ROOT)
    .output()
    .expect("git ls-files runs");
  assert!(
    output.status.success(),
    "git ls-files failed: {}",
    String::from_utf8_lossy(&output.stderr)
  );
  let mut files: Vec<String> = String::from_utf8(output.stdout)
    .expect("tracked paths are UTF-8")
    .split('\0')
    .filter(|path| !path.is_empty())
    .filter(|path| Path::new(ROOT).join(path).is_file())
    .map(str::to_owned)
    .collect();
  files.sort();
  files.dedup();
  files
}

/// The text of a tracked file, or nothing when it is gone from the work tree or is not UTF-8 text.
fn text_of(path: &str) -> Option<String> {
  match fs::read(Path::new(ROOT).join(path)) {
    Ok(bytes) => String::from_utf8(bytes).ok(),
    Err(error) if error.kind() == ErrorKind::NotFound => None,
    Err(error) => panic!("{path} is unreadable: {error}"),
  }
}

fn tracked_texts() -> Vec<(String, String)> {
  tracked_files()
    .into_iter()
    .filter_map(|path| text_of(&path).map(|text| (path, text)))
    .collect()
}

fn file_name(path: &str) -> &str {
  Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

/// Whether a file outside `tests/` is a test by its own name: a Bun or Node test file, or a Python one.
fn is_test_file_by_name(path: &str) -> bool {
  let name = file_name(path);
  name.contains(".test.")
    || name.contains(".spec.")
    || (name.starts_with("test_") && name.ends_with(".py"))
    || name.ends_with("_test.py")
}

/// Whether Rust source holds a test or a test module of its own.
fn holds_rust_test(text: &str) -> bool {
  text
    .lines()
    .map(str::trim_start)
    .any(|line| line.starts_with("#[cfg(test)]") || line.starts_with("#[test]"))
}

#[test]
fn only_the_cargo_manifest_at_the_root() {
  let found: Vec<String> = fs::read_dir(ROOT)
    .expect("the repository root is readable")
    .map(|entry| entry.expect("a root entry is readable").file_name().to_string_lossy().into_owned())
    .filter(|name| OTHER_MANIFESTS.contains(&name.as_str()))
    .collect();
  assert!(found.is_empty(), "the root holds {found:?}; only the Cargo manifest belongs there");
}

#[test]
fn no_directory_is_named_after_its_parent() {
  let twins: Vec<String> = tracked_files()
    .into_iter()
    .filter(|path| {
      let parts: Vec<Component> = Path::new(path).components().collect();
      parts.windows(2).take(parts.len().saturating_sub(2)).any(|pair| pair[0] == pair[1])
    })
    .collect();
  assert!(twins.is_empty(), "these paths repeat a directory inside itself: {twins:?}");
}

#[test]
fn tests_stand_only_in_tests() {
  let outside: Vec<String> = tracked_texts()
    .into_iter()
    .filter(|(path, _)| !path.starts_with("tests/"))
    .filter(|(path, text)| is_test_file_by_name(path) || (path.ends_with(".rs") && holds_rust_test(text)))
    .map(|(path, _)| path)
    .collect();
  assert!(outside.is_empty(), "tests outside tests/: {outside:?}");
}
