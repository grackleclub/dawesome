use super::args::Args;
use clap::{CommandFactory, Parser};
use dawesome::view::format::Format;

/// Every long flag with a short, as `(command, long, short)`;
/// a command of `""` is the global set.
const SHORTS: &[(&str, &str, char)] = &[
    ("", "log-level", 'l'),
    ("", "json", 'j'),
    ("", "toml", 't'),
    ("edit", "path", 'p'),
    ("edit", "sync", 's'),
    ("edit", "restore", 'r'),
    ("edit", "yes", 'y'),
    ("check", "rate", 'r'),
    ("check", "report", 'R'),
    ("check", "strict", 's'),
    ("log", "since", 's'),
    ("log", "until", 'u'),
    ("log", "no-pipewire", 'p'),
    ("log", "no-wireplumber", 'w'),
    ("log", "no-kernel", 'k'),
    ("log", "no-coreaudio", 'c'),
    ("log", "out", 'o'),
    ("install", "no-modify-path", 'm'),
    ("uninstall", "purge", 'p'),
    ("uninstall", "yes", 'y'),
    ("update", "stable", 's'),
    ("update", "beta", 'b'),
    ("update", "dev", 'd'),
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
            if let Some(long) = arg.get_long() {
                assert!(arg.get_short().is_some(), "{} --{long}", command.get_name());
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
    assert!(parse(&["check", "-r", "44100", "-R", "-s"]).is_ok());
    assert!(parse(&["log", "-s", "1h", "-u", "10m", "-o", "-"]).is_ok());
    assert!(parse(&["log", "-p", "-w", "-k", "-c"]).is_ok());
    assert!(parse(&["install", "-m"]).is_ok());
    assert!(parse(&["uninstall", "-p", "-y"]).is_ok());
    assert!(parse(&["uninstall", "-y"]).is_err());
    assert!(parse(&["update", "-b"]).is_ok());
    assert!(parse(&["update", "-d", "abc123"]).is_ok());
    assert!(parse(&["update", "-s", "-b"]).is_err());
}
