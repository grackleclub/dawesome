use super::*;

fn event(severity: Severity, text: &str) -> Event {
    Event {
        severity,
        target: "script".to_string(),
        message: text.to_string(),
        fields: Vec::new(),
        timestamp: String::new(),
    }
}

fn texts(log: &Log) -> Vec<&str> {
    log.shown()
        .into_iter()
        .map(|event| event.message.as_str())
        .collect()
}

fn every_level(log: &mut Log) {
    log.push(event(Severity::Error, "error"));
    log.push(event(Severity::Warn, "warn"));
    log.push(event(Severity::Info, "info"));
    log.push(event(Severity::Debug, "debug"));
}

#[test]
fn info_and_above_show_without_verbose() {
    let mut log = Log::new(16, 16, Severity::Info);
    every_level(&mut log);
    assert_eq!(texts(&log), ["error", "warn", "info"]);
}

#[test]
fn verbose_adds_debug() {
    let mut log = Log::new(16, 16, Severity::Debug);
    every_level(&mut log);
    assert_eq!(texts(&log), ["error", "warn", "info", "debug"]);
}

#[test]
fn a_shown_level_hides_what_is_below_it() {
    let mut log = Log::new(16, 16, Severity::Debug);
    every_level(&mut log);
    log.show(Severity::Warn);
    assert_eq!(texts(&log), ["error", "warn"]);
    log.show(Severity::Error);
    assert_eq!(texts(&log), ["error"]);
    log.show(Severity::Debug);
    assert_eq!(texts(&log), ["error", "warn", "info", "debug"]);
}

#[test]
fn a_held_view_counts_only_the_newer_events_it_shows() {
    let mut log = Log::new(1, 16, Severity::Debug);
    log.show(Severity::Warn);
    every_level(&mut log);
    log.scroll(1);
    assert_eq!((texts(&log), log.newer()), (vec!["error"], 1));
    every_level(&mut log);
    assert_eq!((texts(&log), log.newer()), (vec!["error"], 3));
    log.show(Severity::Info);
    assert_eq!((texts(&log), log.newer()), (vec!["info"], 0));
}

#[test]
fn errors_and_warnings_scroll_off_like_the_rest() {
    let mut log = Log::new(2, 2, Severity::Debug);
    every_level(&mut log);
    assert_eq!(texts(&log), ["info", "debug"]);
}

#[test]
fn counts_keep_what_scrolled_off() {
    let mut log = Log::new(1, 1, Severity::Info);
    assert_eq!(log.count(Severity::Warn), 0);
    every_level(&mut log);
    every_level(&mut log);
    assert_eq!(texts(&log), ["info"]);
    // below the least kept, debug is never counted
    let counts = [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ]
    .map(|severity| log.count(severity));
    assert_eq!(counts, [0, 2, 2, 2]);
}

#[test]
fn drain_keeps_what_shows_with_nothing_queued() {
    let (layer, mut queue) = crate::log::queue::queue(1);
    // the layer stays alive, so the queue reads as empty, not gone
    let _layer = layer;
    let mut log = Log::new(4, 4, Severity::Info);
    log.push(event(Severity::Info, "info"));
    log.drain(&mut queue, |_| {});
    assert_eq!(texts(&log), ["info"]);
    assert_eq!(log.lost(), 0);
}

/// `log` filled with `count` info events, named by their order from 0.
fn numbered(log: &mut Log, count: usize) {
    for at in 0..count {
        log.push(event(Severity::Info, &at.to_string()));
    }
}

#[test]
fn history_keeps_the_newest_past_what_shows() {
    let mut log = Log::new(2, 5, Severity::Info);
    numbered(&mut log, 8);
    assert_eq!(texts(&log), ["6", "7"]);
    log.scroll(100);
    assert_eq!(texts(&log), ["3", "4"]);
    assert_eq!(log.newer(), 3);
}

#[test]
fn scrolling_up_holds_still_while_newer_events_wait() {
    let mut log = Log::new(2, 100, Severity::Info);
    numbered(&mut log, 6);
    log.scroll(2);
    assert_eq!(texts(&log), ["2", "3"]);
    numbered(&mut log, 3);
    assert_eq!(texts(&log), ["2", "3"]);
    assert_eq!(log.newer(), 5);
}

#[test]
fn scrolling_back_down_to_the_newest_follows_again() {
    let mut log = Log::new(2, 100, Severity::Info);
    numbered(&mut log, 6);
    log.scroll(3);
    log.scroll(-10);
    assert_eq!(log.newer(), 0);
    log.push(event(Severity::Info, "next"));
    assert_eq!(texts(&log), ["5", "next"]);
}

#[test]
fn follow_jumps_to_the_newest() {
    let mut log = Log::new(2, 100, Severity::Info);
    numbered(&mut log, 6);
    log.scroll(3);
    log.follow();
    assert_eq!(texts(&log), ["4", "5"]);
    assert_eq!(log.newer(), 0);
}

#[test]
fn a_short_log_does_not_scroll() {
    let mut log = Log::new(4, 100, Severity::Info);
    numbered(&mut log, 3);
    log.scroll(1);
    assert_eq!(log.newer(), 0);
    assert_eq!(texts(&log), ["0", "1", "2"]);
}
