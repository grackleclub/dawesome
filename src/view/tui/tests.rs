use ratatui::buffer::Buffer;

use super::draw::{
    filter_rows, fps_style, held_rows, keyboard_rows, overflow, pane, scene_bar, scene_menu, words,
    Boxes,
};
use super::footer::{Footer, Latest};
use super::keys::{code, key};
use super::log_pane::{log_tail, log_title, LogPlaced};
use super::title::keyed;
use super::*;
use crate::audio::Fault;
use crate::view::log::{padded, COLUMN};

mod colors;
mod floor;
mod help;
mod keyboard;
mod log_fit;

#[test]
fn every_key_survives_the_terminal_and_back() {
    let keys = [
        Key::Char('a'),
        Key::Backspace,
        Key::Delete,
        Key::Enter,
        Key::Tab,
        Key::BackTab,
        Key::Esc,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
    ];
    for k in keys {
        assert_eq!(key(code(k)), Some(k));
    }
}

/// A 16 ms poll allows 62.5 fps: good from 56.25, ok from 37.5.
fn paced() -> crate::spec::TuiConfig {
    let mut config = crate::script::config_defaults().tui;
    config.poll = Duration::from_millis(16);
    config.fps.good = 0.9;
    config.fps.ok = 0.6;
    config
}

#[test]
fn the_frame_rate_is_good_then_ok_then_bad_against_the_ideal() {
    let config = paced();
    let look = Look::new(&config);
    let color = |fps| fps_style(fps, &config, &look).fg;
    let c = &look.color;
    for (fps, want) in [
        (62, None),
        (57, None),
        (56, Some(c.fps_ok)),
        (38, Some(c.fps_ok)),
        (37, Some(c.fps_bad)),
        (0, Some(c.fps_bad)),
    ] {
        assert_eq!(color(fps), want, "{fps}");
    }
}

#[test]
fn a_slower_poll_lowers_the_ideal() {
    let mut config = paced();
    config.poll = Duration::from_millis(40);
    let look = Look::new(&config);
    assert_eq!(fps_style(23, &config, &look).fg, None);
}

/// Hands out each scripted result in turn, then fails.
struct Script(Vec<anyhow::Result<Vec<Read>>>);

impl Source for Script {
    fn reads(&mut self, _: Duration, out: &mut Vec<(Read, Instant)>) -> anyhow::Result<()> {
        if self.0.is_empty() {
            anyhow::bail!("script ran out");
        }
        let reads = self.0.remove(0)?;
        out.extend(reads.into_iter().map(|read| (read, Instant::now())));
        Ok(())
    }
}

fn reads(script: Script) -> anyhow::Result<()> {
    glanced(script, &Hits::default()).0
}

fn glanced(script: Script, hits: &Hits) -> (anyhow::Result<()>, Glance) {
    glanced_from(crate::session::tests::model(), script, hits)
}

fn glanced_from(
    model: crate::session::Model,
    mut script: Script,
    hits: &Hits,
) -> (anyhow::Result<()>, Glance) {
    let mut input = Input::detached(model);
    let (tx, _rx) = rtrb::RingBuffer::new(GLANCES);
    let read = read(
        &mut input,
        &mut script,
        Duration::ZERO,
        &AtomicBool::new(false),
        tx,
        &std::thread::current(),
        hits,
    );
    (read, input.model().glance())
}

#[test]
fn a_click_on_a_nodes_area_focuses_it() {
    let hits = Hits::new(4);
    hits.nodes[3].set(Rect::new(30, 1, 6, 2));
    let click = |column, row| Read::Click { column, row };
    // launched on the keyboard, which a click beside a node leaves be
    let (_, glance) = glanced(Script(vec![Ok(vec![click(29, 2)])]), &hits);
    assert_eq!((glance.ui.node, glance.ui.mode), (0, Mode::Instrument));
    let (_, glance) = glanced(Script(vec![Ok(vec![click(35, 2)])]), &hits);
    assert_eq!((glance.ui.node, glance.ui.mode), (3, Mode::Navigate));
}

#[test]
fn a_click_on_the_log_focuses_it_and_one_on_the_graph_returns() {
    let hits = Hits::new(4);
    hits.graph.set(Rect::new(0, 0, 80, 6));
    hits.nodes[3].set(Rect::new(30, 1, 6, 2));
    hits.log.set(Rect::new(0, 20, 80, 5));
    let click = |column, row| Read::Click { column, row };
    let (_, glance) = glanced(Script(vec![Ok(vec![click(10, 22)])]), &hits);
    assert_eq!(glance.ui.focus, Focus::Log);
    assert_eq!((glance.ui.node, glance.ui.mode), (0, Mode::Navigate));
    let script = Script(vec![Ok(vec![click(10, 22), click(10, 4)])]);
    let (_, glance) = glanced(script, &hits);
    assert_ne!(glance.ui.focus, Focus::Log);
    assert_eq!(glance.ui.node, 0);
    // off every pane
    let script = Script(vec![Ok(vec![click(10, 22), click(10, 12)])]);
    let (_, glance) = glanced(script, &hits);
    assert_eq!(glance.ui.focus, Focus::Log);
}

#[test]
fn the_verbosity_draws_the_same_whether_the_log_has_focus() {
    let drawn = |on_log: bool| {
        let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, true, |model| {
            if on_log {
                model.ui.focus = Focus::Log;
            }
        });
        let at = hits.key(Slot::Verbosity).rect();
        assert!(!at.is_empty());
        let styles: Vec<Style> = (at.x..at.right())
            .map(|x| buffer[(x, at.y)].style())
            .collect();
        (at, styles)
    };
    let (focused, plain) = (drawn(true), drawn(false));
    assert_eq!(focused, plain);
    let reversed = |style: &Style| style.add_modifier.contains(Modifier::REVERSED);
    assert!(!focused.1.iter().any(reversed));
}

#[test]
fn the_screen_places_each_node_where_its_label_draws() {
    // wide enough that no label is cut
    let (buffer, hits, model) =
        screen_sized(DEFAULT_SCENE, false, false, (160, 60), |_| {}, |_| {});
    for (i, node) in model.topology.nodes.iter().enumerate() {
        let (column, row) = cell_of(&buffer, &node.label);
        assert_eq!(hits.target(column, row), Target::Node(i), "{}", node.label);
    }
    // the row under the scene box is the graph's top border
    assert_eq!(hits.target(0, 2), Target::Graph);
}

#[test]
fn an_input_error_keeps_its_kind() {
    let error = anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::UnexpectedEof))
        .context("reading key");
    assert_eq!(io_kind(&error), std::io::ErrorKind::UnexpectedEof);
    assert_eq!(io_kind(&anyhow::anyhow!("eof")), std::io::ErrorKind::Other);
}

#[test]
fn an_input_error_ends_the_read_loop() {
    let eof = std::io::Error::from(std::io::ErrorKind::UnexpectedEof);
    let script = Script(vec![Ok(vec![]), Err(eof.into())]);
    let err = reads(script).unwrap_err();
    assert_eq!(io_kind(&err), std::io::ErrorKind::UnexpectedEof);
}

#[test]
fn ctrl_c_ends_the_read_loop() {
    let quit = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(reads(Script(vec![Ok(vec![Read::Key(quit)])])).is_ok());
}

#[test]
fn the_area_holds_the_log_section_as_drawn() {
    let area = Area::default();
    area.set(Rect::new(3, 20, 40, 5));
    assert!(area.contains(3, 20));
    assert!(area.contains(42, 24));
    assert!(!area.contains(2, 20));
    assert!(!area.contains(43, 24));
    assert!(!area.contains(10, 19));
    assert!(!area.contains(10, 25));
}

#[test]
fn the_wheel_scrolls_the_log_under_the_pointer_without_focus() {
    let hits = Hits::new(4);
    hits.log.set(Rect::new(0, 20, 40, 5));
    hits.graph.set(Rect::new(0, 0, 40, 20));
    let wheel = |row| Read::Wheel {
        lines: 1,
        column: 10,
        row,
    };
    let (_, before) = glanced(Script(vec![Ok(vec![])]), &hits);
    let (_, glance) = glanced(Script(vec![Ok(vec![wheel(5), wheel(30)])]), &hits);
    assert_eq!(glance.ui, before.ui);
    let (_, glance) = glanced(Script(vec![Ok(vec![wheel(22), wheel(24)])]), &hits);
    assert_eq!(glance.ui.scroll.lines, 2);
    assert_eq!(
        (glance.ui.node, glance.ui.mode, glance.ui.focus),
        (before.ui.node, before.ui.mode, before.ui.focus)
    );
}

#[test]
fn the_wheel_finds_open_help_over_its_box_only() {
    use crate::session::Target;
    let hits = Hits::new(4);
    hits.log.set(Rect::new(0, 20, 40, 5));
    assert_eq!(hits.wheel(10, 22), Target::Log);
    assert_eq!(hits.wheel(10, 5), Target::Blank);
    hits.help.set(Rect::new(5, 10, 20, 12));
    assert_eq!(hits.wheel(10, 12), Target::Help);
    assert_eq!(hits.wheel(10, 21), Target::Help);
    assert_eq!(hits.wheel(10, 23), Target::Off);
    assert_eq!(hits.wheel(1, 12), Target::Off);
}

#[test]
fn a_key_no_binding_names_is_dropped() {
    assert_eq!(stroke(KeyEvent::from(KeyCode::F(1))), None);
}

fn keymap() -> Keymap {
    crate::session::tests::model().keyboard.keymap().clone()
}

fn drawn_buffer(width: u16, height: u16, draw: impl FnOnce(&mut Frame)) -> Buffer {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(draw).unwrap();
    terminal.backend().buffer().clone()
}

fn text_of(buffer: &Buffer) -> String {
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn drawn(width: u16, height: u16, draw: impl FnOnce(&mut Frame)) -> String {
    text_of(&drawn_buffer(width, height, draw))
}

fn cell_of(buffer: &Buffer, needle: &str) -> (u16, u16) {
    let text = text_of(buffer);
    for (y, line) in text.lines().enumerate() {
        if let Some(i) = line.find(needle) {
            let x = line[..i].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("{needle:?} not drawn in\n{text}");
}

/// `log` as the bottom of a stats block `width` wide, with `rows` rows.
fn section(log: &Log, width: u16, rows: u16) -> String {
    text_of(&section_buffer(log, width, rows))
}

fn section_buffer(log: &Log, width: u16, rows: u16) -> Buffer {
    drawn_buffer(width, rows + 3, |frame| {
        let block = frame.area();
        frame.render_widget(pane(), block);
        let inner = pane().inner(block);
        log_section(
            frame,
            block,
            inner,
            log,
            false,
            &Look::new(&crate::script::config_defaults().tui),
            Some(Key::Char('v')),
            Style::new().fg(Color::Blue),
            Style::new(),
        );
    })
}

/// A badge color that is none of [`log_look`]'s.
const BADGE: Color = Color::Indexed(205);

/// Each log level in a color of its own,
/// so a cell's color says what drew it.
fn log_look() -> Look {
    let mut config = crate::script::config_defaults().tui;
    config.colors.log_error = Color::Indexed(201);
    config.colors.log_warn = Color::Indexed(202);
    config.colors.log_info = Color::Indexed(203);
    config.colors.log_debug = Color::Indexed(204);
    Look::new(&config)
}

/// [`section_buffer`] in `look`, its key in [`BADGE`]: with where the
/// level and the counts went, and the block's inner area.
fn section_placed(log: &Log, width: u16, rows: u16, look: &Look) -> (Buffer, LogPlaced, Rect) {
    let mut placed = None;
    let buffer = drawn_buffer(width, rows + 3, |frame| {
        let block = frame.area();
        frame.render_widget(pane(), block);
        let inner = pane().inner(block);
        let at = log_section(
            frame,
            block,
            inner,
            log,
            false,
            look,
            Some(Key::Char('v')),
            Style::new().fg(BADGE),
            Style::new(),
        );
        placed = Some((at, inner));
    });
    let (placed, inner) = placed.unwrap();
    (buffer, placed, inner)
}

fn stamped(severity: Severity, text: &str) -> Event {
    Event {
        severity,
        target: "output.audio".to_string(),
        message: text.to_string(),
        fields: vec![("device".to_string(), "pads".to_string())],
        timestamp: "2026-12-14T03:58:48.805819Z".to_string(),
    }
}

#[test]
fn the_log_section_is_titled_by_a_divider_with_zero_counts() {
    let log = Log::new(2, 100, Severity::Info);
    let text = section(&log, 50, 2);
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [
            "┌────────────────────────────────────────────────┐",
            "├ verbosity · INFO  ─ › 0  ✓ 0  ⚠ 0  × 0 ────────┤",
            "│                                                │",
            "│                                                │",
            "└────────────────────────────────────────────────┘",
        ]
    );
}

fn counted(level: Severity) -> Log {
    let mut log = Log::new(2, 100, Severity::Info);
    log.push(stamped(Severity::Warn, "bright"));
    log.push(stamped(Severity::Error, "cannot"));
    log.show(level);
    log
}

#[test]
fn the_log_border_shows_verbosity_then_every_count() {
    let look = log_look();
    let marks = [
        (&look.marks.warning, Severity::Warn),
        (&look.marks.error, Severity::Error),
    ];
    // every level counts, whichever shows
    for level in [Severity::Warn, Severity::Error] {
        let log = counted(level);
        let title = log_title(&log, &look);
        for (mark, severity) in marks {
            let spans = &title.spans;
            let at = spans.iter().position(|span| span.content == mark.as_str());
            let drawn: u64 = spans[at.unwrap() + 1].content.trim().parse().unwrap();
            assert_eq!(drawn, log.count(severity), "{level:?} {severity:?}");
            assert_eq!(drawn, 1, "{level:?} {severity:?}");
        }
        let (buffer, placed, inner) = section_placed(&log, 60, 2, &look);
        // the level, then the counts, along the divider
        for at in [placed.verbosity, placed.warn, placed.error] {
            assert!(!at.is_empty(), "{level:?} {placed:?}");
            assert_eq!(at.y, inner.y, "{level:?} {placed:?}");
            assert_eq!(inner.intersection(at), at, "{level:?} {placed:?}");
        }
        assert!(placed.verbosity.right() <= placed.warn.x, "{placed:?}");
        assert!(placed.warn.right() <= placed.error.x, "{placed:?}");
        let level_at = placed.verbosity;
        let keys = (level_at.x..level_at.right())
            .filter(|&x| buffer[(x, level_at.y)].fg == BADGE)
            .count();
        assert_eq!(keys, 1, "{level:?}");
    }
    assert_eq!(
        log_title(&counted(Severity::Warn), &look),
        log_title(&counted(Severity::Error), &look)
    );
}

#[test]
fn the_log_borders_level_takes_its_rows_color() {
    let look = log_look();
    for (level, color) in [
        (Severity::Error, look.color.log_error),
        (Severity::Warn, look.color.log_warn),
        (Severity::Info, look.color.log_info),
        (Severity::Debug, look.color.log_debug),
    ] {
        let log = counted(level);
        let (buffer, placed, _) = section_placed(&log, 90, 2, &look);
        let label = log.level().label();
        let (x, y) = word_in(&buffer, placed.verbosity, label);
        let wide = u16::try_from(label.chars().count()).unwrap();
        for at in x..x + wide {
            assert_eq!(buffer[(at, y)].fg, color, "{level:?}");
        }
        assert_ne!(buffer[(x - 1, y)].fg, color, "{level:?}");
    }
}

#[test]
fn the_log_section_tails_its_newest_rows_under_the_counts() {
    let mut log = Log::new(2, 100, Severity::Info);
    let (oldest, middle, newest) = ("alpha", "bravo", "charlie");
    for (severity, text) in [
        (Severity::Warn, oldest),
        (Severity::Info, middle),
        (Severity::Error, newest),
    ] {
        log.push(stamped(severity, text));
    }
    let (buffer, placed, _) = section_placed(&log, 70, 2, &the_look());
    assert_eq!(drawn_at(&buffer, buffer.area, oldest), None);
    let (_, above) = word_in(&buffer, buffer.area, middle);
    let (_, below) = word_in(&buffer, buffer.area, newest);
    assert!(placed.verbosity.y < above && above < below, "{placed:?}");
    // off the tail, and counted still
    assert_eq!(log.count(Severity::Warn), 1);
}

#[test]
fn a_row_is_colored_as_dawesome_log_colors_it() {
    let mut log = Log::new(1, 100, Severity::Info);
    log.push(stamped(Severity::Warn, "bright"));
    let look = Look::new(&crate::script::config_defaults().tui);
    let row = &log_tail(&log, Rect::new(0, 0, 200, 1), false, &look)[0];
    let ink = |span: usize| (row.spans[span].content.as_ref(), row.spans[span].style.fg);
    let gray = Some(look.color.log_inactive);
    let yellow = Some(look.color.log_warn);
    assert_eq!(ink(0), ("03:58:48.805", gray));
    assert_eq!(ink(2), (" WARN", yellow));
    let source = format!(" {}", padded("output.audio"));
    let message = format!(" {}", padded("bright"));
    assert_eq!(ink(3), (source.as_str(), None));
    assert_eq!(ink(4), (message.as_str(), None));
    assert_eq!(ink(6), ("device=", gray));
    assert_eq!(ink(7), ("pads", None));
}

#[test]
fn only_the_top_row_dims_and_keeps_its_colors() {
    let mut log = Log::new(3, 100, Severity::Info);
    for text in ["one", "two", "three"] {
        log.push(stamped(Severity::Warn, text));
    }
    let look = Look::new(&crate::script::config_defaults().tui);
    let yellow = look.color.log_warn;
    // the level, which has a color of its own
    let levels: Vec<Style> = log_tail(&log, Rect::new(0, 0, 200, 3), false, &look)
        .iter()
        .map(|line| line.style.patch(line.spans[2].style))
        .collect();
    assert!(levels[0].add_modifier.contains(Modifier::DIM));
    assert_eq!(levels[0].fg, Some(yellow));
    for level in &levels[1..] {
        assert_eq!(*level, Style::new().fg(yellow));
    }
}

#[test]
fn a_held_view_shows_how_many_newer_events_wait() {
    let look = the_look();
    let mut log = Log::new(2, 100, Severity::Info);
    let mut following = Log::new(2, 100, Severity::Info);
    for text in ["one", "two", "three", "four"] {
        log.push(stamped(Severity::Warn, text));
        following.push(stamped(Severity::Warn, text));
    }
    log.scroll(1);
    log.push(stamped(Severity::Info, "five"));
    following.push(stamped(Severity::Info, "five"));
    let newer = log.newer();
    assert_eq!(newer, 2);
    let shown: Vec<&str> = (log.shown().into_iter())
        .map(|event| event.message.as_str())
        .collect();
    assert_eq!(shown, ["two", "three"]);
    // what arrived under the held view is counted
    assert_eq!(log.count(Severity::Info), 1);
    let held = log_title(&log, &look);
    log.follow();
    assert_eq!(log.newer(), 0);
    let followed = log_title(&log, &look);
    let waiting = (held.spans.iter())
        .filter(|span| !followed.spans.contains(span))
        .any(|span| span.content.contains(&newer.to_string()));
    assert!(waiting, "{held:?}");
    assert_eq!(followed, log_title(&following, &look));
}

#[test]
fn a_jump_is_taken_before_the_lines_after_it() {
    let mut log = Log::new(2, 100, Severity::Info);
    for text in ["0", "1", "2", "3", "4", "5"] {
        log.push(stamped(Severity::Info, text));
    }
    let seen = Scroll::default();
    let top = Scroll {
        jumps: 1,
        jump: Jump::Top,
        lines: -1,
    };
    scroll_log(&mut log, &seen, &top);
    assert_eq!(log.newer(), 3);
    let end = Scroll {
        jumps: 2,
        jump: Jump::End,
        lines: 1,
    };
    scroll_log(&mut log, &top, &end);
    assert_eq!(log.newer(), 1);
    scroll_log(&mut log, &end, &Scroll { lines: 3, ..end });
    assert_eq!(log.newer(), 3);
}

#[test]
fn the_target_column_has_a_fixed_width() {
    let mut log = Log::new(2, 100, Severity::Info);
    let mut home = stamped(Severity::Info, "written");
    home.target = "home".to_string();
    log.push(home);
    log.push(stamped(Severity::Warn, "stalled"));
    let rows: Vec<String> = log_tail(
        &log,
        Rect::new(0, 0, 200, 2),
        false,
        &Look::new(&crate::script::config_defaults().tui),
    )
    .iter()
    .map(|line| {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    })
    .collect();
    // time, level, then the source and message columns, each after a space
    let fields = "03:58:48.805  INFO".len() + 2 * (COLUMN + 1) + 1;
    assert_eq!(rows[0].find("device="), Some(fields));
    assert_eq!(rows[1].find("device="), Some(fields));
}

const DEFAULT_SCENE: &str = include_str!("../../../lua/stock/scene/default.lua");

const MORPH_AND_LEAD: &str = include_str!("../../../tests/lua/cases/morph_and_lead.lua");

const A_LOWPASS_NAMING_BOTH_ITS_SETTINGS: &str =
    include_str!("../../../tests/lua/cases/a_lowpass_naming_both_its_settings.lua");

fn event(severity: Severity, message: &str, alert: bool) -> Event {
    let mut event = stamped(severity, message);
    if alert {
        event.fields.push(("alert".to_string(), "true".to_string()));
    }
    event
}

/// The footer alone, `width` wide, on `morph` in `INSTRUMENT`.
fn drawn_footer(
    mode: Mode,
    message: Option<(&str, Severity, bool)>,
    counts: Counts,
    width: u16,
) -> String {
    text_of(&footer_buffer(mode, message, counts, width))
}

fn footer_buffer(
    mode: Mode,
    message: Option<(&str, Severity, bool)>,
    counts: Counts,
    width: u16,
) -> Buffer {
    let look = Look::new(&crate::script::config_defaults().tui);
    drawn_buffer(width, 1, |frame| {
        let footer = Footer {
            mode,
            instrument: (mode == Mode::Instrument).then_some("morph"),
            message,
            counts,
            fps: (60, Style::new()),
            notice: None,
            config: None,
            diagnostics: Some(Key::Char('d')),
            look: &look,
        };
        frame.render_widget(footer, frame.area());
    })
}

fn cells(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

fn dashes(n: usize) -> String {
    "─".repeat(n)
}

#[test]
fn the_footer_lies_along_the_border_tab_message_then_counts() {
    let counts = Counts { warn: 2, error: 1 };
    let message = Some(("underrun", Severity::Error, false));
    let buffer = footer_buffer(Mode::Navigate, message, counts, 60);
    let want = format!(
        "─ NAVIGATE ─ underrun {} 60 fps  ⚠ 2  × 1  diagnostics ─",
        dashes(60 - 54)
    );
    assert_eq!(cells(&buffer, 0, 0, 60), want);
    let look = Look::new(&crate::script::config_defaults().tui);
    for x in 1..11 {
        assert_eq!(buffer[(x, 0)].fg, look.color.navigate, "{x}");
        assert!(buffer[(x, 0)].modifier.contains(Modifier::REVERSED), "{x}");
    }
    assert_eq!(buffer[(0, 0)].fg, Color::Reset);
    assert_eq!(buffer[(13, 0)].fg, look.color.log_error);
    assert_eq!(buffer[(11, 0)].fg, Color::Reset);
    assert_eq!(buffer[(47, 0)].symbol(), "d");
    assert_eq!(buffer[(47, 0)].fg, look.color.shortcut);
    assert!(buffer[(47, 0)].modifier.contains(Modifier::BOLD));
    assert_eq!(buffer[(48, 0)].fg, Color::Reset);
    assert!(!buffer[(48, 0)].modifier.contains(Modifier::BOLD));
}

#[test]
fn the_footers_diagnostics_key_is_plain_in_instrument() {
    let buffer = footer_buffer(Mode::Instrument, None, Counts::default(), 60);
    assert_eq!(cells(&buffer, 0, 46, 60), " diagnostics ─");
    assert_eq!(buffer[(47, 0)].fg, Color::Reset);
}

#[test]
fn the_instrument_tab_names_the_voice_without_an_octave() {
    let look = Look::new(&crate::script::config_defaults().tui);
    let tab = "─ INSTRUMENT · morph ─";
    let buffer = drawn_buffer(60, 1, |frame| {
        let footer = Footer {
            mode: Mode::Instrument,
            instrument: Some("morph"),
            message: None,
            counts: Counts::default(),
            fps: (60, Style::new()),
            notice: None,
            config: None,
            diagnostics: Some(Key::Char('d')),
            look: &look,
        };
        frame.render_widget(footer, frame.area());
    });
    let width = u16::try_from(tab.chars().count()).unwrap();
    assert_eq!(cells(&buffer, 0, 0, width), tab);
    for x in 1..width - 1 {
        assert_eq!(buffer[(x, 0)].fg, look.color.instrument, "{x}");
    }
    assert_ne!(buffer[(width - 1, 0)].fg, look.color.instrument);
}

#[test]
fn a_narrow_footer_cuts_the_message_then_the_instrument_then_diagnostics() {
    let message = Some(("a message that is long", Severity::Warn, false));
    let counts = Counts::default();
    // room for the tab, the counts, the key and a cut message
    let buffer = footer_buffer(Mode::Instrument, message, counts, 74);
    assert_eq!(
        cells(&buffer, 0, 0, 74),
        "─ INSTRUMENT · morph ─ a message that is…  60 fps  ⚠ 0  × 0  diagnostics ─"
    );
    let buffer = footer_buffer(Mode::Instrument, message, counts, 58);
    assert_eq!(
        cells(&buffer, 0, 0, 58),
        "─ INSTRUMENT · morph ─ a…  60 fps  ⚠ 0  × 0  diagnostics ─"
    );
    let buffer = footer_buffer(Mode::Instrument, message, counts, 53);
    assert_eq!(
        cells(&buffer, 0, 0, 53),
        format!(
            "─ INSTRUMENT ─{} 60 fps  ⚠ 0  × 0  diagnostics ─",
            dashes(7)
        )
    );
    let buffer = footer_buffer(Mode::Instrument, message, counts, 38);
    assert_eq!(
        cells(&buffer, 0, 0, 38),
        format!("─ INSTRUMENT ─{} 60 fps  ⚠ 0  × 0 ─", dashes(5))
    );
}

fn drawn_screen(source: &str, diagnostics: bool) -> String {
    text_of(&screen(source, diagnostics, |_| {}))
}

fn screen(
    source: &str,
    diagnostics: bool,
    adjust: impl FnOnce(&mut crate::session::Model),
) -> Buffer {
    screen_hits(source, diagnostics, adjust).0
}

fn screen_hits(
    source: &str,
    diagnostics: bool,
    adjust: impl FnOnce(&mut crate::session::Model),
) -> (Buffer, Hits, crate::session::Model) {
    screen_tapped(source, diagnostics, adjust, |_| {})
}

fn screen_tapped(
    source: &str,
    diagnostics: bool,
    adjust: impl FnOnce(&mut crate::session::Model),
    fed: impl FnOnce(&mut [Option<Tap>]),
) -> (Buffer, Hits, crate::session::Model) {
    screen_sized(source, diagnostics, false, (120, 60), adjust, fed)
}

/// `size` wide and tall, with the audio input open when `audio_in`.
fn screen_sized(
    source: &str,
    diagnostics: bool,
    audio_in: bool,
    size: (u16, u16),
    adjust: impl FnOnce(&mut crate::session::Model),
    fed: impl FnOnce(&mut [Option<Tap>]),
) -> (Buffer, Hits, crate::session::Model) {
    screen_in(&fixture(), source, diagnostics, audio_in, size, adjust, fed)
}

/// The settings a drawn screen's rows and columns ride on, set here so
/// no shipped default moves them.
fn fixture() -> crate::spec::TuiConfig {
    let mut config = crate::script::config_defaults().tui;
    config.log_rows = 4;
    config.midi_notes = 4;
    config.notes_degrees = false;
    config.spectrum_height = 50.0;
    // oscilloscope, peak and tuner
    config.monitor_show.voice = [true, false, true, false, true];
    config.monitor_show.input = NO_HISTORY;
    config.monitor_show.out = [true; Monitor::COUNT];
    config
}

/// [`screen_sized`] drawn with `config`.
fn screen_in(
    config: &crate::spec::TuiConfig,
    source: &str,
    diagnostics: bool,
    audio_in: bool,
    size: (u16, u16),
    adjust: impl FnOnce(&mut crate::session::Model),
    fed: impl FnOnce(&mut [Option<Tap>]),
) -> (Buffer, Hits, crate::session::Model) {
    let config = *config;
    let scene = crate::script::load_source(source, "test", 48000).unwrap();
    let pools = scene.reports.len();
    let streams = crate::graph::Streams {
        output: 1,
        input: audio_in.then_some(2 + pools),
        pools: (0..pools).map(|i| 2 + i).collect(),
    };
    let topology = crate::graph::Topology::new(&scene, audio_in, "test device", &streams);
    let mut model = crate::session::Model::new(
        crate::input::keyboard::Keyboard::new(scene.keymap, crate::input::keyboard::Gating::Held),
        scene.freqs,
        scene.names,
        config.log_rows.into(),
        topology,
        crate::session::Mutes::new(pools),
    );
    model.start(
        &config,
        &crate::session::Persisted::first(&config, Severity::Info),
    );
    model.ui.diagnostics = diagnostics;
    adjust(&mut model);
    let glance = model.glance();
    let mut shown = Vec::new();
    model.shown.read(&mut shown);
    let mut muted = Vec::new();
    model.shown.read_muted(&mut muted);
    let mut taps = taps(&model.topology, &config);
    fed(&mut taps);
    let look = Look::new(&config);
    let log = Log::new(config.log_rows.into(), config.log_history, Severity::Info);
    let snap = Snapshot::default();
    let hits = Hits::new(model.topology.nodes.len());
    let scenes = ["default", "lick"].map(String::from);
    let mut boxes = Boxes::new(&model.topology);
    boxes.key(
        &model.topology,
        &glance,
        &model.names,
        model.keyboard.keymap(),
        &Look::new(&config),
        config.notes_degrees,
    );
    let inputs = model.topology.nodes.iter();
    let inputs = inputs.filter(|node| node.role == crate::graph::Role::Midi);
    boxes.listen(
        &model.topology,
        &vec![Vec::new(); inputs.count()],
        config.midi_notes,
    );
    boxes.press(
        &crate::input::midi::Pressed::new(0),
        0,
        &model.names,
        &Look::new(&crate::script::config_defaults().tui),
        false,
    );
    let view = View {
        names: &model.names,
        keymap: model.keyboard.keymap(),
        glance: &glance,
        snap: &snap,
        rate: 48_000.0,
        latency: &[],
        fps: 60,
        requested: None,
        config: &config,
        notice: None,
        log: &log,
        look: &look,
        hits: &hits,
        topology: &model.topology,
        grid: &model.grid,
        shown: &shown,
        muted: &muted,
        taps: &taps,
        boxes: &boxes,
        message: None,
        counts: Counts::default(),
        scene: "default",
        scenes: &scenes,
    };
    let buffer = drawn_buffer(size.0, size.1, |frame| draw(frame, &view));
    (buffer, hits, model)
}

#[test]
fn a_message_fades_after_its_timeout() {
    let mut latest = Latest::new(
        Duration::from_millis(4000),
        Duration::from_millis(600),
        Duration::from_millis(150),
    );
    let t0 = Instant::now();
    latest.saw(&event(Severity::Error, "underrun", true), t0);
    assert!(latest.at(t0 + Duration::from_millis(100)).unwrap().2);
    assert!(!latest.at(t0 + Duration::from_millis(700)).unwrap().2);
    assert!(latest.at(t0 + Duration::from_millis(4001)).is_none());
}

#[test]
fn the_diagnostics_pane_is_titled_diagnostics_and_hides() {
    assert!(drawn_screen(DEFAULT_SCENE, true).contains("─ diagnostics ─"));
    assert!(!drawn_screen(DEFAULT_SCENE, false).contains("─ diagnostics ─"));
}

#[test]
fn zooming_replaces_the_graph_with_the_focused_node() {
    let (_, hits, _) = screen_hits(MORPH_AND_LEAD, false, navigate);
    let bar = hits.bar.rect();
    assert!(hits.nodes.iter().all(|area| area.rect().width > 0));
    let (buffer, hits, model) = screen_hits(MORPH_AND_LEAD, false, |model| {
        navigate(model);
        model.ui.zoomed = true;
    });
    assert_eq!(hits.bar.rect(), bar);
    assert!(hits.nodes.iter().all(|area| area.rect() == Rect::default()));
    let nodes = &model.topology.nodes;
    let zoomed = crate::session::zoomed_on(&model.topology, &model.ui).unwrap();
    let other = role_of(&model, crate::graph::Role::Instrument(1));
    assert_ne!(zoomed, other);
    let main = hits.graph.rect();
    // between the borders: the footer on the bottom one names voices too
    let inner = pane().inner(main);
    assert!(drawn_at(&buffer, inner, &nodes[zoomed].label).is_some());
    assert_eq!(drawn_at(&buffer, inner, &nodes[other].label), None);
    assert_eq!(hits.target(main.x, main.y + main.height / 2), Target::Graph);
}

#[test]
fn a_zoomed_node_draws_its_own_taps_wave() {
    let zoom = |model: &mut crate::session::Model| {
        navigate(model);
        model.ui.zoomed = true;
        model
            .shown
            .set(model.ui.node, [true, false, false, false, false]);
    };
    let (quiet, _, model) = screen_tapped(DEFAULT_SCENE, false, zoom, |_| {});
    let focus = model.ui.node;
    let (fed, _, _) = screen_tapped(DEFAULT_SCENE, false, zoom, |taps| {
        let tap = taps[focus].as_mut().unwrap();
        tap.wave = tone(440.0);
    });
    let (x, y) = cell_of(&quiet, " oscilloscope ");
    let inside = |buffer: &Buffer| -> String {
        (y + 1..y + 12)
            .map(|row| cells(buffer, row, x, x + 40))
            .collect()
    };
    assert_ne!(inside(&fed), inside(&quiet));
}

fn logged(faults: &[Fault]) -> (Vec<Event>, Counts) {
    use tracing_subscriber::layer::SubscriberExt;
    let (layer, mut queue) = crate::log::queue::queue(16);
    let mut drained = Faults::new(4);
    let mut ring = drained.ring();
    for &fault in faults {
        ring.push(fault);
    }
    crate::log::capture::under(tracing_subscriber::registry().with(layer), || {
        drained.drain();
    });
    (queue.drain().collect(), queue.counts())
}

#[test]
fn the_latest_alert_flashes_in_the_footer_beside_its_count() {
    let underrun = Fault::Underrun {
        stream: StreamName::OutputAudio,
        buffer: 256,
        streak: 1,
        last_callback_us: 5000,
    };
    let (events, counts) = logged(&[underrun]);
    assert_eq!(counts, Counts { warn: 0, error: 1 });
    let mut latest = Latest::new(
        Duration::from_secs(4),
        Duration::from_millis(600),
        Duration::from_millis(150),
    );
    let now = Instant::now();
    for event in &events {
        latest.saw(event, now);
    }
    let message = latest.at(now);
    assert_eq!(message, Some(("underrun", Severity::Error, true)));
    let text = drawn_footer(Mode::Navigate, message, counts, 70);
    assert!(text.starts_with("─ NAVIGATE ─ underrun ─"), "{text}");
    assert!(text.ends_with(" 60 fps  ⚠ 0  × 1  diagnostics ─"), "{text}");
}

fn with_config(message: Option<(&str, Severity, bool)>) -> String {
    let look = Look::new(&crate::script::config_defaults().tui);
    drawn(72, 1, |frame| {
        let footer = Footer {
            mode: Mode::Navigate,
            instrument: None,
            message,
            counts: Counts::default(),
            fps: (60, Style::new()),
            notice: None,
            config: Some("settings.lua is outdated"),
            diagnostics: Some(Key::Char('d')),
            look: &look,
        };
        frame.render_widget(footer, frame.area());
    })
}

#[test]
fn a_message_shows_over_the_config_notice() {
    let text = with_config(Some(("underrun", Severity::Error, false)));
    assert!(text.starts_with("─ NAVIGATE ─ underrun ─"), "{text}");
    let text = with_config(None);
    assert!(
        text.starts_with("─ NAVIGATE ─ settings.lua is outdated ─"),
        "{text}"
    );
}

#[test]
fn a_message_takes_the_warn_or_error_color_from_the_look() {
    let mut config = crate::script::config_defaults().tui;
    config.colors.log_warn = Color::Magenta;
    config.colors.log_error = Color::LightRed;
    let look = Look::new(&config);
    let footer = |severity| {
        drawn_buffer(48, 1, |frame| {
            let footer = Footer {
                mode: Mode::Navigate,
                instrument: None,
                message: Some(("x", severity, false)),
                counts: Counts { warn: 1, error: 1 },
                fps: (60, Style::new()),
                notice: None,
                config: None,
                diagnostics: Some(Key::Char('d')),
                look: &look,
            };
            frame.render_widget(footer, frame.area());
        })
    };
    // `─ NAVIGATE ─ x ─`: the message at 13
    assert_eq!(footer(Severity::Warn)[(13, 0)].fg, Color::Magenta);
    assert_eq!(footer(Severity::Error)[(13, 0)].fg, Color::LightRed);
    let buffer = footer(Severity::Warn);
    assert_eq!(buffer[(25, 0)].fg, Color::Magenta);
    assert_eq!(buffer[(30, 0)].fg, Color::LightRed);
}

#[test]
fn the_mode_tab_takes_its_modes_color() {
    let mut config = crate::script::config_defaults().tui;
    config.colors.navigate = Color::Magenta;
    config.colors.instrument = Color::LightCyan;
    let look = Look::new(&config);
    let tab = |mode| {
        let buffer = drawn_buffer(60, 1, |frame| {
            let footer = Footer {
                mode,
                instrument: Some("morph"),
                message: None,
                counts: Counts::default(),
                fps: (60, Style::new()),
                notice: None,
                config: None,
                diagnostics: Some(Key::Char('d')),
                look: &look,
            };
            frame.render_widget(footer, frame.area());
        });
        let cell = &buffer[(2, 0)];
        (cell.fg, cell.modifier.contains(Modifier::REVERSED))
    };
    assert_eq!(tab(Mode::Navigate), (Color::Magenta, true));
    assert_eq!(tab(Mode::Instrument), (Color::LightCyan, true));
}

#[test]
fn tee_drops_and_input_errors_warn_without_an_alert() {
    // the tees feed only the view, so a drop costs a monitor, not sound
    for (fault, target) in [
        (Fault::OutputAudioTeeDropped { frames: 3 }, "output.audio"),
        (Fault::InputAudioTeeDropped { frames: 3 }, "input.audio"),
        (Fault::InstrumentTeeDropped { frames: 3 }, "instrument"),
        (
            Fault::InputKeyboard(std::io::ErrorKind::UnexpectedEof),
            "input.keyboard",
        ),
    ] {
        let (events, counts) = logged(&[fault]);
        assert_eq!(counts, Counts { warn: 1, error: 0 }, "{fault:?}");
        assert_eq!(events[0].target, target, "{fault:?}");
        assert!(!events[0].alert(), "{fault:?}");
    }
    let (_, counts) = logged(&[
        Fault::OutputAudioTeeDropped { frames: 3 },
        Fault::InputKeyboard(std::io::ErrorKind::UnexpectedEof),
    ]);
    let look = Look::new(&crate::script::config_defaults().tui);
    let marks = &look.marks;
    let spans: Vec<Span> = super::footer::count(&marks.warning, counts.warn, look.color.log_warn)
        .into_iter()
        .chain(super::footer::count(
            &marks.error,
            counts.error,
            look.color.log_error,
        ))
        .collect();
    let span = |mark: &str| {
        spans
            .iter()
            .find(|span| span.content.starts_with(mark))
            .unwrap()
            .clone()
    };
    let after = |mark: &str| {
        let i = spans.iter().position(|s| s.content == mark).unwrap();
        spans[i + 1].clone()
    };
    assert_eq!(span("⚠").style, Style::new().fg(look.color.log_warn));
    assert_eq!(after("⚠"), Span::raw(" 2"));
    assert_eq!(span("×").style, Style::new());
    assert_eq!(after("×"), Span::raw(" 0"));
}

#[test]
fn a_peak_reads_a_non_finite_sample_as_silence() {
    assert_eq!(peak(&[0.5, f32::NAN, -0.7, f32::INFINITY]), 0.7);
    assert_eq!(peak(&[]), 0.0);
}

#[test]
fn a_tap_updates_only_the_monitors_shown() {
    let config = crate::script::config_defaults().tui;
    let mut tap = output_taps(1, &config).remove(0);
    let mut scope = Scope::new(1.0);
    scope.tune(Some(1000.0));
    let window = tone(1000.0);
    let peak_only = [false, false, true, false, false];
    let dt = Duration::from_millis(20);
    tap.update(peak_only, &window, 48000.0, &scope, &equal(), dt)
        .unwrap();
    assert!(tap.wave.is_empty());
    assert!(tap.transform.amplitudes().iter().all(|&a| a == 0.0));
    assert!(tap.meter.level() > 0.0);
    let every = [true; Monitor::COUNT];
    tap.update(every, &window, 48000.0, &scope, &equal(), dt)
        .unwrap();
    assert_eq!(tap.wave.len(), 48);
    assert!(tap.transform.amplitudes().iter().any(|&a| a > 0.0));
}

fn output_taps(count: usize, config: &crate::spec::TuiConfig) -> Vec<Tap> {
    let node = |stream| crate::graph::Node {
        column: crate::graph::Column::Out,
        role: crate::graph::Role::Output,
        label: "out".to_string(),
        device: None,
        filter: None,
        show: None,
        stream: Some(stream),
        voices: 0,
        octave: 0,
    };
    let topology = crate::graph::Topology {
        nodes: (0..count).map(node).collect(),
        edges: Vec::new(),
    };
    taps(&topology, config).into_iter().flatten().collect()
}

fn tuner_tap(config: &crate::spec::TuiConfig) -> Tap {
    output_taps(1, config).remove(0)
}

/// A tuner that hears the tests' tones, detecting on every refresh.
fn tuner_config() -> crate::spec::TuiConfig {
    let mut config = crate::script::config_defaults().tui;
    config.monitor_tuner_interval = Duration::ZERO;
    config.monitor_tuner_range = (25.0, 2000.0);
    config.monitor_tuner_window = Duration::from_millis(85);
    config.monitor_tuner_clarity = 0.5;
    config.monitor_tuner_harmonic = 0.9;
    config.monitor_tuner_floor_db = -50.0;
    config
}

fn tone(hz: f32) -> Vec<f32> {
    (0..4800)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin())
        .collect()
}

/// No note named, so a tuner draws MIDI numbers.
static NO_NAMES: Names = Names::new(Vec::new(), Vec::new(), Vec::new());

/// Twelve-tone equal temperament from A440.
fn equal() -> [f32; 128] {
    core::array::from_fn(|note| 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0))
}

fn tune(tap: &mut Tap, shown: bool, window: &[f32], dt_ms: u64) {
    tap.update(
        [false, false, false, false, shown],
        window,
        48000.0,
        &Scope::new(1.0),
        &equal(),
        Duration::from_millis(dt_ms),
    )
    .unwrap();
}

#[test]
fn a_tap_reads_non_finite_samples_as_silence() {
    let config = crate::script::config_defaults().tui;
    let mut tap = tuner_tap(&config);
    let mut window = tone(440.0);
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for (i, sample) in window.iter_mut().enumerate().skip(4000).step_by(7) {
        *sample = bad[i % 3];
    }
    let mut scope = Scope::new(1.0);
    scope.tune(Some(440.0));
    tap.update(
        [true, true, false, false, false],
        &window,
        48000.0,
        &scope,
        &equal(),
        Duration::from_millis(20),
    )
    .unwrap();
    assert!(!tap.wave.is_empty());
    assert!(tap.wave.iter().all(|s| s.is_finite()));
    assert!(tap.transform.amplitudes().iter().all(|a| a.is_finite()));
}

#[test]
fn a_tap_reads_pitch_only_while_the_tuner_shows() {
    let config = tuner_config();
    let mut tap = tuner_tap(&config);
    tune(&mut tap, false, &tone(440.0), 20);
    assert_eq!(tap.reading(), None);
    tune(&mut tap, true, &tone(440.0), 20);
    let reading = tap.reading().unwrap();
    assert_eq!(reading.note, 69);
    assert!(reading.cents.abs() < 0.5, "{}", reading.cents);
    assert!((reading.hz - 440.0).abs() < 1.0, "{}", reading.hz);
    tune(&mut tap, false, &tone(440.0), 20);
    assert_eq!(tap.reading(), None);
}

#[test]
fn a_tap_detects_once_per_interval() {
    let mut config = tuner_config();
    config.monitor_tuner_interval = Duration::from_millis(100);
    let mut tap = tuner_tap(&config);
    let a4 = tone(440.0);
    let a3 = tone(220.0);
    tune(&mut tap, true, &a4, 20);
    let first = tap.reading();
    assert!(first.is_some());
    // a new pitch, but the interval has not passed
    tune(&mut tap, true, &a3, 20);
    tune(&mut tap, true, &a3, 20);
    assert_eq!(tap.reading(), first);
    // 20 + 20 + 60 reaches 100 ms
    tune(&mut tap, true, &a3, 60);
    assert_ne!(tap.reading(), first);
    assert!(tap.reading().is_some());
}

#[test]
fn with_no_interval_a_tap_detects_on_every_refresh() {
    let config = tuner_config();
    let mut tap = tuner_tap(&config);
    tune(&mut tap, true, &tone(440.0), 0);
    let a4 = tap.reading();
    assert!(a4.is_some());
    tune(&mut tap, true, &tone(220.0), 0);
    assert_ne!(tap.reading(), a4);
    assert!(tap.reading().is_some());
}

#[test]
fn a_reading_holds_across_one_failed_detection() {
    let config = tuner_config();
    let interval = 20;
    let mut tap = tuner_tap(&config);
    tune(&mut tap, true, &tone(440.0), 20);
    let held = tap.reading();
    assert!(held.is_some());
    let silence = vec![0.0; 4800];
    tune(&mut tap, true, &silence, interval);
    assert_eq!(tap.reading(), held);
    tune(&mut tap, true, &silence, interval);
    assert_eq!(tap.reading(), None);
}

fn shortcut() -> Color {
    Look::new(&crate::script::config_defaults().tui)
        .color
        .shortcut
}

/// In `NAVIGATE` on the first voice.
fn navigate(model: &mut crate::session::Model) {
    model.ui.mode = Mode::Navigate;
    model.ui.node = role_of(model, crate::graph::Role::Instrument(0));
}

#[test]
fn the_diagnostics_title_is_only_its_word_its_key_colored_in_navigate() {
    for (mode, key) in [
        (Mode::Navigate, shortcut()),
        (Mode::Instrument, Color::Reset),
    ] {
        let buffer = screen(DEFAULT_SCENE, true, |model| {
            model.ui.mode = mode;
            model.ui.verbosity = Severity::Warn;
        });
        let (x, y) = cell_of(&buffer, " diagnostics ─");
        assert_eq!(buffer[(x + 1, y)].symbol(), "d");
        assert_eq!(buffer[(x + 1, y)].fg, key, "{mode:?}");
        assert_eq!(buffer[(x + 2, y)].fg, Color::Reset, "{mode:?}");
        assert_eq!(buffer[(x - 1, y)].symbol(), "─");
        assert_eq!(buffer[(x + 13, y)].symbol(), "─");
    }
}

#[test]
fn a_key_takes_its_place_in_the_word_or_goes_before_it() {
    let key = Style::new().fg(Color::Blue);
    let plain = Style::new();
    let tab = Key::Tab.name();
    for (bound, want) in [
        (
            Some(Key::Char('b')),
            vec![(" de", plain), ("b", key), ("ug ", plain)],
        ),
        (
            Some(Key::Char('x')),
            vec![(" ", plain), ("x", key), (" debug ", plain)],
        ),
        (
            Some(Key::Tab),
            vec![(" ", plain), (&tab, key), (" debug ", plain)],
        ),
        (None, vec![(" debug ", plain)]),
    ] {
        let line = keyed("debug", bound, key);
        let spans: Vec<_> = line
            .spans
            .iter()
            .map(|s| (s.content.as_ref(), s.style))
            .collect();
        assert_eq!(spans, want, "{bound:?}");
    }
}

#[test]
fn a_zoomed_node_titles_its_monitors_by_key_colored_in_navigate() {
    for (mode, key) in [
        (Mode::Navigate, shortcut()),
        (Mode::Instrument, Color::Reset),
    ] {
        let buffer = screen(DEFAULT_SCENE, false, |model| {
            model.ui.mode = mode;
            model.ui.zoomed = true;
            showing(model, [true; Monitor::COUNT]);
        });
        for title in [" oscilloscope ", " spectrum ", " tuner ", " peak "] {
            let (x, y) = cell_of(&buffer, title);
            assert_eq!(buffer[(x + 1, y)].fg, key, "{mode:?} {title}");
            assert_eq!(buffer[(x + 3, y)].fg, Color::Reset, "{mode:?} {title}");
        }
    }
}

/// Every node shows `shown`, by `Monitor as usize`, so a test draws the
/// monitors it names whatever the settings' defaults are.
fn showing(model: &mut crate::session::Model, shown: [bool; Monitor::COUNT]) {
    for node in 0..model.topology.nodes.len() {
        model.shown.set(node, shown);
    }
}

/// Oscilloscope, spectrum, peak and tuner: all but the peak history.
const NO_HISTORY: [bool; Monitor::COUNT] = [true, true, true, false, true];

fn role_of(model: &crate::session::Model, role: crate::graph::Role) -> usize {
    let nodes = &model.topology.nodes;
    nodes.iter().position(|node| node.role == role).unwrap()
}

fn holding(notes: &[(char, u8)], total: usize) -> crate::input::keyboard::Held {
    let mut held = crate::input::keyboard::Held {
        len: notes.len(),
        total,
        ..Default::default()
    };
    held.notes[..notes.len()].copy_from_slice(notes);
    held
}

/// MIDI notes, as the MIDI record lists them: no key.
fn midi_holding(notes: &[u8], total: usize) -> crate::input::keyboard::Held {
    let keyed: Vec<(char, u8)> = notes.iter().map(|&note| (' ', note)).collect();
    holding(&keyed, total)
}

fn pair(key: &str, value: &str) -> Row {
    Row::pair(key, value)
}

fn dim(key: &str, value: &str) -> Row {
    Row {
        dim: true,
        ..Row::pair(key, value)
    }
}

/// A styled row's text, and the style of each span.
fn spans(row: &Row) -> Vec<(String, Style)> {
    let line = row.styled.as_ref().expect("a styled row");
    let spans = line.spans.iter();
    spans
        .map(|span| (span.content.to_string(), span.style))
        .collect()
}

#[test]
fn each_box_lists_its_rows_and_no_voice_captions_its_note() {
    let (quiet, hits, model) = screen_hits(MORPH_AND_LEAD, false, |_| {});
    let glance = model.glance();
    let look = the_look();
    let bodies = bodies(&model, &glance, 4);
    let mut listed = 0;
    for (node, body) in model.topology.nodes.iter().zip(&bodies) {
        let want = match node.role {
            Role::Keyboard => {
                let keymap = model.keyboard.keymap();
                keyboard_rows(&glance, &model.names, keymap, &look, false)
            }
            // nothing open until the session lists what it opened
            Role::Midi => {
                let silent = midi_holding(&[], 0);
                let octave = super::strip::shifted(node.octave, 0);
                [
                    super::draw::midi_rows(&[], 1),
                    vec![super::strip::labels(octave, &model.names)],
                    super::strip::rows(0, octave, &look).to_vec(),
                    held_rows(&silent, &model.names, node.voices.min(4), false),
                ]
                .concat()
            }
            Role::Sum => {
                assert!(!body.is_empty());
                continue;
            }
            Role::Filter => filter_rows(node.filter.as_ref().unwrap()),
            Role::Instrument(_) => Vec::new(),
            _ => continue,
        };
        assert_eq!(body, &want, "{}", node.label);
        listed += usize::from(!want.is_empty());
    }
    // the keyboard, the MIDI input and the filter
    assert_eq!(listed, 3);
    // a sounding note captions no voice
    let (buffer, sounding, model) = screen_hits(MORPH_AND_LEAD, false, |model| {
        crate::session::tests::mode::press(model, 'a');
    });
    let note = model.glance().sounding.unwrap();
    let name = model.names.name(note).unwrap();
    let voice = role_of(&model, Role::Instrument(0));
    let bottom = bottom_of(&buffer, &sounding, voice).0;
    assert!(!bottom.contains(name), "{bottom}");
    assert_eq!(bottom, bottom_of(&quiet, &hits, voice).0);
}

#[test]
fn the_keyboard_shows_its_layout_with_held_keys_as_notes() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    let keymap = model.keyboard.keymap();
    let look = Look::new(&crate::script::config_defaults().tui);
    let key = crate::view::look::shortcut(look.color.shortcut);
    let played = crate::view::look::shortcut(look.color.instrument);
    let mut glance = model.glance();
    glance.octave = (1, false);
    let rows = keyboard_rows(&glance, names, keymap, &look, false);
    assert_eq!(rows[..2], [pair("gate", "release"), pair("oct", "+1")]);
    // as help lays it out, three cells a key
    let layout = super::help::layout(keymap);
    assert_eq!(rows.len(), 2 + layout.len());
    for (row, keys) in rows[2..].iter().zip(&layout) {
        let spans = spans(row);
        let shown: Vec<_> = spans.iter().filter(|(text, _)| text.trim() != "").collect();
        let want: Vec<_> = keys.iter().flatten().collect();
        assert_eq!(shown.len(), want.len());
        for ((text, style), ch) in shown.into_iter().zip(want) {
            assert_eq!(text, &ch.to_string());
            assert_eq!(*style, key);
        }
    }
    let home = rows[2..]
        .iter()
        .position(|row| spans(row).iter().any(|(text, _)| text == "a"))
        .unwrap();
    let a = spans(&rows[2 + home]);
    let s = a.iter().position(|(text, _)| text == "s").unwrap();
    let gap = &a[s - 1].0;
    assert_eq!(gap.chars().count() + 1, 3);
    // a held key, or its shifted form, shows its note instead
    for held in ['a', 'A'] {
        glance.held = holding(&[(held, 69)], 1);
        let rows = keyboard_rows(&glance, names, keymap, &look, false);
        let spans = spans(&rows[2 + home]);
        assert!(spans.iter().all(|(text, _)| text != "a"), "{held}");
        // no octave, so it fits the key's cells
        let note = names.letter(69).unwrap().to_string();
        assert_eq!(note, "A");
        assert!(spans.contains(&(note, played)), "{held}");
        assert!(spans.contains(&("s".to_string(), key)), "{held}");
    }
    // or its scale degree in the scene's key
    glance.held = holding(&[('a', 69)], 1);
    let rows = keyboard_rows(&glance, names, keymap, &look, true);
    let degree = names.degree(69).unwrap().to_string();
    assert!(spans(&rows[2 + home]).contains(&(degree, played)));
}

#[test]
fn a_midi_box_lists_held_notes_newest_first() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    let name = |note: u8| names.name(note).unwrap();
    let held = midi_holding(&[77, 76, 73, 69], 4);
    assert_eq!(
        held_rows(&held, names, 4, false),
        [
            pair("note", name(77)),
            pair("", name(76)),
            pair("", name(73)),
            dim("", name(69)),
        ]
    );
    // one listed never dims
    let held = midi_holding(&[69], 1);
    assert_eq!(
        held_rows(&held, names, 4, false),
        [
            pair("note", name(69)),
            Row::default(),
            Row::default(),
            Row::default(),
        ]
    );
}

#[test]
fn every_row_shows_a_note_and_the_rest_are_counted_for_the_border() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    let name = |note: u8| names.name(note).unwrap();
    let seven = [81, 79, 77, 76, 74, 73, 69];
    let newest_four = [
        pair("note", name(81)),
        pair("", name(79)),
        pair("", name(77)),
        dim("", name(76)),
    ];
    for (held, count) in [(4, ""), (5, "+1 more"), (7, "+3 more")] {
        let held_notes = midi_holding(&seven[..held], held);
        assert_eq!(
            held_rows(&held_notes, names, 4, false),
            newest_four,
            "{held}"
        );
        assert_eq!(overflow(&held_notes, 4), count, "{held}");
    }
}

#[test]
fn a_mono_midi_box_lists_its_newest_note_and_never_dims() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    assert_eq!(overflow(&midi_holding(&[77], 1), 1), "");
    let held = midi_holding(&[77, 76], 2);
    assert_eq!(
        held_rows(&held, names, 1, false),
        [pair("note", names.name(77).unwrap())]
    );
    assert_eq!(overflow(&held, 1), "+1 more");
}

#[test]
fn a_midi_box_shows_what_its_input_holds_under_its_devices() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let midi = role_of(&model, crate::graph::Role::Midi);
    let names = &model.names;
    let mut boxes = Boxes::new(&model.topology);
    boxes.listen(&model.topology, &[vec!["KeyStep".to_string()]], 1);
    let pressed = crate::input::midi::Pressed::new(1);
    for note in [60, 64] {
        pressed.note(
            0,
            crate::spec::Event::NoteOn {
                instrument: 0,
                note,
                velocity: 100,
                root: None,
            },
        );
    }
    let look = Look::new(&crate::script::config_defaults().tui);
    boxes.press(&pressed, 0, names, &look, false);
    let strip = super::strip::rows(1 << 60 | 1 << 64, 4, &look).to_vec();
    assert_eq!(
        boxes.bodies[midi],
        [
            vec![Row::line("KeyStep")],
            vec![super::strip::labels(4, names)],
            strip,
            vec![pair("note", names.name(64).unwrap())]
        ]
        .concat()
    );
    assert_eq!(boxes.overflows[midi], "+1 more");
    // nothing new held rebuilds nothing
    boxes.bodies[midi] = vec![Row::line("marked")];
    boxes.press(
        &pressed,
        0,
        names,
        &Look::new(&crate::script::config_defaults().tui),
        false,
    );
    assert_eq!(boxes.bodies[midi], [Row::line("marked")]);
}

#[test]
fn a_midi_boxs_strip_follows_the_octave_keys() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let midi = role_of(&model, crate::graph::Role::Midi);
    let mut boxes = Boxes::new(&model.topology);
    boxes.listen(&model.topology, &[vec!["KeyStep".to_string()]], 1);
    let pressed = crate::input::midi::Pressed::new(1);
    let look = Look::new(&crate::script::config_defaults().tui);
    boxes.press(&pressed, 0, &model.names, &look, false);
    let unmoved = boxes.bodies[midi].clone();
    boxes.press(&pressed, 1, &model.names, &look, false);
    let strip = super::strip::rows(0, 5, &look).to_vec();
    assert_eq!(
        boxes.bodies[midi][..5],
        [
            vec![Row::line("KeyStep")],
            vec![super::strip::labels(5, &model.names)],
            strip,
        ]
        .concat()
    );
    boxes.press(&pressed, 0, &model.names, &look, false);
    assert_eq!(boxes.bodies[midi], unmoved);
}

#[test]
fn a_strips_labels_name_its_first_two_cs_over_their_keys() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    for (octave, low) in [(4, 60), (-1, 0), (7, 96)] {
        let label = super::strip::labels(octave, names).key;
        let (left, right) = label.split_at(label.char_indices().nth(12).unwrap().0);
        assert_eq!(left.trim_end(), names.name(low).unwrap(), "{octave}");
        assert_eq!(right, names.name(low + 12).unwrap(), "{octave}");
    }
}

fn midi_voiced(voices: usize) -> String {
    format!(
        r#"
        local v = daw.instrument({{ voice_count = {voices} }})
        local midi = daw.input.midi()
        midi:connect(v)
        return daw.scene({{ input = {{ midi }} }})
        "#
    )
}

#[test]
fn a_midi_box_lists_as_many_note_rows_as_voices_up_to_the_setting() {
    for (voices, cap, rows) in [(1, 4, 1), (2, 4, 2), (32, 4, 4), (32, 16, 16), (8, 16, 8)] {
        let (_, _, model) = screen_hits(&midi_voiced(voices), false, |_| {});
        let midi = role_of(&model, crate::graph::Role::Midi);
        assert_eq!(model.topology.nodes[midi].voices, voices);
        let bodies = bodies(&model, &model.glance(), cap);
        // the device, the strip's labels, its three rows, then the notes
        assert_eq!(bodies[midi].len(), rows + 5, "{voices} {cap}");
    }
}

#[test]
fn a_midi_box_draws_its_labels_and_strip_over_its_notes() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let midi = role_of(&model, crate::graph::Role::Midi);
    let look = Look::new(&crate::script::config_defaults().tui);
    let rows = model.topology.nodes[midi].voices.min(4);
    let mut silent = vec![pair("note", "—")];
    silent.resize(rows, Row::default());
    let want = [
        super::draw::midi_rows(&[], 1),
        vec![super::strip::labels(4, &model.names)],
        super::strip::rows(0, 4, &look).to_vec(),
        silent,
    ]
    .concat();
    assert_eq!(bodies(&model, &model.glance(), 4)[midi], want);
}

#[test]
fn a_midi_box_lists_degrees_when_set() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let names = &model.names;
    let held = midi_holding(&[62], 1);
    assert_eq!(
        held_rows(&held, names, 1, true),
        [pair("note", names.degree(62).unwrap())]
    );
    assert_eq!(
        held_rows(&held, names, 1, false),
        [pair("note", names.name(62).unwrap())]
    );
}

#[test]
fn the_keyboard_box_draws_its_layout_under_gate_and_octave() {
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
        crate::session::tests::mode::press(model, 'a');
        crate::session::tests::mode::press(model, 'g');
    });
    let keyboard = role_of(&model, crate::graph::Role::Keyboard);
    let area = hits.nodes[keyboard].rect();
    let names = &model.names;
    let held = model.glance().held;
    let line = |dy: u16| cells(&buffer, area.y + dy, area.x, area.right());
    let inner = usize::from(area.width) - 4;
    let row = |key: &str, value: &str| {
        let gap = inner - key.chars().count() - value.chars().count();
        format!("│ {key}{}{value} │", " ".repeat(gap))
    };
    assert_eq!(line(1), row("gate", "release"));
    assert_eq!(
        line(2),
        row("oct", &format!("{:+}", model.glance().octave.0))
    );
    let layout = super::help::layout(model.keyboard.keymap()).len() as u16;
    let body: String = (3..3 + layout).map(line).collect();
    for &(_, note) in &held.notes[..held.len] {
        assert!(body.contains(names.letter(note).unwrap()), "{body}");
    }
    assert_eq!(area.height, 2 + 2 + layout);
}

#[test]
fn the_scene_picker_is_the_graph_panes_title_over_a_blank_row() {
    for zoomed in [false, true] {
        let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, true, |model| {
            model.ui.zoomed = zoomed;
        });
        let (bar, main) = (hits.bar.rect(), hits.graph.rect());
        // no box of its own: it lies on the pane's top border
        assert_eq!(bar.height, 1, "{zoomed}");
        assert_eq!((bar.y, main.y), (buffer.area.y, buffer.area.y), "{zoomed}");
        assert_eq!(main.intersection(bar), bar, "{zoomed}");
        // `screen_in` names the scene, and lists others to switch to
        assert_eq!(
            cells(&buffer, bar.y, bar.x, bar.right()).trim(),
            scene_bar("default", true).to_string(),
            "{zoomed}"
        );
        // a blank row under it before any node
        let mut nodes = hits.nodes.iter().map(Area::rect);
        assert!(
            nodes.all(|node| node.is_empty() || node.y > bar.bottom()),
            "{zoomed}"
        );
    }
}

#[test]
fn a_click_on_the_scene_title_opens_the_menu() {
    let (_, hits, _) = screen_hits(DEFAULT_SCENE, true, |_| {});
    let click = Read::Click { column: 5, row: 0 };
    let (_, glance) = glanced(Script(vec![Ok(vec![click])]), &hits);
    assert_eq!(glance.ui.overlay, Overlay::Menu);
    // off the title, the same border row does not
    let click = Read::Click { column: 40, row: 0 };
    let (_, glance) = glanced(Script(vec![Ok(vec![click])]), &hits);
    assert_ne!(glance.ui.overlay, Overlay::Menu);
}

#[test]
fn the_open_menu_drops_from_the_title_over_the_graph() {
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
        model.ui.menu = Menu {
            count: 2,
            current: Some(0),
            ..Menu::default()
        };
        model.ui.overlay = Overlay::Menu;
    });
    assert_eq!(hits.menu.rect(), Rect::new(0, 1, 12, 4));
    assert_eq!(cell_of(&buffer, "▸ default"), (1, 2));
    assert_eq!(cell_of(&buffer, "  lick"), (1, 3));
    let (_, hits, _) = screen_hits(DEFAULT_SCENE, false, |_| {});
    assert_eq!(hits.menu.rect(), Rect::default());
}

#[test]
fn the_scene_bar_names_the_scene_and_marks_a_choice() {
    assert_eq!(scene_bar("lick", true).to_string(), "lick ▾");
    assert_eq!(scene_bar("default", false).to_string(), "default");
}

#[test]
fn the_scene_menu_drops_from_the_bar_marking_the_playing_scene_and_cursor() {
    let look = Look::new(&crate::script::config_defaults().tui);
    let menu = Menu {
        count: 3,
        current: Some(2),
        cursor: 0,
        chosen: None,
        rows: 0,
    };
    let names = ["default", "drone", "lick"].map(String::from);
    let buffer = drawn_buffer(30, 8, |frame| {
        scene_menu(frame, Rect::new(1, 1, 28, 1), &names, &menu, &look);
    });
    let text = text_of(&buffer);
    let rows: Vec<&str> = text.lines().collect();
    // flush with the bar's left border, a cell of padding after the name
    assert_eq!(rows[2].trim_end(), "┌──────────┐");
    assert_eq!(rows[3].trim_end(), "│  default │");
    assert_eq!(rows[5].trim_end(), "│▸ lick    │");
    for x in 1..10 {
        assert_eq!(buffer[(x, 3)].fg, look.color.navigate, "{x}");
        assert!(buffer[(x, 3)].modifier.contains(Modifier::REVERSED), "{x}");
    }
    for x in 1..7 {
        assert_eq!(buffer[(x, 5)].fg, look.color.navigate, "{x}");
        assert!(!buffer[(x, 5)].modifier.contains(Modifier::REVERSED), "{x}");
    }
    let green = (0..30)
        .flat_map(|x| (0..8).map(move |y| (x, y)))
        .any(|cell| buffer[cell].fg == look.color.instrument);
    assert!(!green);
}

/// The scene box across the top, and the menu dropped from it, as drawn.
fn box_and_menu() -> Hits {
    let hits = Hits::default();
    hits.bar.set(Rect::new(0, 0, 40, 3));
    hits.menu.set(Rect::new(0, 2, 11, 5));
    hits
}

#[test]
fn a_click_on_the_box_opens_the_menu_and_one_on_a_scene_switches() {
    let hits = box_and_menu();
    let click = |column, row| Read::Click { column, row };
    // the menu's rows are 3, 4 and 5; the last is the third scene
    let script = Script(vec![Ok(vec![click(20, 1), click(4, 5)])]);
    let (read, glance) = glanced(script, &hits);
    // the loop stopped for the switch, not for the script running out
    assert!(read.is_ok());
    assert_ne!(glance.ui.overlay, Overlay::Menu);
    assert_eq!(glance.ui.menu.chosen, Some(2));
}

#[test]
fn a_click_off_the_menu_shuts_it_and_one_on_its_border_does_nothing() {
    let hits = box_and_menu();
    let click = |column, row| Read::Click { column, row };
    let script = Script(vec![
        Ok(vec![click(20, 1), click(0, 2)]),
        Ok(vec![click(30, 20)]),
    ]);
    let (read, glance) = glanced(script, &hits);
    assert!(read.is_err(), "the script ran out without a switch");
    assert_ne!(glance.ui.overlay, Overlay::Menu);
    assert_eq!(glance.ui.menu.chosen, None);
}

#[test]
fn a_click_off_the_open_menu_reaches_nothing_under_it() {
    let hits = Hits::new(2);
    hits.bar.set(Rect::new(0, 0, 40, 3));
    hits.menu.set(Rect::new(0, 2, 11, 5));
    hits.nodes[1].set(Rect::new(30, 10, 6, 3));
    let click = |column, row| Read::Click { column, row };
    let script = Script(vec![Ok(vec![click(20, 1), click(31, 11)])]);
    let (_, glance) = glanced(script, &hits);
    assert_ne!(glance.ui.overlay, Overlay::Menu);
    assert_ne!(glance.ui.node, 1);
}

#[test]
fn a_click_elsewhere_with_the_menu_shut_does_nothing() {
    let hits = box_and_menu();
    let script = Script(vec![Ok(vec![Read::Click { column: 4, row: 5 }])]);
    let (read, glance) = glanced(script, &hits);
    assert!(read.is_err());
    assert_ne!(glance.ui.overlay, Overlay::Menu);
}

#[test]
fn a_click_lands_on_the_scene_drawn_when_the_menu_scrolled() {
    let hits = Hits::default();
    // one row between the borders, so the cursor's scene is the one shown
    hits.menu.set(Rect::new(0, 2, 11, 3));
    hits.menu_first.store(2, Ordering::Relaxed);
    assert_eq!(hits.target(4, 3), Target::Scene(2));
    // its border is the menu, off its entries
    assert_eq!(hits.target(0, 3), Target::Menu);
}

#[test]
fn the_sum_counts_what_it_mixes() {
    let model = crate::session::tests::mode::started(
        DEFAULT_SCENE,
        true,
        crate::input::keyboard::Gating::Held,
        &crate::script::config_defaults().tui,
        crate::session::Persisted::first(&crate::script::config_defaults().tui, Severity::Info),
    );
    let glance = model.glance();
    let bodies = bodies(&model, &glance, 4);
    let sum = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == crate::graph::Role::Sum)
        .unwrap();
    assert_eq!(bodies[sum], [Row::line("2 in")]);
}

#[test]
fn a_filter_lists_its_settings_a_row_each_and_leaves_out_what_it_lacks() {
    let filter = |kind, cutoff, resonance, gain| FilterReport {
        kind,
        cutoff,
        resonance,
        gain,
        diagnostics: Vec::new(),
    };
    assert_eq!(
        filter_rows(&filter("lowpass", 1234.0, Some(0.7), None)),
        [pair("cutoff", "1.2 kHz"), pair("res", "0.70")]
    );
    assert_eq!(
        filter_rows(&filter("highpass", 80.0, Some(0.0), None)),
        [pair("cutoff", "80 Hz"), pair("res", "0.00")]
    );
    // a shelf has no resonance, and a gain in signed dB
    assert_eq!(
        filter_rows(&filter("low_shelf", 250.0, None, Some(6.0))),
        [pair("cutoff", "250 Hz"), pair("gain", "+6.0 dB")]
    );
    assert_eq!(
        filter_rows(&filter("high_shelf", 4000.0, None, Some(-3.25))),
        [pair("cutoff", "4.0 kHz"), pair("gain", "-3.2 dB")]
    );
}

#[test]
fn the_filter_node_is_titled_by_its_kind_over_its_rows() {
    let (buffer, hits, _) = screen_hits(A_LOWPASS_NAMING_BOTH_ITS_SETTINGS, false, |_| {});
    let (x, y) = cell_of(&buffer, "┌ lowpass ");
    let node = hits
        .nodes
        .iter()
        .map(Area::rect)
        .find(|area| (area.x, area.y) == (x, y))
        .unwrap();
    let line = |dy: u16| cells(&buffer, node.y + dy, node.x, node.right());
    assert_eq!(line(1), "│ cutoff  1.0 kHz │");
    assert_eq!(line(2), format!("│ res{}0.00 │", " ".repeat(8)));
    assert_eq!(node.height, 4);
}

#[test]
fn every_filter_kind_titles_its_node_in_words() {
    let kinds = [
        ("lowpass", "lowpass"),
        ("highpass", "highpass"),
        ("bandpass", "bandpass"),
        ("notch", "notch"),
        ("bell", "bell"),
        ("low_shelf", "low shelf"),
        ("high_shelf", "high shelf"),
    ];
    for (constructor, title) in kinds {
        let source =
            DEFAULT_SCENE.replace("daw.filter.lowpass(", &format!("daw.filter.{constructor}("));
        let (_, _, model) = screen_hits(&source, false, |_| {});
        let filter = role_of(&model, crate::graph::Role::Filter);
        assert_eq!(model.topology.nodes[filter].label, title, "{constructor}");
        let bodies = bodies(&model, &model.glance(), 4);
        let gain = bodies[filter].iter().any(|row| row.key == "gain");
        assert_eq!(
            gain,
            matches!(constructor, "bell" | "low_shelf" | "high_shelf"),
            "{constructor}"
        );
    }
}

#[test]
fn the_footer_is_the_lowest_panes_bottom_border() {
    for (diagnostics, zoomed) in [(true, false), (false, false), (false, true)] {
        let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, diagnostics, |model| {
            navigate(model);
            model.ui.zoomed = zoomed;
        });
        let at = format!("diagnostics {diagnostics} zoomed {zoomed}");
        // 120 by 60: the last row is the border
        let bottom = cells(&buffer, 59, 0, 120);
        assert!(bottom.starts_with("└─ NAVIGATE ─"), "{at}: {bottom}");
        assert!(
            bottom.ends_with(" 60 fps  ⚠ 0  × 0  diagnostics ─┘"),
            "{at}: {bottom}"
        );
        match diagnostics {
            true => assert_eq!(hits.log.rect().bottom(), 59, "{at}"),
            false => assert_eq!(hits.graph.rect().bottom(), 60, "{at}"),
        }
    }
}

#[test]
fn the_instrument_tab_sits_on_the_border_in_its_color() {
    let (buffer, _, model) = screen_hits(DEFAULT_SCENE, false, |model| {
        model.ui.mode = Mode::Instrument;
    });
    let voice = role_of(&model, crate::graph::Role::Instrument(0));
    let label = &model.topology.nodes[voice].label;
    let tab = format!("└─ INSTRUMENT · {label} ─");
    let width = tab.chars().count() as u16;
    assert_eq!(cells(&buffer, 59, 0, width), tab);
    let look = Look::new(&crate::script::config_defaults().tui);
    assert_eq!(buffer[(3, 59)].fg, look.color.instrument);
}

#[test]
fn the_focused_scene_title_draws_in_the_selection_color() {
    let look = Look::new(&crate::script::config_defaults().tui);
    for mode in [Mode::Navigate, Mode::Instrument] {
        let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
            model.ui.mode = mode;
            model.ui.focus = Focus::Scene;
        });
        let title = hits.bar.rect();
        for x in title.left()..title.right() {
            let cell = &buffer[(x, 0)];
            assert_eq!(cell.fg, look.color.navigate, "{mode:?} {x}");
            assert!(cell.modifier.contains(Modifier::REVERSED), "{mode:?} {x}");
        }
    }
    let (buffer, _, _) = screen_hits(DEFAULT_SCENE, false, |_| {});
    assert!(!buffer[(2, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn every_border_takes_the_instrument_color_while_playing() {
    let mut config = fixture();
    // no other role's, so a cell in it took it from the mode
    config.colors.instrument = Color::Indexed(201);
    let look = Look::new(&config);
    // the box drawing block
    let line = |symbol: &str| {
        let lines = '\u{2500}'..='\u{257f}';
        !symbol.is_empty() && symbol.chars().all(|ch| lines.contains(&ch))
    };
    for diagnostics in [true, false] {
        for zoomed in [false, true] {
            for (mode, color) in [
                (Mode::Instrument, look.color.instrument),
                (Mode::Navigate, Color::Reset),
            ] {
                let adjust = |model: &mut crate::session::Model| {
                    model.ui.mode = mode;
                    model.ui.zoomed = zoomed;
                };
                let (buffer, hits, _) = screen_in(
                    &config,
                    DEFAULT_SCENE,
                    diagnostics,
                    false,
                    (120, 60),
                    adjust,
                    |_| {},
                );
                let at = format!("{mode:?} diagnostics {diagnostics} zoomed {zoomed}");
                let area = buffer.area;
                // each pane's borders: the screen's edges, and where panes meet
                let mut rows = vec![area.y, area.bottom() - 1, hits.graph.rect().bottom() - 1];
                if diagnostics {
                    rows.push(hits.log.rect().y);
                }
                let across = rows
                    .iter()
                    .flat_map(|&y| (area.x..area.right()).map(move |x| (x, y)));
                let down = [area.x, area.right() - 1]
                    .into_iter()
                    .flat_map(|x| (area.y..area.bottom()).map(move |y| (x, y)));
                let mut lines = 0;
                for cell in across.chain(down) {
                    if line(buffer[cell].symbol()) {
                        assert_eq!(buffer[cell].fg, color, "{at} {cell:?}");
                        lines += 1;
                    }
                }
                assert!(lines > 0, "{at}");
                // the words on the borders keep their own ink
                let mut words = vec![Slot::Diagnostics, Slot::FooterWarn, Slot::FooterError];
                if diagnostics {
                    words.extend([Slot::DiagnosticsTitle, Slot::Verbosity]);
                }
                for slot in words {
                    let word = hits.key(slot).rect();
                    assert!(!word.is_empty(), "{at} {slot:?}");
                    for x in word.x..word.right() {
                        let ink = buffer[(x, word.y)].fg;
                        assert_ne!(ink, look.color.instrument, "{at} {slot:?} {x}");
                    }
                }
            }
        }
    }
}

fn bottom_of(buffer: &Buffer, hits: &Hits, i: usize) -> (String, u16, u16) {
    let area = hits.nodes[i].rect();
    let y = area.bottom() - 1;
    (cells(buffer, y, area.x, area.right()), area.right(), y)
}

#[test]
fn the_focused_voice_says_its_words_on_its_bottom_border() {
    let look = Look::new(&crate::script::config_defaults().tui);
    for (mode, key, border) in [
        (Mode::Navigate, shortcut(), look.color.navigate),
        (Mode::Instrument, Color::Reset, look.color.instrument),
    ] {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            model.ui.mode = mode;
        });
        let node = hits.nodes[model.ui.node].rect();
        let y = node.bottom() - 1;
        let (left, right) = (hits.key(Slot::Enter).rect(), hits.key(Slot::Zoom).rect());
        assert!(!left.is_empty() && !right.is_empty(), "{mode:?}");
        assert_eq!((left.y, right.y), (y, y), "{mode:?}");
        // one after the other, between the corners
        assert!(node.x < left.x && left.right() <= right.x, "{mode:?}");
        assert!(right.right() < node.right(), "{mode:?}");
        // the zoom key colored in NAVIGATE, the rest of its word plain
        let zoom = model.keyboard.keymap().navigate.zoom[0].name();
        let at = (right.x..right.right()).find(|&x| buffer[(x, y)].symbol() == zoom);
        let at = at.unwrap();
        for x in right.x..right.right() {
            let want = if x == at { key } else { Color::Reset };
            assert_eq!(buffer[(x, y)].fg, want, "{mode:?} {x}");
        }
        // the border still in the mode's
        for x in [node.x, node.right() - 1] {
            assert_eq!(buffer[(x, y)].fg, border, "{mode:?} {x}");
        }
    }
}

const A_KEYBOARD_INTO_A_VOICE_BESIDE_AN_UNCONNECTED_MIDI_INPUT: &str = include_str!(
    "../../../tests/lua/cases/a_keyboard_into_a_voice_beside_an_unconnected_midi_input.lua"
);

#[test]
fn a_connected_keyboard_says_instrument_and_an_idle_pad_does_not() {
    for (role, says) in [
        (crate::graph::Role::Keyboard, true),
        (crate::graph::Role::Midi, false),
    ] {
        let source = A_KEYBOARD_INTO_A_VOICE_BESIDE_AN_UNCONNECTED_MIDI_INPUT;
        let (_, hits, model) = screen_hits(source, false, |model| {
            navigate(model);
            model.ui.node = role_of(model, role);
        });
        let node = hits.nodes[model.ui.node].rect();
        let word = hits.key(Slot::Enter).rect();
        assert_eq!(!word.is_empty(), says, "{role:?}");
        if says {
            assert_eq!(word.y, node.bottom() - 1);
            assert_eq!(node.intersection(word), word);
            assert_eq!(hits.target(word.x, word.y), Target::Mode);
        }
    }
}

#[test]
fn an_unselected_node_keeps_a_plain_bottom_border() {
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, navigate);
    let others: Vec<_> = (0..hits.nodes.len())
        .filter(|&i| i != model.ui.node)
        .collect();
    assert!(!others.is_empty());
    for i in others {
        let (row, _, _) = bottom_of(&buffer, &hits, i);
        assert!(!row.contains("zoom"), "{row}");
    }
}

#[test]
fn no_node_says_zoom_while_the_log_or_the_title_has_focus() {
    for adjust in [
        |model: &mut crate::session::Model| {
            navigate(model);
            model.ui.focus = Focus::Log;
        },
        |model: &mut crate::session::Model| {
            navigate(model);
            model.ui.focus = Focus::Scene;
        },
    ] {
        let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, true, adjust);
        for i in 0..hits.nodes.len() {
            let (row, _, _) = bottom_of(&buffer, &hits, i);
            assert!(!row.contains("zoom"), "{row}");
        }
    }
}

#[test]
fn the_zoomed_window_says_unzoom_on_its_bottom_border() {
    let look = the_look();
    for mode in [Mode::Navigate, Mode::Instrument] {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            model.ui.mode = mode;
            model.ui.zoomed = true;
            showing(model, NO_HISTORY);
        });
        let said = |zoomed| {
            let keymap = model.keyboard.keymap();
            let border = words(keymap, mode, zoomed, true, true, &look);
            let [full, _] = border.right.unwrap();
            full.to_string()
        };
        assert_ne!(said(true), said(false), "{mode:?}");
        // the window is wide enough for the word in full
        let zoom = hits.key(Slot::Zoom).rect();
        assert_eq!(text_in(&buffer, zoom), said(true), "{mode:?}");
        // the peak history is hidden, and its key shares the border
        let key = hits.key(Slot::PeakHistory).rect();
        assert!(!key.is_empty(), "{mode:?}");
        assert_eq!(key.y, zoom.y, "{mode:?}");
        assert_eq!(
            hits.target(key.x, key.y),
            Target::Word(Action::Toggle(Monitor::PeakHistory)),
            "{mode:?}"
        );
    }
}

#[test]
fn the_word_follows_the_zoom_binding() {
    for (key, at) in [("b", 9), ("x", 9)] {
        let source = DEFAULT_SCENE.replace(
            "keyboard({",
            &format!("keyboard({{ navigate = {{ zoom = {{ \"{key}\" }} }},"),
        );
        let (buffer, hits, model) = screen_hits(&source, false, navigate);
        let (row, right, y) = bottom_of(&buffer, &hits, model.ui.node);
        assert!(row.ends_with(" zoom ─┘"), "{row}");
        assert_eq!(buffer[(right - at, y)].symbol(), key);
        assert_eq!(buffer[(right - at, y)].fg, shortcut());
    }
}

/// qwerty's keys.
fn stock() -> Keymap {
    screen_hits(DEFAULT_SCENE, false, |_| {})
        .2
        .keyboard
        .keymap()
        .clone()
}

fn the_look() -> Look {
    Look::new(&crate::script::config_defaults().tui)
}

fn bordered(words: &crate::view::node::Words, width: u16) -> Buffer {
    use ratatui::widgets::Widget;
    let area = Rect::new(0, 0, width, 3);
    let mut buffer = Buffer::empty(area);
    crate::view::node::Node {
        title: "",
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body: &[],
        monitors: &[],
        hidden: &[],
        keys: &[None; Monitor::COUNT],
        badge: Style::new(),
        tinies: &[crate::view::monitor::tuner_tiny(None, None); Monitor::COUNT],
        spectrum: 0,
        large: false,
        cut: Default::default(),
        words: Some(words),
        overflow: "",
    }
    .render(area, &mut buffer);
    buffer
}

fn border_row(words: &crate::view::node::Words, width: u16) -> (String, Buffer) {
    let buffer = bordered(words, width);
    (cells(&buffer, 2, 0, width), buffer)
}

fn plain(width: u16) -> String {
    format!("└{}┘", dashes(usize::from(width) - 2))
}

#[test]
fn a_voice_in_navigate_says_instrument_and_zoom_then_their_keys() {
    let look = the_look();
    let keymap = stock();
    let words = words(&keymap, Mode::Navigate, false, true, true, &look);
    let enter = keymap.navigate.instrument[0].name();
    let zoom = keymap.navigate.zoom[0].name();
    let green = crate::view::look::shortcut(look.color.instrument);
    let pairs = [
        (words.left.as_ref().unwrap(), enter, green),
        (
            words.right.as_ref().unwrap(),
            zoom,
            look.key(Mode::Navigate),
        ),
    ];
    for ([full, short], key, style) in &pairs {
        assert_eq!(short.to_string().trim(), key);
        assert_ne!(full, short, "{key}");
        // only the key is styled, the same in either form
        for form in [full, short] {
            let styled: Vec<&Span> = (form.spans.iter())
                .filter(|span| span.style != Style::new())
                .collect();
            assert_eq!(styled, [&Span::styled(key.clone(), *style)], "{key}");
        }
    }
    // both in full while they fit, then both as keys, then neither
    let (left, right) = (pairs[0].0, pairs[1].0);
    let says = |width: u16, form: usize| {
        let row = border_row(&words, width).0;
        [left, right].map(|word| row.contains(&word[form].to_string()))
    };
    let least = |form: usize| (4..80).find(|&width| says(width, form)[0]).unwrap();
    let (full, short) = (least(0), least(1));
    assert!(short < full);
    assert_eq!(says(full, 0), [true, true]);
    assert_eq!(says(full - 1, 0), [false, false]);
    assert_eq!(says(full - 1, 1), [true, true]);
    assert_eq!(says(short, 1), [true, true]);
    assert_eq!(border_row(&words, short - 1).0, plain(short - 1));
}

#[test]
fn a_voice_in_instrument_says_esc_and_zoom_then_esc_and_a_key() {
    let look = the_look();
    let words = words(&stock(), Mode::Instrument, false, true, true, &look);
    let (row, buffer) = border_row(&words, 16);
    assert_eq!(row, "└─ esc ─ zoom ─┘");
    for x in 3..6 {
        assert_eq!(buffer[(x, 2)].fg, look.color.navigate);
    }
    let (row, _) = border_row(&words, 15);
    assert_eq!(row, format!("└─ esc {} z ─┘", dashes(3)));
    let (row, buffer) = border_row(&words, 13);
    assert_eq!(row, "└─ esc ─ z ─┘");
    assert_eq!(buffer[(3, 2)].fg, look.color.navigate);
    assert_eq!(border_row(&words, 12).0, plain(12));
}

#[test]
fn a_node_that_is_no_voice_says_only_zoom_then_its_key() {
    let look = the_look();
    for mode in [Mode::Navigate, Mode::Instrument] {
        let words = words(&stock(), mode, false, false, true, &look);
        assert_eq!(border_row(&words, 10).0, "└─ zoom ─┘");
        assert_eq!(border_row(&words, 9).0, format!("└{} z ─┘", dashes(3)));
        assert_eq!(border_row(&words, 7).0, "└─ z ─┘");
        assert_eq!(border_row(&words, 6).0, plain(6));
    }
}

#[test]
fn the_zoomed_voice_says_instrument_and_unzoom() {
    let look = the_look();
    let keymap = stock();
    let said = |zoomed| words(&keymap, Mode::Navigate, zoomed, true, true, &look);
    let (shut, open) = (said(false), said(true));
    let [zoom, zoom_key] = shut.right.unwrap();
    let [unzoom, unzoom_key] = open.right.unwrap();
    // another word for the same key
    assert_ne!(zoom, unzoom);
    assert_eq!(zoom_key, unzoom_key);
    assert!(shut.left.is_some());
    assert_eq!(shut.left, open.left);
}

#[test]
fn the_left_word_follows_instrument_and_stop() {
    let look = the_look();
    let bound = |keyboard: &str| {
        let scene = crate::script::tests::with_keyboard(keyboard).unwrap();
        scene.keymap
    };
    let green = crate::view::look::shortcut(look.color.instrument);
    // a key that is no letter of the word, then one that may be
    let outside =
        r#"daw.input.keyboard({ stop = { "backspace" }, navigate = { instrument = { "b" } } })"#;
    let inside = r#"daw.input.keyboard({ navigate = { instrument = { "n" } } })"#;
    for (keyboard, key) in [(outside, Key::Char('b')), (inside, Key::Char('n'))] {
        let keymap = bound(keyboard);
        assert_eq!(keymap.navigate.instrument, [key]);
        let navigate = words(&keymap, Mode::Navigate, false, true, true, &look);
        let [full, short] = navigate.left.unwrap();
        assert!(
            full.spans.contains(&Span::styled(key.name(), green)),
            "{key:?}"
        );
        assert_eq!(short.to_string().trim(), key.name(), "{key:?}");
    }
    let keymap = bound(outside);
    assert_eq!(keymap.stop, [Key::Backspace]);
    let playing = words(&keymap, Mode::Instrument, false, true, true, &look);
    let [full, short] = playing.left.unwrap();
    assert_eq!(full.to_string().trim(), Key::Backspace.name());
    assert_eq!(short, full);
}

#[test]
fn a_node_without_a_tap_offers_the_zoom_downstream() {
    for role in [
        crate::graph::Role::Keyboard,
        crate::graph::Role::Sum,
        crate::graph::Role::Filter,
    ] {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            navigate(model);
            model.ui.node = model
                .topology
                .nodes
                .iter()
                .position(|node| node.role == role)
                .unwrap();
        });
        let (row, _, _) = bottom_of(&buffer, &hits, model.ui.node);
        assert!(
            row.contains("zoom") || row.contains(" z "),
            "{role:?}: {row}"
        );
    }
}

#[test]
fn taps_first_tune_on_staggered_frames() {
    let mut config = tuner_config();
    let interval = Duration::from_millis(100);
    config.monitor_tuner_interval = interval;
    let mut taps = output_taps(3, &config);
    let a4 = tone(440.0);
    let frame = |taps: &mut Vec<Tap>, dt: Duration| {
        for tap in taps.iter_mut() {
            tap.update(
                [false, false, false, false, true],
                &a4,
                48000.0,
                &Scope::new(1.0),
                &equal(),
                dt,
            )
            .unwrap();
        }
        taps.iter()
            .map(|tap| tap.reading().is_some())
            .collect::<Vec<_>>()
    };
    let step = interval / 3;
    assert_eq!(
        frame(&mut taps, Duration::from_millis(1)),
        [true, false, false]
    );
    assert_eq!(frame(&mut taps, step), [true, true, false]);
    assert_eq!(frame(&mut taps, step), [true, true, true]);
}

fn bodies(model: &crate::session::Model, glance: &Glance, notes: usize) -> Vec<Vec<Row>> {
    let look = Look::new(&crate::script::config_defaults().tui);
    let keymap = model.keyboard.keymap();
    let mut boxes = Boxes::new(&model.topology);
    boxes.key(&model.topology, glance, &model.names, keymap, &look, false);
    let inputs = model.topology.nodes.iter();
    let inputs = inputs.filter(|node| node.role == crate::graph::Role::Midi);
    boxes.listen(&model.topology, &vec![Vec::new(); inputs.count()], notes);
    boxes.press(
        &crate::input::midi::Pressed::new(0),
        0,
        &model.names,
        &Look::new(&crate::script::config_defaults().tui),
        false,
    );
    boxes.bodies
}

#[test]
fn fixed_rows_build_once_and_a_keyboards_only_for_a_new_glance() {
    let (_, _, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let keyboard = role_of(&model, crate::graph::Role::Keyboard);
    let sum = role_of(&model, crate::graph::Role::Sum);
    let mut boxes = Boxes::new(&model.topology);
    assert!(boxes.bodies[keyboard].is_empty());
    assert!(!boxes.bodies[sum].is_empty());
    let marked = vec![Row::line("marked")];
    boxes.bodies[sum] = marked.clone();
    let mut glance = model.glance();
    let keymap = model.keyboard.keymap();
    let look = Look::new(&crate::script::config_defaults().tui);
    boxes.key(&model.topology, &glance, &model.names, keymap, &look, false);
    let keyed = boxes.bodies[keyboard].clone();
    assert_eq!(
        keyed,
        keyboard_rows(&glance, &model.names, keymap, &look, false)
    );
    // the same glance again rebuilds nothing
    boxes.bodies[keyboard] = marked.clone();
    boxes.key(&model.topology, &glance, &model.names, keymap, &look, false);
    assert_eq!(boxes.bodies[keyboard], marked);
    // a new one rebuilds the keyboard's rows alone
    glance.octave.0 += 1;
    boxes.key(&model.topology, &glance, &model.names, keymap, &look, false);
    assert_eq!(
        boxes.bodies[keyboard],
        keyboard_rows(&glance, &model.names, keymap, &look, false)
    );
    assert_ne!(boxes.bodies[keyboard], keyed);
    assert_eq!(boxes.bodies[sum], marked);
}

#[test]
fn each_monitor_draws_from_its_own_slot() {
    let config = crate::script::config_defaults().tui;
    let look = Look::new(&config);
    let mut tap = output_taps(1, &config).remove(0);
    tap.wave = vec![0.25; 8];
    tap.meter.update(0.5, Duration::ZERO);
    let tinies = super::draw::tinies(Some(&tap), &NO_NAMES, &config, &look, false);
    assert_eq!(
        tinies[Monitor::Oscilloscope as usize],
        Tiny::Scope {
            wave: &tap.wave,
            trace: look.color.scope_active,
            grid: look.color.scope_grid,
        }
    );
    assert_eq!(
        tinies[Monitor::Spectrum as usize],
        Tiny::Spectrum {
            amplitudes: tap.transform.amplitudes(),
            floor_db: config.spectrum_floor_db,
            bars: look.color.spectrum_active,
            floor: look.color.spectrum_floor,
        }
    );
    assert_eq!(
        tinies[Monitor::Peak as usize],
        Tiny::Peak {
            level: tap.meter.level(),
            clipped: tap.clipped,
            quiet: look.color.peak_floor,
            ink: look.color.peak_active,
            warn: look.color.peak_warn,
            warn_at: crate::view::meter::scale(
                10f32.powf(config.monitor_peak_warn_db / 20.0),
                config.meter_floor_db
            ),
            clip: look.color.peak_clip,
        }
    );
    assert!(matches!(
        tinies[Monitor::Tuner as usize],
        Tiny::Tuner { reading: None, .. }
    ));
    let muted = super::draw::tinies(Some(&tap), &NO_NAMES, &config, &look, true);
    assert!(matches!(
        muted[Monitor::Oscilloscope as usize],
        Tiny::Scope { trace, .. } if trace == look.color.scope_muted
    ));
    assert!(matches!(
        muted[Monitor::Spectrum as usize],
        Tiny::Spectrum { bars, floor, .. }
            if bars == look.color.spectrum_muted && floor == look.color.spectrum_muted
    ));
    assert!(matches!(
        muted[Monitor::Peak as usize],
        Tiny::Peak { ink, .. } if ink == look.color.peak_muted
    ));
    let idle = super::draw::tinies(None, &NO_NAMES, &config, &look, false);
    assert_eq!(
        idle[Monitor::Oscilloscope as usize],
        Tiny::Scope {
            wave: &[],
            trace: look.color.scope_floor,
            grid: look.color.scope_grid,
        }
    );
    assert!(matches!(
        idle[Monitor::Peak as usize],
        Tiny::Peak {
            level: 0.0,
            clipped: false,
            ..
        }
    ));
}

fn footer_placed(
    mode: Mode,
    message: Option<(&str, Severity, bool)>,
    notice: Option<&str>,
) -> super::footer::Placed {
    let look = Look::new(&crate::script::config_defaults().tui);
    let area = Rect::new(0, 0, 67, 1);
    let mut buffer = Buffer::empty(area);
    Footer {
        mode,
        instrument: (mode == Mode::Instrument).then_some("morph"),
        message,
        counts: Counts { warn: 2, error: 1 },
        fps: (60, Style::new()),
        notice,
        config: None,
        diagnostics: Some(Key::Char('d')),
        look: &look,
    }
    .draw(area, &mut buffer)
}

#[test]
fn the_footer_says_where_its_tab_message_counts_and_key_went() {
    // `─ NAVIGATE ─ underrun ─…─ 60 fps  ⚠ 2  × 1  diagnostics ─`
    let placed = footer_placed(
        Mode::Navigate,
        Some(("underrun", Severity::Error, false)),
        None,
    );
    let row = |x, width| Rect::new(x, 0, width, 1);
    assert_eq!(
        placed,
        super::footer::Placed {
            tab: row(1, 10),
            message: Some((row(13, 8), Severity::Error)),
            warn: row(44, 3),
            error: row(49, 3),
            diagnostics: row(53, 13),
        }
    );
    // a notice in its place is not a message to open the log at
    let placed = footer_placed(
        Mode::Navigate,
        Some(("underrun", Severity::Warn, false)),
        Some("no"),
    );
    assert_eq!(placed.message, None);
}

/// Where a click on the first and last cell of `needle` on row `y` lands.
fn lands(buffer: &Buffer, hits: &Hits, y: u16, needle: &str) -> [Target; 2] {
    let row = cells(buffer, y, 0, buffer.area.width);
    let i = row
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} not on row {y}: {row}"));
    let x = u16::try_from(row[..i].chars().count()).unwrap();
    let last = x + u16::try_from(needle.chars().count()).unwrap() - 1;
    [hits.target(x, y), hits.target(last, y)]
}

/// The text drawn in `at`.
fn text_in(buffer: &Buffer, at: Rect) -> String {
    cells(buffer, at.y, at.x, at.right())
}

/// What a click on the first and last cell of `at` lands on.
fn ends(hits: &Hits, at: Rect) -> [Target; 2] {
    [hits.target(at.x, at.y), hits.target(at.right() - 1, at.y)]
}

/// The first reversed cell of row `y` and the one past its last: the
/// mode tab, on the footer's row.
fn reversed(buffer: &Buffer, y: u16) -> (u16, u16) {
    let lit: Vec<u16> = (buffer.area.x..buffer.area.right())
        .filter(|&x| buffer[(x, y)].modifier.contains(Modifier::REVERSED))
        .collect();
    (lit[0], lit[lit.len() - 1] + 1)
}

/// Whether `text` is one word, a pad cell each side of it.
fn padded_word(text: &str) -> bool {
    text == format!(" {} ", text.trim())
}

#[test]
fn every_drawn_key_word_lands_on_what_its_key_does() {
    let both = |target| [target, target];
    let look = the_look();
    // a slot's rect holds what its unit draws, and takes the click
    let said = |buffer: &Buffer, word: &Option<[Line; 2]>, at: Rect| {
        let drawn = text_in(buffer, at);
        let forms = word.as_ref().unwrap();
        forms.iter().any(|form| form.to_string() == drawn)
    };
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, true, navigate);
    let at = |slot: Slot| hits.key(slot).rect();
    let border = words(
        model.keyboard.keymap(),
        Mode::Navigate,
        false,
        true,
        true,
        &look,
    );
    assert!(said(&buffer, &border.left, at(Slot::Enter)));
    assert_eq!(ends(&hits, at(Slot::Enter)), both(Target::Mode));
    assert!(said(&buffer, &border.right, at(Slot::Zoom)));
    assert_eq!(
        ends(&hits, at(Slot::Zoom)),
        both(Target::Word(Action::Zoom))
    );
    let tab = at(Slot::Tab);
    assert_eq!((tab.x, tab.right()), reversed(&buffer, tab.y));
    assert_eq!(ends(&hits, tab), both(Target::Mode));
    for slot in [Slot::Diagnostics, Slot::DiagnosticsTitle] {
        assert!(padded_word(&text_in(&buffer, at(slot))), "{slot:?}");
        assert_eq!(
            ends(&hits, at(slot)),
            both(Target::Word(Action::Diagnostics)),
            "{slot:?}"
        );
    }
    // the level's word, up to the level the log shows
    let level = text_in(&buffer, at(Slot::Verbosity));
    let led = level.starts_with(' ') && !level.starts_with("  ");
    assert!(led && level.ends_with(' '), "{level}");
    let shown = Severity::Info.label();
    assert!(level.trim_end().ends_with(shown), "{level}");
    assert_eq!(
        ends(&hits, at(Slot::Verbosity)),
        both(Target::Word(Action::Verbosity))
    );
    // nothing logged: each count is its mark and a zero
    let marks = &look.marks;
    let counted = log_title(&Log::new(1, 1, Severity::Info), &look);
    for (footer, log, mark, color, severity) in [
        (
            Slot::FooterWarn,
            Slot::LogWarn,
            &marks.warning,
            look.color.log_warn,
            Severity::Warn,
        ),
        (
            Slot::FooterError,
            Slot::LogError,
            &marks.error,
            look.color.log_error,
            Severity::Error,
        ),
    ] {
        let [mark_span, number] = super::footer::count(mark, 0, color);
        let count = format!("{}{}", mark_span.content, number.content);
        assert_eq!(text_in(&buffer, at(footer)), count, "{severity:?}");
        assert_eq!(
            ends(&hits, at(footer)),
            both(Target::Count(severity)),
            "{severity:?}"
        );
        let spans = &counted.spans;
        let i = spans.iter().position(|span| span.content == mark.as_str());
        let i = i.unwrap();
        let count = format!("{}{}", spans[i].content, spans[i + 1].content);
        assert_eq!(text_in(&buffer, at(log)), count, "{severity:?}");
        assert_eq!(
            ends(&hits, at(log)),
            both(Target::Count(severity)),
            "{severity:?}"
        );
    }
    // INSTRUMENT: the voice's word is the stop key, and the tab leaves too
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let at = |slot: Slot| hits.key(slot).rect();
    let border = words(
        model.keyboard.keymap(),
        Mode::Instrument,
        false,
        true,
        true,
        &look,
    );
    assert!(said(&buffer, &border.left, at(Slot::Enter)));
    assert_eq!(ends(&hits, at(Slot::Enter)), both(Target::Mode));
    let tab = at(Slot::Tab);
    assert_eq!((tab.x, tab.right()), reversed(&buffer, tab.y));
    assert_eq!(ends(&hits, tab), both(Target::Mode));
    assert_eq!(at(Slot::Verbosity), Rect::default());
}

#[test]
fn a_zoomed_nodes_monitor_titles_toggle_their_monitors() {
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
        navigate(model);
        model.ui.zoomed = true;
        showing(model, NO_HISTORY);
    });
    for (name, monitor) in [
        ("oscilloscope", Monitor::Oscilloscope),
        ("spectrum", Monitor::Spectrum),
        ("peak", Monitor::Peak),
        ("tuner", Monitor::Tuner),
    ] {
        let (_, y) = cell_of(&buffer, name);
        let want = Target::Word(Action::Toggle(monitor));
        assert_eq!(lands(&buffer, &hits, y, name), [want, want], "{name}");
    }
}

#[test]
fn the_quit_prompts_y_and_n_answer_it_and_only_they_lie_over_the_rest() {
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
        model.ui.overlay = Overlay::Asking;
    });
    let (x, y) = cell_of(&buffer, "quit? (y/n)");
    assert_eq!(hits.target(x + 7, y), Target::Answer(true));
    assert_eq!(hits.target(x + 9, y), Target::Answer(false));
    assert_ne!(hits.target(x + 8, y), Target::Answer(true));
}

#[test]
fn no_node_draws_focused_while_the_title_or_the_log_has_focus() {
    let look = Look::new(&crate::script::config_defaults().tui);
    // the remembered node's top-left corner and its label's first cell
    let styles = |focus| {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, true, |model| {
            navigate(model);
            model.ui.focus = focus;
        });
        let area = hits.nodes[model.ui.node].rect();
        let top = cells(&buffer, area.y, area.x, area.right());
        let label = &model.topology.nodes[model.ui.node].label;
        let at = top[..top.find(label.as_str()).unwrap()].chars().count();
        let at = area.x + u16::try_from(at).unwrap();
        (
            buffer[(area.x, area.y)].style(),
            buffer[(at, area.y)].style(),
        )
    };
    for focus in [Focus::Scene, Focus::Log] {
        let (corner, label) = styles(focus);
        assert_ne!(corner.fg, Some(look.color.navigate), "{focus:?}");
        assert!(!label.add_modifier.contains(Modifier::REVERSED));
    }
    // back on the node, it draws focused again
    let (corner, label) = styles(Focus::Node);
    assert_eq!(corner.fg, Some(look.color.navigate));
    assert!(label.add_modifier.contains(Modifier::REVERSED));
    assert_eq!(label.fg, Some(look.color.navigate));
}

/// Where `word` starts inside `area` of `buffer`, when it is drawn there.
fn drawn_at(buffer: &Buffer, area: Rect, word: &str) -> Option<(u16, u16)> {
    (area.top()..area.bottom()).find_map(|y| {
        let row = cells(buffer, y, area.x, area.right());
        let x = row[..row.find(word)?].chars().count();
        Some((area.x + u16::try_from(x).unwrap(), y))
    })
}

/// Where `word` starts inside `area` of `buffer`.
fn word_in(buffer: &Buffer, area: Rect, word: &str) -> (u16, u16) {
    let at = drawn_at(buffer, area, word);
    at.unwrap_or_else(|| panic!("{word:?} not in {area:?}"))
}

#[test]
fn only_the_focused_nodes_monitor_letters_are_keys_and_take_clicks() {
    let (buffer, hits, model) =
        screen_sized(DEFAULT_SCENE, false, false, (160, 60), navigate, |_| {});
    let voice = model.ui.node;
    let out = role_of(&model, crate::graph::Role::Output);
    let (x, y) = word_in(&buffer, hits.nodes[voice].rect(), "oscilloscope");
    assert_eq!(buffer[(x, y)].fg, shortcut());
    assert_eq!(
        hits.target(x + 4, y),
        Target::Word(Action::Toggle(crate::graph::Monitor::Oscilloscope))
    );
    let (x, y) = word_in(&buffer, hits.nodes[voice].rect(), "peak");
    assert_eq!(
        hits.target(x, y),
        Target::Word(Action::Toggle(crate::graph::Monitor::Peak))
    );
    let (x, y) = word_in(&buffer, hits.nodes[out].rect(), "oscilloscope");
    assert_eq!(buffer[(x, y)].fg, Color::Reset);
    assert_eq!(hits.target(x + 4, y), Target::Node(out));
}

#[test]
fn off_the_graph_no_monitor_letter_is_a_key() {
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
        navigate(model);
        model.ui.focus = Focus::Scene;
    });
    let voice = model.ui.node;
    let (x, y) = word_in(&buffer, hits.nodes[voice].rect(), "oscilloscope");
    assert_eq!(buffer[(x, y)].fg, Color::Reset);
    assert_eq!(hits.target(x + 4, y), Target::Node(voice));
}

#[test]
fn a_click_on_a_row_number_does_what_its_key_does() {
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, navigate);
    let number = hits.rows[0].rect();
    let y = number.y;
    let drawn: Vec<u16> = (number.x..number.right())
        .filter(|&x| buffer[(x, y)].symbol() != " ")
        .collect();
    // one digit in its cells
    let &[x] = drawn.as_slice() else {
        panic!("{drawn:?} in {number:?}");
    };
    assert_eq!(buffer[(x, y)].fg, shortcut());
    assert_eq!(hits.target(x, y), Target::Word(Action::Row(1)));
    // in INSTRUMENT the number is drawn still, and is no key
    let (playing, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
        navigate(model);
        model.ui.mode = Mode::Instrument;
    });
    assert!(hits.rows[0].rect().is_empty());
    assert_eq!(playing[(x, y)].symbol(), buffer[(x, y)].symbol());
    assert_ne!(playing[(x, y)].fg, shortcut());
    assert_eq!(hits.target(x, y), Target::Graph);
}

#[test]
fn a_tight_graph_keeps_a_stub_at_each_bus_and_its_muted_edges() {
    let mute_lead = |model: &mut crate::session::Model| {
        let lead = role_of(model, crate::graph::Role::Instrument(1));
        model.shown.set_muted(lead, true);
    };
    for size in [(120, 40), (80, 30)] {
        let (buffer, hits, model) =
            screen_sized(MORPH_AND_LEAD, false, false, size, mute_lead, |_| {});
        let wire = |role| {
            let at = hits.nodes[role_of(&model, role)].rect();
            cells(&buffer, at.y + 1, at.right(), at.right() + 4)
        };
        assert_eq!(wire(crate::graph::Role::Instrument(0)), " ─┬▶", "{size:?}");
        assert_eq!(wire(crate::graph::Role::Instrument(1)), " ╌┘ ", "{size:?}");
    }
}

#[test]
fn a_key_carries_how_many_scenes_the_menu_shows() {
    let hits = Hits::new(4);
    hits.menu.set(Rect::new(0, 1, 12, 5));
    let page = Read::Key(KeyEvent::from(KeyCode::PageDown));
    let (_, glance) = glanced(Script(vec![Ok(vec![page])]), &hits);
    assert_eq!(glance.ui.menu.rows, 3);
}

#[test]
fn the_zoomed_window_shows_the_mute_key_on_its_right_border() {
    let look = the_look();
    for (muted, color) in [(false, look.color.shortcut), (true, look.color.log_error)] {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            navigate(model);
            model.ui.zoomed = true;
            model.shown.set_muted(model.ui.node, muted);
        });
        let key = model.keyboard.keymap().navigate.mute[0].name();
        let (at, main) = (hits.key(Slot::Mute).rect(), hits.graph.rect());
        assert_eq!((at.width, at.height), (1, 1), "{muted}");
        assert_eq!(main.intersection(at), at, "{muted}");
        assert_eq!(buffer[(at.x, at.y)].symbol(), key, "{muted}");
        assert_eq!(buffer[(at.x, at.y)].fg, color, "{muted}");
        // once down that border
        let marks = (main.y..main.bottom())
            .filter(|&y| buffer[(at.x, y)].symbol() == key)
            .count();
        assert_eq!(marks, 1, "{muted}");
    }
}

#[test]
fn a_click_on_the_focused_nodes_mute_mark_mutes_it() {
    let muted_lead = |model: &mut crate::session::Model| {
        navigate(model);
        let lead = role_of(model, crate::graph::Role::Instrument(1));
        model.shown.set_muted(lead, true);
    };
    let (buffer, hits, model) =
        screen_sized(MORPH_AND_LEAD, false, false, (160, 40), muted_lead, |_| {});
    let voice = hits.nodes[model.ui.node].rect();
    let (x, y) = (voice.right() - 1, voice.y + 1);
    assert_eq!(buffer[(x, y)].symbol(), "m");
    assert_eq!(hits.target(x, y), Target::Word(Action::Mute));
    // a muted node's mark shows unfocused, but its key would act elsewhere
    let lead = role_of(&model, crate::graph::Role::Instrument(1));
    let at = hits.nodes[lead].rect();
    let (x, y) = (at.right() - 1, at.y + 1);
    assert_eq!(buffer[(x, y)].symbol(), "m");
    assert_eq!(hits.target(x, y), Target::Node(lead));
}

#[test]
fn a_muted_voices_spectrum_draws_in_its_muted_color() {
    let look = Look::new(&crate::script::config_defaults().tui);
    let bars = |muted: bool| {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            navigate(model);
            showing(model, NO_HISTORY);
            model.shown.set_muted(model.ui.node, muted);
        });
        let voice = hits.nodes[model.ui.node].rect();
        let (x, y) = word_in(&buffer, voice, "spectrum");
        // the graph's first row, under its name
        buffer[(x + 1, y + 1)].fg
    };
    assert_eq!(bars(true), look.color.spectrum_muted);
    assert_eq!(bars(false), look.color.spectrum_active);
}

#[test]
fn a_click_on_the_diagnostics_title_hides_the_pane() {
    let navigating = |model: &mut crate::session::Model| model.ui.mode = Mode::Navigate;
    let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, true, navigating);
    assert!(model.ui.diagnostics);
    let title = hits.key(Slot::DiagnosticsTitle).rect();
    assert_eq!(title.height, 1);
    assert!(title.width > 1);
    let key: Vec<u16> = (title.x..title.right())
        .filter(|&x| buffer[(x, title.y)].fg == shortcut())
        .collect();
    assert_eq!(key.len(), 1);
    assert!(buffer[(key[0], title.y)].modifier.contains(Modifier::BOLD));
    let first = &buffer[(title.x, title.y)];
    assert_ne!(first.symbol(), "─");
    assert_eq!(buffer[(title.x - 1, title.y)].symbol(), "─");
    assert_eq!(buffer[(title.right(), title.y)].symbol(), "─");
    for x in [title.x, key[0], title.right() - 1] {
        let (_, hits, model) = screen_hits(DEFAULT_SCENE, true, navigating);
        let click = Read::Click {
            column: x,
            row: title.y,
        };
        let (_, glance) = glanced_from(model, Script(vec![Ok(vec![click])]), &hits);
        assert!(!glance.ui.diagnostics, "{x}");
    }
}

#[test]
fn a_midi_box_lists_each_device_it_opened() {
    use super::draw::midi_rows;
    let devices: Vec<String> = ["KeyStep 32", "minilogue"].map(String::from).into();
    let rows = midi_rows(&devices, 4);
    assert_eq!(
        rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>(),
        devices
    );
    assert!(rows.iter().all(|row| !row.dim && row.value.is_empty()));

    let none = midi_rows(&[], 4);
    assert_eq!(none.len(), 1);
    assert!(none[0].dim);
    assert!(!devices.contains(&none[0].key));

    let many: Vec<String> = (0..6).map(|i| format!("pad {i}")).collect();
    let rows = midi_rows(&many, 3);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].key, many[0]);
    assert_eq!(rows[1].key, many[1]);
    assert!(!rows[1].dim);
    assert!(rows[2].dim);
    assert!(!many.contains(&rows[2].key));
}

#[test]
fn a_midi_box_with_nothing_open_draws_one_faint_row_over_its_notes() {
    let source = r"
local a = daw.instrument({})
local pads = daw.input.midi({})
pads:connect(a)
return daw.scene({ input = { pads } })
";
    let (buffer, hits, model) = screen_hits(source, false, |_| {});
    let midi = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == crate::graph::Role::Midi)
        .unwrap();
    let area = hits.nodes[midi].rect();
    let drawn: Vec<&ratatui::buffer::Cell> = (area.y + 1..area.bottom() - 1)
        .flat_map(|y| (area.x + 1..area.right() - 1).map(move |x| (x, y)))
        .map(|at| &buffer[at])
        .filter(|cell| cell.symbol() != " ")
        .collect();
    // the strip's keys aside
    let text: String = drawn
        .iter()
        .map(|cell| cell.symbol())
        .filter(|&symbol| symbol != "█")
        .collect();
    assert_eq!(text, "-C4C5note—", "{area:?}");
    assert!(drawn[0].modifier.contains(Modifier::DIM));
    assert!(drawn[1..]
        .iter()
        .all(|cell| !cell.modifier.contains(Modifier::DIM)));
}

#[test]
fn every_counts_mark_keeps_its_levels_color_at_zero() {
    let log = Log::new(2, 100, Severity::Info);
    let look = Look::new(&crate::script::config_defaults().tui);
    let title = log_title(&log, &look);
    let color = |mark: &str| {
        let span = title.spans.iter().find(|span| span.content == mark);
        span.and_then(|span| span.style.fg)
    };
    assert_eq!(color("›"), Some(look.color.log_debug));
    assert_eq!(color("✓"), Some(look.color.log_info));
    assert_eq!(color("⚠"), Some(look.color.log_warn));
    assert_eq!(color("×"), Some(look.color.log_error));
}

#[test]
fn the_counts_hold_still_as_verbosity_cycles() {
    let at = |level| {
        let buffer = section_buffer(&counted(level), 60, 2);
        cells(&buffer, 1, 0, 60).chars().position(|c| c == '›')
    };
    let first = at(Severity::Debug);
    for level in [Severity::Info, Severity::Warn, Severity::Error] {
        assert_eq!(at(level), first, "{level:?}");
    }
}

#[test]
fn a_node_hiding_every_monitor_keeps_its_tray_and_a_click_brings_one_back() {
    let hide = |model: &mut crate::session::Model| {
        navigate(model);
        for node in 0..model.topology.nodes.len() {
            model.shown.set(node, [false; crate::graph::Monitor::COUNT]);
        }
    };
    let (buffer, hits, model) = screen_sized(DEFAULT_SCENE, false, false, (160, 60), hide, |_| {});
    let voice = hits.nodes[model.ui.node].rect();
    let y = voice.bottom() - 1;
    let n = &model.keyboard.keymap().navigate;
    // by `Monitor as usize`
    let keys = [
        &n.oscilloscope,
        &n.spectrum,
        &n.peak,
        &n.peak_history,
        &n.tuner,
    ];
    let mut tray = Vec::new();
    for monitor in Monitor::ALL {
        let at = hits.key(Slot::title(monitor)).rect();
        assert_eq!((at.width, at.height, at.y), (1, 1, y), "{monitor:?}");
        // between the corners
        assert!(voice.x < at.x && at.x + 1 < voice.right(), "{monitor:?}");
        let key = keys[monitor as usize][0].name();
        assert_eq!(buffer[(at.x, y)].symbol(), key, "{monitor:?}");
        assert_eq!(buffer[(at.x, y)].fg, shortcut(), "{monitor:?}");
        assert_eq!(
            hits.target(at.x, y),
            Target::Word(Action::Toggle(monitor)),
            "{monitor:?}"
        );
        assert!(!tray.contains(&at.x), "{monitor:?}");
        tray.push(at.x);
    }
    // without focus the output shows no tray, and is wide enough for one
    let out = role_of(&model, crate::graph::Role::Output);
    let (row, _, _) = bottom_of(&buffer, &hits, out);
    assert!(row.chars().all(|c| "└─┘".contains(c)), "{row}");
    assert!(row.chars().count() >= crate::view::node::TRAY, "{row}");
}

#[test]
fn under_a_popup_the_midi_strip_gives_up_its_own_background() {
    for overlay in [Overlay::Asking, Overlay::Help] {
        let (buffer, hits, model) = screen_hits(DEFAULT_SCENE, false, |model| {
            model.ui.overlay = overlay;
        });
        let midi = hits.nodes[role_of(&model, crate::graph::Role::Midi)].rect();
        let keys = (midi.top()..midi.bottom())
            .flat_map(|y| (midi.left()..midi.right()).map(move |x| (x, y)))
            .filter(|&at| buffer[at].symbol() == "█");
        let mut seen = 0;
        for at in keys {
            let cell = &buffer[at];
            assert_eq!(cell.bg, Color::Reset, "{overlay:?} {at:?}");
            assert!(cell.modifier.contains(Modifier::DIM), "{overlay:?} {at:?}");
            seen += 1;
        }
        assert!(seen > 0, "{overlay:?}");
    }
}
