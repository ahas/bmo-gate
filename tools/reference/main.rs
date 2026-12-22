//! The `reference` tool's executable: one call handed by the tool host on standard input, answered on standard
//! output (the tool host's `docs/api.md`, 「The call protocol」).

use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
  gate_tool_call::serve(async |asked| {
    gate_reference_tool::answer(asked, |name| std::env::var(name).ok()).await
  })
  .await
}
