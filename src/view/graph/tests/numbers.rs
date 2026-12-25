use super::*;

#[test]
fn every_numbered_line_has_its_number_at_its_nodes_top_row() {
    let case = Case::new(FILTERED_VOICE, true);
    // off the buffer's corner, so the area's edge is not column 0
    let area = Rect::new(2, 3, WIDE.width, WIDE.height);
    let graph = case.graph();
    let laid = graph.laid(area);
    let mut numbered = 0;
    for (number, at) in (1..=9).zip(graph.numbers(&laid)) {
        let Some(node) = case.grid.row(number) else {
            assert!(at.is_empty(), "{number}");
            continue;
        };
        let home = laid.areas()[node];
        assert!(!at.is_empty(), "{number}");
        assert_eq!((at.x, at.y), (area.x, home.y), "{number}");
        assert!(at.right() <= home.x, "{number}");
        numbered += 1;
    }
    assert!(numbered > 1);
}

#[test]
fn a_number_whose_line_is_clipped_out_has_no_place() {
    let case = Case::new(FILTERED_VOICE, true);
    let graph = case.graph();
    let input = case.node(Role::AudioIn);
    let number = (1..=9).find(|&n| case.grid.row(n) == Some(input)).unwrap();
    let top = graph.laid(WIDE).areas()[input].y;
    let laid = graph.laid(Rect::new(0, 0, WIDE.width, top));
    let numbers = graph.numbers(&laid);
    assert!(numbers[number - 1].is_empty());
    assert!(!numbers[0].is_empty());
}
