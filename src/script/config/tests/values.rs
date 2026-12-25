use super::*;

#[test]
fn a_missing_file_reads_as_none() {
    assert_eq!(
        read(Path::new("/nonexistent/dawesome/settings.lua")).unwrap(),
        None
    );
}

#[test]
fn a_config_runs_in_the_sandbox() {
    let config = resolve(
        Some((
            "return { input = { queue = rawget(_G, 'os') and 32 or 64 } }",
            "test",
        )),
        None,
    )
    .unwrap();
    assert_eq!(config.queue, 64);
}

#[test]
fn the_defaults_are_the_built_in_file() {
    let config = resolve(None, None).unwrap();
    assert_eq!(config.buffer.size, None);
    assert_eq!(config.buffer.next(256), Some(512));
    assert_eq!(config.mute_fade, Duration::from_millis(5));
    assert_eq!(config.queue, 256);
    assert_eq!(config.instruments_warn, 1024);
    assert_eq!(config.tui.poll, Duration::from_millis(16));
    assert_eq!(config.tui.meter_fall, Duration::from_millis(280));
    assert_eq!(config.tui.meter_floor_db, -60.0);
    assert_eq!(config.tui.monitor_tuner_interval, Duration::ZERO);
    // a five-string bass's low B, 30.87 Hz, is in range
    assert_eq!(config.tui.monitor_tuner_range, (25.0, 2000.0));
    let scale = config.tui.monitor_tuner_scale;
    assert_eq!(
        (scale.fine, scale.tick, scale.span, scale.zoom),
        (5, 10, 50, 2)
    );
    assert_eq!(config.tui.monitor_tuner_pill_inset, 1);
    assert_eq!(config.tui.monitor_tuner_window, Duration::from_millis(85));
    assert_eq!(config.tui.monitor_tuner_clarity, 0.5);
    assert_eq!(config.tui.monitor_tuner_harmonic, 0.9);
    assert_eq!(config.tui.monitor_tuner_floor_db, -50.0);
    assert_eq!(config.tui.latency_window, Duration::from_secs(5));
    assert_eq!(config.tui.latency_records, 1024);
    assert_eq!(config.tui.faults, 64);
    assert_eq!(config.input.audio.channel, 0);
    assert_eq!(config.tui.source_tee, Duration::from_millis(100));
    assert_eq!(config.tui.scope_history, Duration::from_millis(250));
    assert_eq!(config.tui.scope_cycles, 2.0);
    assert_eq!(config.tui.spectrum_size, 4096);
    assert_eq!(config.tui.spectrum_floor_db, -60.0);
    assert_eq!(config.tui.spectrum_height, 50.0);
    assert_eq!(config.tui.log_rows, 4);
    assert_eq!(config.tui.midi_notes, 4);
    assert_eq!(config.tui.log_queue, 256);
    assert_eq!(config.tui.log_history, 1000);
    assert!(!config.tui.log_wrap);
    assert_eq!(config.log.level, crate::spec::Severity::Debug);
    assert_eq!(config.tui.clip_level, crate::spec::Severity::Warn);
    assert_eq!(config.log.age_hours, 24);
    assert_eq!(config.log.size_kb, 1024);
    assert!(!config.log.strict);
    assert_eq!(config.tui.latency_floor_ms, 0.01);
    assert_eq!(config.tui.latency_ceil_ms, 100.0);
    let budget = |warn, danger| Budget { warn, danger };
    assert_eq!(config.tui.input_budget, budget(1.0, 5.0));
    assert_eq!(config.tui.midi_budget, budget(1.0, 5.0));
    assert_eq!(config.tui.render_budget, budget(5.0, 10.0));
    assert_eq!(config.tui.output_budget, budget(10.0, 20.0));
    assert_eq!(config.tui.total_budget, budget(10.0, 20.0));
    assert_eq!((config.tui.fps.good, config.tui.fps.ok), (0.9, 0.6));
    let defaults = config.defaults;
    assert_eq!(defaults.bpm, 120.0);
    assert_eq!(defaults.voice_count, 32);
    assert_eq!(defaults.note_duration, 0.5);
    assert_eq!(defaults.note_velocity, 127);
    assert_eq!(defaults.sequence_division, 1.0);
    assert_eq!(defaults.sequence_loop, 1);
    assert_eq!(defaults.lfo_rate, 1.0);
    assert_eq!(defaults.position_mod_depth, 0.25);
    assert_eq!(defaults.filter_resonance, 0.0);
    assert_eq!(defaults.filter_gain, 0.0);
    assert_eq!(config.bake.table_size, 2048);
    assert_eq!(config.bake.curve_points, 1024);
    assert_eq!(config.bake.steal_glide, Duration::from_millis(5));
    assert_eq!(config.bake.cutoff_glide, Duration::from_millis(5));
    let keyboard = defaults.keyboard;
    assert_eq!(keyboard.velocity, 127);
    assert_eq!(keyboard.gate, 200.0);
    assert_eq!(keyboard.autorepeat_threshold, 60.0);
    assert_eq!(keyboard.doubletap_threshold, 400.0);
    assert_eq!(
        (keyboard.octave, keyboard.octave_low, keyboard.octave_high),
        (-1, 2, 3)
    );
}

#[test]
fn a_constructor_default_overrides_alone() {
    let source =
        "return { scene = { bpm_default = 90 }, osc = { position_mod = { depth_default = 0.5 } } }";
    let config = resolve(Some((source, "test")), None).unwrap();
    let built_in = resolve(None, None).unwrap().defaults;
    assert_eq!(
        config.defaults,
        DefaultsConfig {
            bpm: 90.0,
            position_mod_depth: 0.5,
            ..built_in
        }
    );
}

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(user("return {}").unwrap(), resolve(None, None).unwrap());
}

#[test]
fn the_mute_fade_is_read_in_ms() {
    let config = resolve(
        Some(("return { buffer = { mute_fade = 0.5 } }", "test")),
        None,
    )
    .unwrap();
    assert_eq!(config.mute_fade, Duration::from_micros(500));
}

#[test]
fn the_degrees_setting_is_tui_notes_degrees() {
    assert!(!crate::script::config_defaults().tui.notes_degrees);
    let config = user(&current("tui = { notes = { degrees = true } }")).unwrap();
    assert!(config.tui.notes_degrees);
    let error = user(&current("tui = { keyboard = { degrees = true } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "keyboard"),
        "{:?}",
        error.kind()
    );
}
