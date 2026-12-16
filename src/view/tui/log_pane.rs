use super::*;

/// How the log pane marks its counts, fixed for a session.
pub(super) struct Look {
    /// the error snippets' marks
    pub(super) marks: miette::ThemeCharacters,
}

impl Look {
    pub(super) fn now() -> Self {
        Self {
            marks: miette::ThemeCharacters::unicode(),
        }
    }
}

/// The log section of the stats block, in `area`: a divider across
/// `block`'s borders titled with the session's counts, then the tail.
pub(super) fn log_section(frame: &mut Frame, block: Rect, area: Rect, log: &Log, look: &Look) {
    let [divider, tail] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let divider = Rect {
        x: block.x,
        width: block.width,
        ..divider
    };
    let line = ratatui::symbols::line::NORMAL;
    let title = log_title(log, look);
    let fill = usize::from(divider.width).saturating_sub(title.width() + 2);
    let mut spans = vec![Span::raw(line.vertical_right)];
    spans.extend(title.spans);
    spans.push(Span::raw(line.horizontal.repeat(fill)));
    spans.push(Span::raw(line.vertical_left));
    frame.render_widget(Line::from(spans), divider);
    let tail = tail.inner(ratatui::layout::Margin::new(1, 0));
    frame.render_widget(Paragraph::new(log_tail(log, tail.height)), tail);
}

/// ` log  × 0  ⚠ 0 `: the session's errors and warnings, then how many
/// newer events wait below a held view, and any lost to a full queue.
pub(super) fn log_title(log: &Log, look: &Look) -> Line<'static> {
    let count = |mark: &str, count: u64, color: Color| {
        let color = if count == 0 { Color::Green } else { color };
        Span::styled(format!("  {mark} {count}"), Style::new().fg(color))
    };
    let (errors, warnings) = log.counts();
    let mut title = vec![
        Span::raw(" log"),
        count(&look.marks.error, errors, Color::Red),
        count(&look.marks.warning, warnings, Color::Yellow),
    ];
    if let newer @ 1.. = log.newer() {
        title.push(Span::raw(format!("  ↓ {newer} newer")));
    }
    if let lost @ 1.. = log.lost() {
        title.push(Span::styled(
            format!("  {lost} lost"),
            Style::new().fg(Color::Yellow),
        ));
    }
    title.push(Span::raw(" "));
    Line::from(title)
}

/// `rows` rows with the newest event at the bottom and the top row dimmed,
/// its colours kept.
pub(super) fn log_tail(log: &Log, rows: u16) -> Vec<Line<'static>> {
    let rows = usize::from(rows);
    let shown = log.shown();
    let (blank, scrolled) = (
        rows.saturating_sub(shown.len()),
        shown.len().saturating_sub(rows),
    );
    let width = log
        .shown()
        .skip(scrolled)
        .map(|event| event.target.chars().count())
        .max()
        .unwrap_or(0);
    let events = shown.skip(scrolled).map(|event| {
        let pretty = crate::view::log::Pretty {
            time: crate::view::log::clock(&event.timestamp),
            level: event.severity.label(),
            source: Some(crate::view::log::Column {
                name: &event.target,
                width,
                outside: false,
            }),
            message: &event.message,
            fields: event
                .fields
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect(),
        };
        let spans = pretty.pieces(false).into_iter().map(|(text, ink)| {
            let style = ink.map_or(Style::new(), |ink| {
                Style::new().fg(Color::from_crossterm(ink))
            });
            Span::styled(text, style)
        });
        Line::from(spans.collect::<Vec<_>>())
    });
    let body = std::iter::repeat_n(Line::default(), blank).chain(events);
    // the newest row never fades
    let fading = usize::from(rows > 1);
    body.enumerate()
        .map(|(row, line)| match row < fading {
            true => line.patch_style(Modifier::DIM),
            false => line,
        })
        .collect()
}

/// Move `log` as asked between the glances `seen` and `now`: any jump to
/// an end made since, then the lines after it.
pub(super) fn scroll_log(log: &mut Log, seen: &Scroll, now: &Scroll) {
    if now.jumps == seen.jumps {
        log.scroll(now.lines - seen.lines);
        return;
    }
    match now.jump {
        Jump::Top => log.scroll(i64::MAX),
        Jump::End => log.follow(),
    }
    log.scroll(now.lines);
}
