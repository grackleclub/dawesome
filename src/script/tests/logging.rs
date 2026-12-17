use super::*;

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
