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
