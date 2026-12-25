//! The settings the service reads at start (`docs/boundary-api.md`, 「Configuration」): one TOML file, held for the
//! service's life. Every address, path and name of a deployment is read from here, and every token from its own
//! file under the data root's `env/`.

use std::path::{Path, PathBuf};

use gate_ports::accounts::PlatformMode;
use serde::Deserialize;

/// A unit the gate calls: its base address, and the file its token stands in.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
  pub address: String,
  pub token_file: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shipped {
  pub folder: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
  #[serde(default)]
  pub set_aside: Vec<String>,
  pub wording: Option<PathBuf>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Settings {
  pub listen: String,
  pub address: String,
  pub token_file: String,
  pub database: String,
  pub data_root: PathBuf,
  pub agency: Unit,
  pub brain: Unit,
  pub receiver: Unit,
  /// The account service, bmo-web's server; none reads no org brain.
  #[serde(default)]
  pub accounts: Option<Unit>,
  pub shipped: Option<Shipped>,
  #[serde(default)]
  pub reading: Reading,
  /// A deployed settings file may still carry the retired keys `chat_agent`, `run_agent` and `session_folder`, and
  /// the table `[gateway]`. They are read and ignored, so a release starts on such a file.
  #[serde(default)]
  pub chat_agent: Option<toml::Value>,
  #[serde(default)]
  pub run_agent: Option<toml::Value>,
  #[serde(default)]
  pub session_folder: Option<toml::Value>,
  #[serde(default)]
  pub gateway: Option<toml::Value>,
  /// What the file holds beyond the keys above: `read` lets only tables through.
  #[serde(flatten)]
  pub unread: toml::Table,
}

/// Why the settings would not stand.
#[derive(Debug)]
pub struct Unread(pub String);

impl std::fmt::Display for Unread {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(&self.0)
  }
}

impl Settings {
  /// The settings a file holds.
  pub fn read(path: &Path) -> Result<Self, Unread> {
    let text = std::fs::read_to_string(path).map_err(|why| Unread(format!("{}: {why}", path.display())))?;

    let settings: Self =
      toml::from_str(&text).map_err(|why| Unread(format!("{}: {why}", path.display())))?;

    match settings.unread.iter().find(|(_, value)| !value.is_table()) {
      Some((key, _)) => Err(Unread(format!("{}: unknown key `{key}`", path.display()))),
      None => Ok(settings),
    }
  }

  /// A file under the data root's `env/`.
  pub fn env_file(&self, name: &str) -> PathBuf {
    self.data_root.join("env").join(name)
  }

  /// The token a file under `env/` holds, trimmed; none where it holds none.
  pub fn token(&self, name: &str) -> Result<Option<String>, Unread> {
    let path = self.env_file(name);
    let text =
      std::fs::read_to_string(&path).map_err(|why| Unread(format!("{}: {why}", path.display())))?;
    let token = text.trim();

    Ok((!token.is_empty()).then(|| token.to_owned()))
  }

  /// The token a unit is called with, where it names a file.
  pub fn unit_token(&self, unit: &Unit) -> Result<Option<String>, Unread> {
    match &unit.token_file {
      Some(name) => self.token(name),
      None => Ok(None),
    }
  }
}

/// The platform mode the data root's `env/platform-mode` names, read once as the service starts: its word trimmed,
/// `standalone` or `console`. A file missing, unreadable, empty or naming any other word is console mode, said in one
/// line.
pub fn platform_mode(data_root: &Path) -> PlatformMode {
  let path = data_root.join("env").join("platform-mode");

  match std::fs::read_to_string(&path).as_deref().map(str::trim) {
    Ok("standalone") => PlatformMode::Standalone,
    Ok("console") => PlatformMode::Console,
    _ => {
      eprintln!(
        "gate-server: {} names no platform mode, so permissions are judged as console mode",
        path.display()
      );
      PlatformMode::Console
    }
  }
}
