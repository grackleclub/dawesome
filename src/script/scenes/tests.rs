use super::*;
use crate::script::tests::TempDir;

/// A custom folder with `lick.lua` and `night.lua` at its root, and the
/// guide and settings that are no scene.
fn custom(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("scenes-{test}"));
    std::fs::create_dir_all(dir.join("patterns")).unwrap();
    for file in [
        "lick.lua",
        "night.lua",
        "globals.lua",
        "settings.lua",
        "patterns/riff.lua",
    ] {
        std::fs::write(dir.join(file), "return {}").unwrap();
    }
    dir
}

#[test]
fn a_name_is_a_scene_at_the_custom_root() {
    let dir = custom("name");
    assert_eq!(
        resolve(Path::new("lick"), Some(&dir)).unwrap(),
        dir.join("lick.lua")
    );
    assert_eq!(
        resolve(Path::new("night.lua"), Some(&dir)).unwrap(),
        dir.join("night.lua")
    );
}

#[test]
fn an_existing_path_wins() {
    let dir = custom("path");
    let here = dir.join("patterns").join("riff.lua");
    assert_eq!(resolve(&here, Some(&dir)).unwrap(), here);
    // a path with folders is never looked up by name
    let missing = Path::new("nowhere/lick");
    assert_eq!(resolve(missing, Some(&dir)).unwrap(), missing);
    assert_eq!(resolve(Path::new("lick"), None).unwrap(), Path::new("lick"));
}

#[test]
fn an_unknown_name_lists_the_scenes() {
    let dir = custom("unknown");
    let error = resolve(Path::new("lik"), Some(&dir)).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "no file lik, and no scene lik in {}; have lick, night",
            dir.display()
        )
    );
    let empty = TempDir::new("scenes-empty");
    let error = resolve(Path::new("lick"), Some(&empty)).unwrap_err();
    assert!(error.to_string().ends_with("; have none"), "{error}");
}

#[test]
fn settings_is_no_scene() {
    let dir = custom("settings");
    for name in ["settings", "settings.lua"] {
        let error = resolve(Path::new(name), Some(&dir)).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::ReservedScene { name: n } if n == name),
            "{error}"
        );
    }
}
