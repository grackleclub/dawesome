use super::*;

const INFO: &str = "✓";
const DEBUG: &str = "›";

/// The log section: a divider titled with the level, then the counts,
/// then the tail. Returns where the level and the counts went.
#[allow(clippy::too_many_arguments)]
pub(super) fn log_section(
    frame: &mut Frame,
    block: Rect,
    area: Rect,
    log: &Log,
    wrap: bool,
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
    let after = Rect {
        x: divider.x.saturating_add(1).min(divider.right()),
        width: divider.width.saturating_sub(2),
        ..divider
    };
    let mut level = keyed("verbosity", key, badge);
    level.spans.push(Span::raw("· "));
    // in the color its rows take below
    let shown = log.level();
    let ink = look.ink(crate::view::log::Ink::level(shown.label()));
    level.spans.push(Span::styled(
        shown.name().to_uppercase(),
        Style::new().fg(ink),
    ));
    // padded to the widest level, so the counts hold still as it cycles
    let widest = [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ]
    .map(|severity| severity.name().len())
    .into_iter()
    .max()
    .unwrap_or(0);
    let pad = widest - shown.name().len();
    level.spans.push(Span::raw(" ".repeat(pad + 1)));
    if focused {
        for span in &mut level.spans {
            if span.style.fg.is_none() {
                span.style = span.style.fg(look.color.navigate);
            }
            span.style = span.style.reversed();
        }
    }
    // the counts after the level, a line's cell between them
    let wide = |line: &Line| u16::try_from(line.width()).unwrap_or(u16::MAX);
    let x = after
        .x
        .saturating_add(wide(&level))
        .saturating_add(1)
        .min(after.right());
    let counts = Rect {
        x,
        width: after.right() - x,
        ..divider
    };
    // the words keep their own ink over a colored line
    own_ink(level.spans.iter_mut().chain(title.spans.iter_mut()));
    // each count is its mark and its number, after the leading pad
    let placed = LogPlaced {
        verbosity: spans_at(after, &level.spans, 0..level.spans.len()),
        warn: spans_at(counts, &title.spans, 7..9),
        error: spans_at(counts, &title.spans, 10..12),
    };
    frame.render_widget(level, after);
    frame.render_widget(title, counts);
    let tail = tail.inner(ratatui::layout::Margin::new(1, 0));
    frame.render_widget(Paragraph::new(log_tail(log, tail, wrap, look)), tail);
    placed
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LogPlaced {
    pub(super) verbosity: Rect,
    pub(super) warn: Rect,
    pub(super) error: Rect,
}

/// ` › 3  ✓ 9  ⚠ 1  × 0 `, each mark always in its level's color,
/// then events waiting below a held view, and any lost to a full queue.
pub(super) fn log_title(log: &Log, look: &Look) -> Line<'static> {
    let marks = [
        (Severity::Debug, DEBUG, look.color.log_debug),
        (Severity::Info, INFO, look.color.log_info),
        (
            Severity::Warn,
            look.marks.warning.as_str(),
            look.color.log_warn,
        ),
        (
            Severity::Error,
            look.marks.error.as_str(),
            look.color.log_error,
        ),
    ];
    let mut title = vec![Span::raw(" ")];
    for (n, (severity, mark, color)) in marks.into_iter().enumerate() {
        if n > 0 {
            title.push(Span::raw("  "));
        }
        title.push(Span::styled(mark.to_string(), Style::new().fg(color)));
        title.push(Span::raw(format!(" {}", log.count(severity))));
    }
    if let newer @ 1.. = log.newer() {
        title.push(Span::raw(format!("  ↓ {newer} newer")));
    }
    if let lost @ 1.. = log.lost() {
        title.push(Span::styled(
            format!("  {lost} lost"),
            Style::new().fg(look.color.log_warn),
        ));
    }
    title.push(Span::raw(" "));
    Line::from(title)
}

/// `area`'s rows with the newest event at the bottom and the top row dimmed,
/// its colors kept. An event wider than `area` wraps onto more rows, or ends
/// in `…` when not `wrap`.
pub(super) fn log_tail(log: &Log, area: Rect, wrap: bool, look: &Look) -> Vec<Line<'static>> {
    let (rows, width) = (usize::from(area.height), usize::from(area.width));
    let shown = log.shown();
    let scrolled = shown.len().saturating_sub(rows);
    let events = shown.into_iter().skip(scrolled).flat_map(|event| {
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
            let style = ink.map_or(Style::new(), |ink| Style::new().fg(look.ink(ink)));
            Span::styled(text, style)
        });
        fit(Line::from(spans.collect::<Vec<_>>()), width, wrap)
    });
    let events: Vec<_> = events.collect();
    let blank = rows.saturating_sub(events.len());
    let newest = events.into_iter().rev().take(rows).rev();
    let body = std::iter::repeat_n(Line::default(), blank).chain(newest);
    // the newest row never fades
    let fading = usize::from(rows > 1);
    body.enumerate()
        .map(|(row, line)| match row < fading {
            true => line.patch_style(Modifier::DIM),
            false => line,
        })
        .collect()
}

/// `line` as rows at most `width` wide: broken across them when `wrap`,
/// else one row ending in `…`.
fn fit(line: Line<'static>, width: usize, wrap: bool) -> Vec<Line<'static>> {
    // narrower than an ellipsis and a column: the pane clips it
    if line.width() <= width || width < 2 {
        return vec![line];
    }
    let line = trimmed(line);
    match (line.width() <= width, wrap) {
        (true, _) => vec![line],
        (false, true) => broken(&line, width),
        (false, false) => {
            let mut head = broken(&line, width - 1).swap_remove(0);
            head.spans.push(Span::raw("…"));
            vec![head]
        }
    }
}

/// `line` without its trailing blanks, so column padding never overflows.
fn trimmed(mut line: Line<'static>) -> Line<'static> {
    while let Some(last) = line.spans.last_mut() {
        let kept = last.content.trim_end().len();
        if kept > 0 {
            last.content.to_mut().truncate(kept);
            break;
        }
        line.spans.pop();
    }
    line
}

/// `line` broken into rows at most `width` wide, each span keeping its style.
fn broken(line: &Line<'static>, width: usize) -> Vec<Line<'static>> {
    let (mut rows, mut row, mut used) = (Vec::new(), Vec::new(), 0);
    for span in &line.spans {
        let mut piece = String::new();
        for grapheme in span.styled_graphemes(Style::new()) {
            let wide = Span::raw(grapheme.symbol).width();
            if used + wide > width && used > 0 {
                if !piece.is_empty() {
                    row.push(Span::styled(std::mem::take(&mut piece), span.style));
                }
                rows.push(Line::from(std::mem::take(&mut row)));
                used = 0;
            }
            piece.push_str(grapheme.symbol);
            used += wide;
        }
        if !piece.is_empty() {
            row.push(Span::styled(piece, span.style));
        }
    }
    rows.push(Line::from(row));
    rows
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
