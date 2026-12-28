use super::*;

#[test]
fn only_what_mute_acts_on_has_a_mark() {
    let case = Case::new(FILTERED_VOICE, true);
    let laid = case.laid(WIDE);
    let marked = |role| laid.mark(case.node(role)).is_some();
    for role in [Role::AudioIn, Role::Instrument(0), Role::Output] {
        assert!(marked(role), "{role:?}");
    }
    for role in [Role::Keyboard, Role::Midi, Role::Sum, Role::Filter] {
        assert!(!marked(role), "{role:?}");
    }
    assert_eq!(laid.mark(case.topology.nodes.len()), None);
}

#[test]
fn a_mark_sits_on_its_boxs_right_border_where_the_edge_leaves() {
    let case = Case::new(MORPH_AND_LEAD, true);
    let laid = case.laid(WIDE);
    for route in laid.routes() {
        let Some((x, y)) = laid.mark(route.from) else {
            continue;
        };
        let at = laid.areas()[route.from];
        assert_eq!(x, usize::from(at.right()) - 1, "{route:?}");
        assert_eq!(y, route.leave, "{route:?}");
    }
}

#[test]
fn a_mark_no_edge_leaves_by_sits_halfway_down_the_border() {
    let case = Case::new(MORPH_AND_LEAD, true);
    let laid = case.laid(WIDE);
    let out = case.node(Role::Output);
    assert!(laid.routes().iter().all(|route| route.from != out));
    let at = laid.areas()[out];
    let halfway = (
        usize::from(at.right()) - 1,
        usize::from(at.y + at.height / 2),
    );
    assert_eq!(laid.mark(out), Some(halfway));
    // not where an edge would leave
    assert_ne!(at.height / 2, 1);
}

#[test]
fn the_mute_key_is_styled_only_while_muted_or_focused() {
    let look = Case::new(ONE_VOICE, false).look;
    let badge = look.key(Mode::Navigate);
    assert_eq!(mute_style(false, None, &look), None);
    assert_eq!(mute_style(false, Some(badge), &look), Some(badge));
    assert_ne!(badge.fg, Some(look.color.log_error));
    for focused in [None, Some(badge)] {
        let fg = mute_style(true, focused, &look).and_then(|style| style.fg);
        assert_eq!(fg, Some(look.color.log_error), "{focused:?}");
    }
}
