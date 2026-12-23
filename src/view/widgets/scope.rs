//! Oscilloscope: a source's newest samples, held on a trigger.
//!
//! Only `core`, `alloc` and ratatui's no_std widgets, so it can draw on an
//! embedded display.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::canvas::{Canvas, Line as Segment};
use ratatui::widgets::Widget;

pub(crate) struct Scope {
    cycles: f32,
    /// kept after the key lifts, so a release tail stays triggered
    hz: Option<f32>,
}

impl Scope {
    /// A window needs one more cycle of history than it draws, to find its
    /// trigger in.
    pub(crate) fn new(cycles: f32) -> Self {
        Self { cycles, hz: None }
    }

    /// `None` keeps the last pitch.
    pub(crate) fn tune(&mut self, hz: Option<f32>) {
        if let Some(hz) = hz.filter(|hz| *hz > 0.0) {
            self.hz = Some(hz);
        }
    }

    /// Starts on the newest rising zero crossing with room after it; empty
    /// before any pitch is known.
    pub(crate) fn window<'a>(&self, history: &'a [f32], sample_rate: f32) -> &'a [f32] {
        let Some(hz) = self.hz else {
            return &[];
        };
        // by hand: f32::round is not in core
        let len = (self.cycles * sample_rate / hz + 0.5) as usize;
        window(history, len)
    }
}

/// Falls back to the last `len` when no crossing has room, so the wave at
/// least shows while it jitters.
fn window(samples: &[f32], len: usize) -> &[f32] {
    let len = len.min(samples.len());
    let last = samples.len() - len;
    let start = (1..=last)
        .rev()
        .find(|&i| samples[i - 1] < 0.0 && samples[i] >= 0.0)
        .unwrap_or(last);
    &samples[start..start + len]
}

/// A fixed -1..1 axis, so clipping reads as a flat top rather than being
/// scaled away. Joined samples keep a high pitch from drawing as dots.
pub(crate) struct Oscilloscope<'a> {
    /// oldest first, already triggered
    pub(crate) wave: &'a [f32],
    pub(crate) trace: Color,
    /// the zero line
    pub(crate) grid: Color,
}

/// One dot column's samples: the first and last join its neighbors, the
/// lowest and highest span it.
#[derive(Clone, Copy)]
struct Column {
    dot: usize,
    first: usize,
    low: usize,
    high: usize,
    last: usize,
}

impl Widget for Oscilloscope<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let wave = self.wave;
        let span = wave.len().saturating_sub(1).max(1) as f64;
        // the dot column the canvas puts a sample in, as it rounds
        let dots = f64::from(area.width) * 2.0 - 1.0;
        let dot = |i: usize| {
            let at = i as f64 * dots / span;
            // half away from zero by hand: f64::round is not in core
            let whole = at as usize;
            whole + usize::from(at - whole as f64 >= 0.5)
        };
        let point = |i: usize| (i as f64, f64::from(wave[i]));
        Canvas::default()
            .marker(Marker::Braille)
            .x_bounds([0.0, span])
            .y_bounds([-1.0, 1.0])
            .paint(|ctx| {
                ctx.draw(&Segment::new(0.0, 0.0, span, 0.0, self.grid));
                ctx.layer();
                // silence before the first samples, drawn as silence after
                if wave.is_empty() {
                    ctx.draw(&Segment::new(0.0, 0.0, span, 0.0, self.trace));
                }
                let mut line = |from: usize, to: usize| {
                    let ((x1, y1), (x2, y2)) = (point(from), point(to));
                    ctx.draw(&Segment::new(x1, y1, x2, y2, self.trace));
                };
                // the same lines the per-sample drawing made, one run per
                // column plus a join to the next
                let mut column: Option<Column> = None;
                for i in 0..wave.len() {
                    match column.as_mut() {
                        Some(c) if c.dot == dot(i) => {
                            if wave[i] < wave[c.low] {
                                c.low = i;
                            }
                            if wave[i] > wave[c.high] {
                                c.high = i;
                            }
                            c.last = i;
                        }
                        _ => {
                            if let Some(c) = column {
                                line(c.low, c.high);
                                line(c.last, i);
                            }
                            column = Some(Column {
                                dot: dot(i),
                                first: i,
                                low: i,
                                high: i,
                                last: i,
                            });
                        }
                    }
                }
                if let Some(c) = column.filter(|c| c.first < c.last) {
                    line(c.low, c.high);
                }
            })
            .render(area, buf);
    }
}

#[cfg(test)]
mod tests;
