//! `bmo translate` (`docs/boundary-api.md`, 「The unit command」): the gate's translator asked for one text in
//! one language, at the service's own address under the gate's key, and the first reading printed.

use std::io::Read;
use std::path::Path;

use bmo_gate_client::TranslationAsk;
use gate_server::settings::Settings;

use crate::{Answered, Fault, credentials};

#[derive(clap::Args, Debug)]
pub struct TranslateArgs {
  /// The language the text is rendered in.
  #[arg(long, default_value = "ko")]
  pub language: String,
  /// The words; read from standard input where none are given.
  #[arg(long)]
  pub text: Option<String>,
}

/// One text translated into the language named.
pub async fn translate(path: &Path, args: TranslateArgs) -> Answered {
  let text = match args.text {
    Some(text) => text,
    None => {
      let mut read = String::new();

      std::io::stdin()
        .read_to_string(&mut read)
        .map_err(|why| Fault::failed(format!("the words could not be read from standard input: {why}")))?;
      read
    }
  };
  let settings =
    Settings::read(path).map_err(|why| Fault::failed(format!("the settings do not stand: {why}")))?;
  let ask = TranslationAsk {
    language: args.language,
    originals: vec![text],
    note: None,
  };
  let ask = &ask;
  let read = credentials(&settings)?
    .call(&settings.address, |client| async move { client.translate(ask).await })
    .await
    .map_err(|why| Fault::failed(format!("{}: {why}", settings.address)))?;

  Ok(vec![read.readings.into_iter().next().map(|one| one.text).unwrap_or_default()])
}
