//! The program OpenRecord starts: it speaks on its standard input and output.

use std::io;
use std::process::ExitCode;

use now_playing::run;
use openrecord_plugin_kit::sdk::SdkError;

fn main() -> ExitCode {
    match run(io::stdin().lock(), io::stdout().lock()) {
        Ok(()) | Err(SdkError::Shutdown) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
