//! What a node's bottom border holds and where: the overflow note, the
//! two words in the form that fits, and the tray of hidden monitors' keys
//! between them. Decided here, with nothing drawn.

use ratatui::layout::Rect;

use crate::graph::Monitor;
use crate::spec::Key;

/// Cells kept clear at each end of the border: the corner and a dash.
pub(super) const LOOSE: u16 = 2;
/// The corner alone: a tray's words may sit tight against it.
pub(super) const TIGHT: u16 = 1;
/// The dash between two words, and between a word and the note.
pub(super) const DASH: usize = 1;

/// Which of a word's two forms is drawn; indexes [`super::Words`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Full,
    Short,
}

/// The cells each word takes, by [`Form`]; `None` for a word not there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Sizes {
    pub(super) left: Option<[usize; 2]>,
    pub(super) right: Option<[usize; 2]>,
}

/// How the words fit a border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fit {
    pub(super) form: Form,
    /// cells kept clear at each end
    pub(super) margin: u16,
    pub(super) tray: bool,
}

/// One hidden monitor's key in the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    pub(super) monitor: Monitor,
    pub(super) key: char,
    pub(super) at: Rect,
}

/// A bottom border, laid out. A rect is empty for what is left off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Border {
    /// the overflow note, its spaces included
    pub(super) note: Rect,
    /// `None` when the words are left off
    pub(super) form: Option<Form>,
    pub(super) left: Rect,
    pub(super) right: Rect,
    /// the tray, its spaces included
    pub(super) tray: Rect,
    /// in drawing order
    pub(super) keys: Vec<Slot>,
}

/// The key of each of `hidden` that has one, in that order.
pub(super) fn tray(
    hidden: &[Monitor],
    keys: &[Option<Key>; Monitor::COUNT],
) -> Vec<(Monitor, char)> {
    (hidden.iter())
        .filter_map(|&monitor| match keys[monitor as usize] {
            Some(Key::Char(key)) => Some((monitor, key)),
            _ => None,
        })
        .collect()
}

/// Where a note of `chars` ends `area`'s bottom border; empty when it is
/// left off: it is never cut.
pub(super) fn note(area: Rect, chars: usize) -> Rect {
    let wide = match chars {
        0 => return Rect::default(),
        n => n + 2,
    };
    let ends = 2 * usize::from(LOOSE);
    if area.height < 2 || wide + ends > usize::from(area.width) {
        return Rect::default();
    }
    let wide = u16::try_from(wide).unwrap_or(u16::MAX);
    Rect::new(area.right() - LOOSE - wide, area.bottom() - 1, wide, 1)
}

/// The first way the words fit `room` cells: with a tray of `tray` keys,
/// in full, then short, then short and tight against the corners; without
/// it, in full, then short.
pub(super) fn fit(room: usize, sizes: Sizes, tray: usize) -> Option<Fit> {
    let Sizes { left, right } = sizes;
    let wide = |word: Option<[usize; 2]>, form: Form| word.map_or(0, |word| word[form as usize]);
    // a word brings its own spaces; a bare end of the tray takes one
    let pads = usize::from(left.is_none()) + usize::from(right.is_none());
    let trayed = |form: Form, margin: u16| {
        let wide = wide(left, form) + tray + pads + wide(right, form);
        tray > 0 && wide + 2 * usize::from(margin) <= room
    };
    let ends = 2 * usize::from(LOOSE);
    let bare = |form: Form| match (left, right) {
        (Some(_), Some(_)) => wide(left, form) + wide(right, form) + ends + DASH <= room,
        (Some(one), None) | (None, Some(one)) => one[form as usize] + ends <= room,
        (None, None) => false,
    };
    [
        (Form::Full, LOOSE),
        (Form::Short, LOOSE),
        (Form::Short, TIGHT),
    ]
    .into_iter()
    .find(|&(form, margin)| trayed(form, margin))
    .map(|(form, margin)| (form, margin, true))
    .or_else(|| {
        [Form::Full, Form::Short]
            .into_iter()
            .find(|&form| bare(form))
            .map(|form| (form, LOOSE, false))
    })
    .map(|(form, margin, tray)| Fit { form, margin, tray })
}

/// `area`'s bottom border: a note of `note` chars at its right end, then
/// the words of `sizes` around the keys of `tray`. `None` for `sizes` is a
/// border without words, which has no tray either.
pub(super) fn border(
    area: Rect,
    sizes: Option<Sizes>,
    tray: &[(Monitor, char)],
    chars: usize,
) -> Border {
    let mut border = Border {
        note: note(area, chars),
        ..Border::default()
    };
    let Some(sizes) = sizes.filter(|_| area.height > 1) else {
        return border;
    };
    let taken = match border.note.width {
        0 => 0,
        wide => usize::from(wide) + DASH,
    };
    let room = usize::from(area.width).saturating_sub(taken);
    let Some(fit) = fit(room, sizes, tray.len()) else {
        return border;
    };
    let cells = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    let wide = |word: [usize; 2]| word[fit.form as usize];
    let y = area.bottom() - 1;
    border.form = Some(fit.form);
    if let Some(right) = sizes.right.map(wide) {
        let x = area.right() - fit.margin - cells(right + taken);
        border.right = Rect::new(x, y, cells(right), 1);
    }
    let mut x = area.x + fit.margin;
    if let Some(left) = sizes.left.map(wide) {
        border.left = Rect::new(x, y, cells(left), 1);
        x = border.left.right();
    }
    if fit.tray {
        let lead = usize::from(sizes.left.is_none());
        // the right word's own space ends it only where they touch
        let end = usize::from(x) + lead + tray.len();
        let touches = sizes.right.is_some() && end == usize::from(border.right.x);
        let tail = usize::from(!touches);
        border.tray = Rect::new(x, y, cells(lead + tray.len() + tail), 1);
        border.keys = (tray.iter().enumerate())
            .map(|(i, &(monitor, key))| Slot {
                monitor,
                key,
                at: Rect::new(x + cells(lead + i), y, 1, 1),
            })
            .collect();
    }
    border
}
