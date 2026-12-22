use super::args::Args;
use clap::{CommandFactory, Parser};
use dawesome::view::format::Format;

/// Every long flag with a short, as `(command, long, short)`;
/// a command of `""` is the global set.
const SHORTS: &[(&str, &str, char)] = &[
    ("", "buffer", 'b'),
    ("", "log-level", 'l'),
    ("", "json", 'j'),
    ("", "toml", 't'),
    ("edit", "path", 'p'),
    ("edit", "sync", 's'),
    ("edit", "restore", 'r'),
    ("edit", "yes", 'y'),
    ("check", "strict", 's'),
    ("log", "since", 's'),
    ("log", "until", 'u'),
    ("log", "out", 'o'),
    ("uninstall", "purge", 'p'),
    ("uninstall", "yes", 'y'),
    ("update", "stable", 's'),
    ("update", "alpha", 'a'),
];

/// Rarely typed flags that stay long-only, as `(command, long)`.
const LONG_ONLY: &[(&str, &str)] = &[
    ("check", "rate"),
    ("check", "report"),
    ("log", "no-pipewire"),
    ("log", "no-wireplumber"),
    ("log", "no-kernel"),
    ("log", "no-coreaudio"),
    // alpha testers on a desktop, who type it from the docs
    ("log", "show"),
    ("install", "no-modify-path"),
    // -b is the global --buffer
    ("update", "beta"),
];

#[test]
fn the_command_has_no_duplicate_shorts() {
    Args::command().debug_assert();
}

#[test]
fn each_long_flag_has_its_short() {
    let mut root = Args::command();
    root.build();
    for (name, long, short) in SHORTS {
        let command = if name.is_empty() {
            &root
        } else {
            root.find_subcommand(name).unwrap()
        };
        let arg = command
            .get_arguments()
            .find(|arg| arg.get_long() == Some(*long))
            .unwrap_or_else(|| panic!("{name} --{long} is missing"));
        assert_eq!(arg.get_short(), Some(*short), "{name} --{long}");
    }
}

#[test]
fn every_flag_has_a_short() {
    let mut root = Args::command();
    root.build();
    for command in std::iter::once(&root).chain(root.get_subcommands()) {
        for arg in command.get_arguments() {
            let Some(long) = arg.get_long() else { continue };
            let name = command.get_name();
            if LONG_ONLY.contains(&(name, long)) {
                assert!(arg.get_short().is_none(), "{name} --{long}");
            } else {
                assert!(arg.get_short().is_some(), "{name} --{long}");
            }
        }
    }
}

#[test]
fn the_shorts_parse() {
    let parse = |args: &[&str]| Args::try_parse_from([&["dawesome"], args].concat());
    assert!(parse(&["-l", "debug", "doctor"]).is_ok());
    assert!(parse(&["-l", "loud", "doctor"]).is_err());
    assert!(parse(&["doctor", "-j"]).is_ok_and(|args| matches!(args.format.format(), Format::Json)));
    assert!(parse(&["doctor", "-t"]).is_ok_and(|args| matches!(args.format.format(), Format::Toml)));
    assert!(parse(&["edit", "-p"]).is_ok());
    assert!(parse(&["edit", "-s", "-n"]).is_ok());
    assert!(parse(&["edit", "-r", "-y"]).is_ok());
    assert!(parse(&["edit", "-y"]).is_err());
    assert!(parse(&["check", "--rate", "44100", "--report", "-s"]).is_ok());
    assert!(parse(&["check", "-r"]).is_err());
    assert!(parse(&["check", "-R"]).is_err());
    assert!(parse(&["log", "-s", "1h", "-u", "10m", "-o", "-"]).is_ok());
    assert!(parse(&[
        "log",
        "--no-pipewire",
        "--no-wireplumber",
        "--no-kernel",
        "--no-coreaudio"
    ])
    .is_ok());
    assert!(parse(&["log", "-p"]).is_err());
    assert!(parse(&["install", "--no-modify-path"]).is_ok());
    assert!(parse(&["install", "-m"]).is_err());
    assert!(parse(&["uninstall", "-p", "-y"]).is_ok());
    assert!(parse(&["uninstall", "-y"]).is_err());
    assert!(parse(&["update", "--beta"]).is_ok());
    assert!(parse(&["update", "-b"]).is_err());
    assert!(parse(&["update", "-a", "abc123"]).is_ok());
    assert!(parse(&["update", "-a", "turk/one-scope"]).is_ok());
    assert!(parse(&["update", "--dev"]).is_err());
    assert!(parse(&["update", "-s", "--beta"]).is_err());
    assert!(parse(&["-b", "64", "play", "scene/lick"]).is_ok_and(|args| args.buffer == Some(64)));
    assert!(parse(&["tui", "-b", "64"]).is_ok_and(|args| args.buffer == Some(64)));
    assert!(parse(&["-b", "-1", "tui"]).is_err());
}
