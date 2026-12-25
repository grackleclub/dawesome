use super::*;

fn tail(log: &Log, width: u16, rows: u16, wrap: bool) -> Vec<String> {
    let look = Look::new(&crate::script::config_defaults().tui);
    log_tail(log, Rect::new(0, 0, width, rows), wrap, &look)
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

fn one(message: &str) -> Log {
    let mut log = Log::new(4, 100, Severity::Info);
    log.push(stamped(Severity::Info, message));
    log
}

fn width(row: &str) -> usize {
    Line::from(row.to_string()).width()
}

#[test]
fn a_cut_event_ends_in_an_ellipsis_at_the_edge() {
    let rows = tail(&one("written"), 30, 4, false);
    let newest = rows.last().map(String::as_str).unwrap_or_default();
    assert!(newest.ends_with('…'));
    assert_eq!(width(newest), 30);
    assert!(rows[..3].iter().all(String::is_empty));
}

#[test]
fn a_wrapped_event_keeps_all_its_text_across_rows() {
    let wide = tail(&one("written"), 200, 1, false);
    let rows = tail(&one("written"), 30, 4, true);
    assert!(rows.iter().all(|row| width(row) <= 30));
    assert_eq!(rows.concat(), wide[0].trim_end());
}

#[test]
fn an_event_that_fits_is_left_whole() {
    let rows = tail(&one("written"), 200, 1, false);
    assert!(!rows[0].contains('…'));
}

#[test]
fn wrapping_keeps_the_newest_event_at_the_bottom() {
    let mut log = Log::new(2, 100, Severity::Info);
    log.push(stamped(Severity::Info, "older"));
    log.push(stamped(Severity::Info, "newer"));
    let rows = tail(&log, 20, 2, true);
    let alone = tail(&one("newer"), 20, 4, true);
    assert_eq!(rows, alone[alone.len() - 2..]);
}
