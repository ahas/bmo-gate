//! Each tool's manifest read as the tool host reads it: its folder's name, the protocol, the executable it runs,
//! its entries' schemas and manual standing beside it, and the deployment that places it.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn table(path: &Path) -> toml::Table {
  fs::read_to_string(path)
    .unwrap_or_else(|error| panic!("{} reads: {error}", path.display()))
    .parse()
    .unwrap_or_else(|error| panic!("{} is TOML: {error}", path.display()))
}

fn tools() -> Vec<PathBuf> {
  let mut found: Vec<PathBuf> = fs::read_dir(Path::new(ROOT).join("tools"))
    .expect("tools/ stands")
    .map(|entry| entry.expect("a tool folder reads").path())
    .filter(|path| path.is_dir())
    .collect();
  found.sort();
  found
}

fn strings(value: Option<&toml::Value>) -> Vec<String> {
  value
    .and_then(toml::Value::as_array)
    .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect())
    .unwrap_or_default()
}

fn declaration() -> toml::Table {
  table(&Path::new(ROOT).join("testbed.toml"))
}

#[test]
fn every_manifest_reads_as_the_tool_host_reads_it() {
  let binaries = strings(declaration()["build"].get("binaries"));

  for folder in tools() {
    let manifest = table(&folder.join("tool.toml"));
    let tool = manifest["tool"].as_table().expect("[tool] is a table");
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();

    assert_eq!(tool["name"].as_str(), Some(name.as_str()), "{name}: the tool is named as its folder");
    assert_eq!(tool["protocol"].as_integer(), Some(1), "{name}: it speaks protocol 1");
    assert!(
      tool.get("timeout").is_none(),
      "{name}: a call waits for the gate's answer, however long it takes"
    );

    let run = strings(tool.get("run"));
    let executable = run.first().unwrap_or_else(|| panic!("{name}: its run command names something"));
    let crate_manifest = table(&folder.join("Cargo.toml"));
    let built: Vec<String> = crate_manifest["bin"]
      .as_array()
      .expect("the tool's crate declares its executable")
      .iter()
      .filter_map(|bin| bin.get("name").and_then(toml::Value::as_str).map(str::to_owned))
      .collect();

    assert!(built.contains(executable), "{name}: its crate builds {executable}");
    assert!(binaries.contains(executable), "{name}: the release's bin/ holds {executable}");

    let entries = manifest["entry"].as_array().expect("[[entry]] is an array of tables");
    assert!(!entries.is_empty(), "{name}: it declares an entry");

    for entry in entries {
      assert!(
        entry
          .get("description")
          .and_then(toml::Value::as_str)
          .is_some_and(|text| !text.is_empty())
      );
      assert!(
        !strings(entry.get("capabilities")).is_empty(),
        "{name}: each entry asks for a capability"
      );
      assert!(
        entry.get("timeout").is_none() && entry.get("unbounded").is_none(),
        "{name}: no entry names a span to answer within"
      );

      for key in ["input", "output"] {
        let Some(file) = entry.get(key).and_then(toml::Value::as_str) else {
          assert_ne!(key, "input", "{name}: each entry names its input schema");
          continue;
        };
        let schema: Value = serde_json::from_str(&fs::read_to_string(folder.join(file)).unwrap())
          .unwrap_or_else(|error| panic!("{name}: {file} is JSON: {error}"));
        assert_eq!(schema["type"], "object", "{name}: {file} is an object's schema");
      }

      if let Some(manual) = entry.get("manual").and_then(toml::Value::as_str) {
        assert!(folder.join(manual).is_file(), "{name}: its manual {manual} stands in its folder");
      }
    }
  }
}
