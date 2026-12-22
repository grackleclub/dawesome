use super::*;

/// The log section of the stats block, in `area`: a divider across
/// `block`'s borders titled `log` and the counts at the shown level, the
/// level centred on it, then the tail. Its name is highlighted while
/// `focused`; the key that cycles the level draws in `badge`, and the
/// divider's line in `border`, as the pane's own. Returns where the level
/// and the counts went.
#[allow(clippy::too_many_arguments)]
pub(super) fn log_section(
    frame: &mut Frame,
    block: Rect,
    area: Rect,
    log: &Log,
    look: &Look,
    focused: bool,
    key: Option<Key>,
    badge: Style,
    border: Style,
) -> LogPlaced {
    let [divider, tail] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let divider = Rect {
        x: block.x,
        width: block.width,
        ..divider
    };
    let line = ratatui::symbols::line::NORMAL;
    let fill = usize::from(divider.width).saturating_sub(2);
    frame.render_widget(
        Line::from(vec![
            Span::raw(line.vertical_right),
            Span::raw(line.horizontal.repeat(fill)),
            Span::raw(line.vertical_left),
        ])
        .style(border),
        divider,
    );
    let mut title = log_title(log, look);
    // ` log`, ` · `, then the warn count and its gap while warnings show,
    // then the error count
    let warned = log.level() <= Severity::Warn;
    if let Some(name) = title.spans.first_mut().filter(|_| focused) {
        name.style = Style::new().reversed().fg(look.navigate);
    }
    let after = Rect {
        x: divider.x.saturating_add(1).min(divider.right()),
        width: divider.width.saturating_sub(2),
        ..divider
    };
    let mut level = keyed("verbosity", key, badge);
    level.spans.push(Span::raw("· "));
    // in the colour its rows take below
    let shown = log.level();
    let ink = Color::from_crossterm(crate::view::log::level_color(shown.label()));
    level
        .spans
        .push(Span::styled(shown.name(), Style::new().fg(ink)));
    level.spans.push(Span::raw(" "));
    // centred, unless that runs into the title: then a cell of border
    // after it
    let wide = |line: &Line| u16::try_from(line.width()).unwrap_or(u16::MAX);
    let centred = divider.x + divider.width.saturating_sub(wide(&level)) / 2;
    let x = centred
        .max(after.x.saturating_add(wide(&title)).saturating_add(1))
        .min(after.right());
    let at = Rect {
        x,
        width: after.right() - x,
        ..divider
    };
    // the words keep their own ink over a coloured line
    own_ink(level.spans.iter_mut().chain(title.spans.iter_mut()));
    let error = if warned { 4 } else { 2 };
    let placed = LogPlaced {
        verbosity: spans_at(at, &level.spans, 0..level.spans.len()),
        warn: match warned {
            true => spans_at(after, &title.spans, 2..3),
            false => Rect::default(),
        },
        error: spans_at(after, &title.spans, error..error + 1),
    };
    frame.render_widget(level, at);
    frame.render_widget(title, after);
    let tail = tail.inner(ratatui::layout::Margin::new(1, 0));
    frame.render_widget(Paragraph::new(log_tail(log, tail.height)), tail);
    placed
}

/// Where the log's border drew what a click can land on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LogPlaced {
    /// `verbosity` and the level it shows
    pub(super) verbosity: Rect,
    /// empty while warnings are not shown
    pub(super) warn: Rect,
    pub(super) error: Rect,
}

/// ` log · ⚠ 1  × 0 `: the session's counts of the levels shown, then how
/// many newer events wait below a held view, and any lost to a full queue.
pub(super) fn log_title(log: &Log, look: &Look) -> Line<'static> {
    let (error, warn) = log.counts();
    let counts = crate::log::queue::Counts { warn, error };
    let shown = super::footer::counts(look, counts, log.level() <= Severity::Warn);
    let mut title = vec![Span::raw(" log"), Span::raw(" · ")];
    title.extend(shown);
    // the counts' trailing pad goes last
    title.pop();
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
    let events = shown.into_iter().skip(scrolled).map(|event| {
        let pretty = crate::view::log::Pretty {
            time: Some(crate::view::log::clock(&event.timestamp)),
            level: event.severity.label(),
            source: Some(crate::view::log::Column {
                name: &event.target,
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
