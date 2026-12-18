use std::process::ExitCode;

use synth::{script, view};

mod cli;

// single point of reporting for a failed command
#[allow(clippy::print_stderr)]
fn main() -> ExitCode {
    match cli::run() {
        Ok(code) => code,
        Err(e) => {
            match scene_error(&e) {
                Some(error) => eprint!(
                    "{}",
                    view::diagnostics::draw(
                        &[synth::diagnostic::Diagnostic::from(error)],
                        view::diagnostics::color()
                    )
                ),
                None => eprintln!("error: {e:#}"),
            }
            ExitCode::FAILURE
        }
    }
}

/// The scene error `e` is, as it was returned: context added on the way
/// out would be dropped by drawing only the scene error.
fn scene_error(e: &anyhow::Error) -> Option<&script::Error> {
    match (**e).downcast_ref::<synth::session::Error>() {
        Some(synth::session::Error::Scene(error)) => Some(error),
        _ => (**e).downcast_ref::<script::Error>(),
    }
}
