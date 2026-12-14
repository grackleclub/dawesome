use super::*;

const FADE: Duration = Duration::from_secs(5);

fn event(severity: Severity, text: &str, at: Instant) -> Event {
    Event {
        severity,
        text: text.to_string(),
        at,
        timestamp: String::new(),
    }
}

fn texts(log: &Log, now: Instant) -> Vec<&str> {
    log.shown(now).map(|event| event.text.as_str()).collect()
}

/// One of each level, pushed at `at`.
fn every_level(log: &mut Log, at: Instant) {
    log.push(event(Severity::Error, "error", at));
    log.push(event(Severity::Warn, "warn", at));
    log.push(event(Severity::Info, "info", at));
    log.push(event(Severity::Debug, "debug", at));
}

#[test]
fn info_and_above_show_without_verbose() {
    let now = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Info);
    every_level(&mut log, now);
    assert_eq!(texts(&log, now), ["error", "warn", "info"]);
}

#[test]
fn verbose_adds_debug() {
    let now = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Debug);
    every_level(&mut log, now);
    assert_eq!(texts(&log, now), ["error", "warn", "info", "debug"]);
}

#[test]
fn info_and_debug_fade_while_error_and_warn_stay() {
    let start = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Debug);
    every_level(&mut log, start);
    let almost = start + FADE - Duration::from_millis(1);
    assert_eq!(texts(&log, almost), ["error", "warn", "info", "debug"]);
    assert_eq!(texts(&log, start + FADE), ["error", "warn"]);
    assert_eq!(texts(&log, start + FADE * 100), ["error", "warn"]);
}

#[test]
fn dismiss_clears_error_and_warn_only() {
    let now = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Info);
    every_level(&mut log, now);
    log.dismiss();
    assert_eq!(texts(&log, now), ["info"]);
}

#[test]
fn nothing_to_report_shows_nothing() {
    let now = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Info);
    assert_eq!(texts(&log, now), Vec::<&str>::new());
    log.push(event(Severity::Debug, "debug", now));
    assert_eq!(texts(&log, now), Vec::<&str>::new());
}

#[test]
fn a_full_pane_pushes_out_its_oldest_and_counts_it() {
    let now = Instant::now();
    let mut log = Log::new(2, FADE, Severity::Info);
    every_level(&mut log, now);
    assert_eq!(texts(&log, now), ["warn", "info"]);
    assert_eq!(log.lost(), 1);
}

#[test]
fn drain_takes_the_queue_and_forgets_what_faded() {
    let (layer, mut queue) = crate::log::queue::queue(1);
    // the layer stays alive, so the queue reads as empty, not gone
    let _layer = layer;
    let start = Instant::now();
    let mut log = Log::new(16, FADE, Severity::Info);
    log.push(event(Severity::Info, "info", start));
    log.push(event(Severity::Warn, "warn", start));
    log.drain(&mut queue, start + FADE);
    assert_eq!(log.events.len(), 1);
    assert_eq!(texts(&log, start + FADE), ["warn"]);
    assert_eq!(log.lost(), 0);
}
