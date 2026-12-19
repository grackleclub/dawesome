use std::path::Path;

use super::*;

#[test]
fn a_path_under_the_working_folder_is_relative_to_it() {
    let shown = shown_from(
        Path::new("/w/s/scene/a.lua"),
        Some(Path::new("/w/s")),
        Some(Path::new("/w")),
    );
    assert_eq!(shown, "scene/a.lua");
}

#[test]
fn a_path_elsewhere_in_home_starts_with_tilde() {
    let shown = shown_from(
        Path::new("/h/data/a.lua"),
        Some(Path::new("/w")),
        Some(Path::new("/h")),
    );
    assert_eq!(
        shown,
        if cfg!(windows) {
            "/h/data/a.lua"
        } else {
            "~/data/a.lua"
        }
    );
}

#[test]
fn any_other_path_is_as_given() {
    assert_eq!(
        shown_from(
            Path::new("/tmp/a.lua"),
            Some(Path::new("/w")),
            Some(Path::new("/h"))
        ),
        "/tmp/a.lua"
    );
    assert_eq!(
        shown_from(
            Path::new("a.lua"),
            Some(Path::new("/w")),
            Some(Path::new("/h"))
        ),
        "a.lua"
    );
}

#[test]
fn the_working_folder_itself_is_not_empty() {
    assert_eq!(
        shown_from(Path::new("/w"), Some(Path::new("/w")), None),
        "/w"
    );
}
