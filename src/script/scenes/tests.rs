use super::*;
use crate::script::tests::TempDir;

/// A home folder with `lick.lua` and `night.lua` in `scenes/`, and a
/// file at the root that is no scene.
fn home(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("scenes-{test}"));
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::create_dir_all(dir.join("patterns")).unwrap();
    for file in [
        "scenes/lick.lua",
        "scenes/night.lua",
        "settings.lua",
        "root.lua",
        "patterns/riff.lua",
    ] {
        std::fs::write(dir.join(file), "return {}").unwrap();
    }
    dir
}

#[test]
fn a_name_is_a_scene_in_scenes() {
    let dir = home("name");
    let scenes = dir.join("scenes");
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
        "only scenes/"
    );
}

#[test]
fn an_existing_path_wins() {
    let dir = home("path");
    let here = dir.join("patterns").join("riff.lua");
    assert_eq!(resolve(&here, Some(&dir)).unwrap(), here);
    // a path with folders is never looked up by name
    let missing = Path::new("nowhere/lick");
    assert_eq!(resolve(missing, Some(&dir)).unwrap(), missing);
    assert_eq!(resolve(Path::new("lick"), None).unwrap(), Path::new("lick"));
}

#[test]
fn an_unknown_name_lists_the_scenes() {
    let dir = home("unknown");
    let error = resolve(Path::new("lik"), Some(&dir)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::NoScene { name, custom, have }
            if name == "lik" && *custom == dir.join("scenes") && *have == ["lick", "night"]),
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
