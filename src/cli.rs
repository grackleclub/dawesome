//! The command line: each command is a function in its own file, returning
//! what [`run`] prints.

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;
use clap::{CommandFactory, FromArgMatches};

use dawesome::input::Gating;
use dawesome::view::format;
use dawesome::view::report;
use dawesome::{release, script, terminal};

mod args;
mod check;
mod doctor;
mod edit;
mod events;
mod install;
mod log;
mod logging;
mod play;
mod show;
mod tui;
mod update;

use args::{Args, Commands};

pub(crate) fn run() -> anyhow::Result<ExitCode> {
    let matches = Args::command().get_matches();
    let args =
        Args::from_arg_matches(&matches).unwrap_or_else(|e| e.format(&mut Args::command()).exit());
    let format = args.format.format();
    let (queue, settings) = logging::init(&args);
    // `log` only reads, so it records nothing
    if !matches!(args.subcommand(), Commands::Log(_)) {
        events::started(matches.subcommand_name().unwrap_or("tui"));
    }
    if let Some(settings) = &settings {
        events::settings(&settings.settings);
        events::paths(settings.custom.as_deref(), args.scene());
    }
    let verbose = args.verbose;
    let buffer = args.buffer;
    match args.into_subcommand() {
        Commands::Doctor => format::print(&doctor::doctor()?, format)?,
        Commands::Check {
            path,
            rate,
            report,
            strict,
        } => {
            let options = check::Options {
                rate,
                report,
                strict,
                format,
                verbose,
            };
            return check::run(path.as_deref(), &options);
        }
        Commands::Play { path } => play::run(&path, buffer)?,
        Commands::Tui { path } => tui::run(path.as_deref(), buffer, verbose, queue)?,
        Commands::Edit {
            restore: Some(name),
            yes,
            ..
        } => {
            let dir = script::custom_folder()?.context(NO_HOME)?;
            let location = dawesome::install::tilde(&dir);
            let restored =
                edit::restore(dir, location, &name, |paths| edit::ask_replace(yes, paths))?;
            format::print(&restored, format)?;
        }
        Commands::Edit {
            name,
            path,
            sync,
            dry_run,
            restore: None,
            ..
        } => {
            if !edit::edit(name.as_deref(), path, sync, dry_run, format)? {
                return Ok(ExitCode::FAILURE);
            }
        }
        Commands::Install { no_modify_path } => {
            format::print(&install::install(no_modify_path)?, format)?;
        }
        Commands::Uninstall { purge, yes } => {
            let removed = install::uninstall(purge, yes)?;
            format::print(&removed, format)?;
            if !removed.not_removed.is_empty() {
                return Err(dawesome::install::Error::FoldersNotRemoved {
                    failed: removed.not_removed.len(),
                }
                .into());
            }
        }
        Commands::Update { channel, dry_run } => {
            format::print(&update::update(channel.channel(), dry_run)?, format)?;
        }
        Commands::Version => format::print(
            &report::Version {
                version: release::VERSION.to_string(),
            },
            format,
        )?,
        Commands::Log(log) => log::run(&log, format)?,
    }
    Ok(ExitCode::SUCCESS)
}

const NO_HOME: &str = "no DAWESOME_HOME: set it, XDG_DATA_HOME, or HOME, or APPDATA on Windows";

fn config(buffer: Option<u32>) -> anyhow::Result<dawesome::spec::Config> {
    let mut config = script::config()?;
    let env = std::env::var(dawesome::env::DAWESOME_BUFFER).ok();
    config.buffer = script::config_buffer(config.buffer, buffer, env.as_deref())?;
    Ok(config)
}

/// The terminal reports a capability; the keyboard decides the policy.
/// Probing switches the terminal to raw mode, which stops the process when
/// it runs in a background job, as under `mise run test:local`, so only the commands
/// that need it ask.
fn gating() -> Gating {
    if terminal::reports_key_release() {
        Gating::Held
    } else {
        Gating::Fixed
    }
}

/// Readies the home folder, when there is one: the stock files when dawesome
/// creates it, and `.meta.lua` for this build. Returns the stock files written, each
/// logged.
fn ready(home: Option<&Path>) -> anyhow::Result<Vec<String>> {
    let Some(home) = home else {
        return Ok(Vec::new());
    };
    let wrote = script::home::ready(home)?;
    for file in &wrote {
        script::home::events::stock_written(file);
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod short_flags;
