use crate::spec::{DiagnosticKind, Instrument, Key};

use super::bake::{inspect, rising_zero};
use super::*;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// A scratch folder, removed on drop so a panicking test cleans up too.
pub(crate) struct TempDir(tempfile::TempDir);

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        Self(scratch(name))
    }
}

/// Named `synth-{name}-*` so leftovers from a killed run stay recognisable.
pub(crate) fn scratch(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("synth-{name}-"))
        .tempdir()
        .unwrap()
}

impl std::ops::Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.0.path()
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        self.0.path()
    }
}

fn wave_from(f: impl Fn(f32) -> f32, points: usize) -> Vec<f32> {
    (0..points)
        .map(|i| f(i as f32 / points as f32).clamp(-1.0, 1.0))
        .collect()
}

fn triangle(phase: f32) -> f32 {
    if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    }
}

/// A linear stage `ms` long; at the 1000 Hz rate inspect is given
/// below, one sample per ms.
fn segment(ms: f64) -> crate::spec::Segment {
    crate::spec::Segment {
        curve: vec![0.0, 1.0],
        ms,
    }
}

fn instrument_with(wave: Vec<f32>) -> Instrument {
    released_after(wave, 2.0)
}

fn released_after(wave: Vec<f32>, release_ms: f64) -> Instrument {
    Instrument::new(
        wave.into(),
        segment(2.0),
        segment(1.0),
        0.7,
        segment(release_ms),
        1,
    )
    .unwrap()
}

#[test]
fn clean_triangle_raises_nothing() {
    let report = inspect(&instrument_with(wave_from(triangle, 2048)), 1000, &[0], &[]);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.peak, 1.0);
    assert!(report.dc.abs() < 1e-6);
}

#[test]
fn flags_clamping() {
    let report = inspect(
        &instrument_with(wave_from(triangle, 2048)),
        1000,
        &[17],
        &[],
    );
    assert!(report.diagnostics.iter().any(|d| d.kind
        == DiagnosticKind::WaveClamped {
            wave: None,
            points: 17
        }));
}

#[test]
fn flags_dc_offset() {
    // a triangle lifted entirely above zero
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.4 + 0.5, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::DcOffset { .. })));
}

#[test]
fn flags_wrap_discontinuity() {
    // a saw ends at +1 and restarts at -1: a step of 2.0 every cycle
    let report = inspect(
        &instrument_with(wave_from(|p| 2.0 * p - 1.0, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::Seam { .. })));
}

#[test]
fn a_jump_the_shape_already_makes_is_not_flagged_at_the_wrap() {
    // a square jumps mid-cycle as well as at the wrap, so the wrap is no
    // rougher than the shape
    let report = inspect(
        &instrument_with(wave_from(|p| if p < 0.5 { 1.0 } else { -1.0 }, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(!report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::Seam { .. })));
}

#[test]
fn flags_a_wave_that_never_rises_through_zero() {
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.4 + 0.5, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::NoRisingZero { wave: None }));
}

#[test]
fn a_cycle_starts_at_its_first_rise_through_zero() {
    // a saw reaches 0 exactly, halfway
    let saw = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75];
    assert_eq!(rising_zero(&saw), Some(4));
    // a square never touches 0, so the first positive point after the
    // crossing counts
    assert_eq!(rising_zero(&[-1.0, -1.0, 1.0, 1.0]), Some(2));
    // the point before the first is the last, since a cycle wraps
    assert_eq!(rising_zero(&[1.0, 1.0, -1.0, -1.0]), Some(0));
    assert_eq!(rising_zero(&[0.5, 0.25, 0.5, 0.75]), None);
}

#[test]
fn a_saw_bakes_starting_from_zero_rising() {
    let scene = load_source(
        &case("a_saw_bakes_starting_from_zero_rising"),
        "test",
        48000,
    )
    .unwrap();
    let wave = scene.timeline.instruments[0].wave().frame(0);
    assert_eq!(wave[0], 0.0);
    assert!(wave[1] > 0.0);
    assert!(wave[wave.len() - 1] < 0.0);
}

#[test]
fn flags_weak_peak() {
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.2, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::LowPeak { wave: None, .. })));
}

#[test]
fn flags_zero_release() {
    // sustain outside 0..1 is no longer a warning here: schema::ENVELOPE
    // rejects it before anything is baked
    let instrument = released_after(wave_from(triangle, 2048), 0.0);
    let report = inspect(&instrument, 1000, &[0], &[]);
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::ReleaseZero));
}

// 48000 Hz at 60 bpm makes one beat exactly 48000 samples.
// `steps` may play the instruments `a` and `b`.
fn seq(steps: &str) -> Scene {
    let source = format!(
        r#"
        local a, b = synth.instrument({{}}), synth.instrument({{}})
        return synth.scene({{
            bpm = 60,
            play = {{ synth.sequence({{ steps = {steps} }}) }},
        }})
        "#
    );
    load_source(&source, "test", 48000).unwrap()
}

#[test]
fn steps_land_one_beat_apart() {
    let scene = seq("{ a:note(69), synth.rest, a:note(69) }");
    let ons: Vec<u64> = scene
        .timeline
        .events
        .iter()
        .filter(|(_, e)| matches!(e, crate::spec::Event::NoteOn { .. }))
        .map(|(at, _)| *at)
        .collect();

    // step 1 at sample 0, step 3 two beats later; the rest emits nothing
    assert_eq!(ons, vec![0, 96_000]);
}

#[test]
fn duration_sets_the_off_position() {
    let scene = seq("{ a:note(69, { duration = 0.25 }) }");
    let offs: Vec<u64> = scene
        .timeline
        .events
        .iter()
        .filter(|(_, e)| matches!(e, crate::spec::Event::NoteOff { .. }))
        .map(|(at, _)| *at)
        .collect();

    assert_eq!(offs, vec![12_000]); // a quarter of one beat
}

fn offs(scene: &Scene) -> Vec<u64> {
    scene
        .timeline
        .events
        .iter()
        .filter(|(_, e)| matches!(e, crate::spec::Event::NoteOff { .. }))
        .map(|(at, _)| *at)
        .collect()
}

#[test]
fn a_long_note_keeps_its_off_under_a_different_pitch() {
    // duration 3 ends at beat 3, past the note on beat 1. A different pitch
    // takes another voice, so the long note still needs its own release.
    let scene = seq("{ a:note(69, { duration = 3 }), a:note(72) }");
    assert_eq!(offs(&scene), vec![48_000 + 24_000, 3 * 48_000]);
}

#[test]
fn a_long_note_keeps_its_off_under_another_instrument() {
    let scene = seq("{ a:note(69, { duration = 3 }), b:note(69) }");
    assert_eq!(offs(&scene), vec![48_000 + 24_000, 3 * 48_000]);
}

#[test]
fn a_long_note_emits_no_off_when_its_pitch_retriggers() {
    // the retrigger takes this note's voice; left unclamped, the Off at
    // beat 3 would release the *second* note instead
    let scene = seq("{ a:note(69, { duration = 3 }), a:note(69) }");

    let offs = scene
        .timeline
        .events
        .iter()
        .filter(|(_, e)| matches!(e, crate::spec::Event::NoteOff { .. }))
        .count();
    assert_eq!(offs, 1, "only the final note should emit an off");

    let last = scene.timeline.events.last().unwrap();
    assert!(matches!(last.1, crate::spec::Event::NoteOff { .. }));
    assert_eq!(last.0, 48_000 + 24_000); // beat 1 plus half a beat
}

#[test]
fn an_off_landing_on_its_retrigger_is_dropped() {
    // duration 1 ends on the very sample the retrigger starts. The clamp
    // keeps only Offs strictly before it, so the retrigger's own Off is the
    // one that ends the voice
    let scene = seq("{ a:note(69, { duration = 1 }), a:note(69) }");
    assert_eq!(offs(&scene), vec![48_000 + 24_000]);
}

#[test]
fn an_off_landing_on_a_different_pitch_is_kept() {
    let scene = seq("{ a:note(69, { duration = 1 }), a:note(72) }");
    assert_eq!(offs(&scene), vec![48_000, 48_000 + 24_000]);
}

fn note_ons(scene: &Scene) -> Vec<(u64, usize, u8)> {
    scene
        .timeline
        .events
        .iter()
        .filter_map(|(at, e)| match e {
            crate::spec::Event::NoteOn {
                instrument, note, ..
            } => Some((*at, *instrument, *note)),
            crate::spec::Event::NoteOff { .. }
            | crate::spec::Event::AllNotesOff { .. }
            | crate::spec::Event::AllSoundOff { .. } => None,
        })
        .collect()
}

#[test]
fn each_note_plays_on_its_own_instrument() {
    let scene = seq("{ a:note(69), a:note(71), b:note(72) }");
    let used: Vec<usize> = note_ons(&scene).iter().map(|on| on.1).collect();
    assert_eq!(used[0], used[1]);
    assert_ne!(used[1], used[2]);
}

#[test]
fn an_instrument_bakes_once_however_many_notes_it_plays() {
    let scene = seq("{ a:note(60), a:note(62), a:note(64) }");
    assert_eq!(scene.timeline.instruments.len(), 1);
    assert_eq!(scene.reports.len(), 1);
}

#[test]
fn two_calls_with_the_same_options_are_two_instruments() {
    let scene = seq("{ synth.instrument({}):note(60), synth.instrument({}):note(60) }");
    assert_eq!(scene.timeline.instruments.len(), 2);
}

#[test]
fn instruments_are_numbered_in_the_order_the_notes_reach_them() {
    let scene = seq("{ b:note(60), a:note(62), b:note(64) }");
    let used: Vec<usize> = note_ons(&scene).iter().map(|on| on.1).collect();
    assert_eq!(used, vec![0, 1, 0]);
}

#[test]
fn a_chord_and_a_list_start_together_on_one_step() {
    let scene = seq("{ { a:notes({ 60, 64 }), b:note(36) }, synth.rest, a:note(67) }");
    assert_eq!(
        note_ons(&scene),
        vec![(0, 0, 60), (0, 0, 64), (0, 1, 36), (96_000, 0, 67)]
    );
    assert_eq!(scene.sequences[0].steps, 3);
}

#[test]
fn a_name_labels_the_report() {
    let scene = seq(r#"{ synth.instrument({ name = "kit" }):note(36) }"#);
    assert_eq!(scene.reports[0].0, "kit");
}

#[test]
fn an_unnamed_instrument_is_labelled_by_its_line() {
    let scene = seq("{ a:note(60) }");
    assert_eq!(scene.reports[0].0, "test:2");
}

#[test]
fn two_instruments_with_one_name_show_their_lines() {
    let scene = seq(r#"{
            synth.instrument({ name = "kit" }):note(36),
            synth.instrument({ name = "kit" }):note(38),
        }"#);
    let labels: Vec<&str> = scene
        .reports
        .iter()
        .map(|(label, _)| label.as_str())
        .collect();
    assert_eq!(labels, vec!["kit (test:6)", "kit (test:7)"]);
}

#[test]
fn an_instrument_from_the_home_folder_is_labelled_by_its_file() {
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/loader/home");
    let scene = load(
        &fixture("from_home"),
        48000,
        Some(&custom),
        warn(),
        Box::new(drop),
    )
    .unwrap();
    assert_eq!(scene.reports[0].0, "lead");
}

#[test]
fn a_scene_playing_many_instruments_warns() {
    let source = r#"
        local steps = {}
        for i = 1, 3 do
            steps[i] = synth.instrument({}):note(60)
        end
        return synth.scene({ play = { synth.sequence({ steps = steps }) } })
    "#;
    let load = |most| load_in(source, "test", 48000, None, None, most, Box::new(drop)).unwrap();
    assert!(load(3).clean());
    let scene = load(2);
    assert_eq!(scene.diagnostics.len(), 1);
    assert_eq!(
        scene.diagnostics[0].kind,
        DiagnosticKind::Instruments { built: 3, most: 2 }
    );
    assert!(!scene.clean());
}

fn with_voices(voice_count: &str) -> Result<Scene, Error> {
    let source = format!(
        r#"
        return synth.scene({{
            bpm = 60,
            play = {{ synth.sequence({{
                steps = {{ synth.instrument({{ {voice_count} }}):note(69) }},
            }}) }},
        }})
        "#
    );
    load_source(&source, "test", 48000)
}

#[test]
fn voice_count_defaults_to_32() {
    let scene = with_voices("").unwrap();
    assert_eq!(scene.timeline.instruments[0].voice_count(), 32);
}

#[test]
fn voice_count_reaches_the_instrument() {
    let scene = with_voices("voice_count = 8").unwrap();
    assert_eq!(scene.timeline.instruments[0].voice_count(), 8);
}

#[test]
fn a_step_emits_its_midi_note() {
    let scene = seq("{ a:note(69) }");
    match scene.timeline.events[0].1 {
        crate::spec::Event::NoteOn { note, .. } => assert_eq!(note, 69),
        _ => panic!("expected a note on first"),
    }
}

fn one_instrument(attack_ms: u32, rate: u32) -> Scene {
    let source = format!(
        r#"
        local a = synth.instrument({{
            oscillator = synth.osc({{ waveforms = {{ synth.wave.triangle }} }}),
            envelope = synth.envelope({{
                attack = {attack_ms}, decay = 120,
                sustain = 0.7, release = 250,
            }}),
        }})
        return synth.scene({{
            play = {{ synth.sequence({{ steps = {{ a:note(60) }} }}) }},
        }})
        "#
    );
    load_source(&source, "test", rate).unwrap()
}

// `body` may play the instruments `a` and `b`.
fn arranged(body: &str) -> Scene {
    let source = format!(
        r#"
        local a, b = synth.instrument({{}}), synth.instrument({{}})
        return synth.scene({{
            bpm = 60,
            play = {{ synth.sequence({{
                {body}
            }}) }},
        }})
        "#
    );
    load_source(&source, "test", 48000).unwrap()
}

#[test]
fn the_anchor_key_lands_on_its_note() {
    let scene = with_keyboard("synth.input.keyboard({})").unwrap();
    let notes = &scene.keymap.notes;

    assert_eq!(notes.get(&'a'), Some(&69)); // concert A
    assert_eq!(notes.get(&'s'), Some(&70)); // chromatic along the row
    assert_eq!(notes.get(&'z'), Some(&64)); // one row down is a 4th below
    assert_eq!(notes.get(&'q'), Some(&74)); // one row up is a 4th above
    assert_eq!(notes.get(&'A'), Some(&81)); // shifted is an octave up
    assert_eq!(notes.get(&'!'), Some(&91)); // and works on the number row
}

#[test]
fn changing_offset_keeps_the_anchor_on_pitch() {
    // a mandolin layout: rows a 5th apart instead of a 4th
    let scene = load_source(
        &case("changing_offset_keeps_the_anchor_on_pitch"),
        "test",
        48000,
    )
    .unwrap();

    assert_eq!(scene.keymap.notes.get(&'a'), Some(&69), "anchor holds");
    assert_eq!(scene.keymap.notes.get(&'q'), Some(&76), "a 5th above");
}

/// Loads a scene whose keyboard is `keyboard`, a Lua expression.
pub(crate) fn with_keyboard(keyboard: &str) -> Result<Scene, Error> {
    let source = format!(
        r#"
        return synth.scene({{
            input = {{ {keyboard} }},
        }})
        "#
    );
    load_source(&source, "test", 48000)
}

/// Loads a scene with instruments `a` and `b`, playing `a` once, whose
/// keyboard keys is wired by `wiring`, a Lua statement.
fn wired(wiring: &str) -> Scene {
    let source = format!(
        r#"
        local a, b = synth.instrument({{}}), synth.instrument({{}})
        local keys = synth.input.keyboard({{}})
        {wiring}
        return synth.scene({{
            play = {{ synth.sequence({{ steps = {{ a:note(60) }} }}) }},
            input = {{ keys }},
        }})
        "#
    );
    load_source(&source, "test", 48000).unwrap()
}

#[test]
fn the_keyboard_plays_the_instrument_it_is_connected_to() {
    let scene = wired("keys:connect(b)");
    assert_eq!(
        scene.timeline.instruments.len(),
        2,
        "b is baked for the keys"
    );
    assert_eq!(scene.keymap.instruments, vec![1]);
    assert!(scene.clean());
}

#[test]
fn connecting_twice_layers_both() {
    assert_eq!(
        wired("keys:connect(b) keys:connect(a)").keymap.instruments,
        vec![1, 0]
    );
    assert_eq!(
        wired("keys:connect(a) keys:connect(a)").keymap.instruments,
        vec![0]
    );
}

#[test]
fn midi_inputs_keep_their_device_channel_and_connections() {
    use crate::spec::{Device, MidiInput};
    let source = r#"
        local a, b = synth.instrument({}), synth.instrument({})
        local keys = synth.input.keyboard({})
        local lower = synth.input.midi({
            device = synth.input.midi.device({ name = "KeyStep" }),
            channel = 2,
        })
        local pads = synth.input.midi({ channel = 10 })
        local all = synth.input.midi()
        keys:connect(a)
        lower:connect(b)
        pads:connect(a)
        pads:connect(b)
        all:connect(b)
        return synth.scene({ input = { lower, keys, pads, all } })
    "#;
    let scene = load_source(source, "test", 48000).unwrap();
    assert_eq!(scene.keymap.instruments, vec![0]);
    assert_eq!(
        scene.midi,
        vec![
            MidiInput {
                device: Device::Named("KeyStep".to_string()),
                channel: Some(2),
                instruments: vec![1],
            },
            MidiInput {
                device: Device::Auto,
                channel: Some(10),
                instruments: vec![0, 1],
            },
            MidiInput {
                device: Device::Auto,
                channel: None,
                instruments: vec![1],
            },
        ]
    );
    assert!(scene.clean());
}

#[test]
fn a_scene_with_no_input_plays_no_keys_but_keeps_its_controls() {
    let scene = one_instrument(10, 48000);
    assert!(scene.keymap.notes.is_empty());
    assert!(scene.keymap.instruments.is_empty());
    assert!(!scene.keymap.stop.is_empty());
    assert!(!scene.keymap.quit_now.is_empty());
}

#[test]
fn structure_records_an_instrument_only_the_keys_reach() {
    let scene = wired("keys:connect(b)");
    let found: Vec<(&str, &str)> = scene
        .structure
        .iter()
        .filter(|node| node.kind == "instrument" || node.kind == "keyboard")
        .map(|node| (node.path.as_str(), node.kind.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("input[1]", "keyboard"),
            ("input[1].connected[1]", "instrument"),
            ("play[1].steps[1][1].instrument", "instrument"),
        ]
    );
}

#[test]
fn a_scene_can_write_its_own_notes() {
    let scene = with_keyboard(
        r#"synth.input.keyboard({ layout = {
            notes = { a = 60, ["é"] = 62 }, octave_up = {}, octave_down = {}, help = {},
        } })"#,
    )
    .unwrap();

    assert_eq!(scene.keymap.notes.len(), 2);
    assert_eq!(scene.keymap.notes.get(&'a'), Some(&60));
    assert_eq!(scene.keymap.notes.get(&'é'), Some(&62));
    assert_eq!(scene.keymap.name, None, "unnamed notes read as custom");
}

#[test]
fn a_scene_with_no_play_has_no_sequences_or_events() {
    let scene = with_keyboard("synth.input.keyboard({})").unwrap();
    assert!(scene.timeline.instruments.is_empty());
    assert!(scene.timeline.events.is_empty());
    assert!(scene.sequences.is_empty());
}

#[test]
fn the_default_layout_is_named() {
    let scene = with_keyboard("synth.input.keyboard({})").unwrap();
    assert_eq!(scene.keymap.name.as_deref(), Some("qwerty"));
}

#[test]
fn the_grid_reads_keys_outside_ascii() {
    let scene = with_keyboard(
        r#"synth.input.keyboard({ layout = synth.input.keyboard.grid({
            note = 60,
            template = {
                anchor = "ö", rows = { "äöü" }, shifted = { "ÄÖÜ" },
                octave_up = {}, octave_down = {}, help = {},
            },
        }) })"#,
    )
    .unwrap();
    let notes = &scene.keymap.notes;

    assert_eq!(notes.get(&'ä'), Some(&59));
    assert_eq!(notes.get(&'ü'), Some(&61));
    assert_eq!(notes.get(&'Ö'), Some(&72));
}

#[test]
fn every_built_in_layout_loads_with_a4_on_its_anchor() {
    for (layout, anchor) in [
        ("qwerty", 'a'),
        ("qwertz", 'a'),
        ("azerty", 'q'),
        ("dvorak", 'a'),
        ("colemak", 'a'),
    ] {
        let scene = with_keyboard(&format!(
            "synth.input.keyboard({{ layout = synth.keyboard.{layout} }})"
        ))
        .unwrap_or_else(|error| panic!("{layout}: {error:#}"));
        let keymap = &scene.keymap;
        assert_eq!(keymap.name.as_deref(), Some(layout));
        assert_eq!(keymap.notes.get(&anchor), Some(&69), "{layout}");
    }
}

#[test]
fn a_position_plays_the_same_note_in_every_layout() {
    // the top row's fourth key: r on qwerty, p on dvorak, r on azerty
    for (layout, key) in [
        ("qwerty", 'r'),
        ("dvorak", 'p'),
        ("azerty", 'r'),
        ("colemak", 'p'),
    ] {
        let scene = with_keyboard(&format!(
            "synth.input.keyboard({{ layout = synth.keyboard.{layout} }})"
        ))
        .unwrap();
        assert_eq!(scene.keymap.notes.get(&key), Some(&77), "{layout}");
    }
}

#[test]
fn a_layout_brings_its_own_control_keys() {
    // qwerty's octave and help characters are notes on qwertz
    let scene = with_keyboard("synth.input.keyboard({ layout = synth.keyboard.qwertz })").unwrap();
    let keymap = &scene.keymap;

    assert!(keymap.notes.contains_key(&'='), "shift 0 plays");
    assert!(keymap.notes.contains_key(&'/'), "shift 7 plays");
    assert_eq!(keymap.octave_down, vec![Key::Char('ß'), Key::Char('?')]);
    assert_eq!(keymap.help, vec![Key::Char('-'), Key::Char('_')]);
}

#[test]
fn a_keyboard_control_replaces_the_layouts() {
    let keymap = load_source(
        &case("a_keyboard_control_replaces_the_layouts"),
        "test",
        48000,
    )
    .unwrap()
    .keymap;

    assert_eq!(keymap.octave_up, vec![Key::Char(']')]);
    assert_eq!(keymap.octave_down, vec![Key::Char('-'), Key::Char('_')]);
    assert_eq!(keymap.name.as_deref(), Some("qwerty"));
}

#[test]
fn the_keyboard_starts_an_octave_down_by_default() {
    let keymap = with_keyboard("synth.input.keyboard({})").unwrap().keymap;
    assert_eq!(
        (keymap.octave, keymap.octave_low, keymap.octave_high),
        (-1, 2, 3)
    );
}

#[test]
fn octave_limits_are_set_separately() {
    let keymap =
        with_keyboard("synth.input.keyboard({ octave = 0, octave_low = 3, octave_high = 4 })")
            .unwrap()
            .keymap;
    assert_eq!(
        (keymap.octave, keymap.octave_low, keymap.octave_high),
        (0, 3, 4)
    );
}

#[test]
fn an_octave_out_of_bounds_is_named() {
    for (field, expected) in [
        (
            "octave = 11",
            r#"OutOfRange { value: 11.0, bound: "-10 to 10" }"#,
        ),
        (
            "octave_low = -1",
            r#"OutOfRange { value: -1.0, bound: "0 to 10" }"#,
        ),
        (
            "octave_high = 1.5",
            r#"WrongType { expected: "a whole number", .. }"#,
        ),
        (
            "octave_range = 4",
            r#"UnknownField { field: "octave_range", .. }"#,
        ),
    ] {
        let error = with_keyboard(&format!("synth.input.keyboard({{ {field} }})"))
            .err()
            .expect(field);
        let got = format!("{:?}", error.kind());
        assert!(matches_debug(&got, expected), "{field}: {got}");
    }
}

#[test]
fn a_note_outside_midi_is_named() {
    for (note, value) in [("128", 128.0), ("-1", -1.0), ("60.5", 60.5)] {
        let error = with_keyboard(&format!(
            "synth.input.keyboard({{ layout = {{
                notes = {{ a = {note} }}, octave_up = {{}}, octave_down = {{}}, help = {{}},
            }} }})"
        ))
        .err()
        .expect("not a MIDI note");
        assert!(
            matches!(error.kind(), ErrorKind::NoteRange { key, value: got }
                if key == "a" && *got == value),
            "{:?}",
            error.kind()
        );
    }
}

#[test]
fn the_frequency_table_covers_every_midi_note() {
    let scene = one_instrument(10, 48000);
    let hz = |note| scene.freqs.hz(note).unwrap();
    assert!(scene.freqs.hz(127).is_some());
    assert!((hz(69) - 440.0).abs() < 0.01);
    assert!((hz(81) - 880.0).abs() < 0.01);
    assert!((hz(57) - 220.0).abs() < 0.01);
}

#[test]
fn a_scene_tuning_replaces_equal_temperament() {
    let scene = load_source(
        &case("a_scene_tuning_replaces_equal_temperament"),
        "test",
        48000,
    )
    .unwrap();
    let hz = |note| scene.freqs.hz(note).unwrap();
    assert!((hz(69) - 432.0).abs() < 0.01);
    // 19 steps up is one octave in 19-EDO
    assert!((hz(88) - 864.0).abs() < 0.01);
}

#[test]
fn constructors_leave_the_callers_table_alone() {
    // a scene reusing one options table must not find defaults written into it
    load_source(
        &case("constructors_leave_the_callers_table_alone"),
        "test",
        48000,
    )
    .unwrap();
}

#[test]
fn list_builds_from_a_function_body() {
    // the point of seq.list: a loop inline where its result is used
    let scene = arranged(
        r#"
        chain = synth.sequence.list(function(add)
            local x = synth.sequence.list(function(add)
                for _ = 1, 3 do
                    add(a:note(60))
                    add(synth.rest, {})
                end
            end)
            for _ = 1, 2 do add(x) end
        end),
        "#,
    );

    // 3 iterations × 3 steps = 9 per pattern, chained twice
    assert_eq!(scene.sequences[0].steps, 18);
    assert_eq!(scene.sequences[0].chain, 2);
}

#[test]
fn a_chain_concatenates_patterns() {
    let scene = arranged(
        r#"
        chain = { { a:note(60), a:note(61) }, { a:note(70) }, { a:note(60), a:note(61) } },
        "#,
    );
    assert_eq!(scene.sequences[0].steps, 5); // 2 + 1 + 2
}

#[test]
fn loop_repeats_the_whole_chain() {
    let scene = arranged(
        r#"
        chain = { { a:note(60), synth.rest } },
        loop = 3,
        "#,
    );
    assert_eq!(scene.sequences[0].steps, 6); // 2 steps × 1 chain entry × 3 loops
}

// A stage's levels, sample by sample, as render reads them: stretched to
// its length at `rate` and scaled from `from` to `to`.
fn levels(stage: &crate::spec::Segment, rate: f64, from: f32, to: f32) -> Vec<f32> {
    let len = stage.samples(rate);
    (0..len)
        .map(|i| from + (to - from) * stage.along(i, len))
        .collect()
}

// The slopes are Lua, so they are exercised through a real bake. Rate
// 1000 makes milliseconds map 1:1 to samples, so ms is the step count.
// attack rises 0 -> 1, release falls sustain -> 0.
fn baked(ctor: &str, ms: u32) -> (Vec<f32>, Vec<f32>) {
    let source = format!(
        r#"
        local slope = synth.slope
        local a = synth.instrument({{
            oscillator = synth.osc({{ waveforms = {{ synth.wave.triangle }} }}),
            envelope = synth.envelope({{
                attack = {ms},
                attack_curve = {ctor},
                sustain = 1,
                release = {ms},
                release_curve = {ctor},
            }}),
        }})
        return synth.scene({{
            play = {{ synth.sequence({{ steps = {{ a:note(60) }} }}) }},
        }})
        "#
    );
    let scene = load_source(&source, "test", 1000).unwrap();
    let instrument = &scene.timeline.instruments[0];
    (
        levels(instrument.attack(), 1000.0, 0.0, 1.0),
        levels(instrument.release(), 1000.0, 1.0, 0.0),
    )
}

#[test]
fn an_exponential_slope_starts_at_initial_and_curves() {
    let (attack, _) = baked("slope.exponential(3)", 8);

    assert_eq!(attack.len(), 8);
    assert_eq!(attack[0], 0.0, "starts exactly at initial, like linear");

    // hand-checked against (1 - e^-3t) / (1 - e^-3)
    for (index, expected) in [(1, 0.329), (2, 0.555), (4, 0.818), (7, 0.976)] {
        assert!(
            (attack[index] - expected).abs() < 1e-3,
            "attack[{index}] = {} want {expected}",
            attack[index]
        );
    }

    // curved, not straight: linear puts the midpoint at 0.5
    let (linear, _) = baked("slope.linear", 8);
    assert!(attack[4] > linear[4] + 0.2);
}

#[test]
fn an_exponential_slope_runs_in_both_directions() {
    let (_, release) = baked("slope.exponential(3)", 8);

    assert_eq!(release[0], 1.0);
    for pair in release.windows(2) {
        assert!(
            pair[1] < pair[0],
            "a falling segment must decrease: {release:?}"
        );
    }
    // the classic quick drop and long tail: past halfway in one eighth
    assert!(release[1] < 0.7);
}

#[test]
fn any_function_of_t_is_a_curve() {
    let (attack, release) = baked("function(t) return t * t end", 4);
    assert_eq!(attack, [0.0, 0.0625, 0.25, 0.5625]);
    // the same shape, scaled to fall from sustain (1) to 0
    assert_eq!(release, [1.0, 0.9375, 0.75, 0.4375]);
}

#[test]
fn a_curve_outside_0_to_1_is_clamped_and_named() {
    let scene = load_source(
        &case("a_curve_outside_0_to_1_is_clamped_and_named"),
        "test",
        1000,
    )
    .unwrap();
    let curve = &scene.timeline.instruments[0].attack().curve;
    assert!(curve.iter().all(|&along| along == 1.0), "{curve:?}");
    let report = &scene.reports[0].1;
    assert!(
        report.diagnostics.iter().any(|d| d.kind
            == DiagnosticKind::CurveClamped {
                field: "attack_curve",
                points: 1025,
            }),
        "{:?}",
        report.diagnostics
    );
    assert!(!scene.clean());
}

#[test]
fn a_zero_length_slope_is_empty() {
    assert!(baked("slope.exponential(3)", 0).0.is_empty());
    assert!(baked("slope.linear", 0).0.is_empty());
}

#[test]
fn bakes_the_triangle_landmarks() {
    let scene = one_instrument(10, 48000);
    let table = &scene.timeline.instruments[0].wave();
    // one waveform is a table of one frame, until wavetables add more
    assert_eq!(table.frame_count(), 1);
    let wave = table.frame(0);
    assert_eq!(wave.len(), 2048);

    for (index, expected) in [(0, 0.0), (512, 1.0), (1024, 0.0), (1536, -1.0)] {
        assert!(
            (wave[index] - expected).abs() < 1e-4,
            "wave[{index}] = {} want {expected}",
            wave[index]
        );
    }
}

// stretching reads between baked points, so a long stage at a high rate
// must still match the curve itself, sample by sample
#[test]
fn a_stretched_curve_matches_the_curve() {
    let rate = 96000.0;
    let scene = load_source(
        &case("a_stretched_curve_matches_the_curve"),
        "test",
        rate as u32,
    )
    .unwrap();
    let attack = levels(scene.timeline.instruments[0].attack(), rate, 0.0, 1.0);
    assert_eq!(attack.len(), 192_000);
    let exact = |t: f64| (1.0 - (-3.0 * t).exp()) / (1.0 - (-3.0f64).exp());
    for (i, &level) in attack.iter().enumerate() {
        let want = exact(i as f64 / attack.len() as f64);
        assert!(
            (f64::from(level) - want).abs() < 1e-5,
            "attack[{i}] = {level} want {want}"
        );
    }
}

#[test]
fn a_curve_is_baked_once_whatever_its_length_or_rate() {
    let short = one_instrument(10, 48000);
    let long = one_instrument(2000, 96000);
    let (short, long) = (
        &short.timeline.instruments[0].attack(),
        &long.timeline.instruments[0].attack(),
    );
    assert_eq!(short.curve.len(), 1025);
    assert_eq!(short.curve, long.curve);

    // the length is stretched to at playback
    assert_eq!(short.samples(48000.0), 480);
    assert_eq!(short.samples(44100.0), 441);
    assert_eq!(long.samples(96000.0), 192_000);
}

/// A scene whose tuning is `tuning`, a Lua function expression.
fn with_tuning(tuning: &str, rate: u32) -> Result<Scene, Error> {
    let source = format!(
        r#"
        return synth.scene({{ tuning = {tuning} }})
        "#
    );
    load_source(&source, "test", rate)
}

#[test]
fn equal_temperament_is_clean_at_48k() {
    let scene = with_tuning("synth.tuning.equal({})", 48000).unwrap();
    assert!(
        scene.tuning_diagnostics.is_empty(),
        "{:?}",
        scene.tuning_diagnostics
    );
    assert!(scene.clean());
}

#[test]
fn a_tuning_that_is_not_a_positive_finite_hz_is_named() {
    for (body, hz) in [
        ("math.huge", f64::INFINITY),
        ("0/0", f64::NAN),
        ("0", 0.0),
        ("-440", -440.0),
        // finite as a Lua number, but too large for the f32 table
        ("1e300", 1e300),
    ] {
        let tuning = format!("function(note) if note == 69 then return {body} end return 440 end");
        let error = with_tuning(&tuning, 48000).err().expect(body);
        assert!(
            matches!(error.kind(), ErrorKind::TuningHz { note: 69, hz: got }
                if *got == hz || got.is_nan() && hz.is_nan()),
            "{body}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn notes_above_nyquist_warn_with_their_range() {
    // equal temperament reaches 12.5 kHz at note 127, over 8 kHz's Nyquist
    let scene = with_tuning("synth.tuning.equal({})", 16000).unwrap();
    assert!(!scene.clean());
    assert_eq!(
        scene.tuning_diagnostics[0].kind,
        DiagnosticKind::AboveNyquist {
            first: 120,
            last: 127,
            count: 8,
            nyquist: 8000.0,
            sample_rate: 16000,
        }
    );
}

#[test]
fn a_single_note_above_nyquist_is_named_alone() {
    let scene = with_tuning(
        "function(note) if note == 0 then return 30000 end return 440 end",
        48000,
    )
    .unwrap();
    assert!(
        matches!(
            scene.tuning_diagnostics[0].kind,
            DiagnosticKind::AboveNyquist {
                first: 0,
                last: 0,
                count: 1,
                ..
            }
        ),
        "{}",
        scene.tuning_diagnostics[0]
    );
}

// a scene with `filter = <expr>`, or no filter for ""
fn with_filter(filter: &str) -> Result<Scene, Error> {
    let field = if filter.is_empty() {
        String::new()
    } else {
        format!("filter = {filter},")
    };
    let source = format!(
        r#"
        local filter = synth.filter
        return synth.scene({{ {field} }})
        "#
    );
    load_source(&source, "test", 48000)
}

#[test]
fn no_filter_means_none() {
    assert_eq!(with_filter("").unwrap().filter, None);
}

#[test]
fn lowpass_reads_into_filter() {
    let scene = with_filter("filter.lowpass({ cutoff = 800 })").unwrap();
    assert_eq!(
        scene.filter,
        Some(crate::spec::Filter {
            kind: crate::spec::Kind::Lowpass,
            cutoff: 800.0,
            damping: std::f32::consts::SQRT_2,
            root: 1.0,
            cutoff_mod: None,
        })
    );
}

#[test]
fn cutoff_mod_bakes_an_lfo_in_its_unit() {
    for (depth, unit) in [
        ("depth_hz = 300", crate::spec::Unit::Hz),
        ("depth_octaves = 1.5", crate::spec::Unit::Octaves),
    ] {
        let lfo = format!("synth.lfo({{ rate = 0.5, {depth} }})");
        let scene = with_filter(&format!(
            "filter.lowpass({{ cutoff = 800, cutoff_mod = {lfo} }})"
        ))
        .unwrap();
        assert!(scene.clean());
        let sweep = scene.filter.unwrap().cutoff_mod.unwrap();
        assert_eq!(sweep.unit, unit);
        assert_eq!(sweep.lfo.rate, 0.5);
        assert!(
            [300.0, 1.5].contains(&sweep.lfo.depth),
            "{}",
            sweep.lfo.depth
        );
        assert_eq!(rising_zero(&sweep.lfo.cycle), Some(0));
    }
}

#[test]
fn bell_gain_converts_from_db() {
    let scene = with_filter("filter.bell({ cutoff = 1000, gain = 6 })").unwrap();
    let root = scene.filter.unwrap().root;
    assert!((root - 10f32.powf(6.0 / 80.0)).abs() < 1e-4, "root {root}");
}

#[test]
fn full_resonance_reaches_min_damping() {
    let scene = with_filter("filter.lowpass({ cutoff = 800, resonance = 1 })").unwrap();
    assert_eq!(scene.filter.unwrap().damping, crate::spec::MIN_DAMPING);
}

#[test]
fn filter_in_sequence_file() {
    let scene = load_source(&case("filter_in_sequence_file"), "test", 48000).unwrap();
    assert_eq!(scene.filter.unwrap().kind, crate::spec::Kind::Highpass);
}

#[test]
fn filter_report_keeps_written_values() {
    let scene = with_filter("filter.bell({ cutoff = 1000, resonance = 0.5, gain = 6 })").unwrap();
    let report = scene.filter_report.as_ref().unwrap();
    assert_eq!(report.kind, "bell");
    assert_eq!(report.cutoff, 1000.0);
    assert_eq!(report.resonance, Some(0.5));
    assert_eq!(report.gain, Some(6.0));
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert!(scene.clean());
}

#[test]
fn shelf_report_has_no_resonance() {
    let scene = with_filter("filter.low_shelf({ cutoff = 200, gain = -3 })").unwrap();
    let report = scene.filter_report.unwrap();
    assert_eq!(report.resonance, None);
    assert_eq!(report.gain, Some(-3.0));
}

#[test]
fn cutoff_above_ceiling_warns() {
    // the ceiling at 48 kHz is 0.49 × 48000 = 23520 Hz
    let scene = with_filter("filter.lowpass({ cutoff = 30000 })").unwrap();
    let warnings = &scene.filter_report.as_ref().unwrap().diagnostics;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        matches!(
            warnings[0].kind,
            DiagnosticKind::CutoffAbove {
                cutoff: 30000.0,
                ceiling,
                sample_rate: 48000,
            } if ceiling.round() == 23520.0
        ),
        "{:?}",
        warnings[0]
    );
    assert!(!scene.clean());
}

#[test]
fn cutoff_below_floor_warns() {
    let scene = with_filter("filter.highpass({ cutoff = 5 })").unwrap();
    let warnings = &scene.filter_report.as_ref().unwrap().diagnostics;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(!scene.clean());
}

#[test]
fn the_root_reexports_every_module() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();

    // the constructors' helpers are theirs, not a scene's
    for (name, _) in MODULES
        .iter()
        .filter(|(name, _)| ![module::CONSTRUCT, module::CONNECT].contains(name))
    {
        let Some(short) = name.strip_prefix("synth.") else {
            continue;
        };
        // the same table, not a copy: a module is loaded once per state
        let same: bool = lua
            .load(format!(
                r#"return rawequal(require("synth").{short}, require("{name}"))"#
            ))
            .eval()
            .unwrap();
        assert!(same, "synth.{short} is not re-exported by the root");
    }
}

#[test]
fn structure_records_every_constructed_table_by_path() {
    let scene = load_source(
        &case("structure_records_every_constructed_table_by_path"),
        "song.lua",
        48000,
    )
    .unwrap();
    let found: Vec<(&str, &str, &str)> = scene
        .structure
        .iter()
        .map(|node| (node.path.as_str(), node.kind.as_str(), node.at.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            // the root is a tail call, so it is named by its file
            ("", "scene", "song.lua"),
            ("play[1]", "sequence", "song.lua:5"),
            // once, at the first note that plays it; notes are not recorded
            ("play[1].steps[1][1].instrument", "instrument", "song.lua:1"),
            (
                "play[1].steps[1][1].instrument.envelope",
                "envelope",
                "song.lua:3"
            ),
            (
                "play[1].steps[1][1].instrument.oscillator",
                "osc",
                "song.lua:2"
            ),
        ]
    );
}

#[test]
fn the_default_scene_loads_clean() {
    // what `synth tui` plays with no file; nothing else exercises it
    let scene = load_default(48000, None, warn(), Box::new(drop)).unwrap();
    assert!(scene.clean(), "default.lua raised warnings");
    assert_eq!(scene.structure[0].kind, "scene");
    // plays from any controller plugged in
    use crate::spec::{Device, MidiInput};
    assert_eq!(
        scene.midi,
        vec![MidiInput {
            device: Device::Auto,
            channel: None,
            instruments: vec![0],
        }]
    );
}

/// Calls a constructor module, which is a table with `__call`, as Lua would.
fn construct(lua: &mlua::Lua, module: &str, opts: mlua::Table) -> mlua::Table {
    let require: mlua::Function = lua.globals().get("require").unwrap();
    let table: mlua::Table = require.call(module).unwrap();
    let call: mlua::Function = table.metatable().unwrap().get("__call").unwrap();
    call.call((table, opts)).unwrap()
}

#[test]
fn every_lua_default_passes_rust_validation() {
    // Lua owns the defaults and Rust owns what is valid; this keeps the two
    // from drifting apart
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let empty = || lua.create_table().unwrap();

    let envelope = construct(&lua, "synth.envelope", empty());
    super::schema::ENVELOPE.check(&envelope, None).unwrap();
    let instrument = construct(&lua, "synth.instrument", empty());
    super::schema::INSTRUMENT.check(&instrument, None).unwrap();
    let keyboard = construct(&lua, "synth.input.keyboard", empty());
    super::schema::KEYBOARD.check(&keyboard, None).unwrap();

    // a sequence needs one note to resolve, which takes every note default
    let opts: mlua::Table = lua
        .load(case("every_lua_default_passes_rust_validation"))
        .eval()
        .unwrap();
    let sequence = construct(&lua, "synth.sequence", opts);
    super::schema::SEQUENCE.check(&sequence, None).unwrap();
    let steps: mlua::Table = sequence.get("steps").unwrap();
    for step in steps.sequence_values::<mlua::Table>() {
        for note in step.unwrap().sequence_values::<mlua::Table>() {
            super::schema::NOTE.check(&note.unwrap(), None).unwrap();
        }
    }
}

/// The built-in many-instruments threshold.
fn warn() -> usize {
    config_defaults().instruments_warn
}

/// A scene in `tests/lua/loader/{case}/`, the folder its modules sit in.
fn fixture(case: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/loader")
        .join(case)
        .join("song.lua")
}

#[test]
fn a_scene_requires_modules_beside_it() {
    load(&fixture("beside"), 48000, None, warn(), Box::new(drop)).unwrap();
}

#[test]
fn a_scene_requires_from_the_home_folder() {
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/loader/home");
    load(
        &fixture("from_home"),
        48000,
        Some(&custom),
        warn(),
        Box::new(drop),
    )
    .unwrap();
}

#[test]
fn a_file_beside_the_scene_never_replaces_the_language() {
    load(&fixture("no_shadow"), 48000, None, warn(), Box::new(drop)).unwrap();
}

/// A home folder with every stock file but `deleted`.
fn home_without(test: &str, deleted: &str) -> TempDir {
    let home = TempDir::new(test);
    home::ready(&home).unwrap();
    std::fs::remove_file(home.join(deleted)).unwrap();
    home
}

/// The error loading `source` as `scene.lua` in `home`.
fn missing(home: &TempDir, source: &str) -> Error {
    let scene = home.join("scene.lua");
    std::fs::write(&scene, source).unwrap();
    load(&scene, 48000, Some(home), warn(), Box::new(drop))
        .err()
        .expect("a stock file is missing")
}

/// Loads `source` as `scene.lua` in `home`, returning the result and the
/// home folder's events meanwhile.
fn logged_load(home: &TempDir, source: &str) -> (Result<Scene, Error>, Vec<home::Event>) {
    let scene = home.join("scene.lua");
    std::fs::write(&scene, source).unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let loaded = load(
        &scene,
        48000,
        Some(home),
        warn(),
        Box::new(move |event| sink.lock().unwrap().push(event)),
    );
    let events = std::mem::take(&mut *events.lock().unwrap());
    (loaded, events)
}

/// The files a built-in copy stood in for.
fn fell_back(events: &[home::Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            home::Event::StockMissing { file, .. } => Some(file.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_default_with_its_stock_file_missing_uses_the_built_in_copy() {
    let home = home_without("fallback-slope", "slopes/linear.lua");
    let (loaded, lines) = logged_load(
        &home,
        "local lead = synth.instrument({ envelope = synth.envelope({}) })\n\
         return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })",
    );
    loaded.unwrap();
    let missing: Vec<_> = lines
        .iter()
        .filter(|event| matches!(event, home::Event::StockMissing { .. }))
        .collect();
    assert_eq!(missing.len(), 1, "{lines:#?}");
    let home::Event::StockMissing { file, restore, .. } = missing[0] else {
        unreachable!();
    };
    assert_eq!(file, "slopes/linear.lua");
    assert_eq!(restore, &error::restore("slopes/linear.lua"));
}

#[test]
fn a_default_uses_its_stock_file_when_present() {
    let home = TempDir::new("default-present");
    home::ready(&home).unwrap();
    std::fs::write(home.join("waves/square.lua"), "error('edited square')").unwrap();
    let (loaded, lines) = logged_load(
        &home,
        "local lead = synth.instrument({})\n\
         return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })",
    );
    let error = loaded.err().expect("the edited file runs");
    assert!(
        matches!(error.kind(), ErrorKind::Runtime { message, .. } if message == "edited square"),
        "{error:?}"
    );
    assert!(fell_back(&lines).is_empty(), "{lines:#?}");
}

#[test]
fn a_missing_stock_file_used_by_name_fails_after_a_default_fell_back() {
    let home = home_without("fallback-then-name", "slopes/linear.lua");
    let error = missing(
        &home,
        "synth.envelope({})\nlocal linear = synth.slope.linear\nreturn synth.scene({})",
    );
    assert_eq!(
        error.kind().help().as_deref(),
        Some("it's a stock file; restore it: synth edit --restore slopes/linear")
    );
    assert_eq!(error.at().and_then(|at| at.line), Some(2));
}

#[test]
fn a_deleted_module_names_the_require_that_needed_it() {
    let home = home_without("missing-require", "waves/saw.lua");
    let error = missing(
        &home,
        "local saw = require(\"waves.saw\")\nreturn synth.scene({})",
    );
    assert!(
        matches!(error.kind(), ErrorKind::StockMissing { file, why }
            if file == "waves/saw.lua" && why == "needed by require(\"waves.saw\")"),
        "{error}"
    );
    assert_eq!(error.at().and_then(|at| at.line), Some(1));
}

#[test]
fn a_folder_file_is_a_value_by_its_path() {
    let home = TempDir::new("by-path");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("instruments/bass.lua"),
        "return synth.instrument({ voice_count = 2 })",
    )
    .unwrap();
    let scene = home.join("scene.lua");
    std::fs::write(
        &scene,
        "local bass = synth.instrument.bass\n\
         assert(rawequal(bass, synth.instrument.bass), 'run once')\n\
         assert(rawequal(bass, require('instruments.bass')), 'one module')\n\
         return synth.scene({ play = { synth.sequence({ steps = { bass:note(40) } }) } })",
    )
    .unwrap();
    let scene = load(&scene, 48000, Some(&home), warn(), Box::new(drop)).unwrap();
    assert_eq!(scene.reports[0].0, "bass");
}

#[test]
fn an_unknown_name_lists_the_files_there_are() {
    let home = TempDir::new("unknown-name");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("instruments/bass.lua"),
        "return synth.instrument({})",
    )
    .unwrap();
    let error = missing(
        &home,
        "local bas = synth.instrument.bas\nreturn synth.scene({})",
    );
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, folder, have, stock: None }
            if kind == "instrument" && name == "bas" && folder == "instruments"
                && *have == ["bass", "lead", "morph", "sweep"]),
        "{:?}",
        error.kind()
    );
    assert_eq!(error.kind().help(), None, "not a stock file");
    assert_eq!(error.at().and_then(|at| at.line), Some(1));
}

#[test]
fn a_file_a_builder_hides_fails_naming_it() {
    let home = TempDir::new("shadowed");
    home::ready(&home).unwrap();
    std::fs::write(home.join("tunings/equal.lua"), "return function() end").unwrap();
    let error = missing(&home, "return synth.scene({})");
    assert!(
        matches!(error.kind(), ErrorKind::ShadowedFile { file, value, name }
            if file == "tunings/equal.lua" && value == "tuning" && name == "equal"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_builder_is_callable_and_reads_its_folder() {
    let source = case("a_builder_is_callable_and_reads_its_folder");
    load_source(&source, "test", 48000).unwrap();
}

#[test]
fn a_deleted_stock_value_says_how_to_restore_it() {
    let home = home_without("missing-value", "waves/saw.lua");
    let error = missing(&home, "local saw = synth.wave.saw\nreturn synth.scene({})");
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, have, stock: Some(stock), .. }
            if kind == "wave" && name == "saw" && *have == ["sine", "square", "triangle"]
                && stock == "waves/saw.lua"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn without_a_home_folder_the_values_are_the_stock_files() {
    let source = "local saw = synth.wave.saw\n\
                  assert(type(saw) == 'function')\n\
                  return synth.scene({ tuning = synth.tuning.a440_12tet })";
    load_source(source, "test", 48000).unwrap();
    let error = load_source("return synth.instrument.bass", "test", 48000)
        .err()
        .expect("no bass in stock");
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, have, .. }
            if kind == "instrument" && name == "bass" && *have == ["lead", "morph", "sweep"]),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_fallback_logs_when_the_scene_then_fails() {
    let home = home_without("fallback-then-fail", "slopes/linear.lua");
    let (loaded, lines) = logged_load(&home, "synth.envelope({})\nerror('later')");
    assert!(loaded.is_err());
    assert_eq!(fell_back(&lines), ["slopes/linear.lua"], "{lines:#?}");
}

#[test]
fn a_scene_with_no_keyboard_gets_its_control_keys_without_qwerty() {
    let home = home_without("missing-qwerty", "keyboards/qwerty.lua");
    let (loaded, lines) = logged_load(&home, "return synth.scene({})");
    loaded.unwrap();
    assert_eq!(fell_back(&lines), ["keyboards/qwerty.lua"], "{lines:#?}");
}

#[test]
fn a_deleted_file_that_is_not_stock_lists_the_paths_tried() {
    let home = TempDir::new("missing-own");
    home::ready(&home).unwrap();
    let error = missing(&home, "return require(\"helpers.chords\")");
    let looked = home.join("helpers").join("chords.lua");
    assert!(
        matches!(error.kind(), ErrorKind::NoModule { name, tried, .. }
            if name == "helpers.chords" && tried.contains(&looked)),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_missing_module_lists_only_the_scene_folder() {
    let song = fixture("missing");
    let error = load(&song, 48000, None, warn(), Box::new(drop))
        .err()
        .expect("nowhere.lua");
    // neither the cwd nor the system's Lua folders are searched
    let folder = song.parent().unwrap();
    assert!(
        matches!(error.kind(), ErrorKind::NoModule { tried, .. }
            if tried.first() == Some(&song.with_file_name("nowhere.lua"))
                && tried.iter().all(|path| path.starts_with(folder))),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_module_name_cannot_leave_its_folder() {
    for name in ["..secret", "a..b", "a/b", ""] {
        let error = load_source(&format!("return require('{name}')"), "test", 48000)
            .err()
            .expect(name);
        assert!(
            matches!(error.kind(), ErrorKind::ModuleName { name: got } if got == name),
            "{name}: {:?}",
            error.kind()
        );
    }
}

/// The `.lua` files in `tests/lua/{folder}/`, sorted.
fn lua_files(folder: &str) -> Vec<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua")
        .join(folder);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "lua"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no cases in {}", dir.display());
    files
}

/// The Lua in `tests/lua/cases/{name}.lua`.
pub(crate) fn case(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/cases")
        .join(format!("{name}.lua"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A Debug form, `Name { a: 1, b: "x" }` or `Name(inner)`, as its name,
/// whether it is a tuple, and its top-level entries.
pub(crate) fn debug_parts(debug: &str) -> (&str, bool, Vec<&str>) {
    let end = debug
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(debug.len());
    let (name, rest) = debug.split_at(end);
    let rest = rest.trim();
    let (tuple, body) = match (rest.strip_prefix('{'), rest.strip_prefix('(')) {
        (Some(body), _) => (false, body.strip_suffix('}')),
        (_, Some(body)) => (true, body.strip_suffix(')')),
        _ => (false, None),
    };
    let Some(body) = body else {
        return (name, false, Vec::new());
    };
    let mut parts = Vec::new();
    let (mut depth, mut quote, mut escaped, mut start) = (0, None, false, 0);
    for (i, c) in body.char_indices() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == open {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(body[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(body[start..].trim());
    parts.retain(|part| !part.is_empty());
    (name, tuple, parts)
}

/// Whether the Debug form `debug` matches `pattern`, a Debug form in
/// which `..` stands for the entries it leaves out, at any depth.
pub(crate) fn matches_debug(debug: &str, pattern: &str) -> bool {
    if debug == pattern {
        return true;
    }
    let (name, tuple, got) = debug_parts(debug);
    let (want_name, want_tuple, mut wanted) = debug_parts(pattern);
    if name != want_name || tuple != want_tuple || got.is_empty() {
        return false;
    }
    let open = wanted.contains(&"..");
    wanted.retain(|entry| *entry != "..");
    let value = |entry: &str| -> (String, String) {
        match entry.split_once(": ") {
            Some((key, value)) if !tuple => (key.to_string(), value.to_string()),
            _ => (String::new(), entry.to_string()),
        }
    };
    let found = |want: &&str| {
        let (key, want) = value(want);
        got.iter()
            .map(|entry| value(entry))
            .any(|(k, v)| k == key && matches_debug(&v, &want))
    };
    wanted.iter().all(found) && (open || wanted.len() == got.len())
}

/// The first line of a fixture's expectation, `<line> <pattern>`, where
/// `<line>` is `-` when the place is not in the fixture itself.
fn expectation(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("-- expect: ")?.split_once(' ')
}

/// The line in `name` that `at` names, or `-`.
fn line_in(name: &str, at: Option<&At>) -> String {
    at.filter(|at| at.file == name)
        .and_then(|at| at.line)
        .map_or("-".to_string(), |line| line.to_string())
}

/// Every scene in `tests/lua/reject/` fails to load with the error on its
/// first line, `-- expect: <line> ErrorKind::Variant { field: value, .. }`;
/// see [`matches_debug`]. Each file is loaded under its bare name, so an
/// expected error never holds a path that differs between machines.
#[test]
fn every_rejected_scene_fails_with_its_expected_error() {
    let mut failures = Vec::new();
    for path in &lua_files("reject") {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = std::fs::read_to_string(path).unwrap();
        let Some((line, want)) = source.lines().next().and_then(expectation) else {
            failures.push(format!("{name}: the first line must be `-- expect: …`"));
            continue;
        };
        let error = match load_source(&source, &name, 48000) {
            Ok(_) => {
                failures.push(format!("{name}: loaded, expected {want}"));
                continue;
            }
            Err(error) => error,
        };
        let got = format!("{:?}", error.kind());
        let at = line_in(&name, error.at());
        let want = want.strip_prefix("ErrorKind::").unwrap_or(want);
        if at != line || !matches_debug(&got, want) {
            failures.push(format!(
                "{name}: expected {line} {want}\n    got {at} {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn severities_map_to_the_first_otel_number_of_their_range() {
    use crate::spec::Severity;
    let numbers = [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ]
    .map(Severity::otel);
    assert_eq!(numbers, [5, 9, 13, 17]);
}

/// Every scene in `tests/lua/warn/` loads with exactly the diagnostics its
/// first lines list, one `-- expect: <line> Variant { field: value, .. }`
/// each, matched as [`matches_debug`] matches.
#[test]
fn every_warned_scene_raises_exactly_its_expected_diagnostics() {
    let mut failures = Vec::new();
    for path in &lua_files("warn") {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = std::fs::read_to_string(path).unwrap();
        let expected: Vec<(&str, &str)> = source.lines().map_while(expectation).collect();
        if expected.is_empty() {
            failures.push(format!("{name}: the first line must be `-- expect: …`"));
            continue;
        }
        let scene = match load_source(&source, &name, 48000) {
            Ok(scene) => scene,
            Err(error) => {
                failures.push(format!("{name}: did not load: {error:?}"));
                continue;
            }
        };
        let reports = scene
            .reports
            .iter()
            .flat_map(|(_, report)| &report.diagnostics);
        let filter = scene
            .filter_report
            .iter()
            .flat_map(|report| &report.diagnostics);
        let found: Vec<_> = scene
            .tuning_diagnostics
            .iter()
            .chain(reports)
            .chain(filter)
            .chain(&scene.logged)
            .chain(&scene.diagnostics)
            .collect();
        let mut got: Vec<(String, String)> = found
            .iter()
            .map(|d| {
                let at = d.at.as_deref().map(At::parse);
                (line_in(&name, at.as_ref()), format!("{:?}", d.kind))
            })
            .collect();
        let mut missing = Vec::new();
        for (line, want) in &expected {
            match got
                .iter()
                .position(|(at, kind)| at == line && matches_debug(kind, want))
            {
                Some(i) => drop(got.remove(i)),
                None => missing.push(format!("{line} {want}")),
            }
        }
        if !missing.is_empty() || !got.is_empty() {
            failures.push(format!(
                "{name}: missing {missing:#?}\n    unexpected {got:#?}"
            ));
        }
        let warned = found
            .iter()
            .any(|d| d.severity() >= crate::spec::Severity::Warn);
        if scene.clean() == warned {
            failures.push(format!("{name}: clean() disagrees with its diagnostics"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_stock_scene_loads_clean_from_disk_and_from_memory() {
    let home = TempDir::new("stock-load");
    home::ready(&home).unwrap();
    for &(path, source) in home::STOCK.iter() {
        if !path.starts_with("scenes/") || !path.ends_with(".lua") {
            continue;
        }
        let scene = load(&home.join(path), 48000, Some(&home), warn(), Box::new(drop)).unwrap();
        assert!(scene.clean(), "{path}: {:?}", scene.diagnostics);
        let scene = load_in(source, path, 48000, None, None, warn(), Box::new(drop)).unwrap();
        assert!(scene.clean(), "{path} from memory: {:?}", scene.diagnostics);
    }
    assert!(load_default(48000, None, warn(), Box::new(drop))
        .unwrap()
        .clean());
}

#[test]
fn every_stock_module_loads() {
    for &(path, _) in home::STOCK.iter() {
        let Some(name) = path.strip_suffix(".lua") else {
            continue;
        };
        if name.starts_with("scenes/") {
            continue;
        }
        let source = format!(
            "require('{}') return synth.scene({{}})",
            name.replace('/', ".")
        );
        load_source(&source, path, 48000).unwrap_or_else(|e| panic!("{path}: {e:#}"));
    }
}

#[test]
fn constructed_values_share_no_default() {
    load_source(&case("constructed_values_share_no_default"), "test", 48000).unwrap();
}

#[test]
fn an_osc_table_bakes_one_frame_per_wave_each_rising_from_zero() {
    let scene = load_source(
        &case("an_osc_table_bakes_one_frame_per_wave_each_rising_from_zero"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let wave = &scene.timeline.instruments[0].wave();
    assert_eq!(wave.frame_count(), 3);
    assert_eq!(scene.reports[0].1.frames, 3);
    for k in 0..3 {
        assert_eq!(rising_zero(wave.frame(k)), Some(0), "frame {k}");
    }
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn a_missing_scene_file_is_matched_by_variant() {
    let path = std::env::temp_dir().join("synth-no-such-scene.lua");
    let error = load(&path, 48000, None, warn(), Box::new(drop))
        .err()
        .expect("no file");
    assert!(
        matches!(
            error.kind(),
            ErrorKind::Io { action: "reading", path: at, .. } if *at == path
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
fn one_waveform_warns_that_slopes_and_position_do_nothing() {
    let scene = load_source(
        &case("one_waveform_warns_that_slopes_and_position_do_nothing"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let wave = &scene.timeline.instruments[0].wave();
    assert_eq!(wave.frame_count(), 1);
    assert_eq!(wave.blend(), (0, 0, 0.0));
    let unused: Vec<&DiagnosticKind> = scene.reports[0]
        .1
        .diagnostics
        .iter()
        .map(|d| &d.kind)
        .filter(|kind| matches!(kind, DiagnosticKind::OneWaveform { .. }))
        .collect();
    assert_eq!(
        unused,
        [
            &DiagnosticKind::OneWaveform { field: "slopes" },
            &DiagnosticKind::OneWaveform { field: "position" },
        ]
    );
}

#[test]
fn a_position_mod_bakes_an_lfo_that_starts_from_rest() {
    let scene = load_source(
        &case("a_position_mod_bakes_an_lfo_that_starts_from_rest"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let lfo = scene.timeline.instruments[0]
        .wave()
        .position_mod
        .as_ref()
        .unwrap();
    assert_eq!((lfo.rate, lfo.depth), (0.5, 0.3));
    assert_eq!(rising_zero(&lfo.cycle), Some(0));
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn one_waveform_bakes_no_lfo_and_warns_about_position_mod() {
    let scene = load_source(
        &case("one_waveform_bakes_no_lfo_and_warns_about_position_mod"),
        "scene.lua",
        48000,
    )
    .unwrap();
    assert!(scene.timeline.instruments[0].wave().position_mod.is_none());
    assert!(scene.reports[0].1.diagnostics.iter().any(|d| d.kind
        == DiagnosticKind::OneWaveform {
            field: "position_mod"
        }));
}

#[test]
fn osc_fills_position_mod_depth_on_a_copy() {
    let scene = load_source(
        &case("osc_fills_position_mod_depth_on_a_copy"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let lfo = scene.timeline.instruments[0]
        .wave()
        .position_mod
        .as_ref()
        .unwrap();
    assert_eq!(lfo.depth, 0.25);
}

#[test]
fn the_stock_sweep_instrument_loads_clean() {
    let source = case("the_stock_sweep_instrument_loads_clean");
    let scene = load_source(&source, "scene.lua", 48000).unwrap();
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn morph_starts_on_its_first_waveform() {
    let source = case("morph_starts_on_its_first_waveform");
    let scene = load_source(&source, "scene.lua", 48000).unwrap();
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
    let wave = scene.timeline.instruments[0].wave();
    let lfo = wave.position_mod.as_ref().unwrap();
    assert_eq!(wave.position + lfo.depth * lfo.cycle[0], 0.0);
}

/// What `chunk` returns inside the sandbox of a state with the modules
/// registered, as a scene would see it.
fn sandboxed<T: mlua::FromLuaMulti>(chunk: &str) -> T {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    sandbox::chunk(&lua, chunk, "test").unwrap().eval().unwrap()
}

#[test]
fn package_cpath_is_not_searched() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let cpath: String = lua
        .load(case("package_cpath_is_not_searched"))
        .eval()
        .unwrap();
    assert_eq!(cpath, "");
}

#[test]
fn the_globals_table_is_the_sandbox() {
    let (same, io, package, version): (bool, mlua::Value, mlua::Value, mlua::Value) =
        sandboxed(&case("the_globals_table_is_the_sandbox"));
    assert!(same, "_G is not its own _G");
    assert!(io.is_nil(), "_G.io is reachable");
    assert!(package.is_nil(), "_G.package is reachable");
    assert!(version.is_nil(), "_VERSION is reachable");
}

#[test]
fn the_kept_globals_are_there() {
    for name in [
        "string.rep",
        "table.insert",
        "math.sin",
        "bit.band",
        "coroutine.wrap",
        "pairs",
        "pcall",
        "setmetatable",
        "unpack",
        "require",
        "load",
        "loadstring",
    ] {
        let found: mlua::Value = sandboxed(&format!("return {name}"));
        assert!(!found.is_nil(), "{name} is missing");
    }
}

#[test]
fn a_loaded_chunk_runs_in_the_sandbox() {
    let (io, os, pieces): (mlua::Value, mlua::Value, i64) =
        sandboxed(&case("a_loaded_chunk_runs_in_the_sandbox"));
    assert!(io.is_nil(), "load reached io");
    assert!(os.is_nil(), "loadstring reached os");
    assert_eq!(pieces, 2);
}

#[test]
fn load_rejects_a_binary_chunk() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let compiled = lua
        .load(case("load_rejects_a_binary_chunk"))
        .into_function()
        .unwrap()
        .dump(true);
    let load: mlua::Function = sandbox::environment(&lua).unwrap().get("load").unwrap();
    let (chunk, message): (mlua::Value, Option<String>) =
        load.call(lua.create_string(&compiled).unwrap()).unwrap();
    assert!(chunk.is_nil() && message.is_some());
    // the same chunk as text loads, so only the binary form is refused
    let text: mlua::Value = load.call(case("load_rejects_a_binary_chunk")).unwrap();
    assert!(text.is_function());
}

#[test]
fn a_module_from_disk_runs_in_the_sandbox() {
    load(&fixture("sandboxed"), 48000, None, warn(), Box::new(drop)).unwrap();
}

#[test]
fn the_language_is_never_read_from_the_home_folder() {
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/loader/home");
    let error = load(
        &fixture("no_home_require"),
        48000,
        Some(&custom),
        warn(),
        Box::new(drop),
    )
    .err()
    .expect("synth/extra.lua is not a module");
    assert!(
        matches!(error.kind(), ErrorKind::NoBuiltIn { name } if name == "synth.extra"),
        "{:?}",
        error.kind()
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
        matches!(error.kind(), ErrorKind::Runtime { traceback, .. } if traceback.is_empty()),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_traceback_of_only_internal_frames_is_dropped() {
    let error = mlua::Error::RuntimeError(
        "boom\nstack traceback:\n\t[C]: in ?\n\t[string \"synth.osc\"]:9: in function 'osc'"
            .to_string(),
    );
    assert!(
        matches!(error::trimmed(error), mlua::Error::RuntimeError(message) if message == "boom")
    );
}

#[test]
fn a_required_module_is_named_by_its_path() {
    let error = load(&fixture("bad_module"), 48000, None, warn(), Box::new(drop))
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

#[test]
fn play_starts_every_sequence_together() {
    let scene = load_source(&case("play_starts_every_sequence_together"), "test", 48000).unwrap();
    assert_eq!(scene.timeline.instruments.len(), 2);
    assert_eq!(scene.sequences.len(), 2);
    assert_eq!(scene.sequences[1].step_ms, 500.0, "bpm is the scene's");
    let ons: Vec<(u64, usize, u8)> = scene
        .timeline
        .events
        .iter()
        .filter_map(|(at, event)| match event {
            crate::spec::Event::NoteOn {
                instrument, note, ..
            } => Some((*at, *instrument, *note)),
            _ => None,
        })
        .collect();
    assert_eq!(ons, [(0, 0, 60), (0, 1, 48), (48000, 0, 62)]);
}

/// A field JSON cannot hold is named, never dropped: a synth value by its
/// constructor, a function by where it was defined, any other by its type.
#[test]
fn a_log_field_json_cannot_hold_is_named() {
    let source = case("a_log_field_json_cannot_hold_is_named");
    let scene = load_source(&source, "lick.lua", 48000).unwrap();
    let fields: serde_json::Map<_, _> = scene.logged[0].fields.iter().cloned().collect();
    assert_eq!(
        serde_json::Value::Object(fields),
        serde_json::json!({
            "fn": "function lick.lua:1",
            "native": "function",
            "lead": "synth.instrument({…})",
            "low": "synth.filter.lowpass({…})",
            "rest": "synth.rest",
            "level": "synth.log.level.warn",
            "co": "thread",
            "nan": "number",
            "nested": { "inner": { "fn": "function lick.lua:1", "n": 1 } },
            "list": ["function lick.lua:1", 2],
            "loop": { "n": 1, "self": "table" },
        })
    );
}

/// What the scene warned about keys bound twice.
fn bound_twice(scene: &Scene) -> Vec<&DiagnosticKind> {
    scene
        .diagnostics
        .iter()
        .map(|d| &d.kind)
        .filter(|kind| matches!(kind, DiagnosticKind::KeyTaken { .. }))
        .collect()
}

fn taken(key: &str, written: &'static str, default: &'static str, left: &[&str]) -> DiagnosticKind {
    DiagnosticKind::KeyTaken {
        key: key.to_string(),
        written,
        default,
        left: left.iter().map(|key| key.to_string()).collect(),
    }
}

#[test]
fn a_binding_the_scene_writes_replaces_a_default_with_a_warning() {
    let scene = with_keyboard(r#"synth.input.keyboard({ octave_up = { "pageup" } })"#).unwrap();
    assert_eq!(
        bound_twice(&scene),
        [&taken("pageup", "octave_up", "page_up", &[])]
    );
    assert_eq!(scene.keymap.octave_up, [Key::PageUp]);
    assert!(scene.keymap.page_up.is_empty());
}

#[test]
fn a_default_that_loses_one_of_its_keys_keeps_the_rest() {
    let scene = with_keyboard(r#"synth.input.keyboard({ scope = { "ctrl-d" } })"#).unwrap();
    assert_eq!(
        bound_twice(&scene),
        [&taken("ctrl-d", "scope", "quit_now", &["ctrl-c"])]
    );
    assert_eq!(scene.keymap.quit_now, [Key::Ctrl('c')]);
}

#[test]
fn two_bindings_the_scene_writes_on_one_key_fail_to_load() {
    let Err(error) = with_keyboard(
        r#"synth.input.keyboard({ stop = { "escape", "enter" }, scope = { "tab", "enter" } })"#,
    ) else {
        panic!("loaded");
    };
    assert!(
        matches!(error.kind(), ErrorKind::KeyBoundTwice { key, first: "stop", second: "scope" }
            if key == "enter"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn the_defaults_bind_no_key_twice() {
    let scene = with_keyboard("synth.input.keyboard()").unwrap();
    assert_eq!(bound_twice(&scene), Vec::<&DiagnosticKind>::new());
    let scene = with_keyboard(r#"synth.input.keyboard({ octave_up = { "]" } })"#).unwrap();
    assert_eq!(bound_twice(&scene), Vec::<&DiagnosticKind>::new());
}
