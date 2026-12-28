use super::*;

fn column(case: &Case, node: usize) -> usize {
    case.topology.nodes[node].column as usize
}

fn line_of_rows(rows: usize) -> Vec<Row> {
    vec![Row::line("held"); rows]
}

#[test]
fn columns_run_left_to_right() {
    for case in cases() {
        let laid = case.laid(WIDE);
        let areas = laid.areas();
        // a source that feeds no voice may run on under the voices
        let nodes = || (0..areas.len()).filter(|&i| !case.grid.alone(i));
        for (a, b) in nodes().flat_map(|a| nodes().map(move |b| (a, b))) {
            if column(&case, a) < column(&case, b) {
                assert!(areas[a].right() <= areas[b].x, "{a} {b}");
            }
        }
    }
}

#[test]
fn no_two_boxes_overlap() {
    for case in cases() {
        let laid = case.laid(WIDE);
        let areas = laid.areas();
        for (a, b) in (0..areas.len()).flat_map(|a| (0..a).map(move |b| (a, b))) {
            assert!(!areas[a].intersects(areas[b]), "{a} {b}");
        }
    }
}

#[test]
fn a_box_is_the_size_its_node_takes() {
    let mut case = Case::new(FILTERED_VOICE, true);
    let keys = case.node(Role::Keyboard);
    case.bodies[keys] = vec![Row::pair("oct", "+0"), Row::pair("last", "c")];
    let laid = case.laid(WIDE);
    for (i, (node, at)) in case.topology.nodes.iter().zip(laid.areas()).enumerate() {
        let shows = monitors(node, case.shown[i]);
        let body = &case.bodies[i];
        let wide = node::width(case.chars(i), body, &shows);
        let wide = match node.stream {
            Some(_) => wide.max(node::TRAY),
            None => wide,
        };
        assert_eq!(usize::from(at.width), wide, "{i}");
        assert_eq!(at.height, node::height(body, &shows), "{i}");
    }
    // a body and a tap's monitors each make their node taller than a bare one
    let tall = |role| laid.areas()[case.node(role)].height;
    for taller in [Role::Keyboard, Role::Instrument(0), Role::Output] {
        assert!(tall(Role::Midi) < tall(taller), "{taller:?}");
    }
}

#[test]
fn a_tapped_node_is_at_least_a_tray_wide_whatever_it_shows() {
    let mut case = Case::new(FILTERED_VOICE, false);
    case.show(&[]);
    let voice = case.node(Role::Instrument(0));
    assert!(node::width(case.chars(voice), &[], &[]) < node::TRAY);
    let laid = case.laid(WIDE);
    assert_eq!(usize::from(laid.areas()[voice].width), node::TRAY);
    // an untapped one is as narrow as its name
    let midi = case.node(Role::Midi);
    let wide = node::width(case.chars(midi), &[], &[]);
    assert!(wide < node::TRAY);
    assert_eq!(usize::from(laid.areas()[midi].width), wide);
}

#[test]
fn a_source_sits_a_blank_row_under_the_one_above_it() {
    let mut case = Case::new(FILTERED_VOICE, false);
    let (keys, midi) = (case.node(Role::Keyboard), case.node(Role::Midi));
    assert!(case.grid.line(keys) < case.grid.line(midi));
    // by the upper one's own height, whatever it lists
    for rows in [0, 3] {
        case.bodies[keys] = line_of_rows(rows);
        let laid = case.laid(WIDE);
        let (upper, lower) = (laid.areas()[keys], laid.areas()[midi]);
        assert_eq!(lower.y, upper.bottom() + 1, "{rows}");
        assert_eq!(lower.x, upper.x, "{rows}");
    }
}

#[test]
fn a_row_is_as_tall_as_its_tallest_node() {
    let mut case = Case::new(MORPH_AND_LEAD, false);
    let (first, second) = (
        case.node(Role::Instrument(0)),
        case.node(Role::Instrument(1)),
    );
    let (keys, midi) = (case.node(Role::Keyboard), case.node(Role::Midi));
    let laid = case.laid(WIDE);
    let voice = laid.areas()[first];
    assert!(laid.areas()[midi].bottom() < voice.bottom());
    assert_eq!(laid.areas()[second].y, voice.bottom());

    // its stacked sources, once they reach below the voice
    case.bodies[keys] = line_of_rows(usize::from(voice.height));
    let laid = case.laid(WIDE);
    assert!(laid.areas()[first].bottom() < laid.areas()[midi].bottom());
    assert_eq!(laid.areas()[second].y, laid.areas()[midi].bottom());
}

#[test]
fn a_source_that_feeds_no_voice_runs_on_under_the_voices_and_moves_none() {
    let (bare, case) = (
        Case::new(FILTERED_VOICE, false),
        Case::new(FILTERED_VOICE, true),
    );
    let (without, with) = (bare.laid(WIDE), case.laid(WIDE));
    let input = case.node(Role::AudioIn);
    for role in [Role::Keyboard, Role::Midi, Role::Instrument(0)] {
        assert_eq!(
            with.areas()[case.node(role)],
            without.areas()[bare.node(role)],
            "{role:?}"
        );
    }
    let at = with.areas()[input];
    assert!(at.right() > with.areas()[case.node(Role::Instrument(0))].x);
    // under every row
    let others = (0..with.areas().len()).filter(|&i| i != input);
    let floor = others.map(|i| with.areas()[i].bottom()).max();
    assert_eq!(Some(at.y), floor);
}

#[test]
fn an_empty_column_takes_no_room() {
    // from the sum to the output, and the filter's width when there is one
    let gap = |source: &str| {
        let case = Case::new(source, false);
        let laid = case.laid(WIDE);
        let at = |role| laid.areas()[case.node(role)];
        let nodes = &case.topology.nodes;
        let filter = nodes.iter().position(|node| node.role == Role::Filter);
        let wide = filter.map_or(0, |i| laid.areas()[i].width);
        (at(Role::Output).x - at(Role::Sum).right(), wide)
    };
    let (with, filter) = gap(FILTERED_VOICE);
    let (without, none) = gap(ONE_VOICE);
    assert!(filter > 0);
    assert_eq!(none, 0);
    assert_eq!(without, with - filter);
}

#[test]
fn boxes_are_placed_from_the_areas_corner() {
    const OFF: (u16, u16) = (2, 3);
    for case in cases() {
        let home = case.laid(WIDE);
        let moved = case.laid(Rect::new(OFF.0, OFF.1, WIDE.width, WIDE.height));
        for (i, (&at, &was)) in moved.areas().iter().zip(home.areas()).enumerate() {
            let shifted = Rect::new(was.x + OFF.0, was.y + OFF.1, was.width, was.height);
            assert_eq!(at, shifted, "{i}");
            if case.grid.line(i) == 0 {
                assert_eq!(at.y, OFF.1, "{i}");
            }
        }
    }
}

#[test]
fn a_box_is_inside_the_area_or_empty() {
    let case = Case::new(MORPH_AND_LEAD, true);
    for width in 0..64 {
        for height in 0..14 {
            let area = Rect::new(3, 2, width, height);
            let laid = case.laid(area);
            for (i, &at) in laid.areas().iter().enumerate() {
                let inside = !at.is_empty() && area.intersection(at) == at;
                assert!(at == Rect::default() || inside, "{area:?} {i} {at:?}");
            }
        }
    }
}

#[test]
fn a_box_the_areas_edge_cuts_says_which_side() {
    let case = Case::new(FILTERED_VOICE, false);
    let (keys, voice) = (case.node(Role::Keyboard), case.node(Role::Instrument(0)));
    let whole = case.laid(WIDE);
    for i in 0..case.topology.nodes.len() {
        let cut = whole.cut(i);
        assert!(!cut.right && !cut.bottom, "{i}");
    }
    let home = whole.areas()[keys];

    // a cell short of the first column's right border
    let narrow = Rect::new(0, 0, home.right() - 1, WIDE.height);
    let laid = case.laid(narrow);
    let at = laid.areas()[keys];
    assert_eq!((at.x, at.right()), (home.x, narrow.right()));
    assert!(laid.cut(keys).right);
    assert!(!laid.cut(keys).bottom);
    assert!(laid.areas()[voice].is_empty());

    let short = Rect::new(0, 0, WIDE.width, home.bottom() - 1);
    let laid = case.laid(short);
    assert_eq!(laid.areas()[keys].bottom(), short.bottom());
    assert!(laid.cut(keys).bottom);
    assert!(!laid.cut(keys).right);
    // taller, so cut there too, and whole across
    assert!(laid.cut(voice).bottom);
    assert!(!laid.cut(voice).right);
}
