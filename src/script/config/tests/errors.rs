use super::*;

#[test]
fn a_bad_value_is_named() {
    for (source, path, expected) in [
        (
            "return { buffer = { size = -1 } }",
            "buffer.size",
            r#"OutOfRange { value: -1.0, bound: "at least 0" }"#,
        ),
        (
            "return { buffer = { size = 2.5 } }",
            "buffer.size",
            r#"WrongType { expected: "a whole number", got: "2.5" }"#,
        ),
        (
            "return { buffer = { size = '256' } }",
            "buffer.size",
            r#"WrongType { expected: "a whole number", got: "a string" }"#,
        ),
        (
            "return { buffer_frames = 256 }",
            "",
            r#"UnknownField { field: "buffer_frames", .. }"#,
        ),
        (
            "return { input = { queue = 8 } }",
            "input.queue",
            r#"OutOfRange { value: 8.0, bound: "at least 16" }"#,
        ),
        (
            "return { editor = 5 }",
            "editor",
            r#"WrongType { expected: "a string", got: "5" }"#,
        ),
        (
            "return { custom_dir = '/music' }",
            "",
            r#"UnknownField { field: "custom_dir", .. }"#,
        ),
        (
            "return { tui = 16 }",
            "tui",
            r#"WrongType { expected: "a table", got: "16" }"#,
        ),
        (
            "return { tui = { poll = 0 } }",
            "tui.poll",
            r#"OutOfRange { value: 0.0, bound: "1 to 1000" }"#,
        ),
        (
            "return { tui = { meter_fall = 0 } }",
            "tui.meter_fall",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { tuner_interval = 100 } }",
            "tui",
            r#"UnknownField { field: "tuner_interval", .. }"#,
        ),
        (
            "return { tui = { monitor = { tuner_interval = -1 } } }",
            "tui.monitor.tuner_interval",
            r#"OutOfRange { value: -1.0, bound: "0 to 2000" }"#,
        ),
        (
            "return { tui = { monitor = { tuner_interval = 2001 } } }",
            "tui.monitor.tuner_interval",
            r#"OutOfRange { value: 2001.0, bound: "0 to 2000" }"#,
        ),
        (
            "return { tui = { monitor = { gain = { color = { active = 256 } } } } }",
            "tui.monitor.gain.color.active",
            r#"OutOfRange { value: 256.0, bound: "0 to 255" }"#,
        ),
        (
            "return { tui = { monitor = { gain = { color = { active = 1.5 } } } } }",
            "tui.monitor.gain.color.active",
            r##"WrongType { expected: "a color name, an index 0 to 255, \"#rrggbb\", or a palette color", got: "1.5" }"##,
        ),
        (
            "return { tui = { monitor = { gain = { color = { active = true } } } } }",
            "tui.monitor.gain.color.active",
            r##"WrongType { expected: "a color name, an index 0 to 255, \"#rrggbb\", or a palette color", .. }"##,
        ),
        (
            "return { tui = { monitor = { tuner_low = 0 } } }",
            "tui.monitor.tuner_low",
            r#"OutOfRange { value: 0.0, bound: "10 to 5000" }"#,
        ),
        (
            "return { tui = { monitor = { tuner_high = 6000 } } }",
            "tui.monitor.tuner_high",
            r#"OutOfRange { value: 6000.0, bound: "10 to 5000" }"#,
        ),
        (
            "return { tui = { monitor = { tuner_low = 2000 } } }",
            "tui.monitor",
            r#"ConfigOrder { low: "tuner_low", low_value: 2000.0, high: "tuner_high", high_value: 2000.0 }"#,
        ),
        (
            "return { tui = { meter_floor = 0 } }",
            "tui.meter_floor",
            r#"OutOfRange { value: 0.0, bound: "below 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { window = 0 } } }",
            "tui.meter_latency.window",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { records = 0 } } }",
            "tui.meter_latency.records",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { log = { size = -1 } }",
            "log.size",
            r#"OutOfRange { value: -1.0, bound: "0 to 1048576" }"#,
        ),
        (
            "return { log = { strict = 1 } }",
            "log.strict",
            r#"WrongType { expected: "true or false", got: "1" }"#,
        ),
        (
            "return { tui = { faults = 0 } }",
            "tui.faults",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { tui = { log = { queue = 0 } } }",
            "tui.log.queue",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { tui = { log = { rows = 0 } } }",
            "tui.log.rows",
            r#"OutOfRange { value: 0.0, bound: "1 to 64" }"#,
        ),
        (
            "return { tui = { keyboard = { notes = 0 } } }",
            "tui.keyboard.notes",
            r#"OutOfRange { value: 0.0, bound: "1 to 16" }"#,
        ),
        (
            "return { tui = { keyboard = { notes = 17 } } }",
            "tui.keyboard.notes",
            r#"OutOfRange { value: 17.0, bound: "1 to 16" }"#,
        ),
        (
            "return { tui = { log = { history = 0 } } }",
            "tui.log.history",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { input = { audio = { channel = 65 } } }",
            "input.audio.channel",
            r#"OutOfRange { value: 65.0, bound: "0 to 64" }"#,
        ),
        (
            "return { input = { audio = 1 } }",
            "input.audio",
            r#"WrongType { expected: "a table", got: "1" }"#,
        ),
        (
            "return { tui = { source = { tee = 0 } } }",
            "tui.source.tee",
            r#"OutOfRange { value: 0.0, bound: "1 to 10000" }"#,
        ),
        (
            "return { tui = { scope = { cycles = 0 } } }",
            "tui.scope.cycles",
            r#"OutOfRange { value: 0.0, bound: "0.25 to 64" }"#,
        ),
        (
            "return { tui = { scope = { history = 0 } } }",
            "tui.scope.history",
            r#"OutOfRange { value: 0.0, bound: "1 to 10000" }"#,
        ),
        (
            "return { scene = { bpm_default = 0 } }",
            "scene.bpm_default",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { instrument = { voice_count_default = 0 } }",
            "instrument.voice_count_default",
            r#"OutOfRange { value: 0.0, bound: "at least 1" }"#,
        ),
        (
            "return { note = { velocity_default = 128 } }",
            "note.velocity_default",
            r#"OutOfRange { value: 128.0, bound: "1 to 127" }"#,
        ),
        (
            "return { sequence = { loop_default = 1.5 } }",
            "sequence.loop_default",
            r#"WrongType { expected: "a whole number", got: "1.5" }"#,
        ),
        (
            "return { lfo = { rate_default = -1 } }",
            "lfo.rate_default",
            r#"OutOfRange { value: -1.0, bound: "at least 0" }"#,
        ),
        (
            "return { osc = { position_mod = { depth_default = 2 } } }",
            "osc.position_mod.depth_default",
            r#"OutOfRange { value: 2.0, bound: "0 to 1" }"#,
        ),
        (
            "return { filter = { resonance_default = 2 } }",
            "filter.resonance_default",
            r#"OutOfRange { value: 2.0, bound: "0 to 1" }"#,
        ),
        (
            "return { input = { keyboard = { doubletap_threshold_default = 2000 } } }",
            "input.keyboard.doubletap_threshold_default",
            r#"OutOfRange { value: 2000.0, bound: "0 to 1000" }"#,
        ),
        (
            "return { instrument = { count_warn = 0 } }",
            "instrument.count_warn",
            r#"OutOfRange { value: 0.0, bound: "at least 1" }"#,
        ),
        (
            "return { queue = 256 }",
            "",
            r#"UnknownField { field: "queue", .. }"#,
        ),
        (
            "return { keyboard = { gate_default = 100 } }",
            "",
            r#"UnknownField { field: "keyboard", .. }"#,
        ),
        (
            "return { wave = { table_size = 128 } }",
            "wave.table_size",
            r#"OutOfRange { value: 128.0, bound: "256 to 8192" }"#,
        ),
        (
            "return { slope = { points = 8 } }",
            "slope.points",
            r#"OutOfRange { value: 8.0, bound: "16 to 8192" }"#,
        ),
        (
            "return { buffer = { mute_fade = 0.05 } }",
            "buffer.mute_fade",
            r#"OutOfRange { value: 0.05, bound: "0.1 to 100" }"#,
        ),
        (
            "return { buffer = { mute_fade = 101 } }",
            "buffer.mute_fade",
            r#"OutOfRange { value: 101.0, bound: "0.1 to 100" }"#,
        ),
        (
            "return { instrument = { steal_glide = 0 } }",
            "instrument.steal_glide",
            r#"OutOfRange { value: 0.0, bound: "1 to 50" }"#,
        ),
        (
            "return { filter = { cutoff_glide = 500 } }",
            "filter.cutoff_glide",
            r#"OutOfRange { value: 500.0, bound: "1 to 100" }"#,
        ),
        (
            "return { defaults = { scene = { bpm = 90 } } }",
            "",
            r#"UnknownField { field: "defaults", .. }"#,
        ),
        (
            "return { scene = { bpm = 90 } }",
            "scene",
            r#"UnknownField { field: "bpm", .. }"#,
        ),
        (
            "return { tui = { spectrum = { size = 128 } } }",
            "tui.spectrum.size",
            r#"OutOfRange { value: 128.0, bound: "256 to 32768" }"#,
        ),
        (
            "return { tui = { spectrum = { size = 3000 } } }",
            "",
            r#"SpectrumSize { size: 3000 }"#,
        ),
        (
            "return { tui = { spectrum = { floor = 0 } } }",
            "tui.spectrum.floor",
            r#"OutOfRange { value: 0.0, bound: "below 0" }"#,
        ),
        (
            "return { tui = { spectrum = { height = 100 } } }",
            "tui.spectrum.height",
            r#"OutOfRange { value: 100.0, bound: "1 to 99" }"#,
        ),
        (
            "return { tui = { meter_latency = { records = 1.5 } } }",
            "tui.meter_latency.records",
            r#"WrongType { expected: "a whole number", got: "1.5" }"#,
        ),
        (
            "return { tui = { meter_latency = { floor = 0 } } }",
            "tui.meter_latency.floor",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { floor = 100 } } }",
            "tui.meter_latency",
            r#"ConfigOrder { low: "floor", low_value: 100.0, high: "ceil", high_value: 100.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { render = { warn = 10 } } } }",
            "tui.meter_latency.render",
            r#"ConfigOrder { low: "warn", low_value: 10.0, high: "danger", high_value: 10.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { input = { wran = 1 } } } }",
            "tui.meter_latency.input",
            r#"UnknownField { field: "wran", .. }"#,
        ),
        (
            "return { tui = { meter_fps = { danger = 30 } } }",
            "tui.meter_fps",
            r#"ConfigOrder { low: "danger", low_value: 30.0, high: "warn", high_value: 30.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { windw = 1 } } }",
            "tui.meter_latency",
            r#"UnknownField { field: "windw", .. }"#,
        ),
        (
            "return { tui = { pol = 16 } }",
            "tui",
            r#"UnknownField { field: "pol", .. }"#,
        ),
        (
            "return 256",
            "test",
            r#"ReturnNotATable { got: "integer" }"#,
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        let got = format!("{:?}", error.kind());
        assert_eq!(fields(&error).join("."), path, "{source}");
        assert!(matches_debug(&got, expected), "{source}: {got}");
    }
}

#[test]
fn a_config_that_does_not_run_is_matched_by_variant() {
    let error = user("return {").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::Run { name, .. } if name == "test"),
        "{error}"
    );
    let error = user("return 256").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ReturnNotATable { got: "integer" })
            && error.path() == [PathSegment::Field("test".to_string())],
        "{error}"
    );
}

#[test]
fn input_audios_meter_takes_a_channel() {
    let config = user("return { input = { audio = { channel = 2 } } }").unwrap();
    assert_eq!(config.input.audio.channel, 2);
}
