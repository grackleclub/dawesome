use super::*;

#[test]
fn a_missing_file_reads_as_none() {
    assert_eq!(
        read(Path::new("/nonexistent/synth/settings.lua")).unwrap(),
        None
    );
}

#[test]
fn a_config_runs_in_the_sandbox() {
    let config = resolve(Some((
        "return { queue = rawget(_G, 'os') and 32 or 64 }",
        "test",
    )))
    .unwrap();
    assert_eq!(config.queue, 64);
}

#[test]
fn the_defaults_are_the_built_in_file() {
    let config = resolve(None).unwrap();
    assert_eq!(config.buffer.size, None);
    assert_eq!(config.buffer.next(256), Some(512));
    assert_eq!(config.queue, 256);
    assert_eq!(config.tui.poll, Duration::from_millis(16));
    assert_eq!(config.tui.meter_hold, Duration::from_millis(560));
    assert_eq!(config.tui.meter_fall, Duration::from_millis(280));
    assert_eq!(config.tui.meter_floor_db, -60.0);
    assert_eq!(config.tui.latency_window, Duration::from_secs(5));
    assert_eq!(config.tui.latency_records, 1024);
    assert_eq!(config.tui.faults, 64);
    assert_eq!(config.input.audio.channel, 0);
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 0);
    assert_eq!(config.tui.source_tee, Duration::from_millis(100));
    assert_eq!(config.tui.scope_history, Duration::from_millis(250));
    assert_eq!(config.tui.scope_cycles, 2.0);
    assert_eq!(config.tui.spectrum_size, 4096);
    assert_eq!(config.tui.spectrum_floor_db, -60.0);
    assert_eq!(config.tui.spectrum_height, 50.0);
    assert_eq!(config.tui.log_rows, 4);
    assert_eq!(config.tui.log_queue, 256);
    assert_eq!(config.tui.log_history, 1000);
    assert_eq!(config.log.level, crate::spec::Severity::Debug);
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
    assert_eq!(config.tui.fps, budget(30.0, 24.0));
}

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(user("return {}").unwrap(), resolve(None).unwrap());
}
