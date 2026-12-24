//! The `graphfmt` command.

use {
    clap::Parser,
    graphfmt::{Arguments, Tool},
};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match Tool::new(Arguments::parse()).run().await {
        Ok(code) => code.into(),
        // There is no place left to report that nothing can be printed.
        Err(_) => graphfmt::ExitCode::Io.into(),
    }
}
