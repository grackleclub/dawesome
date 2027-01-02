use super::*;
use crate::script::tests::TempDir;
use crate::script::ErrorKind;
use crate::spec::{DiagnosticKind, Severity, StreamName};

/// The error loading `scene`, written into a scratch folder with `files`
/// beside it.
fn load_error(name: &str, files: &[(&str, &str)], scene: &str) -> script::Error {
    let dir = TempDir::new(&format!("diagnostic-{name}"));
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let path = dir.join("scene.lua");
    std::fs::write(&path, scene).unwrap();
    script::load(&path, 48000, None, &crate::script::config_defaults())
        .err()
        .expect("fails")
}

#[test]
fn an_error_keeps_its_kind() {
    let error = script::Error::from(ErrorKind::NoFile {
        kind: "wave".to_string(),
        name: "saw".to_string(),
        have: Vec::new(),
        stock: None,
    });
    let d = Diagnostic::from(&error);
    assert!(matches!(d.source, Source::Script(ErrorKind::NoFile { .. })));
    assert_eq!(d.severity, Severity::Error);
    assert!(d.place.is_none());
}

#[test]
fn a_scene_warning_keeps_its_data() {
    let mut warning = spec::Diagnostic::new(DiagnosticKind::Seam {
        wave: Some(1),
        seam: 0.4998,
    });
    warning.at = Some("scene.lua:2".to_string());
    let d = Diagnostic::warning(&warning, Some("lead"));
    assert!(matches!(d.source, Source::Scene(DiagnosticKind::Seam { seam, .. }) if seam == 0.4998));
    assert_eq!(d.severity, Severity::Warn);
    assert_eq!(
        d.place.as_ref().map(|p| (p.file.as_str(), p.line)),
        Some(("scene.lua", Some(2)))
    );
    assert_eq!(d.about.as_deref(), Some("lead"));
    assert_eq!(d.message, warning.text());
    assert_eq!(d.noun, Some("wave"));
    assert_eq!(
        d.place.as_ref().and_then(|p| p.field.as_deref()),
        Some("waveforms")
    );
}

#[test]
fn an_error_keeps_its_primary_and_related_places() {
    let error = load_error(
        "places",
        &[(
            "lead.lua",
            "return function(envelope)\n\tlocal lead = daw.instrument({ name = \"lead\", envelope = envelope })\n\treturn lead\nend\n",
        )],
        "local swell = daw.envelope({ sustain = 2 })\n\
         local lead = require(\"lead\")(swell)\n\
         return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })\n",
    );
    let d = Diagnostic::from(&error);
    let place = d.place.as_ref().expect("placed");
    assert!(place.file.ends_with("scene.lua"), "{place:?}");
    assert_eq!(place.line, Some(1));
    assert_eq!(place.field.as_deref(), Some("sustain"));
    let files: Vec<_> = d
        .related
        .iter()
        .map(|r| {
            let file = std::path::Path::new(&r.place.file).file_name().unwrap();
            (file.to_str().unwrap(), r.place.line)
        })
        .collect();
    assert_eq!(files, [("lead.lua", Some(2)), ("scene.lua", Some(1))]);
}

#[test]
fn an_error_kind_help_becomes_help() {
    let kind = ErrorKind::StockMissing {
        file: "wave/sine.lua".to_string(),
        why: "needed".to_string(),
    };
    let d = Diagnostic::from(&script::Error::from(kind.clone()));
    assert_eq!(d.help, kind.help());
    assert!(!d.help.is_empty());
}

#[test]
fn a_command_error_keeps_its_causes() {
    let wrapped = anyhow::Error::from(std::io::Error::other("disk gone")).context("reading x");
    let d = last(&wrapped);
    assert!(matches!(d.source, Source::Cli(Cli::Command { .. })));
    assert_eq!(d.causes.len(), 1);
}

#[test]
fn a_scene_error_inside_anyhow_is_still_a_scene_error() {
    let error = script::Error::from(ErrorKind::Cycle);
    let wrapped = anyhow::Error::from(crate::session::Error::Scene(error));
    assert!(matches!(
        last(&wrapped).source,
        Source::Script(ErrorKind::Cycle)
    ));
    let bare = anyhow::Error::from(script::Error::from(ErrorKind::Cycle));
    assert!(matches!(
        last(&bare).source,
        Source::Script(ErrorKind::Cycle)
    ));
}

#[test]
fn logged_kinds_are_not_logged_again() {
    let log = Diagnostic::warning(
        &spec::Diagnostic::new(DiagnosticKind::Log {
            severity: Severity::Warn,
            message: "bright".to_string(),
        }),
        None,
    );
    let fallback = Diagnostic::fallback("wave/sine.lua");
    let seam = Diagnostic::warning(
        &spec::Diagnostic::new(DiagnosticKind::Seam {
            wave: None,
            seam: 0.5,
        }),
        None,
    );
    assert!(log.logged && fallback.logged);
    assert!(!seam.logged);
}

#[test]
fn a_fallback_is_placeless_and_lists_its_file() {
    let d = Diagnostic::fallback("wave/sine.lua");
    assert!(d.place.is_none());
    assert_eq!(d.items, ["wave/sine.lua"]);
    assert_eq!(d.help, [script::SYNC]);
}

#[test]
fn a_cli_notice_takes_its_severity_from_its_variant() {
    let d = Diagnostic::from(Cli::TokenRejected).with_help("dawesome update");
    assert_eq!(d.severity, Severity::Warn);
    assert_eq!(d.help, ["dawesome update"]);
    let d = Diagnostic::from(Cli::Command {
        error: "x".to_string(),
    });
    assert_eq!(d.severity, Severity::Error);
}

/// The metadata name of each event `emit` raises.
fn names(emit: impl FnOnce()) -> Vec<&'static str> {
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::layer::{Context, SubscriberExt};

    #[derive(Clone, Default)]
    struct Names(Arc<Mutex<Vec<&'static str>>>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Names {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            self.0.lock().unwrap().push(event.metadata().name());
        }
    }
    let names = Names::default();
    crate::log::capture::under(tracing_subscriber::registry().with(names.clone()), emit);
    let seen = names.0.lock().unwrap().clone();
    seen
}

#[test]
fn events_the_sink_draws_are_named_drawn() {
    let fallback = names(|| crate::script::home::events::stock_missing("wave/sine.lua", "x", "y"));
    assert_eq!(fallback, [DRAWN]);
    let dir = TempDir::new("diagnostic-drawn");
    let path = dir.join("scene.lua");
    std::fs::write(
        &path,
        "daw.log.warn(\"loud\")\ndaw.log.info(\"fine\")\nreturn daw.scene({})\n",
    )
    .unwrap();
    let logged = names(|| {
        script::load(&path, 48000, None, &crate::script::config_defaults()).expect("loads");
    });
    assert!(logged.contains(&DRAWN), "{logged:?}");
    assert_eq!(
        logged.iter().filter(|name| **name == DRAWN).count(),
        1,
        "{logged:?}"
    );
}

#[test]
fn context_around_a_scene_error_is_kept() {
    let error = anyhow::Error::from(script::Error::from(ErrorKind::Cycle)).context("loading x");
    let d = last(&error);
    assert!(matches!(d.source, Source::Cli(Cli::Command { .. })));
    assert_eq!(d.causes.len(), 1);
}

/// The error itself, last of what `from_error` gives.
fn last(error: &anyhow::Error) -> Diagnostic {
    from_error(error).pop().expect("the error")
}

#[test]
fn warnings_before_a_load_error_are_drawn_with_it() {
    let error = load_error(
        "before",
        &[],
        "daw.log.warn(\"loud\")\ndaw.log.info(\"fine\")\nerror(\"boom\")\n",
    );
    let found = from_error(&anyhow::Error::from(error));
    assert_eq!(found.len(), 2);
    assert!(matches!(
        found[0].source,
        Source::Scene(DiagnosticKind::Log { .. })
    ));
    assert!(matches!(
        found[1].source,
        Source::Script(ErrorKind::Runtime { .. })
    ));
}

#[test]
fn a_played_run_reports_what_was_heard_wrong() {
    let snap = crate::audio::Snapshot {
        overruns: 2,
        input_overruns: 1,
        stalls: 1,
        buffer_frames: 256,
        ..Default::default()
    };
    let found = played(&snap);
    assert_eq!(found.len(), 2);
    assert!(matches!(
        found[0].source,
        Source::Cli(Cli::Overruns {
            count: 3,
            buffer: 256
        })
    ));
    assert!(matches!(
        found[1].source,
        Source::Cli(Cli::Stalls { count: 1 })
    ));
    assert!(played(&crate::audio::Snapshot::default()).is_empty());
}

#[test]
fn a_played_run_reports_a_refused_realtime_request() {
    let refused = crate::audio::Snapshot {
        realtime: crate::audio::Realtime::Refused,
        ..Default::default()
    };
    let found = played(&refused);
    assert_eq!(found.len(), 1);
    assert!(matches!(
        found[0].source,
        Source::Cli(Cli::NotRealtime {
            stream: StreamName::OutputAudio
        })
    ));
    let promoted = crate::audio::Snapshot {
        realtime: crate::audio::Realtime::Promoted,
        ..Default::default()
    };
    assert!(played(&promoted).is_empty());
}

#[test]
fn a_played_run_reports_a_demoted_callback() {
    let demoted = crate::audio::Snapshot {
        demotions: 2,
        realtime: crate::audio::Realtime::Promoted,
        ..Default::default()
    };
    let found = played(&demoted);
    assert_eq!(found.len(), 1);
    assert!(matches!(
        found[0].source,
        Source::Cli(Cli::RealtimeDemoted {
            stream: StreamName::OutputAudio,
            count: 2
        })
    ));
}

#[test]
fn a_played_run_counts_both_streams_driver_errors() {
    let snap = crate::audio::Snapshot {
        errors: 2,
        input_audio_errors: 1,
        ..Default::default()
    };
    let found = played(&snap);
    assert_eq!(found.len(), 1);
    assert!(matches!(
        found[0].source,
        Source::Cli(Cli::DeviceErrors { count: 3 })
    ));
}

#[test]
fn a_played_run_names_the_stream_realtime_failed_on() {
    let snap = crate::audio::Snapshot {
        realtime: crate::audio::Realtime::Promoted,
        input_realtime: crate::audio::Realtime::Refused,
        input_demotions: 1,
        ..Default::default()
    };
    let found = played(&snap);
    assert_eq!(found.len(), 2);
    assert!(matches!(
        found[0].source,
        Source::Cli(Cli::NotRealtime {
            stream: StreamName::InputAudio
        })
    ));
    assert!(matches!(
        found[1].source,
        Source::Cli(Cli::RealtimeDemoted {
            stream: StreamName::InputAudio,
            count: 1
        })
    ));
}

#[test]
fn a_midi_device_left_unplayed_is_a_diagnostic() {
    use crate::input::midi::Status;
    let found = crate::input::events::midi_status(&Status::NotFound("pads".to_string()));
    assert!(
        matches!(found.map(|d| d.source), Some(Source::Cli(Cli::MidiNotFound { device })) if device == "pads")
    );
    assert!(crate::input::events::midi_status(&Status::Ports(2)).is_none());
}
