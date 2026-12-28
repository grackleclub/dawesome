use super::*;

/// The route from `from` to `to`.
fn route(case: &Case, laid: &Laid, from: Role, to: Role) -> Route {
    let (from, to) = (case.node(from), case.node(to));
    let found = laid.routes().iter().find(|r| (r.from, r.to) == (from, to));
    *found.unwrap()
}

#[test]
fn every_edge_has_a_route_in_the_topologys_order() {
    for case in cases() {
        let laid = case.laid(WIDE);
        let routed: Vec<_> = laid.routes().iter().map(|r| (r.from, r.to)).collect();
        let edges: Vec<_> = (case.topology.edges.iter())
            .map(|edge| (edge.from, edge.to))
            .collect();
        assert_eq!(routed, edges);
    }
}

#[test]
fn a_route_runs_from_past_its_source_to_an_arrow_before_its_target() {
    for case in cases() {
        let laid = case.laid(WIDE);
        for route in laid.routes() {
            let (source, target) = (laid.areas()[route.from], laid.areas()[route.to]);
            assert!(route.start >= usize::from(source.right()), "{route:?}");
            assert!(route.start < route.arrow, "{route:?}");
            assert!(route.arrow < usize::from(target.x), "{route:?}");
        }
    }
}

#[test]
fn a_route_leaves_and_arrives_a_row_under_each_boxs_top() {
    for case in cases() {
        let laid = case.laid(WIDE);
        for route in laid.routes() {
            let (source, target) = (laid.areas()[route.from], laid.areas()[route.to]);
            assert_eq!(route.leave, usize::from(source.y) + 1, "{route:?}");
            assert_eq!(route.arrive, usize::from(target.y) + 1, "{route:?}");
        }
    }
}

#[test]
fn a_route_bends_only_between_rows_and_in_the_gap_before_its_target() {
    let mut bent = 0;
    for case in cases() {
        let laid = case.laid(WIDE);
        for route in laid.routes() {
            let Some(bend) = route.bend else {
                assert_eq!(route.leave, route.arrive, "{route:?}");
                continue;
            };
            assert_ne!(route.leave, route.arrive, "{route:?}");
            let column = case.topology.nodes[route.to].column as usize;
            let band = laid.layout.bands[column];
            let gap = band - laid.layout.gaps[column]..band;
            assert!(gap.contains(&bend), "{route:?}");
            assert!(route.start < bend && bend < route.arrow, "{route:?}");
            bent += 1;
        }
    }
    assert!(bent > 0);
}

#[test]
fn a_source_joining_from_below_bends_up() {
    let case = Case::new(FILTERED_VOICE, false);
    let laid = case.laid(WIDE);
    let up = route(&case, &laid, Role::Midi, Role::Instrument(0));
    assert!(up.bend.is_some());
    assert!(up.leave > up.arrive);
    let level = route(&case, &laid, Role::Keyboard, Role::Instrument(0));
    assert_eq!(level.bend, None);
}

#[test]
fn a_forks_routes_share_a_start_and_the_lower_one_bends_down() {
    let case = Case::new(TWO_VOICES, false);
    let laid = case.laid(WIDE);
    let first = route(&case, &laid, Role::Keyboard, Role::Instrument(0));
    let second = route(&case, &laid, Role::Keyboard, Role::Instrument(1));
    assert_eq!((first.start, first.leave), (second.start, second.leave));
    assert_eq!(first.arrow, second.arrow);
    assert_eq!(first.bend, None);
    assert!(second.bend.is_some());
    assert!(second.arrive > second.leave);
}

#[test]
fn routes_bending_into_one_column_share_the_bends_column() {
    let case = Case::new(MORPH_AND_LEAD, true);
    let laid = case.laid(WIDE);
    let down = route(&case, &laid, Role::Keyboard, Role::Instrument(1));
    let up = route(&case, &laid, Role::Midi, Role::Instrument(0));
    assert!(down.bend.is_some());
    assert_eq!(down.bend, up.bend);
    let lower = route(&case, &laid, Role::Instrument(1), Role::Sum);
    let input = route(&case, &laid, Role::AudioIn, Role::Sum);
    assert!(lower.bend.is_some());
    assert_eq!(lower.bend, input.bend);
    assert_ne!(lower.bend, down.bend);
}

#[test]
fn a_route_is_muted_while_its_source_is() {
    let mut case = Case::new(MORPH_AND_LEAD, true);
    let muted = |case: &Case| -> Vec<usize> {
        let laid = case.laid(WIDE);
        let muted = laid.routes().iter().filter(|route| route.muted);
        muted.map(|route| route.from).collect()
    };
    assert!(muted(&case).is_empty());
    case.mute(Role::AudioIn);
    assert_eq!(muted(&case), [case.node(Role::AudioIn)]);
    // muting where a route ends leaves it live
    case.mute(Role::Output);
    assert_eq!(muted(&case), [case.node(Role::AudioIn)]);
    case.mute(Role::Instrument(1));
    assert_eq!(
        muted(&case),
        [case.node(Role::Instrument(1)), case.node(Role::AudioIn)]
    );
}
