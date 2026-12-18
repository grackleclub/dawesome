use super::*;
use crate::script::tests::TempDir;

/// A home folder with `lick.lua` and `night.lua` in `scene/`, and a
/// file at the root that is no scene.
fn home(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("scenes-{test}"));
    std::fs::create_dir_all(dir.join("scene")).unwrap();
    std::fs::create_dir_all(dir.join("pattern")).unwrap();
    for file in [
        "scene/lick.lua",
        "scene/night.lua",
        "settings.lua",
        "root.lua",
        "pattern/riff.lua",
    ] {
        std::fs::write(dir.join(file), "return {}").unwrap();
    }
    dir
}

#[test]
fn a_name_is_a_scene_in_scenes() {
    let dir = home("name");
    let scenes = dir.join("scene");
    assert_eq!(
        resolve(Path::new("lick"), Some(&dir)).unwrap(),
        scenes.join("lick.lua")
    );
    assert_eq!(
        resolve(Path::new("night.lua"), Some(&dir)).unwrap(),
        scenes.join("night.lua")
    );
    assert!(
        resolve(Path::new("root"), Some(&dir)).is_err(),
        "only scene/"
    );
}

#[test]
fn an_existing_path_wins() {
    let dir = home("path");
    let here = dir.join("pattern").join("riff.lua");
    assert_eq!(resolve(&here, Some(&dir)).unwrap(), here);
}

#[test]
fn a_path_with_folders_is_found_in_the_home() {
    let dir = home("home-path");
    assert_eq!(
        resolve(Path::new("pattern/riff"), Some(&dir)).unwrap(),
        dir.join("pattern/riff.lua")
    );
    assert_eq!(
        resolve(Path::new("scene/lick"), Some(&dir)).unwrap(),
        dir.join("scene/lick.lua")
    );
}

#[test]
fn a_missing_path_offers_what_its_folder_has() {
    let dir = home("missing-path");
    let error = resolve(Path::new("scene/nothing"), Some(&dir)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoHomeFile { name, have: Some(have), error: None, .. }
            if name == "scene/nothing" && *have == ["lick", "night"]),
        "{:?}",
        error.kind()
    );
    let looked = crate::diagnostic::path_shown(&dir.join("scene/nothing.lua"));
    assert_eq!(
        error.kind().help(),
        [
            format!("looked in {looked}"),
            "have lick, night".to_string()
        ]
    );
}

#[test]
fn a_missing_path_in_an_empty_folder_offers_the_restore() {
    let dir = TempDir::new("scenes-empty-folder");
    std::fs::create_dir_all(dir.join("scene")).unwrap();
    let error = resolve(Path::new("scene/default"), Some(&dir)).unwrap_err();
    let help = error.kind().help();
    assert_eq!(help.len(), 2, "{help:?}");
    assert_eq!(help[1], "synth edit --sync (your scene folder is empty)");
}

#[test]
fn without_a_home_a_missing_name_is_no_file() {
    let error = resolve(Path::new("lick"), None).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoHomeFile { looked, have: None, .. }
            if *looked == [Path::new("lick")]),
        "{:?}",
        error.kind()
    );
    assert_eq!(error.kind().help(), ["looked in lick"]);
}

#[test]
fn an_unknown_name_offers_the_scenes() {
    let dir = home("unknown-help");
    let error = resolve(Path::new("lead"), Some(&dir)).unwrap_err();
    assert_eq!(error.kind().help(), ["have lick, night"]);
    let empty = TempDir::new("scenes-empty-help");
    let error = resolve(Path::new("lead"), Some(&empty)).unwrap_err();
    let looked = crate::diagnostic::path_shown(&empty.join("scene/lead.lua"));
    assert_eq!(
        error.kind().help(),
        [
            format!("looked in {looked}"),
            "synth edit --sync (your scene folder is empty)".to_string()
        ]
    );
}

#[test]
fn an_unknown_name_lists_the_scenes() {
    let dir = home("unknown");
    let error = resolve(Path::new("lik"), Some(&dir)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoScene { name, custom, have }
            if name == "lik" && *custom == dir.join("scene") && *have == ["lick", "night"]),
        "{:?}",
        error.kind()
    );
    let empty = TempDir::new("scenes-empty");
    let error = resolve(Path::new("lick"), Some(&empty)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoScene { have, .. } if have.is_empty()),
        "{:?}",
        error.kind()
    );
}

#[test]
fn settings_is_no_scene() {
    let dir = home("settings");
    for name in ["settings", "settings.lua"] {
        let error = resolve(Path::new(name), Some(&dir)).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::ReservedScene { name: n } if n == name),
            "{error}"
        );
    }
}

#[test]
fn a_bare_file_that_is_no_lua_is_in_the_home_root() {
    let dir = home("root-files");
    // names the working folder, the repo, has no file for
    std::fs::write(dir.join("GUIDE.md"), "#").unwrap();
    std::fs::write(dir.join(".synthrc.json"), "{}").unwrap();
    for name in ["GUIDE.md", ".synthrc.json"] {
        assert_eq!(
            resolve(Path::new(name), Some(&dir)).unwrap(),
            dir.join(name)
        );
    }
    let error = resolve(Path::new("NOTES.md"), Some(&dir)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoHomeFile { looked, .. } if *looked == [dir.join("NOTES.md")]),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_missing_absolute_path_is_looked_for_only_there() {
    let dir = home("absolute");
    let path = dir.join("pattern").join("none.lua");
    let error = resolve(&path, Some(&dir)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoHomeFile { looked, have: None, .. } if *looked == [path.clone()]),
        "{:?}",
        error.kind()
    );
    assert_eq!(error.kind().help().len(), 1);
}

#[test]
fn a_dotted_path_stays_in_the_working_folder() {
    let dir = home("dotted");
    for name in ["./pattern/riff.lua", "../pattern/riff.lua"] {
        let path = Path::new(name);
        let error = resolve(path, Some(&dir)).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::NoHomeFile { looked, have: None, .. } if *looked == [path]),
            "{name}: {:?}",
            error.kind()
        );
    }
}
