use super::*;

/// Everything one frame is drawn from, gathered once per iteration.
///
/// Grouped rather than passed positionally: the list had reached the point
/// where the order of eight arguments was the only thing telling them apart,
/// and whatever a second screen needs will land here too.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    /// the focus pane's scope window, oldest first
    pub(super) wave: &'a [f32],
    pub(super) transform: &'a Transform,
    /// the focused stream's, which places its bins in hz
    pub(super) sample_rate: f32,
    pub(super) keymap: &'a Keymap,
    pub(super) glance: &'a Glance,
    pub(super) snap: &'a Snapshot,
    pub(super) peak: &'a Meter,
    /// input.audio's level; `None` when the device has none open
    pub(super) heard: Option<&'a Meter>,
    pub(super) activity: &'a Activity,
    pub(super) freqs: &'a Freqs,
    pub(super) names: &'a Names,
    pub(super) gating: Gating,
    /// the meter's floor, from `settings.lua`
    pub(super) floor_db: f32,
    pub(super) latency: &'a [Stage],
    /// frames drawn in the last second
    pub(super) fps: usize,
    /// frames per callback asked of the device; `None` left it to the
    /// platform
    pub(super) requested: Option<u32>,
    pub(super) config: &'a TuiConfig,
    /// about the config, in the footer when nothing newer is
    pub(super) notice: Option<&'static str>,
    pub(super) midi: &'a str,
    pub(super) log: &'a Log,
    pub(super) look: &'a Look,
    /// where this frame put what a click or the wheel can land on
    pub(super) hits: &'a Hits,
    pub(super) topology: &'a Topology,
    pub(super) grid: &'a Grid,
    /// per node, indexed by `Monitor as usize`
    pub(super) shown: &'a [[bool; 4]],
    /// per node; `Some` for each tapped one
    pub(super) taps: &'a [Option<Tap>],
    /// the newest warn or error, from [`Latest::at`]
    pub(super) message: Option<(&'a str, Severity, bool)>,
    pub(super) counts: Counts,
}

/// The buffer the device gave, and whether it differs from the one asked
/// for. `got` is 0 before the first callback.
pub(super) fn buffer(requested: Option<u32>, got: u32) -> (String, bool) {
    let shown = match got {
        0 => "—".to_string(),
        frames => frames.to_string(),
    };
    match requested {
        None => (format!("buffer {shown} (default)"), false),
        Some(asked) if got == 0 || got == asked => (format!("buffer {asked}"), false),
        Some(asked) => (format!("buffer {shown} (asked {asked})"), true),
    }
}

pub(super) fn fps_style(fps: usize, config: &TuiConfig) -> Style {
    match fps {
        fps if (fps as f32) < config.fps.danger => Style::new().fg(Color::Red),
        fps if (fps as f32) < config.fps.warn => Style::new().fg(Color::Yellow),
        _ => Style::new(),
    }
}

/// The one status line: the buffer, the view's rate, and the MIDI ports.
/// Faults are counted in the footer, since every fault logs.
pub(super) fn status(
    snap: &Snapshot,
    requested: Option<u32>,
    fps: usize,
    midi: &str,
    config: &TuiConfig,
) -> Line<'static> {
    let (buffer, differs) = buffer(requested, snap.buffer_frames);
    let buffer_style = match differs {
        true => Style::new().fg(Color::Yellow),
        false => Style::new(),
    };
    Line::from(vec![
        Span::styled(buffer, buffer_style),
        Span::styled(format!("  view {fps} fps"), fps_style(fps, config)),
        Span::raw(match midi {
            "" => String::new(),
            midi => format!("  {midi}"),
        }),
    ])
}

/// Top to bottom: the tree, the focused node, the debug pane while it
/// shows, then the footer, which has no border.
pub(super) fn draw(frame: &mut Frame, view: &View) {
    let View {
        keymap,
        glance,
        config,
        look,
        hits,
        topology,
        grid,
        shown,
        taps,
        ..
    } = *view;

    let [panes, footer_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(frame.area());

    let floors = &config.monitor_floor;
    let monitors = |node: usize, monitor: Monitor| {
        let tap = taps.get(node).and_then(Option::as_ref);
        Tiny {
            monitor,
            wave: tap.map_or(&[], |tap| &tap.wave),
            amplitudes: tap.map_or(&[], |tap| tap.transform.amplitudes()),
            level: tap.map_or(0.0, |tap| tap.meter.level()),
            clipped: tap.is_some_and(|tap| tap.clipped),
            reading: tap.and_then(Tap::reading),
            floors,
        }
    };
    let tree = Tree {
        topology,
        grid,
        focus: glance.focus,
        mode: glance.mode,
        shown,
        monitors: &monitors,
        floors,
        look,
    };

    // the tree is sized to what it draws; the focus pane takes the rest,
    // so the graphs grow with the window
    let tree_rows = tree.height(panes.width.saturating_sub(2)) + 2;
    let mut rows = vec![Constraint::Length(tree_rows), Constraint::Min(0)];
    if glance.debug {
        rows.push(Constraint::Length(STATS_ROWS + config.log_rows + 1 + 2));
    }
    let areas = Layout::vertical(rows)
        .spacing(Spacing::Overlap(1))
        .split(panes);

    let tree_block = pane().title(" tree ");
    let tree_inner = tree_block.inner(areas[0]);
    frame.render_widget(tree_block, areas[0]);
    hits.tree.set(areas[0]);
    for (at, area) in hits.nodes.iter().zip(tree.areas(tree_inner)) {
        at.set(area);
    }
    frame.render_widget(tree, tree_inner);

    focus(frame, areas[1], view);

    match areas.get(2) {
        Some(&area) => debug(frame, area, view),
        // nothing to scroll while it is hidden
        None => hits.log.set(Rect::default()),
    }

    let focused = topology.nodes.get(glance.focus);
    frame.render_widget(
        Footer {
            mode: glance.mode,
            instrument: focused
                .filter(|_| glance.mode == Mode::Instrument)
                .map(|node| node.label.as_str()),
            octave: glance.octave,
            message: view.message,
            counts: view.counts,
            notice: glance.notice,
            config: view.notice,
            look,
        },
        footer_area,
    );

    // last, so it lands on top of everything already drawn
    if glance.help {
        popup(frame, " keymap ", help(keymap), " any key closes ");
    }
    if glance.asking {
        popup(frame, " quit ", vec![Line::from("quit? (y/n)")], "");
    }
}

/// The focused node at full size: its scope over its spectrum, titled by
/// its label, beside the notes while the keyboard plays it.
fn focus(frame: &mut Frame, area: Rect, view: &View) {
    let View {
        wave,
        transform,
        sample_rate,
        keymap,
        glance,
        freqs,
        names,
        gating,
        config,
        topology,
        shown,
        taps,
        look,
        ..
    } = *view;
    let Some(node) = topology.nodes.get(glance.focus) else {
        return;
    };
    let titled = |word: &str, keys: &[Key]| match keys.first() {
        Some(&key) => prefixed(word, key, shortcut(glance.mode, look)),
        None => Line::from(format!(" {word} ")),
    };

    let area = match glance.mode {
        Mode::Instrument => {
            let [notes, rest] =
                Layout::horizontal([Constraint::Length(INPUT_WIDTH), Constraint::Min(0)])
                    .spacing(Spacing::Overlap(1))
                    .areas(area);
            let block = pane().title(" notes ");
            let inner = block.inner(notes);
            frame.render_widget(block, notes);
            frame.render_widget(state(keymap, glance, freqs, names, gating), inner);
            rest
        }
        Mode::Normal => area,
    };

    // the scope reads the focused node's stream, so a channel picked on it
    // is named beside its label
    let pick = match (node.stream, glance.scope) {
        (Some(stream), Selection { stream: at, pick }) if stream == at => match pick {
            Pick::Channel(channel) => format!(" ch {}", channel + 1),
            Pick::Mix => String::new(),
        },
        _ => String::new(),
    };
    let title = format!(" focus: {}{pick} ", node.label);
    if node.stream.is_none() {
        let block = pane().title(title);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(
            Line::from("not tapped").style(Style::new().fg(view.look.dim)),
            inner,
        );
        return;
    }

    // the spectrum takes what the scope leaves, so the two always reach
    // the pane's bottom edge between them
    let height = config.spectrum_height.round() as u16;
    let [scope_area, spectrum_area] =
        Layout::vertical([Constraint::Percentage(100 - height), Constraint::Min(0)])
            .spacing(Spacing::Overlap(1))
            .areas(area);

    let mut scope_block = pane()
        .title(title)
        .title(titled("scope", &keymap.normal.scope).right_aligned());
    let tuner = shown
        .get(glance.focus)
        .is_some_and(|shown| shown[Monitor::Tuner as usize]);
    if tuner {
        let reading = taps
            .get(glance.focus)
            .and_then(Option::as_ref)
            .and_then(Tap::reading)
            .unwrap_or("—");
        let tuner = titled(&format!("tuner {reading}"), &keymap.normal.tuner);
        scope_block = scope_block.title_bottom(tuner.right_aligned());
    }
    let scope_inner = scope_block.inner(scope_area);
    frame.render_widget(scope_block, scope_area);
    // an instrument's tee is raw, so a non-finite sample draws as silence
    let wave: Vec<f32> = wave.iter().copied().map(finite).collect();
    frame.render_widget(Oscilloscope { wave: &wave }, scope_inner);

    let spectrum = Spectrum {
        amplitudes: transform.amplitudes(),
        size: transform.size(),
        sample_rate,
        floor_db: config.spectrum_floor_db,
    };
    let (low, high) = spectrum.axis();
    let spectrum_block = pane()
        .title(titled("spectrum", &keymap.normal.spectrum))
        .title_bottom(Line::from(format!(" {low} ")).left_aligned())
        .title_bottom(Line::from(format!(" {high} ")).right_aligned());
    let spectrum_inner = spectrum_block.inner(spectrum_area);
    frame.render_widget(spectrum_block, spectrum_area);
    frame.render_widget(spectrum, spectrum_inner);
}

/// Today's stats, titled `debug`: latency, meters, the status line, and
/// the log.
fn debug(frame: &mut Frame, area: Rect, view: &View) {
    let View {
        snap,
        peak,
        heard,
        activity,
        floor_db,
        latency,
        fps,
        requested,
        config,
        midi,
        log,
        look,
        hits,
        keymap,
        glance,
        ..
    } = *view;
    let log_rows = config.log_rows + 1;

    // bound so its inner area can be split: the gauges and the sparkline sit
    // inside one border rather than carrying one each
    let key = keymap.normal.debug.first().copied();
    // centred: the spectrum's axis labels sit on this border's row at either end
    let stats_block = pane().title(keyed("debug", key, shortcut(glance.mode, look)).centered());
    let stats_inner = stats_block.inner(area);
    frame.render_widget(stats_block, area);

    // latency, then graph, then input.audio, then output.audio, then cpu,
    // then status, then the log: region order is what stacks them, not the
    // order the widgets are rendered in
    let [latency_area, clip_area, heard_area, peak_area, load_area, status_area, log_area] =
        Layout::vertical([
            Constraint::Length(LATENCY_ROWS),
            Constraint::Length(SPARK_ROWS),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(log_rows),
        ])
        .areas(stats_inner);
    let scale = Scale {
        floor_ms: config.latency_floor_ms,
        ceil_ms: config.latency_ceil_ms,
    };
    latency_rows(frame, latency_area, latency, scale);
    log_section(frame, area, log_area, log, look, glance.on_log);
    hits.log.set(Rect {
        x: area.x,
        width: area.width,
        ..log_area
    });
    frame.render_widget(status(snap, requested, fps, midi, config), status_area);

    frame.render_widget(
        Sparkline::default()
            // height is the level, colour is whether that frame clipped:
            // one encoding, because clipping is a property of a loud frame
            .data(activity.history().map(|(level, clipped)| {
                let colour = if clipped { Color::Red } else { Color::Green };
                SparklineBar::from(level).style(Style::new().fg(colour))
            }))
            // absolute heights, so a quiet passage is not drawn as tall as
            // a loud one by scaling to whatever is in the window
            .max(meter::STEPS)
            // index 0 is the newest sample, so it belongs at the right
            // edge; this also drops the oldest when the row is narrow
            .direction(RenderDirection::RightToLeft)
            // a zero bar is a space, so without a background a silent
            // stream draws nothing at all. bg paints every rendered cell,
            // which turns the row into a track the bars sit in.
            .style(Style::new().bg(Color::DarkGray)),
        clip_area,
    );

    // load's full scale is the deadline itself, so a healthy stream reads
    // nearly empty; that space is the headroom polyphony gets to spend.
    frame.render_widget(
        bar(
            format!("cpu {:>6.1}%", snap.load * 100.0),
            snap.load,
            0.5,
            0.9,
        ),
        load_area,
    );
    // peak is logarithmic, so the thresholds are dB, placed on whatever
    // floor the scale has
    let at = |db: f32| meter::scale(10f32.powf(db / 20.0), floor_db);
    let level = |name, meter: Option<&Meter>| {
        bar(
            level_label(name, meter, floor_db),
            meter.map_or(0.0, Meter::level),
            at(-12.0),
            at(-0.6),
        )
    };
    frame.render_widget(level("input.audio", heard), heard_area);
    frame.render_widget(level("output.audio", Some(peak)), peak_area);

    // drawn after the spark, so these land on top of it. the left end is
    // the oldest history, which is the cheapest part of the row to cover:
    // Sparkline has no read-through-the-label trick, so the cells under
    // text are overwritten rather than composited.
    let [peak_row, clip_row] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(clip_area);
    let over = Style::new().bg(Color::DarkGray);
    frame.render_widget(
        // the newest bar, not the ballistic meter, so the number describes
        // the bar it sits next to rather than the gauge above
        Line::from(format!(
            " peak {} dB ",
            meter::db_label(meter::scale(snap.peak, floor_db), floor_db)
        ))
        .style(over),
        peak_row,
    );
    frame.render_widget(
        Line::from(format!(" clipped {} ", activity.clipped())).style(over),
        clip_row,
    );
}

/// A bordered section.
///
/// `Spacing::Overlap(1)` makes neighbouring areas share the cell their
/// borders land on, and `MergeStrategy::Exact` resolves whatever lands there
/// into the right junction. Every pane keeps all four sides, so the panes
/// tile the whole frame and their outer edges *are* the frame: there is no
/// wrapping block, whose title would collide with the tree's on the shared
/// top row. Paired here so a new pane cannot forget the strategy.
pub(super) fn pane() -> Block<'static> {
    Block::bordered().merge_borders(MergeStrategy::Exact)
}

/// `lines` in a box over the top of whatever is behind it, sized to them
/// and no larger than the frame.
pub(super) fn popup(frame: &mut Frame, title: &str, lines: Vec<Line>, bottom: &str) {
    let widest = lines.iter().map(Line::width).max().unwrap_or(0);
    // two borders and two cells of padding
    let width = widest.max(title.len()).max(bottom.len()) as u16 + 4;
    let height = lines.len() as u16 + 2;

    let [area] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(frame.area());
    let [area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);

    shadow(frame, area);
    // without Clear the cells the text does not write would still show what
    // is underneath, since ratatui only diffs what a widget touches
    frame.render_widget(Clear, area);

    // Block::render paints its style across the whole area first, so one
    // style covers the fill, the border and the titles, and the text
    // inherits it
    let block = pane()
        .style(Style::new().fg(POPUP_INK).bg(POPUP_FILL))
        .padding(Padding::horizontal(1))
        .title(Line::from(title).style(Style::new().add_modifier(Modifier::BOLD)))
        .title_bottom(bottom);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Darken the band one cell down and right of `area`, keeping the symbols
/// already there so it reads as a shadow rather than a black rectangle.
pub(super) fn shadow(frame: &mut Frame, area: Rect) {
    let dim = Style::new().fg(Color::DarkGray).bg(Color::Black);
    let buffer = frame.buffer_mut();
    for y in area.top() + 1..area.bottom() + 1 {
        for x in area.left() + 1..area.right() + 1 {
            // the rest of the offset box is about to be covered anyway
            if x < area.right() && y < area.bottom() {
                continue;
            }
            if let Some(cell) = buffer.cell_mut((x, y)) {
                cell.set_style(dim);
            }
        }
    }
}

/// Read the bindings off the resolved keymap, so this screen cannot drift
/// from what the keys actually do: the keys of every mode on the left,
/// `NORMAL`'s on the right.
pub(super) fn help(keymap: &Keymap) -> Vec<Line<'static>> {
    let keys = |keys: &[Key]| match keys {
        [] => "—".to_string(),
        keys => keys
            .iter()
            .map(|&key| label(key))
            .collect::<Vec<_>>()
            .join(" or "),
    };
    let controls = [
        ("octave up", keys(&keymap.octave_up)),
        ("octave down", keys(&keymap.octave_down)),
        ("silence", keys(&keymap.stop)),
        ("next channel or tap", keys(&keymap.scope)),
        ("scroll up", keys(&keymap.scroll_up)),
        ("scroll down", keys(&keymap.scroll_down)),
        ("page up", keys(&keymap.page_up)),
        ("page down", keys(&keymap.page_down)),
        ("scroll to top", keys(&keymap.scroll_top)),
        ("scroll to end", keys(&keymap.scroll_end)),
        ("help", keys(&keymap.help)),
        ("quit", keys(&keymap.quit)),
        ("quit now", keys(&keymap.quit_now)),
    ];
    // a row whose key another control took keeps its place
    let rows = keymap
        .normal
        .rows
        .iter()
        .map(|key| key.map_or_else(|| "—".to_string(), label))
        .collect::<Vec<_>>()
        .join(" ");
    let normal: Vec<(&str, String)> = normal_bindings(keymap)
        .into_iter()
        .map(|(what, bound)| (what, keys(&bound)))
        .chain([("focus row n", rows)])
        .chain(
            log_bindings(keymap)
                .into_iter()
                .map(|(what, bound)| (what, keys(&bound))),
        )
        .chain([("click", "a node or the log".to_string())])
        .collect();
    let column = |pairs: &[(&str, String)]| {
        let width = pairs
            .iter()
            .map(|(what, _)| what.chars().count())
            .max()
            .unwrap_or(0);
        pairs
            .iter()
            .map(|(what, keys)| format!("{what:<width$}  {keys}"))
            .collect::<Vec<_>>()
    };
    let left = column(&controls);
    let right = column(&normal);
    let width = left
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let heading = format!("{:<width$}   NORMAL", "every mode");
    let lines = (0..left.len().max(right.len())).map(|i| {
        let left = left.get(i).map_or("", String::as_str);
        match right.get(i) {
            Some(right) => format!("{left:<width$}   {right}"),
            None => left.to_string(),
        }
    });
    std::iter::once(heading)
        .chain(lines)
        .map(Line::from)
        .collect()
}

/// The `NORMAL` actions in the order help lists them, each with its keys.
pub(super) fn normal_bindings(keymap: &Keymap) -> [(&'static str, Vec<Key>); 10] {
    let normal = &keymap.normal;
    [
        ("move left", normal.left.clone()),
        ("move down", normal.down.clone()),
        ("move up", normal.up.clone()),
        ("move right", normal.right.clone()),
        ("enter INSTRUMENT", normal.instrument.clone()),
        ("toggle scope", normal.scope.clone()),
        ("toggle spectrum", normal.spectrum.clone()),
        ("toggle gain", normal.gain.clone()),
        ("toggle tuner", normal.tuner.clone()),
        ("debug pane", normal.debug.clone()),
    ]
}

/// The keys that move focus between the tree and the log: a down move
/// off the bottom of a column reaches the log, and `stop` hands focus
/// back to the tree.
pub(super) fn log_bindings(keymap: &Keymap) -> [(&'static str, Vec<Key>); 2] {
    [
        ("log from bottom", keymap.normal.down.clone()),
        ("log to tree", keymap.stop.clone()),
    ]
}

/// Live input state as a centred table.
///
/// Colour carries meaning rather than decoration: the label column is dim so
/// the values read first, a sounding note is green, a shifted octave is cyan
/// because it is modal state that is easy to forget, and `fixed` gating is
/// yellow because it means the terminal will not report key release, so note
/// length is not the player's choice.
pub(super) fn state(
    keymap: &Keymap,
    glance: &Glance,
    freqs: &Freqs,
    names: &Names,
    gating: Gating,
) -> Table<'static> {
    let dim = Style::new().fg(Color::DarkGray);

    let note = match glance.sounding {
        // the scene's tuning defines frequency
        Some(note) => {
            let hz = freqs.hz(note).unwrap_or(0.0);
            (
                format!("{} ({hz:.1} Hz)", names.name(note).unwrap_or("?")),
                Style::new().fg(Color::Green),
            )
        }
        None => ("—".to_string(), dim),
    };

    let (octave, at_start) = glance.octave;
    let (low, high) = glance.reach;
    let octave = (
        format!("{octave:+}  ({low:+}..{high:+})"),
        // dim at the start, so the row lights up only once it has moved
        if at_start {
            dim
        } else {
            Style::new().fg(Color::Cyan)
        },
    );

    let gating = match gating {
        Gating::Held => ("gated".to_string(), dim),
        Gating::Fixed => (
            format!("{}ms", keymap.gate.as_millis()),
            Style::new().fg(Color::Yellow),
        ),
    };

    let char = match glance.last_key {
        Some(ch) => (ch.to_string(), Style::new().fg(Color::Reset)),
        None => ("—".to_string(), dim),
    };

    let layout = match keymap.name.as_deref() {
        Some(name) => (name.to_string(), Style::new().fg(Color::Reset)),
        // a scene supplying its own notes without a name
        None => ("custom".to_string(), dim),
    };

    let rows = [
        ("note", note),
        ("char", char),
        ("octave", octave),
        ("gating", gating),
        ("layout", layout),
    ];
    // fixed rather than measured, so the table's width matches the pane's
    // and neither drifts when a row is added
    Table::new(
        rows.into_iter().map(|(label, (value, style))| {
            Row::new([Cell::from(label).style(dim), Cell::from(value).style(style)])
        }),
        [
            Constraint::Length(LABEL_WIDTH),
            Constraint::Length(VALUE_WIDTH),
        ],
    )
    .column_spacing(COLUMN_GAP)
}
