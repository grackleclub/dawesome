use super::*;
use crate::spec::Effect;

/// A home folder with every stock file, plus `effect/{name}.lua` copied
/// from `tests/lua/live`.
fn home_with(test: &str, names: &[&str]) -> TempDir {
    let home = TempDir::new(test);
    home::ready(&home).unwrap();
    let live = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/live");
    for name in names {
        let file = format!("{name}.lua");
        std::fs::copy(live.join(&file), home.join("effect").join(&file)).unwrap();
    }
    home
}

fn load_home(home: &TempDir, source: &str) -> Result<Scene, Error> {
    let scene = home.join("scene.lua");
    std::fs::write(&scene, source).unwrap();
    load(&scene, 48000, Some(home), &settings())
}

#[test]
fn effects_keep_the_order_the_scene_lists_them_in() {
    let home = home_with("effects-order", &[]);
    let scene = load_home(
        &home,
        "return daw.scene({ effects = {
            daw.effect.reverb,
            daw.filter.lowpass({ cutoff = 800 }),
            daw.effect.reverb,
        } })",
    )
    .unwrap();

    assert!(matches!(
        scene.effects.as_slice(),
        [Effect::Script(_), Effect::Filter(_), Effect::Script(_)]
    ));
    assert_eq!(scene.effect_reports.len(), 3);
}

#[test]
fn a_lua_effect_is_its_file_and_builds_for_the_player() {
    let home = home_with("effects-file", &["svf"]);
    let scene = load_home(&home, "return daw.scene({ effects = { daw.effect.svf } })").unwrap();

    let [Effect::Script(script)] = scene.effects.as_slice() else {
        panic!("one Lua effect");
    };
    let file = std::fs::read_to_string(home.join("effect/svf.lua")).unwrap();
    assert_eq!(script.source, file);
    assert_eq!(links(scene.effects, 48_000.0).unwrap().len(), 1);
}

// text.lua reaches for `string`, which the audio thread's state lacks
#[test]
fn a_file_that_cannot_run_on_the_audio_thread_fails_the_scene() {
    let home = home_with("effects-text", &["text"]);
    let error = load_home(&home, "return daw.scene({ effects = { daw.effect.text } })")
        .err()
        .expect("the effect does not build");

    assert!(matches!(error.kind(), ErrorKind::Runtime { .. }));
}

#[test]
fn an_effect_that_is_not_a_table_from_a_constructor_is_refused() {
    let home = home_with("effects-plain", &[]);
    let error = load_home(
        &home,
        "return daw.scene({ effects = { { cutoff = 800 } } })",
    )
    .err()
    .expect("a plain table is no effect");

    assert!(matches!(error.kind(), ErrorKind::PlainTable { .. }));
}
