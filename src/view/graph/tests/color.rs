//! What a color means, read at a cell `Laid` names.

use ratatui::buffer::Cell;
use ratatui::style::Modifier;
use ratatui::text::Line;

use super::*;

const LIVE: Color = Color::Indexed(41);
const DIM: Color = Color::Indexed(42);
const KEY: Color = Color::Indexed(43);
const ERROR: Color = Color::Indexed(44);
const NAVIGATE: Color = Color::Indexed(45);
const INSTRUMENT: Color = Color::Indexed(46);

const KEYS: [Option<Key>; Monitor::COUNT] = [
    Some(Key::Char('o')),
    Some(Key::Char('s')),
    Some(Key::Char('p')),
    Some(Key::Char('P')),
    Some(Key::Char('t')),
];

/// `source` in a look whose edge, key, error and focus roles are test
/// colors.
fn wired(source: &str, audio_in: bool) -> Case {
    let mut config = crate::script::config_defaults().tui;
    config.colors.shortcut = KEY;
    config.colors.graph_live = LIVE;
    config.colors.graph_inactive = DIM;
    config.colors.log_error = ERROR;
    config.colors.navigate = NAVIGATE;
    config.colors.instrument = INSTRUMENT;
    let mut case = Case::new(source, audio_in);
    case.look = Look::new(&config);
    case
}

/// Border words, so the focused node shows its keys.
fn words() -> Words<'static> {
    Words {
        left: None,
        right: Some([Line::from(""), Line::from("")]),
    }
}

/// The cell `x`, `y` from the graph's corner.
fn at<'a>(buffer: &'a Buffer, laid: &Laid, (x, y): (usize, usize)) -> &'a Cell {
    &buffer[cell(laid.area, x, y).unwrap()]
}

/// The first route out of `role`.
fn leaving(case: &Case, laid: &Laid, role: Role) -> Route {
    let from = case.node(role);
    *laid.routes().iter().find(|r| r.from == from).unwrap()
}

#[test]
fn an_edge_is_lit_while_live_and_dim_while_muted() {
    let mut case = wired(FILTERED_VOICE, false);
    for (muted, color) in [(false, LIVE), (true, DIM)] {
        if muted {
            case.mute(Role::Instrument(0));
        }
        let graph = case.graph();
        let laid = graph.laid(WIDE);
        let (buffer, _) = draw(&graph, &laid);
        let route = leaving(&case, &laid, Role::Instrument(0));
        for x in route.start..=route.arrow {
            assert_eq!(at(&buffer, &laid, (x, route.leave)).fg, color, "{x}");
        }
    }
}

#[test]
fn an_arrow_two_edges_share_is_lit_while_either_is_live() {
    const SOURCES: [Role; 2] = [Role::Instrument(0), Role::AudioIn];
    for (muted, color) in [
        (&[][..], LIVE),
        (&SOURCES[..1], LIVE),
        (&SOURCES[1..], LIVE),
        (&SOURCES[..], DIM),
    ] {
        let mut case = wired(FILTERED_VOICE, true);
        for &role in muted {
            case.mute(role);
        }
        let graph = case.graph();
        let laid = graph.laid(WIDE);
        let (buffer, _) = draw(&graph, &laid);
        let arrows = SOURCES.map(|role| {
            let route = leaving(&case, &laid, role);
            (route.arrow, route.arrive)
        });
        assert_eq!(arrows[0], arrows[1]);
        assert_eq!(at(&buffer, &laid, arrows[0]).fg, color, "{muted:?}");
    }
}

/// The voice's mute mark cell, and where the graph says the focused
/// node's mute key went.
fn marked(muted: bool, focus: Option<Role>, words: Option<&Words>) -> (Cell, Rect, Rect) {
    let mut case = wired(FILTERED_VOICE, false);
    if muted {
        case.mute(Role::Instrument(0));
    }
    let mut graph = case.graph();
    graph.focus = focus.map(|role| case.node(role));
    graph.words = words;
    let laid = graph.laid(WIDE);
    let (buffer, placed) = draw(&graph, &laid);
    let (x, y) = laid.mark(case.node(Role::Instrument(0))).unwrap();
    let (cx, cy) = cell(laid.area, x, y).unwrap();
    (
        buffer[(cx, cy)].clone(),
        Rect::new(cx, cy, 1, 1),
        placed.mute,
    )
}

const VOICE: Option<Role> = Some(Role::Instrument(0));

#[test]
fn the_focused_nodes_mute_key_is_a_shortcut_and_says_where_it_is() {
    let words = words();
    let (cell, mark, placed) = marked(false, VOICE, Some(&words));
    assert_eq!(cell.symbol(), MUTE);
    assert_eq!(cell.fg, KEY);
    assert_eq!(placed, mark);
}

#[test]
fn a_muted_nodes_mute_key_is_the_error_color_focused_or_not() {
    let words = words();
    for (focus, words) in [(None, None), (VOICE, None), (VOICE, Some(&words))] {
        let (cell, mark, placed) = marked(true, focus, words);
        assert_eq!(cell.symbol(), MUTE, "{focus:?}");
        assert_eq!(cell.fg, ERROR, "{focus:?}");
        let key = if words.is_some() {
            mark
        } else {
            Rect::default()
        };
        assert_eq!(placed, key, "{focus:?}");
    }
}

#[test]
fn an_unmuted_node_shows_no_mute_key_without_the_focused_nodes_words() {
    let words = words();
    for (focus, words) in [(None, None), (VOICE, None), (Some(Role::Sum), Some(&words))] {
        let (cell, _, placed) = marked(false, focus, words);
        assert_ne!(cell.symbol(), MUTE, "{focus:?}");
        assert!(![KEY, ERROR].contains(&cell.fg), "{focus:?}");
        assert_eq!(placed, Rect::default(), "{focus:?}");
    }
}

#[test]
fn the_mute_key_is_styled_only_while_muted_or_focused() {
    let look = wired(ONE_VOICE, false).look;
    let badge = look.key(Mode::Navigate);
    assert_eq!(mute_style(false, None, &look), None);
    assert_eq!(mute_style(false, Some(badge), &look), Some(badge));
    for focused in [None, Some(badge)] {
        let fg = mute_style(true, focused, &look).and_then(|style| style.fg);
        assert_eq!(fg, Some(ERROR), "{focused:?}");
    }
}

#[test]
fn the_focused_nodes_border_and_reversed_label_take_the_modes_color() {
    let case = wired(FILTERED_VOICE, false);
    let (keys, voice) = (case.node(Role::Keyboard), case.node(Role::Instrument(0)));
    let reversed = |buffer: &Buffer, at: Rect| {
        let top = (at.x..at.right()).map(|x| &buffer[(x, at.y)]);
        top.filter(|cell| cell.modifier.contains(Modifier::REVERSED))
            .map(|cell| cell.fg)
            .collect::<Vec<_>>()
    };
    for (mode, color) in [(Mode::Navigate, NAVIGATE), (Mode::Instrument, INSTRUMENT)] {
        let mut graph = case.graph();
        (graph.focus, graph.mode) = (Some(voice), mode);
        let laid = graph.laid(WIDE);
        let (buffer, _) = draw(&graph, &laid);
        let at = laid.areas()[voice];
        let (right, bottom) = (at.right() - 1, at.bottom() - 1);
        let across = (at.x..=right).flat_map(|x| [(x, at.y), (x, bottom)]);
        let down = (at.y..=bottom).flat_map(|y| [(at.x, y), (right, y)]);
        for cell in across.chain(down) {
            assert_eq!(buffer[cell].fg, color, "{mode:?} {cell:?}");
        }
        // the label, and not the border beside it
        let label = reversed(&buffer, at);
        assert!(label.iter().all(|&fg| fg == color), "{mode:?}");
        let cells = case.chars(voice)..usize::from(at.width) - 1;
        assert!(cells.contains(&label.len()), "{mode:?}");

        let other = laid.areas()[keys];
        assert_ne!(buffer[(other.x, other.y)].fg, color, "{mode:?}");
        assert_eq!(reversed(&buffer, other), [], "{mode:?}");
    }
}

#[test]
fn row_numbers_take_the_shortcut_color_only_in_navigate() {
    let case = wired(FILTERED_VOICE, false);
    for (mode, color) in [(Mode::Navigate, KEY), (Mode::Instrument, DIM)] {
        let mut graph = case.graph();
        graph.mode = mode;
        let laid = graph.laid(WIDE);
        let (buffer, _) = draw(&graph, &laid);
        let first = graph.numbers(&laid)[0];
        assert!(!first.is_empty());
        assert_eq!(buffer[(first.right() - 1, first.y)].fg, color, "{mode:?}");
    }
}

#[test]
fn a_monitors_name_badges_its_key_only_in_navigate() {
    let case = wired(ONE_VOICE, false);
    // the cells of the peak's name drawn as a key
    let keyed = |mode: Mode| {
        let mut graph = case.graph();
        (graph.focus, graph.mode) = (Some(case.node(Role::Instrument(0))), mode);
        graph.keys = &KEYS;
        let laid = graph.laid(WIDE);
        let (buffer, placed) = draw(&graph, &laid);
        let name = placed.titles[Monitor::Peak as usize];
        assert!(!name.is_empty());
        let cells = (name.x..name.right()).map(|x| &buffer[(x, name.y)]);
        cells
            .filter(|cell| cell.modifier.contains(Modifier::BOLD))
            .map(|cell| cell.fg)
            .collect::<Vec<_>>()
    };
    assert_eq!(keyed(Mode::Navigate), [KEY]);
    assert_eq!(keyed(Mode::Instrument), []);
}
