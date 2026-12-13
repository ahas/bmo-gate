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
pub struct Gateway {
  pub address: String,
  pub key_file: String,
  /// Whether the gateway takes a unit's key: the gate's own is asked under first, the file's key where refused.
  /// Absent, as in a settings file written before it was, it does where `key_file` is the platform gateway's own.
  #[serde(default)]
  pub keyed: Option<bool>,
}

/// The file the platform gateway's own key stands in under the data root's `env/`.
const PLATFORM_GATEWAY_KEY: &str = "llm-gateway.key";

impl Gateway {
  /// Whether the gate's key is asked under first.
  pub fn takes_key(&self) -> bool {
    self.keyed.unwrap_or(self.key_file == PLATFORM_GATEWAY_KEY)
  }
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
#[serde(deny_unknown_fields)]
pub struct Settings {
  pub listen: String,
  pub address: String,
  pub token_file: String,
  pub database: String,
  pub data_root: PathBuf,
  pub chat_agent: String,
  /// The agent a gate run's own session stands under, so its program keeps a place of its own; none keeps the
  /// caller's agent, and the stage's name where the caller names none.
  #[serde(default)]
  pub run_agent: Option<String>,
  pub session_folder: String,
  pub agency: Unit,
  pub brain: Unit,
  pub receiver: Unit,
  /// The account service, bmo-web's server; none reads no org brain.
  #[serde(default)]
  pub accounts: Option<Unit>,
  pub gateway: Gateway,
  pub shipped: Option<Shipped>,
  #[serde(default)]
  pub reading: Reading,
  /// A deployed settings file may still carry the retired `[laya]` and `[arbiter]` tables. They are read and
  /// ignored, so a release starts on such a file; nothing of them reaches the service.
  #[serde(default)]
  pub laya: Option<toml::Value>,
  #[serde(default)]
  pub arbiter: Option<toml::Value>,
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

    toml::from_str(&text).map_err(|why| Unread(format!("{}: {why}", path.display())))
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
