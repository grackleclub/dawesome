use dawesome::log::capture::captured;
use dawesome::spec::Severity;

use super::*;

#[test]
fn started_names_the_version_command_and_platform() {
    let events = captured(|| started("check"));
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "run");
    assert_eq!(event.field("version"), Some(release::VERSION));
    assert_eq!(event.field("command"), Some("check"));
    assert_eq!(event.field("os"), Some(std::env::consts::OS));
    assert_eq!(event.field("arch"), Some(std::env::consts::ARCH));
}

#[test]
fn checked_names_the_scene_its_counts_and_its_time() {
    let events = captured(|| {
        checked(
            std::path::Path::new("scene/lick.lua"),
            1,
            4,
            std::time::Duration::from_micros(12_345),
        );
    });
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "check");
    assert_eq!(event.field("path"), Some("scene/lick.lua"));
    assert_eq!(event.field("errors"), Some("1"));
    assert_eq!(event.field("warnings"), Some("4"));
    assert_eq!(event.field("check_ms"), Some("12.345"));
}

/// A `value` as the subscriber received it, by the `record_*` it reached.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Integer(i64),
    Number(f64),
    Boolean(bool),
    Text(String),
}

/// Each event's `path` and typed `value`.
#[derive(Clone, Default)]
struct Typed(std::sync::Arc<std::sync::Mutex<Vec<Recorded>>>);

/// An event's `path`, and its `value` if it had one.
type Recorded = (String, Option<Value>);

#[derive(Default)]
struct Fields {
    path: String,
    value: Option<Value>,
}

impl tracing::field::Visit for Fields {
    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        if field.name() == "value" {
            self.value = Some(Value::Integer(value));
        }
    }
    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() == "value" {
            self.value = Some(Value::Number(value));
        }
    }
    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        if field.name() == "value" {
            self.value = Some(Value::Boolean(value));
        }
    }
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "value" => self.value = Some(Value::Text(value.to_string())),
            "path" => self.path = value.to_string(),
            _ => {}
        }
    }
    fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Typed {
    fn on_event(&self, event: &tracing::Event, _: tracing_subscriber::layer::Context<S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        self.0.lock().unwrap().push((fields.path, fields.value));
    }
}

fn typed(emit: impl FnOnce()) -> Vec<Recorded> {
    use tracing_subscriber::layer::SubscriberExt;
    let typed = Typed::default();
    dawesome::log::capture::under(tracing_subscriber::registry().with(typed.clone()), emit);
    let events = typed.0.lock().unwrap().clone();
    events
}

#[test]
fn settings_logs_one_debug_event_per_option() {
    let config = dawesome::script::built_in_config().unwrap();
    let events = captured(|| settings(&config.settings));
    assert_eq!(events.len(), config.settings.len());
    assert!(events
        .iter()
        .all(|event| event.severity == Severity::Debug && event.target == "run"));
}

#[test]
fn each_value_keeps_its_type() {
    let config = dawesome::script::built_in_config().unwrap();
    let events = typed(|| settings(&config.settings));
    let at = |path: &str| {
        events
            .iter()
            .find(|(at, _)| at == path)
            .and_then(|(_, value)| value.clone())
    };
    // the type, whatever the default is
    let visible = at("tui.diagnostics.visible");
    assert!(matches!(visible, Some(Value::Boolean(_))), "{visible:?}");
    let size = at("buffer.size");
    assert!(matches!(size, Some(Value::Integer(_))), "{size:?}");
    let poll = at("tui.poll");
    assert!(matches!(poll, Some(Value::Number(_))), "{poll:?}");
    let level = at("log.level");
    assert!(matches!(level, Some(Value::Text(_))), "{level:?}");
}

#[test]
fn paths_names_the_home_and_the_scene() {
    let events = captured(|| paths(Some(Path::new("home")), Some(Path::new("scene/lick"))));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].severity, Severity::Debug);
    assert_eq!(events[0].field("home"), Some("home"));
    assert_eq!(events[0].field("scene"), Some("scene/lick"));
    let events = captured(|| paths(None, None));
    assert_eq!(events[0].field("scene"), None);
}
