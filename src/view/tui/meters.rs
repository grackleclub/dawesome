use super::*;

/// One labelled bar, in `warn` at `warn` and `error` at `danger`.
///
/// `ratio` panics outside 0.0..=1.0 and load is not bounded above, so the
/// bar is clamped while the caller's label keeps the true figure: an
/// excursion reads past full instead of disappearing.
pub(super) fn bar(
    label: Span<'static>,
    value: f32,
    warn: f32,
    danger: f32,
    look: &Look,
) -> Gauge<'static> {
    let color = look.health(value, warn, danger);
    Gauge::default()
        .label(label)
        // fg fills, bg is the empty track; one style covers both
        .gauge_style(Style::new().fg(color).bg(look.color.meter_inactive))
        // eighth-blocks, so a few percent is still a visible sliver
        // rather than rounding away to an empty bar
        .use_unicode(true)
        .ratio(value.clamp(0.0, 1.0) as f64)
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
