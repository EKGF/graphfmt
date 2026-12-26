//! The `graphfmt` command.

use {
    clap::Parser,
    graphfmt::{Arguments, ExitCode, Tool},
};

fn main() -> std::process::ExitCode {
    let tool = Tool::new(Arguments::parse());
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("graphfmt: error: cannot start: {error}");
            return ExitCode::Io.into();
        },
    };
    // The threads of the runtime have the same stack on every system. That of
    // the main thread is only 1 MiB on Windows.
    let ran = runtime.block_on(runtime.spawn(tool.run()));
    // Do not wait for a read of standard input: an editor may keep it open
    // after it told the language server to exit.
    runtime.shutdown_background();
    match ran {
        Ok(Ok(code)) => code.into(),
        // There is no place left to report that nothing can be printed.
        Ok(Err(_)) => ExitCode::Io.into(),
        Err(stopped) => std::panic::resume_unwind(stopped.into_panic()),
    }
}
