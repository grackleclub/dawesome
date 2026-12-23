use super::*;
use crate::script::tests::TempDir;

/// `source` written as `{folder}/{name}.lua` in a scratch folder, and
/// loaded as a preset of `folder`.
fn load(folder: &'static str, name: &str, source: &str) -> (Result<Scene, Error>, String) {
    let dir = TempDir::new("presets");
    let path = dir.join(folder).join(format!("{name}.lua"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, source).unwrap();
    let loaded =
        super::super::load_preset(&path, folder, 48000, None, &super::super::config_defaults());
    (loaded, path.display().to_string())
}

#[test]
fn a_preset_of_the_wrong_kind_names_expected_and_got() {
    let (loaded, file) = load("instrument", "lead", "return function(t) return t end");
    let Err(error) = loaded else { panic!("loaded") };
    assert!(matches!(
        error.kind(),
        ErrorKind::FileKind {
            folder: "instrument",
            expected: "instrument",
            got,
        } if got == "function"
    ));
    assert_eq!(error.at().map(|at| at.file.as_str()), Some(file.as_str()));
}

#[test]
fn a_constructed_preset_of_the_wrong_kind_is_named_by_its_stamp() {
    let (loaded, _) = load("effect", "lead", "return daw.instrument({})");
    let Err(error) = loaded else { panic!("loaded") };
    assert!(matches!(
        error.kind(),
        ErrorKind::FileKind { expected: "filter", got, .. } if got == "instrument"
    ));
}

#[test]
fn a_buzzing_wave_warns_at_its_own_file() {
    let (loaded, file) = load("wave", "ramp", "return function(t) return 2 * t - 1 end");
    let scene = loaded.unwrap();
    let seam = scene
        .every()
        .find(|(_, d)| matches!(d.kind, DiagnosticKind::Seam { .. }))
        .map(|(about, d)| (about, d.at.clone()));
    assert_eq!(seam, Some((Some("ramp"), Some(file))));
}

#[test]
fn every_kind_of_preset_loads_when_sound() {
    let cases = [
        ("instrument", "return daw.instrument({})"),
        (
            "envelope",
            "return daw.envelope({ attack = 5, release = 50 })",
        ),
        (
            "wave",
            "return function(t) return math.sin(2 * math.pi * t) end",
        ),
        ("slope", "return function(t) return t end"),
        ("temperament", "return daw.temperament.equal(19)"),
        (
            "tuning",
            "return daw.tuning({ temperament = daw.temperament.equal(19), reference = { note = 69, hz = 432 } })",
        ),
        ("effect", "return daw.filter.lowpass({ cutoff = 800 })"),
        ("keyboard", "return daw.keyboard.qwerty"),
        (
            "device",
            r#"return daw.input.midi.device({ name = "pads" })"#,
        ),
        (
            "pattern",
            "return function(lead) return { lead:note(60) } end",
        ),
    ];
    for (folder, source) in cases {
        let (loaded, _) = load(folder, "x", source);
        assert!(loaded.is_ok_and(|scene| scene.clean()), "{folder}");
    }
}

#[test]
fn a_broken_layout_fails_as_a_keyboard_would() {
    let (loaded, _) = load("keyboard", "x", "return { name = \"x\", notes = {} }");
    assert!(loaded.is_err());
}
