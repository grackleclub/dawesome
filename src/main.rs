use std::process::ExitCode;

use dawesome::diagnostic;

mod cli;

// single point of reporting for a failed command
fn main() -> ExitCode {
    match cli::run() {
        Ok(code) => code,
        Err(e) => {
            diagnostic::report(&diagnostic::from_error(&e));
            ExitCode::FAILURE
        }
    }
}
