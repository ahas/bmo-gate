//! The gate's own policy, one part a file under `parts/`, each compiled in and read once on first use. A
//! part whose file does not read as its type is a fault of the build, which the policy's tests meet before
//! anything runs on it.

pub use bmo_text::marks::fill_marks;
use serde::de::DeserializeOwned;

pub mod holders;
pub mod memories;
pub mod organisation;
pub mod reference;
pub mod shared;
pub mod translation;

/// One part read from its file's text.
pub fn read<T: DeserializeOwned>(file: &str, text: &str) -> T {
  toml::from_str(text).unwrap_or_else(|error| panic!("the gate's policy {file} does not read: {error}"))
}

/// A part of the policy, compiled in from its file under `parts/` and read once on first use:
/// `part!(pub TRANSLATION: Translation = "translation.toml");`
#[macro_export]
macro_rules! part {
  ($vis:vis $name:ident: $type:ty = $file:literal) => {
    $vis static $name: std::sync::LazyLock<$type> = std::sync::LazyLock::new(|| {
      $crate::read($file, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/parts/", $file)))
    });
  };
}
