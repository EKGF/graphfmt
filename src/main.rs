//! The `graphfmt` command.

use {
    clap::Parser,
    graphfmt::{Arguments, ExitCode, Tool},
};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let tool = Tool::new(Arguments::parse());
    // The threads of the runtime have the same stack on every system. That of
    // the main thread is only 1 MiB on Windows.
    match tokio::spawn(tool.run()).await {
        Ok(Ok(code)) => code.into(),
        // There is no place left to report that nothing can be printed.
        Ok(Err(_)) => ExitCode::Io.into(),
        Err(stopped) => std::panic::resume_unwind(stopped.into_panic()),
    }
}
