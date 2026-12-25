//! Each `tui.*.color` setting reaches the cells it colors.

use ratatui::widgets::Widget;

use super::*;
use crate::view::monitor::Tiny;

/// The defaults, with `set` changed.
fn look(set: impl FnOnce(&mut crate::spec::Colors)) -> (crate::spec::TuiConfig, Look) {
    let mut config = crate::script::config_defaults().tui;
    set(&mut config.colors);
    let look = Look::new(&config);
    (config, look)
}

fn rendered(widget: impl Widget, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    widget.render(area, &mut buffer);
    buffer
}

fn fgs(buffer: &Buffer) -> Vec<Color> {
    buffer.content.iter().map(|cell| cell.fg).collect()
}

/// The peak bar's ink with each peak role its own test color, warning
/// above -30 dBFS on a -60 dBFS floor, halfway up: drawn at `level` (0.0 to 1.0 of the meter), clipped or
/// not, muted or not.
fn gain_ink(level: f32, clipped: bool, muted: bool) -> Color {
    let (mut config, look) = look(|colors| {
        colors.peak_active = Color::Indexed(1);
        colors.peak_warn = Color::Indexed(2);
        colors.peak_clip = Color::Indexed(3);
        colors.peak_floor = Color::Indexed(4);
        colors.peak_muted = Color::Indexed(5);
    });
    config.meter_floor_db = -60.0;
    config.monitor_peak_warn_db = -30.0;
    let tinies = super::super::draw::tinies(None, &super::NO_NAMES, &config, &look, muted);
    let Tiny::Peak {
        quiet,
        ink,
        warn,
        warn_at,
        clip,
        ..
    } = tinies[Monitor::Peak as usize]
    else {
        panic!("a peak");
    };
    let tiny = Tiny::Peak {
        level,
        clipped,
        quiet,
        ink,
        warn,
        warn_at,
        clip,
    };
    // the bottom row: the floor mark when silent, else the bar
    rendered(tiny, 2, 2)[(0, 1)].fg
}

#[test]
fn the_gain_bar_takes_floor_active_warn_and_clip_by_level() {
    assert_eq!(gain_ink(0.0, false, false), Color::Indexed(4));
    assert_eq!(gain_ink(0.3, false, false), Color::Indexed(1));
    assert_eq!(gain_ink(0.8, false, false), Color::Indexed(2));
    assert_eq!(gain_ink(1.0, true, false), Color::Indexed(3));
}

#[test]
fn a_muted_gain_bar_is_its_muted_color_at_every_level() {
    for (level, clipped) in [(0.0, false), (0.3, false), (0.8, false), (1.0, true)] {
        assert_eq!(
            gain_ink(level, clipped, true),
            Color::Indexed(5),
            "{level} {clipped}"
        );
    }
}

#[test]
fn scope_draws_its_trace_and_grid() {
    let (config, look) = look(|colors| {
        colors.scope_active = Color::Magenta;
        colors.scope_grid = Color::Cyan;
    });
    let mut tap = output_taps(1, &config).remove(0);
    tap.wave = (0..64).map(|i| (i as f32 / 4.0).sin()).collect();
    tap.meter.update(0.5, Duration::ZERO);
    let tinies = super::super::draw::tinies(Some(&tap), &super::NO_NAMES, &config, &look, false);
    let drawn = fgs(&rendered(tinies[Monitor::Oscilloscope as usize], 16, 5));
    assert!(drawn.contains(&Color::Magenta));
    assert!(drawn.contains(&Color::Cyan));
}

/// The scope's trace color, each scope role its own test color, for a
/// tap at `level` of the meter, muted or not.
fn trace(level: f32, muted: bool) -> Color {
    let (config, look) = look(|colors| {
        colors.scope_active = Color::Indexed(1);
        colors.scope_floor = Color::Indexed(2);
        colors.scope_muted = Color::Indexed(3);
    });
    let mut tap = output_taps(1, &config).remove(0);
    tap.wave = (0..64).map(|i| (i as f32 / 4.0).sin()).collect();
    tap.meter.update(level, Duration::ZERO);
    let tinies = super::super::draw::tinies(Some(&tap), &super::NO_NAMES, &config, &look, muted);
    let drawn = fgs(&rendered(tinies[Monitor::Oscilloscope as usize], 16, 5));
    let traced: Vec<Color> = [1, 2, 3]
        .map(Color::Indexed)
        .into_iter()
        .filter(|color| drawn.contains(color))
        .collect();
    assert_eq!(traced.len(), 1, "{traced:?}");
    traced[0]
}

#[test]
fn a_live_tap_below_the_floor_traces_in_scope_floor_and_muted_wins() {
    assert_eq!(trace(0.5, false), Color::Indexed(1));
    assert_eq!(trace(0.0, false), Color::Indexed(2));
    assert_eq!(trace(0.0, true), Color::Indexed(3));
    assert_eq!(trace(0.5, true), Color::Indexed(3));
}

#[test]
fn a_silent_spectrum_marks_its_floor_and_muted_wins() {
    let (config, look) = look(|colors| {
        colors.spectrum_active = Color::Indexed(1);
        colors.spectrum_floor = Color::Indexed(2);
        colors.spectrum_muted = Color::Indexed(3);
    });
    for (muted, color) in [(false, Color::Indexed(2)), (true, Color::Indexed(3))] {
        let tinies = super::super::draw::tinies(None, &super::NO_NAMES, &config, &look, muted);
        let drawn = rendered(tinies[Monitor::Spectrum as usize], 8, 2);
        assert!((0..8).all(|x| drawn[(x, 1)].fg == color), "{muted}");
        assert!((0..8).all(|x| drawn[(x, 0)].symbol() == " "), "{muted}");
    }
}

#[test]
fn the_meter_colors_reach_bars_and_their_track() {
    let (_, look) = look(|colors| {
        colors.meter_ok = Color::Magenta;
        colors.meter_warn = Color::Cyan;
        colors.meter_danger = Color::LightRed;
        colors.meter_inactive = Color::Blue;
    });
    for (value, color) in [
        (0.2, Color::Magenta),
        (0.6, Color::Cyan),
        (0.95, Color::LightRed),
    ] {
        let area = Rect::new(0, 0, 20, 1);
        let mut drawn = Buffer::empty(area);
        super::super::meters::bar(&mut drawn, area, value, 0.5, 0.9, &look);
        assert_eq!(drawn[(0, 0)].fg, color, "{value}");
        // the track is a line in its color, over no background of its own
        assert_eq!(drawn[(19, 0)].symbol(), "─", "{value}");
        assert_eq!(drawn[(19, 0)].fg, Color::Blue, "{value}");
        assert_eq!(drawn[(19, 0)].bg, Color::Reset, "{value}");
    }
}

#[test]
fn the_fps_colors_reach_the_frame_rate() {
    let (config, look) = look(|colors| {
        colors.fps_ok = Color::Cyan;
        colors.fps_bad = Color::LightRed;
    });
    for (fps, color) in [(40, Color::Cyan), (1, Color::LightRed)] {
        assert_eq!(fps_style(fps, &config, &look).fg, Some(color), "{fps}");
    }
}

#[test]
fn meter_max_marks_a_latency_bars_max() {
    let (config, look) = look(|colors| colors.meter_max = Color::Magenta);
    let stage = super::super::latency::Stage {
        name: "render",
        spread: Some(crate::session::Spread {
            p50: Duration::from_micros(100),
            p99: Duration::from_millis(1),
            max: Duration::from_millis(50),
        }),
        budget: config.render_budget,
    };
    let scale = super::super::latency::Scale {
        floor_ms: config.latency_floor_ms,
        ceil_ms: config.latency_ceil_ms,
    };
    let buffer = drawn_buffer(40, 1, |frame| {
        super::super::latency::range(frame, frame.area(), &stage, scale, &look);
    });
    let max = buffer
        .content
        .iter()
        .find(|cell| cell.symbol() == "│")
        .expect("a max mark");
    assert_eq!(max.fg, Color::Magenta);
}

#[test]
fn each_level_colors_its_rows_in_the_log_pane() {
    let (_, look) = look(|colors| {
        colors.log_error = Color::Indexed(1);
        colors.log_warn = Color::Indexed(2);
        colors.log_info = Color::Indexed(3);
        colors.log_debug = Color::Indexed(4);
        colors.log_trace = Color::Indexed(5);
        colors.log_inactive = Color::Indexed(6);
    });
    for (severity, color) in [
        (Severity::Error, Color::Indexed(1)),
        (Severity::Warn, Color::Indexed(2)),
        (Severity::Info, Color::Indexed(3)),
        (Severity::Debug, Color::Indexed(4)),
    ] {
        let mut log = Log::new(1, 10, Severity::Debug);
        log.push(stamped(severity, "row"));
        let row = &log_tail(&log, Rect::new(0, 0, 200, 1), false, &look)[0];
        assert_eq!(
            row.spans[0].style.fg,
            Some(Color::Indexed(6)),
            "{severity:?}"
        );
        assert_eq!(row.spans[2].style.fg, Some(color), "{severity:?}");
    }
    // the pane shows no trace, but a trace row would take its color
    assert_eq!(look.ink(crate::view::log::Ink::Trace), Color::Indexed(5));
}

#[test]
fn log_warn_marks_events_lost_to_a_full_queue() {
    let (_, look) = look(|colors| colors.log_warn = Color::Magenta);
    let (layer, mut queue) = crate::log::queue::queue(1);
    crate::log::capture::under(
        tracing_subscriber::layer::SubscriberExt::with(tracing_subscriber::registry(), layer),
        || {
            for _ in 0..3 {
                tracing::warn!(target: "output.audio", "full");
            }
        },
    );
    let mut log = Log::new(4, 4, Severity::Info);
    log.drain(&mut queue, |_| {});
    assert!(log.lost() > 0);
    let title = log_title(&log, &look);
    assert!(title
        .spans
        .iter()
        .any(|span| span.style.fg == Some(Color::Magenta)));
}

fn popped(set: impl FnOnce(&mut crate::spec::Colors)) -> Look {
    look(|colors| {
        colors.popup_border = Color::Magenta;
        colors.popup_background = Color::Cyan;
        colors.popup_key = Color::LightRed;
        colors.popup_text = Color::Blue;
        set(colors);
    })
    .1
}

#[test]
fn the_quit_prompt_draws_keys_text_and_border() {
    let look = popped(|_| {});
    let answers = Line::from(vec![
        Span::raw("quit? ("),
        Span::styled("y", Style::new().fg(look.color.popup_key)),
        Span::raw(")"),
    ]);
    let mut placed = Rect::default();
    let buffer = drawn_buffer(40, 10, |frame| {
        placed = super::super::draw::popup(frame, " quit ", vec![answers], "", &look);
    });
    let words = &buffer[(placed.x, placed.y)];
    assert_eq!((words.fg, words.bg), (Color::Blue, Color::Cyan));
    let key = &buffer[(placed.x + 7, placed.y)];
    assert_eq!(key.symbol(), "y");
    assert_eq!((key.fg, key.bg), (Color::LightRed, Color::Cyan));
    let border = &buffer[(placed.x - 2, placed.y - 1)];
    assert_eq!(border.fg, Color::Magenta);
}

/// A frame filled in one test style, then grayed out and popped over by
/// `pop`, which returns the box, border included.
fn popped_over(look: &Look, pop: impl FnOnce(&mut ratatui::Frame) -> Rect) -> (Buffer, Rect) {
    let mut placed = Rect::default();
    let buffer = drawn_buffer(80, 50, |frame| {
        let whole = frame.area();
        frame.buffer_mut().set_style(whole, UNDER);
        super::super::help::dim(frame, look);
        placed = pop(frame);
    });
    (buffer, placed)
}

const UNDER: Style = Style::new().fg(Color::Indexed(7)).bg(Color::Indexed(8));
const GRAY: Color = Color::Indexed(9);
const PAPER: Color = Color::Indexed(10);

#[test]
fn under_a_popup_every_cell_turns_one_faint_gray_on_the_themes_background() {
    let look = popped(|colors| {
        colors.popup_under = GRAY;
        colors.background = Some(PAPER);
    });
    let quit = |frame: &mut ratatui::Frame| {
        let text = super::super::draw::popup(frame, " quit ", vec![Line::from("quit?")], "", &look);
        // the text sits inside a border and a cell of padding
        Rect::new(text.x - 2, text.y - 1, text.width + 4, text.height + 2)
    };
    let help = |frame: &mut ratatui::Frame| {
        let area = frame.area();
        super::super::help::overlay(frame, area, &stock(), &look, 0).area
    };
    for (buffer, placed) in [popped_over(&look, quit), popped_over(&look, help)] {
        assert!(!placed.is_empty());
        let area = buffer.area;
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &buffer[(x, y)];
                let grayed = (Some(cell.fg), Some(cell.bg), cell.modifier)
                    == (Some(GRAY), Some(PAPER), Modifier::DIM);
                let inside = placed.contains(ratatui::layout::Position::new(x, y));
                assert_eq!(grayed, !inside, "{x} {y} {placed:?}");
                if inside {
                    assert_ne!(cell.fg, GRAY, "{x} {y}");
                    assert!(!cell.modifier.contains(Modifier::DIM), "{x} {y}");
                }
            }
        }
    }
}

#[test]
fn help_draws_keys_text_and_border() {
    let look = popped(|_| {});
    let mut placed = Rect::default();
    let buffer = drawn_buffer(80, 50, |frame| {
        placed = super::super::help::overlay(frame, frame.area(), &stock(), &look, 0).area;
    });
    let row = (placed.y + 1..placed.bottom())
        .find(|&y| (placed.x..placed.right()).any(|x| buffer[(x, y)].fg == Color::LightRed))
        .expect("a row with a key");
    let cells: Vec<_> = (placed.x + 1..placed.right() - 1)
        .map(|x| &buffer[(x, row)])
        .filter(|cell| cell.symbol() != " ")
        .collect();
    assert!(cells
        .iter()
        .any(|cell| (cell.fg, cell.bg) == (Color::LightRed, Color::Cyan)));
    assert!(cells
        .iter()
        .any(|cell| (cell.fg, cell.bg) == (Color::Blue, Color::Cyan)));
    assert_eq!(buffer[(placed.x, placed.y)].fg, Color::Magenta);
}

#[test]
fn a_theme_background_fills_the_frame_under_every_role_without_its_own() {
    let mut config = crate::script::config_defaults().tui;
    config.colors.background = Some(Color::Rgb(0x28, 0x2a, 0x36));
    config.colors.meter_inactive = Color::Blue;
    let (buffer, _, _) = screen_in(
        &config,
        DEFAULT_SCENE,
        true,
        false,
        (120, 60),
        |_| {},
        |_| {},
    );
    // the graph's empty middle, and a pane border
    for cell in [(60, 3), (0, 1)] {
        assert_eq!(buffer[cell].bg, Color::Rgb(0x28, 0x2a, 0x36), "{cell:?}");
    }
    // a meter's track is a line over it
    assert!(buffer
        .content
        .iter()
        .any(|cell| (cell.symbol(), cell.fg, cell.bg)
            == ("─", Color::Blue, Color::Rgb(0x28, 0x2a, 0x36))));
    let (plain, _, _) = screen_sized(DEFAULT_SCENE, false, false, (120, 60), |_| {}, |_| {});
    // the MIDI box's strip has a background of its own
    let strip = config.colors.key_background;
    assert!(plain
        .content
        .iter()
        .all(|cell| cell.bg == Color::Reset || cell.bg == strip));
}

/// The look settings.lua gives when it picks `theme`.
fn themed(theme: &str) -> Look {
    let template = crate::script::config_template().unwrap();
    let source = template.replace(
        "-- theme = daw.theme.default,",
        &format!("theme = daw.theme.{theme},"),
    );
    assert_ne!(source, template);
    Look::new(&crate::script::config_resolved(&source, "test").unwrap().tui)
}

#[test]
fn a_picked_themes_popups_draw_in_its_popup_roles() {
    for theme in ["dracula", "tokyonight"] {
        let look = themed(theme);
        let surface = look.color.popup_background;
        assert_ne!(look.color, themed("default").color, "{theme}");
        let answers = Line::from(vec![
            Span::raw("quit? ("),
            Span::styled("y", Style::new().fg(look.color.popup_key)),
            Span::raw(")"),
        ]);
        let mut placed = Rect::default();
        let buffer = drawn_buffer(40, 10, |frame| {
            placed = super::super::draw::popup(frame, " quit ", vec![answers], "", &look);
        });
        let words = &buffer[(placed.x, placed.y)];
        assert_eq!(
            (words.fg, words.bg),
            (look.color.popup_text, surface),
            "{theme}"
        );
        let key = &buffer[(placed.x + 7, placed.y)];
        assert_eq!((key.fg, key.bg), (look.color.popup_key, surface), "{theme}");

        let mut placed = Rect::default();
        let buffer = drawn_buffer(80, 50, |frame| {
            placed = super::super::help::overlay(frame, frame.area(), &stock(), &look, 0).area;
        });
        let cells: Vec<_> = (placed.y + 1..placed.bottom() - 1)
            .flat_map(|y| (placed.x + 1..placed.right() - 1).map(move |x| (x, y)))
            .map(|at| &buffer[at])
            .filter(|cell| cell.symbol() != " ")
            .collect();
        assert!(cells
            .iter()
            .any(|cell| (cell.fg, cell.bg) == (look.color.popup_key, surface)));
        assert!(cells
            .iter()
            .any(|cell| (cell.fg, cell.bg) == (look.color.popup_text, surface)));
    }
}

#[test]
fn a_muted_tuner_keeps_its_band_colors() {
    let (config, look) = look(|_| {});
    for muted in [false, true] {
        let tinies = super::super::draw::tinies(None, &super::NO_NAMES, &config, &look, muted);
        let Tiny::Tuner { ink, .. } = tinies[Monitor::Tuner as usize] else {
            panic!("a tuner");
        };
        assert_eq!(ink.exact, look.color.tuner_exact, "{muted}");
        assert_eq!(ink.none, look.color.tuner_none, "{muted}");
    }
}
