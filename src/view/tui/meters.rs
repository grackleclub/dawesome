use super::*;

use ratatui::buffer::Buffer;
use ratatui::widgets::Widget;

/// One bar on a ruled track, in `warn` at `warn` and `error` at `danger`.
///
/// `ratio` panics outside 0.0..=1.0 and load is not bounded above, so the
/// bar is clamped while the caller's label keeps the true figure: an
/// excursion reads past full instead of disappearing.
pub(super) fn bar(
    buffer: &mut Buffer,
    area: Rect,
    value: f32,
    warn: f32,
    danger: f32,
    look: &Look,
) {
    let color = look.health(value, warn, danger);
    Gauge::default()
        // no background, so the track shows the frame's own
        .gauge_style(Style::new().fg(color))
        // eighth-blocks, so a few percent is still a visible sliver
        // rather than rounding away to an empty bar
        .use_unicode(true)
        .ratio(value.clamp(0.0, 1.0) as f64)
        .label("")
        .render(area, buffer);
    for x in area.left()..area.right() {
        let Some(cell) = buffer.cell_mut((x, area.top())) else {
            continue;
        };
        if cell.symbol() == " " {
            cell.set_symbol("─").set_fg(look.color.meter_inactive);
        }
    }
}

/// As an amplitude; non-finite, as a raw tee can carry, reads as silence.
pub(super) fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .copied()
        .map(finite)
        .map(f32::abs)
        .fold(0.0, f32::max)
}
