use super::*;
use crate::cli::args::Args;
use clap::Parser;

#[test]
fn macos_selects_the_file() {
    let (program, args) = show_command("macos", Path::new("/r/report.jsonl"));
    assert_eq!(program, "open");
    assert_eq!(args, ["-R", "/r/report.jsonl"]);
}

#[test]
fn windows_selects_the_file_in_one_argument() {
    let (program, args) = show_command("windows", Path::new(r"C:\r\report.jsonl"));
    assert_eq!(program, "explorer");
    assert_eq!(args, [r"/select,C:\r\report.jsonl"]);
}

#[test]
fn linux_opens_the_folder() {
    let (program, args) = show_command("linux", Path::new("/r/report.jsonl"));
    assert_eq!(program, "xdg-open");
    assert_eq!(args, ["/r"]);
}

#[test]
fn show_needs_a_file() {
    assert_eq!(check(true, None), Err(NoFile));
    assert_eq!(check(true, Some(Path::new("r.jsonl"))), Ok(()));
    assert_eq!(check(false, None), Ok(()));
}

#[test]
fn show_is_a_log_flag() {
    assert!(Args::try_parse_from(["dawesome", "log", "--show"]).is_ok());
    assert!(Args::try_parse_from(["dawesome", "doctor", "--show"]).is_err());
}
