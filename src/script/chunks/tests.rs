use super::*;

#[test]
fn a_file_is_named_from_the_nearest_folder() {
    let chunks = Chunks::new(
        Some(PathBuf::from("/home/me/scenes")),
        Some(PathBuf::from("/home/me/.local/share/synth/custom")),
    );
    assert_eq!(chunks.id(Path::new("/home/me/scenes/lick.lua")), "lick.lua");
    assert_eq!(
        chunks.id(Path::new(
            "/home/me/.local/share/synth/custom/instruments/bass.lua"
        )),
        "custom/instruments/bass.lua"
    );
    assert_eq!(
        chunks.path("custom/instruments/bass.lua").as_deref(),
        Some("/home/me/.local/share/synth/custom/instruments/bass.lua")
    );
}

#[test]
fn a_name_too_long_for_lua_is_counted() {
    let deep = format!("/elsewhere/{}/bass.lua", "folder/".repeat(12));
    let chunks = Chunks::new(None, None);
    let id = chunks.id(Path::new(&deep));
    assert!(id.len() <= MOST, "{id}");
    assert!(id.ends_with("bass.lua"), "{id}");
    assert_eq!(chunks.path(&id).as_deref(), Some(deep.as_str()));
}
