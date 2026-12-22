use ratatui::widgets::{List, ListItem, ListState};

use super::*;
use crate::input::keyboard::{bindings, Action};
use crate::tree::Dir;

/// Everything one frame is drawn from, gathered once per iteration.
///
/// Grouped rather than passed positionally: the list had reached the point
/// where the order of eight arguments was the only thing telling them apart,
/// and whatever a second screen needs will land here too.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub(super) keymap: &'a Keymap,
    pub(super) glance: &'a Glance,
    pub(super) snap: &'a Snapshot,
    pub(super) peak: &'a Meter,
    /// input.audio's level; `None` when the device has none open
    pub(super) heard: Option<&'a Meter>,
    pub(super) activity: &'a Activity,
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
    /// what each node's box lists and its bottom border counts
    pub(super) boxes: &'a Boxes,
    /// the newest warn or error, from [`Latest::at`]
    pub(super) message: Option<(&'a str, Severity, bool)>,
    pub(super) counts: Counts,
    /// the playing scene, in the scene box
    pub(super) scene: &'a str,
    /// what the scene menu lists
    pub(super) scenes: &'a [String],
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

/// Top to bottom: the tree or the zoomed node in a pane titled with the
/// scene picker, then the diagnostics pane while it shows. The footer lies along
/// the lowest one's bottom border. The scene menu drops from the title over
/// the tree.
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
        scene,
        scenes,
        ..
    } = *view;

    // what names a key is set again as this frame draws it
    hits.clear_keys();
    let panes = frame.area();
    // the lowest pane's bottom border, between its corners, whichever
    // pane that is
    let footer_area = Rect {
        x: panes.x.saturating_add(1),
        y: panes.bottom().saturating_sub(1),
        width: panes.width.saturating_sub(2),
        height: panes.height.min(1),
    };

    let monitors: Vec<Tinies> = (0..topology.nodes.len())
        .map(|i| tinies(taps.get(i).and_then(Option::as_ref), config, look))
        .collect();
    let Boxes {
        bodies, overflows, ..
    } = view.boxes;
    let n = &keymap.navigate;
    let keys =
        [&n.oscilloscope, &n.spectrograph, &n.gain, &n.tuner].map(|keys| keys.first().copied());
    let focused = topology.nodes.get(glance.ui.node);
    let voice = focused.is_some_and(|node| crate::session::plays(keymap, node.role));
    let zooms = focused.is_some_and(crate::session::zooms);
    let words = words(keymap, glance.ui.mode, glance.ui.zoomed, voice, zooms, look);
    let tree = Tree {
        topology,
        grid,
        focus: glance.ui.node,
        mode: glance.ui.mode,
        shown,
        monitors: &monitors,
        look,
        keys: &keys,
        bodies,
        overflows,
        words: (glance.ui.focus == Focus::Node).then_some(&words),
    };

    let mut rows = vec![Constraint::Min(0)];
    if glance.ui.diagnostics {
        rows.push(Constraint::Length(STATS_ROWS + config.log_rows + 1 + 2));
    }
    let areas = Layout::vertical(rows)
        .spacing(Spacing::Overlap(1))
        .split(panes);
    let main = areas[0];
    // the scene picker is the main pane's title, whatever the pane shows
    let mut title = scene_bar(scene, !scenes.is_empty());
    title.spans.insert(0, Span::raw(" "));
    title.spans.push(Span::raw(" "));
    // focused, it draws as the selection does
    if glance.ui.focus == Focus::Scene {
        let selected = Style::new().fg(look.navigate).reversed();
        for span in &mut title.spans {
            span.style = span.style.patch(selected);
        }
    }
    let title_at = Rect {
        x: main.x.saturating_add(1),
        width: u16::try_from(title.width()).unwrap_or(u16::MAX),
        height: 1,
        ..main
    }
    .intersection(main);
    hits.bar.set(title_at);
    // a blank row under the title, so the picker stands apart
    let mut main_block = pane().title(title).padding(Padding::top(1));
    // playing, the pane that holds what plays says so all round
    if glance.ui.mode == Mode::Instrument {
        main_block = main_block.border_style(Style::new().fg(look.instrument));
    }
    let main_inner = main_block.inner(main);
    frame.render_widget(main_block, main);

    // a click anywhere here hands focus back from the log
    hits.tree.set(main);
    if let Some(node) = topology
        .nodes
        .get(glance.ui.node)
        .filter(|_| glance.ui.zoomed)
    {
        for at in &hits.nodes {
            at.set(Rect::default());
        }
        let row = (1..=9).find(|&n| grid.row_voice(n) == Some(glance.ui.node));
        let row = row.map_or(String::new(), |n| format!("{n} "));
        let shows = shown.get(glance.ui.node).copied().unwrap_or_default();
        let node = Node {
            title: &format!("{row}{}", node.label),
            cap: usize::MAX,
            focus: Style::new(),
            label: Style::new(),
            body: &bodies[glance.ui.node],
            monitors: &crate::view::tree::monitors(node, shows),
            keys: &keys,
            badge: look.key(glance.ui.mode),
            tinies: &monitors[glance.ui.node],
            spectrum: config.spectrum_height.round() as u16,
            large: true,
            words: Some(&words),
            overflow: &overflows[glance.ui.node],
        };
        let placed = node.draw(main_inner, frame.buffer_mut());
        for monitor in [
            Monitor::Oscilloscope,
            Monitor::Spectrograph,
            Monitor::Gain,
            Monitor::Tuner,
        ] {
            hits.key(Slot::title(monitor))
                .set(placed.titles[monitor as usize]);
        }
        hits.key(Slot::Enter).set(placed.left);
        hits.key(Slot::Zoom).set(placed.right);
    } else {
        let laid = tree.laid(main_inner);
        for (at, &area) in hits.nodes.iter().zip(laid.areas()) {
            at.set(area);
        }
        let placed = tree.draw(&laid, frame.buffer_mut());
        hits.key(Slot::Enter).set(placed.left);
        hits.key(Slot::Zoom).set(placed.right);
    }

    match areas.get(1) {
        Some(&area) => diagnostics_pane(frame, area, view),
        // nothing to scroll while it is hidden
        None => hits.log.set(Rect::default()),
    }

    let focused = topology.nodes.get(glance.ui.node);
    let placed = Footer {
        mode: glance.ui.mode,
        instrument: focused
            .filter(|_| glance.ui.mode == Mode::Instrument)
            .map(|node| node.label.as_str()),
        octave: glance.octave,
        message: view.message,
        counts: view.counts,
        notice: glance.ui.notice,
        config: view.notice,
        diagnostics: keymap.navigate.diagnostics.first().copied(),
        look,
    }
    .draw(footer_area, frame.buffer_mut());
    hits.key(Slot::Tab).set(placed.tab);
    hits.key(Slot::FooterWarn).set(placed.warn);
    hits.key(Slot::FooterError).set(placed.error);
    hits.key(Slot::Diagnostics).set(placed.diagnostics);
    let message = |severity| {
        placed
            .message
            .filter(|&(_, said)| said == severity)
            .map_or(Rect::default(), |(at, _)| at)
    };
    hits.key(Slot::WarnMessage).set(message(Severity::Warn));
    hits.key(Slot::ErrorMessage).set(message(Severity::Error));

    // over the panes, under the popups
    match glance.ui.overlay {
        Overlay::Menu => {
            let menu = scene_menu(frame, title_at, scenes, &glance.ui.menu, look);
            let shown = first(glance.ui.menu.cursor, pane().inner(menu).height);
            hits.menu_first.store(shown as u64, Ordering::Relaxed);
            hits.menu.set(menu);
        }
        _ => hits.menu.set(Rect::default()),
    }

    // last, so it lands on top of everything already drawn
    match glance.ui.overlay {
        Overlay::Help => {
            let closes = keymap.help.iter().map(|key| key.name()).collect::<Vec<_>>();
            let closes = format!(" {} closes ", closes.join(" or "));
            popup(frame, " keymap ", help(keymap), &closes);
        }
        Overlay::Asking => {
            let answers = Line::from(vec![
                Span::raw("quit? ("),
                Span::raw("y"),
                Span::raw("/"),
                Span::raw("n"),
                Span::raw(")"),
            ]);
            let text = popup(frame, " quit ", vec![answers.clone()], "");
            hits.key(Slot::Yes)
                .set(spans_at(text, &answers.spans, 1..2));
            hits.key(Slot::No).set(spans_at(text, &answers.spans, 3..4));
        }
        Overlay::None | Overlay::Menu => {}
    }
}

/// What the focused node's bottom border says, each word in full and as its
/// key alone: on a voice, at the left, the key that plays it, or in
/// `INSTRUMENT` the one that stops it; at the right, the key that zooms
/// or unzooms, on a node that zooms. A word whose action has no key stays
/// whole.
pub(super) fn words(
    keymap: &Keymap,
    mode: Mode,
    zoomed: bool,
    voice: bool,
    zooms: bool,
    look: &Look,
) -> Words<'static> {
    let short = |key: Key, style: Style| {
        Line::from(vec![
            Span::raw(" "),
            Span::styled(key.name(), style),
            Span::raw(" "),
        ])
    };
    let both = |full: Line<'static>, key: Option<Key>, style: Style| {
        let short = key.map_or_else(|| full.clone(), |key| short(key, style));
        [full, short]
    };
    let zoom = keymap.navigate.zoom.first().copied();
    let badge = look.key(mode);
    let word = match zoomed {
        true => "unzoom",
        false => "zoom",
    };
    let right = zooms.then(|| both(keyed(word, zoom, badge), zoom, badge));
    let left = match mode {
        Mode::Navigate => {
            let key = keymap.navigate.instrument.first().copied();
            let green = Style::new().fg(look.instrument);
            Some(both(keyed("instrument", key, green), key, green))
        }
        Mode::Instrument => keymap.stop.first().map(|&key| {
            let stop = Line::from(Span::styled(
                format!(" {} ", key.name()),
                Style::new().fg(look.navigate),
            ));
            [stop.clone(), stop]
        }),
    };
    Words {
        left: left.filter(|_| voice),
        right,
    }
}

/// The scene picker, the main pane's title: the playing scene, marked when
/// there are scenes to switch to.
pub(super) fn scene_bar(scene: &str, switches: bool) -> Line<'static> {
    match switches {
        true => Line::from(format!("{scene} ▾")),
        false => Line::from(scene.to_string()),
    }
}

/// The scene menu, dropped from the title at `row` over what is under it,
/// flush with the pane's left border: each scene, the playing one marked,
/// the cursor's highlighted. Returns where it landed, borders included.
pub(super) fn scene_menu(
    frame: &mut Frame,
    row: Rect,
    scenes: &[String],
    menu: &Menu,
    look: &Look,
) -> Rect {
    let widest = scenes.iter().map(|name| name.chars().count()).max();
    // the mark, a cell of padding after the name, and both borders
    let width = u16::try_from(widest.unwrap_or(0) + 5).unwrap_or(u16::MAX);
    let height = u16::try_from(scenes.len() + 2).unwrap_or(u16::MAX);
    let left = row.x.saturating_sub(1);
    let area = Rect::new(left, row.bottom(), width, height).intersection(frame.area());
    let items = scenes.iter().enumerate().map(|(index, name)| {
        let (mark, style) = match menu.current == Some(index) {
            true => ("▸ ", Style::new().fg(look.navigate)),
            false => ("  ", Style::new()),
        };
        ListItem::new(format!("{mark}{name}")).style(style)
    });
    let list = List::new(items).block(pane()).highlight_style(
        Style::new()
            .fg(look.navigate)
            .add_modifier(Modifier::REVERSED),
    );
    // an offset of its own, rather than the list's, so a click can tell
    // which scene is on the row it landed on
    let rows = area.height.saturating_sub(2);
    let mut state = ListState::default()
        .with_selected(Some(menu.cursor))
        .with_offset(first(menu.cursor, rows));
    frame.render_widget(Clear, area);
    frame.render_stateful_widget(list, area, &mut state);
    area
}

/// What each of a node's monitors draws from its `tap`; without one, they
/// draw silence.
pub(super) fn tinies<'a>(tap: Option<&'a Tap>, config: &TuiConfig, look: &Look) -> Tinies<'a> {
    let mut tinies = [Tiny::Tuner(None); 4];
    tinies[Monitor::Oscilloscope as usize] = Tiny::Scope(tap.map_or(&[], |tap| &tap.wave));
    tinies[Monitor::Spectrograph as usize] = Tiny::Spectrum {
        amplitudes: tap.map_or(&[], |tap| tap.transform.amplitudes()),
        floor_db: config.spectrum_floor_db,
    };
    tinies[Monitor::Gain as usize] = Tiny::Gain {
        level: tap.map_or(0.0, |tap| tap.meter.level()),
        clipped: tap.is_some_and(|tap| tap.clipped),
        quiet: look.navigate,
    };
    tinies[Monitor::Tuner as usize] = Tiny::Tuner(tap.and_then(Tap::reading));
    tinies
}

/// The first scene a menu `rows` tall shows, so `cursor` is always in view.
pub(super) fn first(cursor: usize, rows: u16) -> usize {
    (cursor + 1).saturating_sub(usize::from(rows))
}

/// What each node's box lists: the keyboard its gating, octave, and held
/// notes, a MIDI input its device, the sum how many it mixes, and a filter
/// its settings; and what each bottom border counts, the held notes a
/// keyboard has no row for.
#[derive(Clone)]
pub(super) struct Boxes {
    /// per node
    pub(super) bodies: Vec<Vec<Row>>,
    /// per node; empty but for a keyboard with notes past its rows
    pub(super) overflows: Vec<String>,
    /// the glance the keyboards' rows show
    keyed: Option<Glance>,
}

impl Boxes {
    /// The rows that hold for the whole session, built once; a keyboard's
    /// wait for [`Boxes::key`].
    pub(super) fn new(topology: &Topology) -> Self {
        let bodies = topology
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| match node.role {
                Role::Keyboard => Vec::new(),
                Role::Sum => {
                    let mixed = topology.edges.iter().filter(|edge| edge.to == i).count();
                    vec![Row::line(format!("{mixed} in"))]
                }
                _ => match &node.filter {
                    Some(filter) => filter_rows(filter),
                    None => node.device.iter().map(Row::line).collect(),
                },
            })
            .collect();
        Self {
            bodies,
            overflows: vec![String::new(); topology.nodes.len()],
            keyed: None,
        }
    }

    /// Rebuild each keyboard's rows and count from `glance`, listing at
    /// most `notes` held notes, unless they show it already.
    pub(super) fn key(
        &mut self,
        topology: &Topology,
        glance: &Glance,
        names: &Names,
        notes: usize,
    ) {
        if self.keyed == Some(*glance) {
            return;
        }
        self.keyed = Some(*glance);
        for (i, node) in topology.nodes.iter().enumerate() {
            if node.role == Role::Keyboard {
                let rows = node.voices.min(notes);
                self.bodies[i] = keyboard_rows(glance, names, rows);
                self.overflows[i] = overflow(glance, rows);
            }
        }
    }
}

/// The keyboard's rows: how a note ends, the octave, then `rows` rows of
/// held notes, newest first, each its key and its note's name. While every
/// row is full, and there is more than one, the bottom row dims. As many
/// rows silent as sounding, so the box keeps its height.
pub(super) fn keyboard_rows(glance: &Glance, names: &Names, rows: usize) -> Vec<Row> {
    let gate = match glance.gating {
        Gating::Held => "release",
        Gating::Fixed => "repeat",
    };
    let mut out = vec![
        Row::pair("gate", gate),
        Row::pair("oct", format!("{:+}", glance.octave.0)),
    ];
    let rows = rows.max(1);
    let held = &glance.held;
    let shown = rows.min(held.len);
    for (i, &(key, note)) in held.notes[..shown].iter().enumerate() {
        let label = if i == 0 { "note " } else { "     " };
        let name = names
            .name(note)
            .map_or_else(|| note.to_string(), str::to_string);
        out.push(Row::pair(format!("{label}{key}"), name));
    }
    if shown == 0 {
        out.push(Row::pair("note", "—"));
    }
    if let Some(bottom) = out.last_mut().filter(|_| shown == rows && rows > 1) {
        bottom.dim = true;
    }
    out.resize(rows + 2, Row::default());
    out
}

/// The held notes the keyboard's `rows` have no room for, as its bottom
/// border counts them: `+n more`, or nothing.
pub(super) fn overflow(glance: &Glance, rows: usize) -> String {
    match glance.held.total.saturating_sub(rows.max(1)) {
        0 => String::new(),
        more => format!("+{more} more"),
    }
}

/// A filter's settings, a row each: its cutoff, its resonance when it has
/// one, and its gain when it has one.
pub(super) fn filter_rows(filter: &FilterReport) -> Vec<Row> {
    let cutoff = match filter.cutoff {
        hz if hz < 1000.0 => format!("{hz:.0} Hz"),
        hz => format!("{:.1} kHz", hz / 1000.0),
    };
    let mut rows = vec![Row::pair("cutoff", cutoff)];
    rows.extend(
        filter
            .resonance
            .map(|resonance| Row::pair("res", format!("{resonance:.2}"))),
    );
    rows.extend(
        filter
            .gain
            .map(|db| Row::pair("gain", format!("{db:+.1} dB"))),
    );
    rows
}

/// Today's stats, titled `diagnostics`: latency, meters, the status line, and
/// the log.
fn diagnostics_pane(frame: &mut Frame, area: Rect, view: &View) {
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
    let style = look.key(glance.ui.mode);
    let mut title = keyed(
        "diagnostics",
        keymap.navigate.diagnostics.first().copied(),
        style,
    );
    // its top border is the main pane's bottom one, which may be coloured;
    // the words keep the plain ink
    own_ink(&mut title.spans);
    // centred: the spectrum's axis labels sit on this border's row at either end
    let mut stats_block = pane().title(title.centered());
    // playing, every border on screen says so, this pane's too
    let border = match glance.ui.mode {
        Mode::Instrument => Style::new().fg(look.instrument),
        Mode::Navigate => Style::new(),
    };
    stats_block = stats_block.border_style(border);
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
    let placed = log_section(
        frame,
        area,
        log_area,
        log,
        look,
        glance.ui.focus == Focus::Log,
        keymap.navigate.verbosity.first().copied(),
        style,
        border,
    );
    hits.key(Slot::Verbosity).set(placed.verbosity);
    hits.key(Slot::LogWarn).set(placed.warn);
    hits.key(Slot::LogError).set(placed.error);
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
///
/// Returns where its text starts: the first line's row, from its left.
pub(super) fn popup(frame: &mut Frame, title: &str, lines: Vec<Line>, bottom: &str) -> Rect {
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
    let text = block.inner(area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
    text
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
/// `NAVIGATE`'s on the right.
pub(super) fn help(keymap: &Keymap) -> Vec<Line<'static>> {
    let keys = |keys: &[Key]| match keys {
        [] => "—".to_string(),
        keys => keys
            .iter()
            .map(|&key| key.name())
            .collect::<Vec<_>>()
            .join(" or "),
    };
    let controls = [
        ("octave up", keys(&keymap.octave_up)),
        ("octave down", keys(&keymap.octave_down)),
        ("silence", keys(&keymap.stop)),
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
        .navigate
        .rows
        .iter()
        .map(|key| key.map_or_else(|| "—".to_string(), Key::name))
        .collect::<Vec<_>>()
        .join(" ");
    let navigate: Vec<(&str, String)> = bindings(&keymap.navigate)
        .into_iter()
        .map(|(action, bound)| (action_words(action), keys(bound)))
        .chain([(action_words(Action::Row(1)), rows)])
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
    let right = column(&navigate);
    let width = left
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let heading = format!("{:<width$}   NAVIGATE", "every mode");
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

/// What help calls a `NAVIGATE` action.
pub(super) fn action_words(action: Action) -> &'static str {
    match action {
        Action::Move(Dir::Left) => "move left",
        Action::Move(Dir::Down) => "move down",
        Action::Move(Dir::Up) => "move up",
        Action::Move(Dir::Right) => "move right",
        Action::Instrument => "enter INSTRUMENT",
        Action::Toggle(Monitor::Oscilloscope) => "oscilloscope",
        Action::Toggle(Monitor::Spectrograph) => "spectrograph",
        Action::Toggle(Monitor::Gain) => "gain",
        Action::Toggle(Monitor::Tuner) => "tuner",
        Action::Diagnostics => "diagnostics",
        Action::Verbosity => "log level",
        Action::Zoom => "zoom",
        Action::Select => "select",
        Action::Next(true) => "next tapped node",
        Action::Next(false) => "previous tapped node",
        Action::Row(_) => "focus row n",
    }
}
