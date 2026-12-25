use super::*;

#[test]
fn the_path_prefers_xdg() {
    assert_eq!(
        at(Some("/x"), Some("/h")),
        Some(abs("/x/dawesome/settings.lua"))
    );
    assert_eq!(
        at(None, Some("/h")),
        Some(abs("/h/.local/share/dawesome/settings.lua"))
    );
}

#[test]
fn the_path_ignores_relative_dirs() {
    assert_eq!(
        at(Some("x"), Some("/h")),
        Some(abs("/h/.local/share/dawesome/settings.lua"))
    );
    assert_eq!(at(None, Some("h")), None);
    assert_eq!(at(None, None), None);
}

#[test]
fn the_log_prefers_xdg_state() {
    let log = |xdg, home| unix(xdg, home).state().map(|dir| under(dir, &LOG));
    assert_eq!(
        log(Some("/x"), Some("/h")),
        Some(abs("/x/dawesome/log.jsonl"))
    );
    assert_eq!(
        log(None, Some("/h")),
        Some(abs("/h/.local/state/dawesome/log.jsonl"))
    );
    assert_eq!(log(Some("x"), None), None);
}

/// The home folder with `DAWESOME_HOME` at `dawesome_home`, an absolute one
/// made absolute on the host, as `var` does.
fn custom(
    dawesome_home: &str,
    xdg: Option<&str>,
    home: Option<&str>,
) -> Result<Option<PathBuf>, Error> {
    let dirs = Dirs {
        dawesome_home: Some(var(dawesome_home)),
        ..unix(xdg, home)
    };
    dirs.custom()
}

#[test]
fn the_custom_folder_defaults_to_the_data_dir() {
    assert_eq!(
        custom("", Some("/d"), Some("/h")).unwrap(),
        Some(abs("/d/dawesome"))
    );
    assert_eq!(
        custom("", None, Some("/h")).unwrap(),
        Some(abs("/h/.local/share/dawesome"))
    );
    assert_eq!(custom("", Some("d"), None).unwrap(), None);
}

#[test]
fn the_template_names_no_folder() {
    let written = template().unwrap();
    assert!(!written.contains("custom_dir"), "{written}");
    assert!(
        written
            .lines()
            .any(|line| line.starts_with("\t-- editor = ")),
        "{written}"
    );
}

#[test]
fn dawesome_home_takes_absolute_and_home_paths() {
    assert_eq!(
        custom("/music/dawesome", Some("/d"), Some("/h")).unwrap(),
        Some(abs("/music/dawesome"))
    );
    assert_eq!(
        custom("~/music", None, Some("/h")).unwrap(),
        Some(abs("/h/music"))
    );
}

#[test]
fn windows_uses_appdata_for_config_and_custom() {
    let dirs = windows(Some("/appdata"), Some("/users/me"));
    assert_eq!(dirs.config(), Some(abs("/appdata")));
    assert_eq!(dirs.custom().unwrap(), Some(abs("/appdata/dawesome")));
    // with no HOME, ~/ is the user profile
    let moved = Dirs {
        dawesome_home: Some(var("~/music")),
        ..dirs
    };
    assert_eq!(moved.custom().unwrap(), Some(abs("/users/me/music")));
}

#[test]
fn xdg_wins_on_windows_too() {
    let dirs = Dirs {
        xdg_config: Some(var("/x/config")),
        xdg_data: Some(var("/x/data")),
        ..windows(Some("/appdata"), None)
    };
    assert_eq!(dirs.config(), Some(abs("/x/config")));
    assert_eq!(dirs.data(), Some(abs("/x/data")));
}

#[test]
fn userprofile_stands_in_for_home_only_on_windows() {
    let unix = Dirs {
        userprofile: Some(var("/users/me")),
        ..unix(None, None)
    };
    assert_eq!(unix.home(), None);
}

#[test]
fn a_relative_dawesome_home_is_named() {
    let error = custom("music", None, Some("/h")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::DawesomeHomeRelative { value } if value == "music"),
        "{error}"
    );
    let error = custom("~/music", None, None).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::DawesomeHomeNoHome),
        "{error}"
    );
}

#[test]
fn folders_are_dawesome_under_each_directory() {
    let dirs = Dirs {
        xdg_config: Some(var("/c")),
        xdg_data: Some(var("/d")),
        xdg_state: Some(var("/s")),
        ..unix(None, Some("/h"))
    };
    assert_eq!(
        folders_in(&dirs),
        ["/c/dawesome", "/d/dawesome", "/s/dawesome"].map(abs)
    );
    assert_eq!(
        folders_in(&unix(None, Some("/h"))),
        [
            "/h/.config/dawesome",
            "/h/.local/share/dawesome",
            "/h/.local/state/dawesome"
        ]
        .map(abs)
    );
    assert_eq!(
        folders_in(&windows(Some("/appdata"), None)),
        [abs("/appdata/dawesome")]
    );
    assert!(folders_in(&unix(None, None)).is_empty());
}

#[test]
fn folders_include_dawesome_home_outside_them() {
    let moved = |dawesome_home: &str| Dirs {
        dawesome_home: Some(var(dawesome_home)),
        ..unix(None, Some("/h"))
    };
    let bases = [
        "/h/.config/dawesome",
        "/h/.local/share/dawesome",
        "/h/.local/state/dawesome",
    ];
    let mut expected = bases.map(abs).to_vec();
    expected.push(abs("/h/music"));
    assert_eq!(folders_in(&moved("/h/music")), expected);
    assert_eq!(
        folders_in(&moved("/h/.local/share/dawesome/mine")),
        bases.map(abs),
        "inside a folder already named"
    );
    // purging these would take the home folder with them
    assert_eq!(folders_in(&moved("/h")), bases.map(abs));
    assert_eq!(folders_in(&moved("/")), bases.map(abs));
}
