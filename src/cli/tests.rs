use super::args::Args;
use super::edit::{editor, EditorSource};
use super::log::pretty;
use clap::Parser;
use synth::view::format::Format;
use synth::view::report::{FileAction, FileChange};

#[test]
fn doctor_takes_no_file() {
    assert!(Args::try_parse_from(["synth", "doctor"]).is_ok());
    assert!(Args::try_parse_from(["synth", "doctor", "scene.lua"]).is_err());
}

#[test]
fn edit_syncs_only_the_folder() {
    let parse = |args: &[&str]| Args::try_parse_from([&["synth", "edit"], args].concat());
    assert!(parse(&[]).is_ok());
    assert!(parse(&["settings", "--path"]).is_ok());
    assert!(parse(&["--sync"]).is_ok());
    assert!(parse(&["settings", "--sync"]).is_err());
    assert!(parse(&["--path", "--sync"]).is_err());
    for gone in ["config", "custom"] {
        assert!(Args::try_parse_from(["synth", gone]).is_err());
    }
}

fn some(value: &str) -> Option<String> {
    Some(value.to_string())
}

/// The editor chosen with `VISUAL` and `EDITOR` as given, no setting,
/// outside VS Code, off Windows.
fn chosen(visual: Option<String>, from_env: Option<String>) -> (Vec<String>, EditorSource) {
    editor(visual, from_env, Vec::new(), None, false)
}

#[test]
fn visual_wins_then_editor_then_vi() {
    assert_eq!(
        chosen(some("nvim"), some("nano")),
        (vec!["nvim".to_string()], EditorSource::Visual)
    );
    assert_eq!(
        chosen(None, some("nano")),
        (vec!["nano".to_string()], EditorSource::Editor)
    );
    assert_eq!(chosen(some(" "), some("nano")).1, EditorSource::Editor);
    assert_eq!(
        chosen(None, None),
        (vec!["vi".to_string()], EditorSource::Fallback)
    );
}

#[test]
fn an_editor_keeps_its_flags() {
    assert_eq!(chosen(some("code --wait"), None).0, ["code", "--wait"]);
}

#[test]
fn the_setting_comes_after_the_variables() {
    let setting = vec!["hx".to_string()];
    let vscode = some("vscode");
    assert_eq!(
        editor(some("nvim"), None, setting.clone(), vscode.clone(), true).1,
        EditorSource::Visual
    );
    assert_eq!(
        editor(None, None, setting.clone(), vscode.clone(), true),
        (setting, EditorSource::Setting)
    );
}

#[test]
fn vs_code_then_the_platform_follow_the_setting() {
    assert_eq!(
        editor(None, None, Vec::new(), some("vscode"), true),
        (
            vec!["code".to_string(), "--wait".to_string()],
            EditorSource::VsCode
        )
    );
    assert_eq!(
        editor(None, None, Vec::new(), some("iTerm.app"), true),
        (vec!["notepad".to_string()], EditorSource::Fallback)
    );
    assert_eq!(editor(None, None, Vec::new(), None, false).0, ["vi"]);
}

#[test]
fn the_reason_names_where_the_editor_came_from() {
    assert_eq!(EditorSource::Visual.reason(), synth::env::VISUAL);
    assert_eq!(EditorSource::Fallback.reason(), "VISUAL and EDITOR unset");
}

#[test]
fn synth_log_draws_lines_only_on_a_terminal() {
    assert!(pretty(Format::Pretty, true, true));
    assert!(pretty(Format::Json, true, true), "--json changes nothing");
    assert!(!pretty(Format::Pretty, true, false), "piped is JSON lines");
    assert!(!pretty(Format::Pretty, false, true), "a file is JSON lines");
    assert!(!pretty(Format::Toml, true, true));
}

#[test]
fn log_follows_with_f() {
    for args in [["synth", "log", "-f"], ["synth", "log", "--follow"]] {
        let Ok(Args {
            command: super::Commands::Log(log),
            ..
        }) = Args::try_parse_from(args)
        else {
            panic!("{args:?} does not parse");
        };
        assert!(log.follow, "{args:?}");
    }
    assert!(Args::try_parse_from(["synth", "log", "--tail"]).is_err());
}

/// What `edit --restore {name}` did in `dir`, answering `replace`.
fn restored(dir: &std::path::Path, name: &str, replace: bool) -> Vec<FileChange> {
    super::edit::restore(dir.to_path_buf(), String::new(), name, |_| replace)
        .unwrap()
        .files
}

fn change(path: &str, action: FileAction) -> FileChange {
    FileChange {
        path: path.to_string(),
        action,
    }
}

#[test]
fn restore_writes_back_a_deleted_stock_file_and_asks_before_replacing() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("synth");
    synth::script::home::ready(&dir).unwrap();
    let triangle = dir.join("waves/triangle.lua");
    let stock = std::fs::read_to_string(&triangle).unwrap();
    std::fs::remove_file(&triangle).unwrap();

    let all = restored(&dir, "", false);
    assert_eq!(all, [change("waves/triangle.lua", FileAction::Added)]);
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), stock);

    std::fs::write(&triangle, "-- mine").unwrap();
    let kept = restored(&dir, "waves/triangle", false);
    assert_eq!(kept, [change("waves/triangle.lua", FileAction::Kept)]);
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), "-- mine");

    let replaced = restored(&dir, "waves/triangle", true);
    assert_eq!(
        replaced,
        [change("waves/triangle.lua", FileAction::Updated)]
    );
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), stock);

    let unknown = super::edit::restore(dir.clone(), String::new(), "waves/none", |_| true);
    assert!(unknown.is_err());
    assert!(!dir.join("waves/none.lua").exists());
}

#[test]
fn restore_into_a_folder_synth_did_not_create_writes_only_the_file_named() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("synth");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mine.lua"), "return {}").unwrap();
    synth::script::home::ready(&dir).unwrap();
    assert!(!dir.join("waves").exists());

    let added = restored(&dir, "keyboards/qwerty", false);
    assert_eq!(added, [change("keyboards/qwerty.lua", FileAction::Added)]);
    assert!(dir.join("keyboards/qwerty.lua").is_file());
    assert!(!dir.join("waves").exists(), "only the file named");
}

/// Our own -h and -V, so their help is lowercase as every other flag's is.
#[test]
fn help_and_version_are_our_own_lowercase_flags() {
    use clap::{ArgAction, CommandFactory};

    let mut command = Args::command();
    command.build();
    let action = |command: &clap::Command, id: &str| {
        command
            .get_arguments()
            .find(|arg| arg.get_id() == id)
            .map(|arg| arg.get_action().clone())
    };
    assert!(matches!(action(&command, "help"), Some(ArgAction::Help)));
    assert!(matches!(
        action(&command, "version"),
        Some(ArgAction::Version)
    ));
    let log = command.find_subcommand("log").unwrap();
    assert!(matches!(action(log, "help"), Some(ArgAction::Help)));
    let commands = std::iter::once(&command).chain(command.get_subcommands());
    for command in commands {
        for arg in command.get_arguments() {
            let help = arg.get_help().map(ToString::to_string).unwrap_or_default();
            assert!(!help.starts_with(char::is_uppercase), "{}", arg.get_id());
        }
    }
}
