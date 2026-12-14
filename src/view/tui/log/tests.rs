use super::*;

fn event(severity: Severity, text: &str) -> Event {
    Event {
        severity,
        message: text.to_string(),
        fields: Vec::new(),
        timestamp: String::new(),
    }
}

fn texts(log: &Log) -> Vec<&str> {
    log.shown().map(|event| event.message.as_str()).collect()
}

fn every_level(log: &mut Log) {
    log.push(event(Severity::Error, "error"));
    log.push(event(Severity::Warn, "warn"));
    log.push(event(Severity::Info, "info"));
    log.push(event(Severity::Debug, "debug"));
}

#[test]
fn info_and_above_show_without_verbose() {
    let mut log = Log::new(16, Severity::Info);
    every_level(&mut log);
    assert_eq!(texts(&log), ["error", "warn", "info"]);
}

#[test]
fn verbose_adds_debug() {
    let mut log = Log::new(16, Severity::Debug);
    every_level(&mut log);
    assert_eq!(texts(&log), ["error", "warn", "info", "debug"]);
}

#[test]
fn errors_and_warnings_scroll_off_like_the_rest() {
    let mut log = Log::new(2, Severity::Debug);
    every_level(&mut log);
    assert_eq!(texts(&log), ["info", "debug"]);
}

#[test]
fn counts_keep_what_scrolled_off() {
    let mut log = Log::new(1, Severity::Info);
    assert_eq!(log.counts(), (0, 0));
    every_level(&mut log);
    every_level(&mut log);
    assert_eq!(texts(&log), ["info"]);
    assert_eq!(log.counts(), (2, 2));
}

#[test]
fn drain_keeps_what_shows_with_nothing_queued() {
    let (layer, mut queue) = crate::log::queue::queue(1);
    // the layer stays alive, so the queue reads as empty, not gone
    let _layer = layer;
    let mut log = Log::new(4, Severity::Info);
    log.push(event(Severity::Info, "info"));
    log.drain(&mut queue);
    assert_eq!(texts(&log), ["info"]);
    assert_eq!(log.lost(), 0);
}
