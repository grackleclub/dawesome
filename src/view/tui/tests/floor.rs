use super::*;
use crate::view::tui::latency::{latency_rows, Floor, Scale, Stage};

fn floor(frames: u32, requested: Option<u32>) -> Floor {
    Floor {
        frames,
        requested,
        rate: 48_000.0,
    }
}

#[test]
fn the_floor_is_one_buffer_at_the_rate() {
    assert_eq!(floor(128, None).ms(), Some(128.0 / 48.0));
    assert_eq!(floor(0, None).ms(), None);
    let unknown = Floor {
        rate: 0.0,
        ..floor(128, None)
    };
    assert_eq!(unknown.ms(), None);
}

#[test]
fn the_floor_says_whether_its_buffer_was_the_default_or_asked_for() {
    let differs = |frames, requested| floor(frames, requested).label().1;
    assert!(!differs(256, None));
    assert!(!differs(256, Some(256)));
    assert!(differs(512, Some(128)));
    assert!(!differs(0, Some(128)));
}

fn table(width: u16) -> Vec<String> {
    let scale = Scale {
        floor_ms: 0.01,
        ceil_ms: 100.0,
    };
    let look = Look::new(&crate::script::config_defaults().tui);
    drawn(width, 4, |frame| {
        let area = frame.area();
        latency_rows(frame, area, &[], &floor(128, None), 0.25, scale, &look);
    })
    .lines()
    .map(str::to_string)
    .collect()
}

#[test]
fn the_floor_and_cpu_rows_describe_their_bars() {
    let rows = table(100);
    // names on the left, descriptions ending where the numbers do
    let end = |row: &str, what: &str| row.find(what).map(|at| at + what.len());
    let numbers = end(&rows[0], "max");
    assert!(rows[1].starts_with("floor "), "{rows:?}");
    assert_eq!(end(&rows[1], "(system best possible)"), numbers, "{rows:?}");
    assert!(rows[3].starts_with("cpu "), "{rows:?}");
    assert_eq!(end(&rows[3], "(budget used)"), numbers, "{rows:?}");
    // each figure from its bar's left, a cell in
    let label = "128 (buffer.size, default) / 48000 (sample rate, system) = 2.67ms";
    for (row, figure) in [(&rows[1], label), (&rows[3], "25.0%")] {
        let start = row.find(figure).expect(figure);
        let before: String = row[..start].chars().filter(|&ch| ch != '█').collect();
        assert_eq!(before.len(), before.trim_end().len() + 1, "{rows:?}");
    }
}

#[test]
fn the_latency_headings_are_bold_and_the_scale_is_not() {
    let scale = Scale {
        floor_ms: 0.01,
        ceil_ms: 100.0,
    };
    let look = Look::new(&crate::script::config_defaults().tui);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 1)).unwrap();
    let drawn = terminal
        .draw(|frame| {
            let area = frame.area();
            latency_rows(frame, area, &[], &floor(128, None), 0.0, scale, &look);
        })
        .unwrap();
    let bold = |x: u16| drawn.buffer[(x, 0)].modifier.contains(Modifier::BOLD);
    let row: String = (0..100).map(|x| drawn.buffer[(x, 0)].symbol()).collect();
    for word in ["latency", "p50", "p99", "max", "0.01ms", "100ms"] {
        let at = row.find(word).expect(word) as u16;
        let want = !word.ends_with("ms");
        for x in at..at + word.len() as u16 {
            assert_eq!(bold(x), want, "{word} {row}");
        }
    }
}

#[test]
fn every_axis_label_carries_its_unit() {
    let rows = table(100);
    for label in ["0.01ms", "0.1ms", "1ms", "10ms", "100ms"] {
        assert!(
            rows[0].split_whitespace().any(|word| word == label),
            "{label} {rows:?}"
        );
    }
    for label in ["0%", "25%", "50%", "75%", "100%"] {
        assert!(
            rows[2].split_whitespace().any(|word| word == label),
            "{label} {rows:?}"
        );
    }
}

#[test]
fn without_room_for_bars_the_floor_and_cpu_are_figures() {
    let rows = table(30);
    assert!(
        rows[1].starts_with("floor") && rows[1].contains("2.67"),
        "{rows:?}"
    );
    assert!(!rows[1].contains("best possible"), "{rows:?}");
    assert!(
        rows[3].starts_with("cpu") && rows[3].contains("25.0%"),
        "{rows:?}"
    );
}

#[test]
fn cpu_is_ruled_at_each_inner_quarter() {
    let rows = table(100);
    let axis: Vec<char> = rows[2].chars().collect();
    let cpu: Vec<char> = rows[3].chars().collect();
    // 25% fills up to its own rule, so the 50% and 75% rules show
    for label in ["50%", "75%"] {
        let at = rows[2].find(label).map(|at| rows[2][..at].chars().count());
        let at = at.expect(label);
        assert_eq!(axis[at], label.chars().next().unwrap(), "{rows:?}");
        assert_eq!(cpu[at], '┼', "{label} {rows:?}");
    }
    let rules = cpu.iter().filter(|&&ch| ch == '┼').count();
    assert!((2..=3).contains(&rules), "{rows:?}");
}

#[test]
fn a_stage_is_ruled_at_each_inner_decade() {
    let scale = Scale {
        floor_ms: 0.01,
        ceil_ms: 100.0,
    };
    let look = Look::new(&crate::script::config_defaults().tui);
    let stage = Stage {
        name: "input",
        spread: None,
        budget: crate::spec::Budget {
            warn: 1.0,
            danger: 2.0,
        },
    };
    let rows: Vec<String> = drawn(100, 2, |frame| {
        let area = frame.area();
        latency_rows(frame, area, &[stage], &floor(128, None), 0.0, scale, &look);
    })
    .lines()
    .map(str::to_string)
    .collect();
    let track: String = rows[1]
        .chars()
        .skip_while(|&ch| ch != '─' && ch != '┼')
        .collect();
    // 0.1, 1 and 10 inside 0.01 to 100, on a line
    assert_eq!(track.matches('┼').count(), 3, "{rows:?}");
    assert!(track.chars().all(|ch| ch == '─' || ch == '┼'), "{rows:?}");
}

#[test]
fn the_floor_and_cpu_names_keep_the_default_ink() {
    let scale = Scale {
        floor_ms: 0.01,
        ceil_ms: 100.0,
    };
    let look = Look::new(&crate::script::config_defaults().tui);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 4)).unwrap();
    let drawn = terminal
        .draw(|frame| {
            let area = frame.area();
            latency_rows(frame, area, &[], &floor(128, None), 0.25, scale, &look);
        })
        .unwrap();
    for (y, name) in [(1, "floor"), (3, "cpu")] {
        for x in 0..name.len() as u16 {
            assert_eq!(drawn.buffer[(x, y)].fg, Color::Reset, "{name}");
        }
    }
}

#[test]
fn a_description_too_wide_for_the_columns_is_left_out() {
    // only p99's column beside a bar
    let rows = table(45);
    assert!(rows[1].starts_with("floor "), "{rows:?}");
    assert!(!rows[1].contains("best possible"), "{rows:?}");
    assert!(rows[3].starts_with("cpu "), "{rows:?}");
}
