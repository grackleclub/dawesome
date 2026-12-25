use super::*;

/// One latency row: a stage, its spread, and its budget.
pub(super) struct Stage {
    pub(super) name: &'static str,
    pub(super) spread: Option<Spread<Duration>>,
    pub(super) budget: Budget,
}

/// The stages in signal order, then their per-key total.
pub(super) fn stages(latency: &Latency, config: &TuiConfig) -> Vec<Stage> {
    let stage = |name, window: &Window<Duration>, budget| Stage {
        name,
        spread: window.spread(),
        budget,
    };
    vec![
        stage("input", &latency.input, config.input_budget),
        stage("midi", &latency.midi, config.midi_budget),
        stage("render", &latency.render, config.render_budget),
        stage("output", &latency.output, config.output_budget),
        stage("total", &latency.total, config.total_budget),
    ]
}

/// A number column's header, and the value it shows.
pub(super) type Column = (&'static str, fn(&Spread<Duration>) -> Duration);

/// Which number columns a latency row shows, and whether it has a bar,
/// for the width it has.
pub(super) fn latency_columns(width: u16) -> (&'static [Column], bool) {
    const ALL: [Column; 3] = [("p50", |s| s.p50), ("p99", |s| s.p99), ("max", |s| s.max)];
    const P99: [Column; 1] = [("p99", |s| s.p99)];
    match width {
        width if width >= LATENCY_FULL => (&ALL, true),
        width if width >= LATENCY_BAR => (&P99, true),
        _ => (&ALL, false),
    }
}

/// The output's least latency: one buffer at the device's rate.
pub(super) struct Floor {
    /// frames the last callback was handed; 0 before the first
    pub(super) frames: u32,
    /// frames asked of the device; `None` left it to the platform
    pub(super) requested: Option<u32>,
    /// Hz; 0 when unknown
    pub(super) rate: f32,
}

impl Floor {
    pub(super) fn ms(&self) -> Option<f32> {
        (self.frames > 0 && self.rate > 0.0).then(|| self.frames as f32 / self.rate * 1e3)
    }

    /// `128 (buffer.size, default) / 48000 (sample rate, system) = 2.67ms`,
    /// and whether the device gave a buffer other than the one asked for.
    /// No setting asks for a rate, so the system's is always the one.
    pub(super) fn label(&self) -> (String, bool) {
        let Some(ms) = self.ms() else {
            return ("—".to_string(), false);
        };
        let (frames, rate) = (self.frames, self.rate);
        let (size, differs) = match self.requested {
            None => ("buffer.size, default".to_string(), false),
            Some(asked) if asked == frames => ("buffer.size".to_string(), false),
            Some(asked) => (format!("buffer.size, asked {asked}"), true),
        };
        let label = format!("{frames} ({size}) / {rate:.0} (sample rate, system) = {ms:.2}ms");
        (label, differs)
    }
}

/// The header, then one row per stage: label, numbers in ms, and a bar on
/// one log scale shared by every row, so bars compare across rows. Under
/// them, the floor on the same scale, then cpu on its own.
#[allow(clippy::too_many_arguments)]
pub(super) fn latency_rows(
    frame: &mut Frame,
    area: Rect,
    stages: &[Stage],
    floor: &Floor,
    load: f32,
    scale: Scale,
    look: &Look,
) {
    let dim = Style::new().fg(look.color.meter_inactive);
    let (columns, has_bar) = latency_columns(area.width);
    let mut widths = vec![Constraint::Length(STAGE_WIDTH)];
    widths.extend(columns.iter().map(|_| Constraint::Length(NUMBER_WIDTH)));
    widths.push(Constraint::Min(0));
    let split = |row: Rect| Layout::horizontal(widths.clone()).spacing(1).split(row);
    let right = |text: String| Line::from(text).right_aligned();

    let mut rows = area.rows();
    let Some(header) = rows.next() else {
        return;
    };
    let cells = split(header);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    frame.render_widget(Line::from("latency").style(bold), cells[0]);
    for ((name, _), &cell) in columns.iter().zip(&cells[1..]) {
        frame.render_widget(right((*name).to_string()).style(bold), cell);
    }
    if has_bar {
        axis(
            frame.buffer_mut(),
            cells[cells.len() - 1],
            Style::new(),
            scale,
        );
    }

    for (stage, row) in stages.iter().zip(rows.by_ref()) {
        let cells = split(row);
        frame.render_widget(Line::from(stage.name), cells[0]);
        for ((_, pick), &cell) in columns.iter().zip(&cells[1..]) {
            let text = match &stage.spread {
                Some(spread) => format!("{:.2}", ms(pick(spread))),
                None => "—".to_string(),
            };
            frame.render_widget(right(text), cell);
        }
        if has_bar {
            range(frame, cells[cells.len() - 1], stage, scale, look);
        }
    }

    let summary = |frame: &mut Frame, row: Rect, [name, what]: [&'static str; 2], short: String| {
        let cells = split(row);
        let numbers = cells[1].union(cells[columns.len()]);
        frame.render_widget(Line::from(name), cells[0]);
        // the description ends where the numbers do, or the figure stands
        // there when no bar fits beside them
        match has_bar {
            true => {
                // past the name and a space; left out where it would not fit
                // whole, as when only p99's column is shown
                let span = cells[0].union(numbers);
                let skip = name.len() as u16 + 1;
                let what = format!("({what})");
                if what.len() as u16 + skip <= span.width {
                    let area = Rect {
                        x: span.x + skip,
                        width: span.width - skip,
                        ..span
                    };
                    let line = Line::from(Span::styled(what, dim)).right_aligned();
                    frame.render_widget(line, area);
                }
            }
            false => frame.render_widget(right(short), numbers),
        }
        cells[cells.len() - 1]
    };
    let Some(row) = rows.next() else {
        return;
    };
    let ms = floor.ms();
    let short = ms.map_or("—".to_string(), |ms| format!("{ms:.2}"));
    let track = summary(frame, row, ["floor", "system best possible"], short);
    if has_bar {
        // a buffer alone past the total's budget leaves no room for the rest
        let total = stages.last().map(|stage| stage.budget);
        let (warn, danger) = total.map_or((1.0, 1.0), |budget| {
            (scale.at(budget.warn), scale.at(budget.danger))
        });
        let (label, differs) = floor.label();
        let ink = match differs {
            true => Style::new().fg(look.color.meter_warn),
            false => Style::new(),
        };
        let at = ms.map_or(0.0, |ms| scale.at(ms));
        bar(frame.buffer_mut(), track, at, warn, danger, look);
        let fill = look.health(at, warn, danger);
        left_label(frame.buffer_mut(), track, at, &label, ink, fill, look);
    }

    let Some(row) = rows.next() else {
        return;
    };
    if has_bar {
        let track = split(row)[columns.len() + 1];
        cpu_axis(frame.buffer_mut(), track, Style::new());
    }
    let Some(row) = rows.next() else {
        return;
    };
    let percent = format!("{:.1}%", load * 100.0);
    let track = summary(frame, row, ["cpu", "budget used"], percent.clone());
    if has_bar {
        // full scale is the deadline itself, so a healthy stream reads
        // nearly empty; that space is the headroom polyphony gets to spend
        bar(frame.buffer_mut(), track, load, 0.5, 0.9, look);
        let inner = CPU_TICKS.iter().map(|&(at, _)| at);
        rule(
            frame.buffer_mut(),
            track,
            load,
            inner.filter(|&at| at > 0.0 && at < 1.0),
        );
        let fill = look.health(load, 0.5, 0.9);
        left_label(
            frame.buffer_mut(),
            track,
            load,
            &percent,
            Style::new(),
            fill,
            look,
        );
    }
}

/// `label` from a bar's left edge, a cell in: on the fill it takes the
/// fill's color as its background, as a gauge's centered label does.
fn left_label(
    buffer: &mut ratatui::buffer::Buffer,
    area: Rect,
    ratio: f32,
    label: &str,
    ink: Style,
    fill: Color,
    look: &Look,
) {
    let filled = ratio.clamp(0.0, 1.0) * f32::from(area.width);
    let track = look.color.meter_inactive;
    let cells = (area.left() + 1..area.right()).zip(label.chars());
    for (x, ch) in cells {
        let style = match f32::from(x - area.left()) < filled {
            true => Style::new().fg(track).bg(fill),
            false => ink,
        };
        if let Some(cell) = buffer.cell_mut((x, area.top())) {
            cell.set_char(ch).set_style(style);
        }
    }
}

/// cpu's axis in quarters: its labels, and a rule at each between its ends.
const CPU_TICKS: [(f32, &str); 5] = [
    (0.0, "0%"),
    (0.25, "25%"),
    (0.5, "50%"),
    (0.75, "75%"),
    (1.0, "100%"),
];

/// A `┼` at each of `ticks`, as fractions of `area`, where `filled` has not
/// covered it.
fn rule(
    buffer: &mut ratatui::buffer::Buffer,
    area: Rect,
    filled: f32,
    ticks: impl Iterator<Item = f32>,
) {
    let filled = filled * f32::from(area.width);
    for at in ticks {
        let x = cell_at(at, area.width);
        if f32::from(x) < filled {
            continue;
        }
        if let Some(cell) = buffer.cell_mut((area.left() + x, area.top())) {
            cell.set_symbol("┼").set_fg(Color::Reset);
        }
    }
}

fn cpu_axis(buffer: &mut ratatui::buffer::Buffer, area: Rect, style: Style) {
    let mut free = area.left();
    for (at, label) in CPU_TICKS {
        let width = label.chars().count() as u16;
        let x = (area.left() + cell_at(at, area.width)).min(area.right().saturating_sub(width));
        if x >= free && x + width <= area.right() {
            buffer.set_string(x, area.top(), label, style);
            free = x + width + 1;
        }
    }
}

pub(super) fn ms(at: Duration) -> f32 {
    at.as_secs_f32() * 1e3
}

/// The latency bars' shared log scale, from `settings.lua`.
#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub(super) floor_ms: f32,
    pub(super) ceil_ms: f32,
}

impl Scale {
    pub(super) fn at(self, ms: f32) -> f32 {
        meter::ms_scale(ms, self.floor_ms, self.ceil_ms)
    }

    pub(super) fn decades(self) -> Vec<f32> {
        meter::decades(self.floor_ms, self.ceil_ms)
    }
}

/// The cell `scaled` falls in across `width`.
pub(super) fn cell_at(scaled: f32, width: u16) -> u16 {
    ((scaled * f32::from(width)) as u16).min(width.saturating_sub(1))
}

/// Decade labels across the bar column, each left out where it would run
/// into the one before or off the end.
pub(super) fn axis(buffer: &mut ratatui::buffer::Buffer, area: Rect, style: Style, scale: Scale) {
    let mut free = area.left();
    let decades = scale.decades();
    for &decade in &decades {
        let label = format!("{}ms", meter::decade_label(decade));
        let width = label.chars().count() as u16;
        let x = (area.left() + cell_at(scale.at(decade), area.width))
            .min(area.right().saturating_sub(width));
        if x >= free && x + width <= area.right() {
            buffer.set_string(x, area.top(), &label, style);
            free = x + width + 1;
        }
    }
}

/// p50 as the fill, colored by the stage's budget; then decade ticks on the
/// empty track, a heavy p99 tick, and a light max marker, written over it
/// cell by cell, with max winning where they share a cell.
pub(super) fn range(frame: &mut Frame, area: Rect, stage: &Stage, scale: Scale, look: &Look) {
    let (warn, danger) = (scale.at(stage.budget.warn), scale.at(stage.budget.danger));
    let p50 = stage.spread.map_or(0.0, |s| scale.at(ms(s.p50)));
    bar(frame.buffer_mut(), area, p50, warn, danger, look);

    let inner = scale
        .decades()
        .into_iter()
        .filter(|&decade| decade > scale.floor_ms && decade < scale.ceil_ms);
    rule(
        frame.buffer_mut(),
        area,
        p50,
        inner.map(|decade| scale.at(decade)),
    );
    let buffer = frame.buffer_mut();
    let y = area.top();

    let Some(spread) = stage.spread else {
        return;
    };
    let p99 = scale.at(ms(spread.p99));
    let marks = [
        ("┃", look.health(p99, warn, danger)),
        ("│", look.color.meter_max),
    ];
    for ((symbol, color), at) in marks.into_iter().zip([p99, scale.at(ms(spread.max))]) {
        let x = area.left() + cell_at(at, area.width);
        if let Some(cell) = buffer.cell_mut((x, y)) {
            cell.set_symbol(symbol).set_fg(color);
        }
    }
}
