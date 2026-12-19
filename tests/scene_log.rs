use std::path::Path;

use dawesome::spec::{Diagnostic, DiagnosticKind, Severity};
use serde_json::json;

/// `print` and each `daw.log` level become a diagnostic with the scene's
/// own message, its line, and its fields.
#[test]
fn print_and_every_log_level_are_diagnostics() {
    let path = Path::new("tests/lua/cases/print_and_every_log_level_reach_the_log.lua");
    let scene = dawesome::script::load(
        path,
        48000,
        None,
        &dawesome::script::built_in_config().unwrap(),
    )
    .unwrap();
    let logged =
        |severity, line: u32, message: &str, fields: Vec<(&str, serde_json::Value)>| Diagnostic {
            kind: DiagnosticKind::Log {
                severity,
                message: message.to_string(),
            },
            at: Some(format!("{}:{line}", path.display())),
            fields: fields
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        };
    assert_eq!(
        scene.logged,
        [
            logged(Severity::Info, 6, "custom\tnil\ttrue", vec![]),
            logged(
                Severity::Debug,
                7,
                "table",
                vec![
                    ("size", json!(2048)),
                    ("wave", json!("function (stock)/wave/sine.lua:3")),
                ],
            ),
            logged(Severity::Info, 8, "cutoff", vec![("hz", json!(800))]),
            logged(Severity::Warn, 9, "bright", vec![]),
            logged(
                Severity::Error,
                10,
                "no tuning for this key",
                vec![("key", json!(61)), ("name", json!("C#"))],
            ),
        ]
    );
    assert!(!scene.clean());
}
