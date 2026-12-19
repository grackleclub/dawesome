use super::*;

#[test]
fn a_missing_scene_file_is_matched_by_variant() {
    let path = std::env::temp_dir().join("dawesome-no-such-scene.lua");
    let error = load(&path, 48000, None, &settings())
        .err()
        .expect("no file");
    assert!(
        matches!(
            error.kind(),
            ErrorKind::NoHomeFile { looked, error: Some(_), .. } if *looked == [path.clone()]
        ),
        "{error:#}"
    );
}

#[test]
fn an_instrument_error_holds_its_label_and_line() {
    let name = "an_instrument_error_holds_its_label_and_line";
    let error = load_source(&case(name), "scene.lua", 48000)
        .err()
        .expect("loads");
    assert!(
        matches!(error.kind(), ErrorKind::OutOfRange { .. }),
        "{error}"
    );
    assert_eq!(
        error.path(),
        [
            PathSegment::Instrument("pad".to_string()),
            PathSegment::Field("envelope".to_string()),
            PathSegment::Field("sustain".to_string()),
        ]
    );
    let at = error.at().expect("placed");
    assert_eq!((at.file.as_str(), at.line), ("scene.lua", Some(1)));
}

#[test]
fn a_wrong_kind_holds_its_path() {
    let name = "a_wrong_kind_holds_its_path";
    let error = load_source(&case(name), "scene.lua", 48000)
        .err()
        .expect("loads");
    assert!(
        matches!(error.kind(), ErrorKind::WrongKind { .. }),
        "{error}"
    );
    let field = |name: &str| PathSegment::Field(name.to_string());
    assert_eq!(
        error.path(),
        [
            field("play"),
            PathSegment::Index(1),
            field("steps"),
            PathSegment::Index(1),
            PathSegment::Index(1),
            field("instrument"),
            field("envelope"),
        ]
    );
}

#[test]
fn a_scene_error_names_its_file_without_internal_frames() {
    let source = case("a_scene_error_names_its_file_without_internal_frames");
    let error = load_source(&source, "e.lua", 48000).err().expect("error()");
    // its only frame is the line it names, so no traceback is kept
    assert!(
        matches!(error.kind(), ErrorKind::Runtime { message, traceback }
            if message == "no tuning for this key" && traceback.is_empty()),
        "{:?}",
        error.kind()
    );
    let at = error.at().expect("placed");
    assert_eq!((at.file.as_str(), at.line), ("e.lua", Some(2)));
}

#[test]
fn a_runtime_error_keeps_frames_in_other_lines() {
    let error = load_source(
        &case("a_runtime_error_keeps_frames_in_other_lines"),
        "f.lua",
        48000,
    )
    .err()
    .expect("error()");
    let ErrorKind::Runtime { traceback, .. } = error.kind() else {
        panic!("{error}");
    };
    let frames: Vec<_> = traceback
        .iter()
        .map(|frame| (frame.at.line, frame.function.as_str()))
        .collect();
    assert_eq!(frames, [(Some(2), "in local 'fail'")], "{error}");
    assert_eq!(error.at().and_then(|at| at.line), Some(4));
}

#[test]
fn an_error_from_an_embedded_module_keeps_only_the_scene_frames() {
    let error = load_source(
        &case("an_error_from_an_embedded_module_keeps_only_the_scene_frames"),
        "g.lua",
        48000,
    )
    .err()
    .expect("offest");
    assert!(
        matches!(error.kind(), ErrorKind::Fault { traceback, .. } if traceback.is_empty()),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_traceback_of_only_internal_frames_is_dropped() {
    let error = mlua::Error::RuntimeError(
        "boom\nstack traceback:\n\t[C]: in ?\n\t[string \"daw.osc\"]:9: in function 'osc'"
            .to_string(),
    );
    assert!(
        matches!(error::trimmed(error), mlua::Error::RuntimeError(message) if message == "boom")
    );
}

#[test]
fn a_required_module_is_named_by_its_path() {
    let error = load(&fixture("bad_module"), 48000, None, &settings())
        .err()
        .expect("inner");
    // Lua cuts a long path to `...tail`, so only the file name is fixed
    let at = error.at().expect("placed");
    assert!(at.file.ends_with("bad.lua"), "{at}");
    assert_eq!(at.line, Some(1));
    assert!(
        matches!(error.kind(), ErrorKind::Runtime { message, .. } if message == "inner"),
        "{:?}",
        error.kind()
    );
}
