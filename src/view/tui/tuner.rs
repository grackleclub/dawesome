//! The tuner's settings as its widget takes them: the widget keeps its own
//! copies, since it names nothing else of the crate.

use crate::spec;
use crate::view::widgets::tuner;

impl From<spec::Tolerances> for tuner::Tolerances {
    fn from(t: spec::Tolerances) -> Self {
        Self {
            exact: t.exact,
            near: t.near,
            off: t.off,
        }
    }
}

impl From<spec::Scale> for tuner::Scale {
    fn from(s: spec::Scale) -> Self {
        Self {
            span: s.span,
            tick: s.tick,
            fine: s.fine,
            zoom: s.zoom,
        }
    }
}
