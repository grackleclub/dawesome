use super::*;
use crate::spec::Event;

// 48000 Hz at 60 bpm makes one beat exactly 48000 samples.
// `steps` may play the instruments `a` and `b`.
fn seq(steps: &str) -> Scene {
    let source = format!(
        r#"
        local a, b = daw.instrument({{}}), daw.instrument({{}})
        return daw.scene({{
            bpm = 60,
            play = {{ daw.sequence({{ steps = {steps} }}) }},
        }})
        "#
    );
    load_fixed(&source, "test", 48000).unwrap()
}

#[test]
fn steps_land_one_beat_apart() {
    let scene = seq("{ a:note(69), daw.rest, a:note(69) }");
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
    let scene = seq("{ daw.instrument({}):note(60), daw.instrument({}):note(60) }");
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
    let scene = seq("{ { a:notes({ 60, 64 }), b:note(36) }, daw.rest, a:note(67) }");
    assert_eq!(
        note_ons(&scene),
        vec![(0, 0, 60), (0, 0, 64), (0, 1, 36), (96_000, 0, 67)]
    );
    assert_eq!(scene.sequences[0].steps, 3);
}

#[test]
fn a_name_labels_the_report() {
    let scene = seq(r#"{ daw.instrument({ name = "kit" }):note(36) }"#);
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
            daw.instrument({ name = "kit" }):note(36),
            daw.instrument({ name = "kit" }):note(38),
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
    let custom = fixture_home("home-label");
    let scene = load(&fixture("from_home"), 48000, Some(&*custom), &settings()).unwrap();
    assert_eq!(scene.reports[0].0, "lead");
}

#[test]
fn a_scene_playing_many_instruments_warns() {
    let source = case("a_scene_playing_many_instruments_warns");
    let load = |most| {
        let config = crate::spec::Config {
            instruments_warn: most,
            ..settings()
        };
        load_in(&source, "test", 48000, None, None, &config).unwrap()
    };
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
        return daw.scene({{
            bpm = 60,
            play = {{ daw.sequence({{
                steps = {{ daw.instrument({{ {voice_count} }}):note(69) }},
            }}) }},
        }})
        "#
    );
    load_source(&source, "test", 48000)
}

#[test]
fn voice_count_defaults_to_the_setting() {
    let scene = with_voices("").unwrap();
    assert_eq!(
        scene.timeline.instruments[0].voice_count(),
        settings().defaults.voice_count as usize
    );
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
    let source = case("list_builds_from_a_function_body");
    let scene = load_fixed(&source, "test", 48000).unwrap();

    // 3 iterations × 3 steps = 9 per pattern, chained twice
    assert_eq!(scene.sequences[0].steps, 18);
    assert_eq!(scene.sequences[0].chain, 2);
}

#[test]
fn a_chain_concatenates_patterns() {
    let scene = arranged(
        r#"
        chain = { { a:note(60), a:note(61) }, { a:note(70) }, { a:note(60), a:note(61) } },
        loop = 1,
        "#,
    );
    assert_eq!(scene.sequences[0].steps, 5); // 2 + 1 + 2
}

#[test]
fn loop_repeats_the_whole_chain() {
    let scene = arranged(
        r#"
        chain = { { a:note(60), daw.rest } },
        loop = 3,
        "#,
    );
    assert_eq!(scene.sequences[0].steps, 6); // 2 steps × 1 chain entry × 3 loops
}

#[test]
fn play_starts_every_sequence_together() {
    let scene = load_fixed(&case("play_starts_every_sequence_together"), "test", 48000).unwrap();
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

/// Each note-on's note and root, in timeline order. `lead` and the keys
/// `c` (C major) and `g` (G major) are in scope.
fn played(scene: &str) -> Vec<(u8, Option<u8>)> {
    let source = format!(
        "local lead = daw.instrument({{}})\n\
         local c = daw.scale.ionian:on(60)\n\
         local g = daw.scale.ionian:on(67)\n\
         {scene}"
    );
    let scene = load_fixed(&source, "test", 48000).unwrap();
    scene
        .timeline
        .events
        .iter()
        .filter_map(|(_, event)| match *event {
            Event::NoteOn { note, root, .. } => Some((note, root)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_sequence_key_plays_unbound_steps_and_roots_its_notes() {
    let notes = played(
        "return daw.scene({ play = { daw.sequence({ key = g, \
         steps = { lead:note(daw.chord.I), lead:note(50), lead:note(c.chord.I) } }) } })",
    );
    assert_eq!(
        notes,
        [
            (67, Some(67)),
            (71, Some(67)),
            (74, Some(67)),
            (50, Some(67)),
            // bound to C, so rooted on C
            (60, Some(60)),
            (64, Some(60)),
            (67, Some(60)),
        ]
    );
}

#[test]
fn a_note_in_no_key_leaves_its_root_to_the_scene() {
    let notes =
        played("return daw.scene({ play = { daw.sequence({ steps = { lead:note(50) } }) } })");
    assert_eq!(notes, [(50, None)]);
}

#[test]
fn the_scene_key_plays_what_no_sequence_key_did() {
    let notes = played(
        "return daw.scene({ key = g, play = { daw.sequence({ steps = { lead:note(daw.degree(2)) } }) } })",
    );
    assert_eq!(notes, [(69, Some(67))]);
}

#[test]
fn transpose_moves_a_sequence_and_its_unbound_steps_only() {
    let notes = played(
        "local verse = daw.sequence({ steps = { lead:note(daw.degree(1)), lead:note(c:degree(1)) } })\n\
         return daw.scene({ play = { daw.sequence({ key = c, chain = { verse, verse:transpose(2) } }) } })",
    );
    assert_eq!(
        notes,
        [
            (60, Some(60)),
            (60, Some(60)),
            // the unbound degree moved; the bound one did not
            (62, Some(62)),
            (60, Some(60)),
        ]
    );
}

#[test]
fn a_keyless_sequence_in_a_keyed_chain_moves_once() {
    let notes = played(
        "local verse = daw.sequence({ steps = { lead:note(daw.degree(1)) } })\n\
         local song = daw.sequence({ key = c, chain = { verse, { lead:note(daw.degree(1)) } } })\n\
         return daw.scene({ play = { song:transpose(2) } })",
    );
    assert_eq!(notes, [(62, Some(62)), (62, Some(62))]);
}

#[test]
fn transpose_moves_a_sequence_key() {
    let notes = played(
        "local verse = daw.sequence({ key = c, steps = { lead:note(daw.chord.V) } })\n\
         return daw.scene({ play = { verse:transpose(-5) } })",
    );
    // G major's V is D F♯ A
    assert_eq!(notes, [(62, Some(55)), (66, Some(55)), (69, Some(55))]);
}

#[test]
fn a_sequence_in_a_chain_keeps_its_own_key() {
    let notes = played(
        "local bridge = daw.sequence({ key = g, steps = { lead:note(daw.chord.I) } })\n\
         return daw.scene({ play = { daw.sequence({ key = c, chain = { { lead:note(daw.degree(1)) }, bridge } }) } })",
    );
    assert_eq!(
        notes,
        [
            (60, Some(60)),
            (67, Some(67)),
            (71, Some(67)),
            (74, Some(67))
        ]
    );
}

#[test]
fn a_transposed_instrument_bakes_its_transposition() {
    let source = "local lead = daw.instrument({})\n\
                  local clarinet = lead:transpose(-2)\n\
                  return daw.scene({ play = { daw.sequence({ steps = { lead:note(60), clarinet:note(60) } }) } })";
    let scene = load_source(source, "test", 48000).unwrap();
    let transposed: Vec<i8> = scene
        .timeline
        .instruments
        .iter()
        .map(|instrument| instrument.transpose())
        .collect();
    assert_eq!(transposed, [0, -2]);
    let twice = load_source(
        "local low = daw.instrument({}):transpose(-2):transpose(-12)\n\
         return daw.scene({ play = { daw.sequence({ steps = { low:note(60) } }) } })",
        "test",
        48000,
    )
    .unwrap();
    assert_eq!(twice.timeline.instruments[0].transpose(), -14);
}

#[test]
fn a_sequence_in_a_chain_keeps_its_own_division() {
    // 48000 Hz at 60 bpm: a sixteenth is 12000 samples, a quintuplet 9600
    let source = "local lead = daw.instrument({})\n\
                  local five = daw.sequence({ division = 5, loop = 1, steps = { lead:note(60), lead:note(62), lead:note(64), lead:note(65), lead:note(67, { duration = 1 }) } })\n\
                  return daw.scene({ bpm = 60, play = { daw.sequence({ division = 4, loop = 1, \
                  chain = { { lead:note(48), lead:note(50) }, five, { lead:note(52) } } }) } })";
    let scene = load_source(source, "test", 48000).unwrap();
    let ons: Vec<(u64, u8)> = scene
        .timeline
        .events
        .iter()
        .filter_map(|(at, event)| match *event {
            Event::NoteOn { note, .. } => Some((*at, note)),
            _ => None,
        })
        .collect();
    assert_eq!(
        ons,
        [
            (0, 48),
            (12_000, 50),
            (24_000, 60),
            (33_600, 62),
            (43_200, 64),
            (52_800, 65),
            (62_400, 67),
            (72_000, 52),
        ]
    );
    // a duration of 1 is one step of its own division
    let off_67 = scene
        .timeline
        .events
        .iter()
        .find_map(|(at, event)| match *event {
            Event::NoteOff { note: 67, .. } => Some(*at),
            _ => None,
        });
    assert_eq!(off_67, Some(72_000));
    assert_eq!(
        scene.timeline.total_samples,
        84_000 + scene.timeline.instruments[0].release().samples(48000.0) as u64
    );
}
