//! Where each edge runs and where each mute mark sits: decided here from
//! the layout, with nothing drawn, so a test reads the decision itself.

use super::{spot, Layout, Part, BENT};

/// One edge's path, in cells from the graph's corner. It leaves its source
/// on `leave`, and reaches its target's row of names, `arrive`, turning in
/// `bend` when those differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// its source is muted
    pub(crate) muted: bool,
    /// the first cell, a gap past the source's right border
    pub(crate) start: usize,
    pub(crate) leave: usize,
    /// the column it turns in; `None` when it runs straight
    pub(crate) bend: Option<usize>,
    pub(crate) arrive: usize,
    /// the arrow's cell, on `arrive`
    pub(crate) arrow: usize,
}

/// Each of `edges`, `(from, to)`, routed across `layout`.
pub(super) fn routes(
    edges: &[(usize, usize)],
    parts: &[Part],
    layout: &Layout,
    wides: &[usize],
    muted: impl Fn(usize) -> bool,
) -> Vec<Route> {
    edges
        .iter()
        .map(|&(from, to)| {
            let (source, target) = (&parts[from], &parts[to]);
            let leave = layout.rows[source.line] + 1;
            let arrive = layout.rows[target.line] + 1;
            let (band, gap) = (layout.bands[target.column], layout.gaps[target.column]);
            let turn = match gap {
                BENT => band - gap + 3,
                _ => band.saturating_sub(gap) + 2,
            };
            Route {
                from,
                to,
                muted: muted(from),
                start: layout.bands[source.column] + wides[from] + 1,
                leave,
                bend: (leave != arrive).then_some(turn),
                arrive,
                arrow: band.saturating_sub(2),
            }
        })
        .collect()
}

/// The cell of `part`'s mute mark: on its right border, on the row its
/// edge leaves by, else halfway down.
pub(super) fn mark(part: &Part, layout: &Layout, wide: usize, leaves: bool) -> (usize, usize) {
    let (x, y) = spot(part, layout);
    let down = match leaves {
        true => 1,
        false => usize::from(part.tall()) / 2,
    };
    (x + wide - 1, y + down)
}
