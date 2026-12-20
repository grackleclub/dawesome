use super::*;

/// One labelled bar, turning yellow at `warn` and red at `danger`.
///
/// `ratio` panics outside 0.0..=1.0 and load is not bounded above, so the
/// bar is clamped while the caller's label keeps the true figure: an
/// excursion reads past full instead of disappearing.
pub(super) fn bar(label: String, value: f32, warn: f32, danger: f32) -> Gauge<'static> {
    let colour = health(value, warn, danger);
    Gauge::default()
        .label(label)
        // fg fills, bg is the empty track; one style covers both
        .gauge_style(Style::new().fg(colour).bg(Color::DarkGray))
        // eighth-blocks, so a few percent is still a visible sliver
        // rather than rounding away to an empty bar
        .use_unicode(true)
        .ratio(value.clamp(0.0, 1.0) as f64)
}

/// A level meter's label: its level and hold, or that its stream is not
/// open.
pub(super) fn level_label(name: &str, meter: Option<&Meter>, floor_db: f32) -> String {
    match meter {
        Some(meter) => format!(
            "{name} {} dB  hold {} dB",
            meter::db_label(meter.level(), floor_db),
            meter::db_label(meter.hold(), floor_db),
        ),
        None => format!("{name} none"),
    }
}

/// Green, then yellow at `warn`, then red at `danger`.
pub(super) fn health(value: f32, warn: f32, danger: f32) -> Color {
    match value {
        value if value < warn => Color::Green,
        value if value < danger => Color::Yellow,
        _ => Color::Red,
    }
}

/// The loudest of `samples`, as an amplitude; a non-finite one, as a raw
/// instrument tee can carry, reads as silence.
pub(super) fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .copied()
        .map(finite)
        .map(f32::abs)
        .fold(0.0, f32::max)
}
