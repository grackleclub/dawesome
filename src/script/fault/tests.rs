use super::super::tests::case;
use super::super::*;
use super::LuaFault;

/// The error `source`, loaded as `f.lua`, fails with. A one-line
/// expression is evaluated as a `return`, a tail call that drops its line.
fn failed(source: &str) -> Error {
    load_source(source, "f.lua", 48000).err().expect("loads")
}

fn fault(error: &Error) -> &LuaFault {
    match error.kind() {
        ErrorKind::Fault { fault, .. } => fault,
        other => panic!("{other:?}"),
    }
}

fn line(error: &Error) -> Option<(&str, Option<u32>)> {
    error.at().map(|at| (at.file.as_str(), at.line))
}

/// A kind, a scene raising it, and whether the fault reads as it should.
type Kind = (&'static str, &'static str, fn(&LuaFault) -> bool);

/// One scene per kind stock Lua raises.
const KINDS: [Kind; 40] = [
    ("connect_with_dot", "daw.input.keyboard().connect(daw.instrument())", |f| {
        *f == LuaFault::ConnectWithDot
    }),
    ("connect_not_an_instrument", "daw.input.keyboard():connect({})", |f| {
        *f == LuaFault::ConnectNotAnInstrument
    }),
    ("note_with_dot", "daw.instrument().note(60)", |f| {
        *f == LuaFault::NoteWithDot
    }),
    ("note_options_not_a_table", "daw.instrument():note(60, 1)", |f| {
        *f == LuaFault::NoteOptionsNotATable
    }),
    ("note_option_field", "daw.instrument():note(60, { note = 1 })", |f| {
        *f == LuaFault::NoteOptionField
    }),
    ("notes_not_a_list", "daw.instrument():notes(60)", |f| {
        *f == LuaFault::NotesNotAList
    }),
    ("grid_unknown_field", "daw.input.keyboard.grid({ achor = 1 })", |f| {
        matches!(f, LuaFault::GridUnknownField { field } if field == "achor")
    }),
    ("grid_no_template", "daw.input.keyboard.grid({})", |f| {
        *f == LuaFault::GridNoTemplate
    }),
    (
        "grid_row_count",
        "daw.input.keyboard.grid({ template = { rows = { 'a' }, shifted = {} } })",
        |f| *f == LuaFault::GridRowCount,
    ),
    (
        "grid_row_length",
        "daw.input.keyboard.grid({ template = { rows = { 'ab' }, shifted = { 'A' } } })",
        |f| *f == LuaFault::GridRowLength { row: 1 },
    ),
    (
        "grid_anchor",
        "daw.input.keyboard.grid({ template = { rows = { 'a' }, shifted = { 'A' }, anchor = 'z' } })",
        |f| matches!(f, LuaFault::GridAnchor { anchor } if anchor == "z"),
    ),
    ("sequence_unknown_field", "daw.sequence({ stesp = {} })", |f| {
        matches!(f, LuaFault::SequenceUnknownField { field } if field == "stesp")
    }),
    (
        "sequence_steps_and_chain",
        "daw.sequence({ steps = {}, chain = {} })",
        |f| *f == LuaFault::SequenceStepsAndChain,
    ),
    ("chain_not_a_list", "daw.sequence({ chain = 1 })", |f| {
        matches!(f, LuaFault::ChainNotAList { got, .. } if got == "number")
    }),
    ("pattern_not_a_list", "daw.sequence({ chain = { {}, true } })", |f| {
        matches!(f, LuaFault::PatternNotAList { chain: Some(2), got, .. } if got == "boolean")
    }),
    ("step_key", "daw.sequence({ steps = { { x = 1 } } })", |f| {
        matches!(f, LuaFault::StepKey { chain: None, step: 1, key, .. } if key == "x")
    }),
    (
        "step_not_a_step",
        "daw.sequence({ chain = { { daw.rest, 3 } } })",
        |f| {
            matches!(f, LuaFault::StepNotAStep { chain: Some(1), step: 2, got, .. } if got == "number")
        },
    ),
    ("system_shape", "daw.system({ tones = 12 })", |f| {
        *f == LuaFault::SystemShape
    }),
    (
        "scale_shape",
        "daw.scale({ system = daw.system.tone_12, tones = { 0, 4, 2 } })",
        |f| *f == LuaFault::ScaleShape,
    ),
    ("scale_unknown_field", "daw.scale({ tone = {} })", |f| {
        matches!(f, LuaFault::ScaleUnknownField { field } if field == "tone")
    }),
    ("scale_with_dot", "daw.scale.ionian.mode(2)", |f| {
        *f == LuaFault::ScaleWithDot
    }),
    ("mode_out_of_range", "daw.scale.ionian:mode(8)", |f| {
        *f == LuaFault::ModeOutOfRange { count: 7 }
    }),
    ("mode_unknown_field", "daw.scale.ionian:mode(2, { name = 'x' })", |f| {
        matches!(f, LuaFault::ModeUnknownField { field } if field == "name")
    }),
    ("key_shape", "daw.key({ scale = daw.scale.ionian, tonic = 60.5 })", |f| {
        *f == LuaFault::KeyShape
    }),
    ("key_unknown_field", "daw.scale.ionian:on(60, daw.sharp)", |f| {
        matches!(f, LuaFault::KeyUnknownField { field } if field == "sharp")
    }),
    ("key_with_dot", "daw.scale.ionian:on(60).degree(3)", |f| {
        *f == LuaFault::KeyWithDot
    }),
    ("transpose_not_whole", "daw.scale.ionian:on(60):transpose(0.5)", |f| {
        *f == LuaFault::TransposeNotWhole
    }),
    ("degree_out_of_range", "daw.scale.ionian:on(60):degree(0)", |f| {
        *f == LuaFault::DegreeOutOfRange
    }),
    ("not_a_note", "daw.scale.ionian:on(60):name('C')", |f| {
        *f == LuaFault::NotANote
    }),
    ("chord_numeral", "daw.chord.Vi", |f| {
        matches!(f, LuaFault::ChordNumeral { numeral } if numeral == "Vi")
    }),
    (
        "system_triad",
        "daw.scale({ system = daw.system({ tones = 2, note = {}, spell = function() return '1' end }), tones = { 0 } }):on(60).chord.I",
        |f| matches!(f, LuaFault::SystemTriad { quality } if quality == "major"),
    ),
    ("chord_with_dot", "daw.scale.ionian:on(60).chord.V.over(3)", |f| {
        *f == LuaFault::ChordWithDot
    }),
    ("chord_over", "daw.scale.ionian:on(60).chord.V:over(2)", |f| {
        *f == LuaFault::ChordOver { count: 3 }
    }),
    ("instrument_with_dot", "daw.instrument().transpose(2)", |f| {
        *f == LuaFault::InstrumentWithDot
    }),
    ("sequence_with_dot", "daw.sequence({}).transpose(2)", |f| {
        *f == LuaFault::SequenceWithDot
    }),
    ("sequence_key", "daw.sequence({ key = 60 })", |f| {
        matches!(f, LuaFault::SequenceKey { got, .. } if got == "number")
    }),
    (
        "pending_without_key",
        "daw.scene({ play = { daw.sequence({ steps = { daw.instrument():note(daw.chord.I) } }) } })",
        |f| matches!(f, LuaFault::PendingWithoutKey { .. }),
    ),
    ("tones_not_whole", "daw.tones(4.5)", |f| *f == LuaFault::TonesNotWhole),
    (
        "grid_offset",
        "daw.input.keyboard.grid({ template = { rows = { 'a' }, shifted = { 'A' }, anchor = 'a' }, offset = '5' })",
        |f| *f == LuaFault::GridOffset,
    ),
    ("input_key", "daw.input.keyboard({ key = daw.scale.ionian })", |f| {
        *f == LuaFault::InputKey
    }),
];

#[test]
fn every_kind_reads_as_its_fault() {
    for (kind, source, read) in KINDS {
        let error = failed(source);
        assert!(read(fault(&error)), "{kind}: {:?}", error.kind());
    }
}

/// Every `fail("kind"` in the embedded modules, so a kind no test raises
/// cannot hide a name Rust lacks.
#[test]
fn every_kind_stock_lua_raises_is_tested() {
    let mut raised = Vec::new();
    for (_, source) in MODULES {
        for (start, _) in source.match_indices("fail(\"") {
            let rest = &source[start + "fail(\"".len()..];
            raised.push(&rest[..rest.find('"').expect("closed")]);
        }
    }
    raised.sort_unstable();
    // a kind raised from several places is tested once
    raised.dedup();
    let mut tested: Vec<_> = KINDS.iter().map(|(kind, ..)| *kind).collect();
    tested.sort_unstable();
    assert_eq!(raised, tested);
}

#[test]
#[should_panic]
fn an_unknown_kind_fails_loudly() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let fail: mlua::Function = lua.named_registry_value(FAIL).unwrap();
    let _ = fail.call::<()>("no_such_kind");
}

#[test]
fn a_fault_is_placed_at_the_scene_line_that_called_stock_lua() {
    let error = failed("local a = 1\ndaw.input.keyboard.grid({ achor = 1 })");
    assert_eq!(line(&error), Some(("f.lua", Some(2))));
}

#[test]
fn a_fault_through_a_stock_helper_is_placed_at_the_scene_line() {
    // `note` reaches the check through `play`, a frame deeper
    let error = failed("local lead = daw.instrument()\nlead.note(60)");
    assert_eq!(*fault(&error), LuaFault::NoteWithDot);
    assert_eq!(line(&error), Some(("f.lua", Some(2))));
}

#[test]
fn a_fault_in_a_sequence_constructor_is_placed_at_the_scene_line() {
    // `new` is called by the constructor's `__call`, itself stock Lua
    let error = failed("local a = 1\ndaw.sequence({ stesp = {} })");
    assert_eq!(line(&error), Some(("f.lua", Some(2))));
}

#[test]
fn a_fault_in_a_scene_helper_keeps_the_calling_frame() {
    let error = failed(&case("a_fault_in_a_scene_helper_keeps_the_calling_frame"));
    assert_eq!(line(&error), Some(("f.lua", Some(2))));
    let ErrorKind::Fault { traceback, .. } = error.kind() else {
        panic!("{:?}", error.kind());
    };
    let lines: Vec<_> = traceback.iter().map(|frame| frame.at.line).collect();
    assert_eq!(lines, [Some(4)]);
}

#[test]
fn a_step_fault_names_its_sequence_not_a_line() {
    let error = failed("local a = 1\ndaw.sequence({ steps = { 1 } })");
    assert_eq!(line(&error), None);
    assert!(
        matches!(fault(&error), LuaFault::StepNotAStep { at, .. } if at == "f.lua:2"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_scene_error_call_stays_text() {
    let error = failed("local a = 1\nerror('mine')");
    assert!(
        matches!(error.kind(), ErrorKind::Runtime { .. }),
        "{:?}",
        error.kind()
    );
}

/// Every table a scene can reach from its globals, metatables included.
fn reachable(env: mlua::Table) -> Vec<mlua::Value> {
    let mut seen: Vec<mlua::Table> = Vec::new();
    let mut values = Vec::new();
    let mut todo = vec![env];
    while let Some(table) = todo.pop() {
        if seen.contains(&table) {
            continue;
        }
        seen.push(table.clone());
        if let Some(meta) = table.metatable() {
            todo.push(meta);
        }
        for pair in table.pairs::<mlua::Value, mlua::Value>() {
            let (key, value) = pair.unwrap();
            for value in [key, value] {
                if let mlua::Value::Table(inner) = &value {
                    todo.push(inner.clone());
                }
                values.push(value);
            }
        }
    }
    values
}

#[test]
fn a_scene_cannot_reach_fail() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let fail: mlua::Function = lua.named_registry_value(FAIL).unwrap();
    let env = sandbox::environment(&lua).unwrap();
    let string: mlua::Table = lua.globals().get("string").unwrap();
    let mut values = reachable(env);
    values.extend(reachable(string));
    let fail = mlua::Value::Function(fail);
    assert!(!values.contains(&fail));
}
