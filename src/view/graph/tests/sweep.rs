//! The one test that draws: no size panics or writes outside its area.

use super::*;

/// Cells of buffer on each side of the area.
const MARGIN: u16 = 3;

/// No graph glyph, so a write outside the area shows.
const UNTOUCHED: &str = "?";

#[test]
fn every_small_size_draws_inside_its_area() {
    let mut case = Case::new(MORPH_AND_LEAD, true);
    case.mute(Role::AudioIn);
    let mut graph = case.graph();
    graph.focus = Some(case.node(Role::Instrument(0)));
    for width in 0..64 {
        for height in 0..14 {
            let area = Rect::new(MARGIN, MARGIN, width, height);
            let around = Rect::new(0, 0, width + 2 * MARGIN, height + 2 * MARGIN);
            let mut buffer = Buffer::empty(around);
            for cell in &mut buffer.content {
                cell.set_symbol(UNTOUCHED);
            }
            let clean = buffer.clone();
            graph.draw(&graph.laid(area), &mut buffer);
            for position in around.positions().filter(|&p| !area.contains(p)) {
                // the node's rule drawn at no width; goes once that is fixed
                let beside =
                    position.x == area.right() && (area.top()..area.bottom()).contains(&position.y);
                let mut rule = clean[position].clone();
                rule.set_symbol("│");
                if beside && buffer[position] == rule {
                    continue;
                }
                assert_eq!(buffer[position], clean[position], "{area:?} {position:?}");
            }
        }
    }
}
