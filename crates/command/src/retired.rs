//! Tables a release no longer reads, taken out of the settings file before the release reads it.

use std::fs;
use std::path::Path;

use toml_edit::DocumentMut;

use crate::{Answered, Fault};

/// The file at `path` written again without `keys`, the rest as it stood; a file holding none is left alone.
pub fn drop_settings(path: &Path, keys: &[String]) -> Answered {
  let failed = |why: String| Fault::failed(format!("{}: {why}", path.display()));
  let target = path.canonicalize().map_err(|why| failed(why.to_string()))?;
  let text = fs::read_to_string(&target).map_err(|why| failed(why.to_string()))?;
  let mut held: DocumentMut = text.parse().map_err(|why: toml_edit::TomlError| failed(why.to_string()))?;
  let dropped: Vec<&str> =
    keys.iter().map(String::as_str).filter(|key| held.remove(key).is_some()).collect();

  if dropped.is_empty() {
    return Ok(vec![]);
  }

  let writing = target.with_extension("writing");
  // Copied first, so the file keeps the mode it stood in.
  fs::copy(&target, &writing).map_err(|why| failed(why.to_string()))?;
  fs::write(&writing, held.to_string()).map_err(|why| failed(why.to_string()))?;
  fs::rename(&writing, &target).map_err(|why| failed(why.to_string()))?;

  Ok(vec![format!("dropped {} from {}", dropped.join(", "), path.display())])
}
