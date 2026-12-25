use ratatui::widgets::{List, ListItem, ListState};

use super::*;
use crate::input::keyboard::Held;
use crate::input::midi::Pressed;
use crate::view::node::Placed;
use crate::view::widgets::tuner::{self, Ink};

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
    pub(super) hits: &'a Hits,
    pub(super) topology: &'a Topology,
    pub(super) grid: &'a Grid,
    /// indexed by `Monitor as usize`
    pub(super) shown: &'a [[bool; 4]],
    pub(super) muted: &'a [bool],
    pub(super) taps: &'a [Option<Tap>],
    /// each note as the scene spells it, for the tuner
    pub(super) names: &'a Names,
    pub(super) boxes: &'a Boxes,
    pub(super) message: Option<(&'a str, Severity, bool)>,
    pub(super) counts: Counts,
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

pub(super) fn fps_style(fps: usize, config: &TuiConfig, look: &Look) -> Style {
    match fps {
        fps if (fps as f32) < config.fps.danger => Style::new().fg(look.color.meter_danger),
        fps if (fps as f32) < config.fps.warn => Style::new().fg(look.color.meter_warn),
        _ => Style::new(),
    }
}

/// Faults are counted in the footer, since every fault logs.
pub(super) fn status(
    snap: &Snapshot,
    requested: Option<u32>,
    fps: usize,
    midi: &str,
    config: &TuiConfig,
    look: &Look,
) -> Line<'static> {
    let (buffer, differs) = buffer(requested, snap.buffer_frames);
    let buffer_style = match differs {
        true => Style::new().fg(look.color.meter_warn),
        false => Style::new(),
    };
    Line::from(vec![
        Span::styled(buffer, buffer_style),
        Span::styled(format!("  view {fps} fps"), fps_style(fps, config, look)),
        Span::raw(match midi {
            "" => String::new(),
            midi => format!("  {midi}"),
        }),
    ])
}

/// The footer lies along the lowest pane's bottom border.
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
        muted,
        taps,
        names,
        scene,
        scenes,
        ..
    } = *view;

    // a frame sets only what it draws
    hits.clear_keys();
    let panes = frame.area();
    fill(frame, panes, look);
    let footer_area = Rect {
        x: panes.x.saturating_add(1),
        y: panes.bottom().saturating_sub(1),
        width: panes.width.saturating_sub(2),
        height: panes.height.min(1),
    };

    let monitors: Vec<Tinies> = (0..topology.nodes.len())
        .map(|i| {
            let tap = taps.get(i).and_then(Option::as_ref);
            tinies(
                tap,
                names,
                config,
                look,
                muted.get(i).copied().unwrap_or(false),
            )
        })
        .collect();
    let Boxes {
        bodies, overflows, ..
    } = view.boxes;
    let n = &keymap.navigate;
    let keys =
        [&n.oscilloscope, &n.spectrograph, &n.gain, &n.tuner].map(|keys| keys.first().copied());
    let voice = crate::session::keyboard_of(topology, keymap, glance.ui.node).is_some();
    let zoom = crate::session::monitor_of(topology, glance.ui.node);
    let zooms = zoom.is_some();
    let words = words(keymap, glance.ui.mode, glance.ui.zoomed, voice, zooms, look);
    // one cell at a node's exit
    let mute = keymap
        .navigate
        .mute
        .first()
        .map(|&key| key.name())
        .filter(|key| key.chars().count() == 1)
        .unwrap_or_default();
    let on_graph = glance.ui.focus == Focus::Node;
    let graph = Graph {
        topology,
        grid,
        focus: on_graph.then_some(glance.ui.node),
        mode: glance.ui.mode,
        shown,
        monitors: &monitors,
        look,
        keys: &keys,
        bodies,
        overflows,
        words: on_graph.then_some(&words),
        muted,
        mute: &mute,
    };

    let mut rows = vec![Constraint::Min(0)];
    if glance.ui.diagnostics {
        rows.push(Constraint::Length(STATS_ROWS + config.log_rows + 1 + 2));
    }
    let areas = Layout::vertical(rows)
        .spacing(Spacing::Overlap(1))
        .split(panes);
    let main = areas[0];
    let mut title = scene_bar(scene, !scenes.is_empty());
    title.spans.insert(0, Span::raw(" "));
    title.spans.push(Span::raw(" "));
    if glance.ui.focus == Focus::Scene {
        let selected = Style::new().fg(look.color.navigate).reversed();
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
    // a blank row so the picker stands apart
    let mut main_block = pane().title(title).padding(Padding::top(1));
    if glance.ui.mode == Mode::Instrument {
        main_block = main_block.border_style(Style::new().fg(look.color.instrument));
    }
    if let Some(&key) = keymap.help.first() {
        let word = Line::from(vec![
            Span::raw(" "),
            Span::styled(key.name(), crate::view::look::shortcut(look.color.shortcut)),
            Span::raw(" help "),
        ]);
        let width = u16::try_from(word.width()).unwrap_or(u16::MAX);
        hits.key(Slot::Help).set(
            Rect {
                x: main.right().saturating_sub(1 + width),
                width,
                height: 1,
                ..main
            }
            .intersection(main),
        );
        main_block = main_block.title(word.right_aligned());
    }
    let main_inner = main_block.inner(main);
    frame.render_widget(main_block, main);

    // a click anywhere here hands focus back from the log
    hits.graph.set(main);
    if let Some((at, node)) = crate::session::zoomed_on(topology, &glance.ui)
        .filter(|_| glance.ui.zoomed)
        .and_then(|at| Some((at, topology.nodes.get(at)?)))
    {
        for at in &hits.nodes {
            at.set(Rect::default());
        }
        let row = (1..=9).find(|&n| grid.row_voice(n) == Some(at));
        let row = row.map_or(String::new(), |n| format!("{n} "));
        let shows = shown.get(at).copied().unwrap_or_default();
        let node = Node {
            title: &format!("{row}{}", node.label),
            cap: usize::MAX,
            focus: Style::new(),
            label: Style::new(),
            body: &bodies[at],
            monitors: &crate::view::graph::monitors(node, shows),
            keys: &keys,
            badge: match on_graph {
                true => look.key(glance.ui.mode),
                false => Style::new(),
            },
            tinies: &monitors[at],
            spectrum: config.spectrum_height.round() as u16,
            large: true,
            cut: Default::default(),
            words: on_graph.then_some(&words),
            overflow: &overflows[at],
        };
        let mut placed = node.draw(main_inner, frame.buffer_mut());
        let focused = on_graph.then(|| look.key(glance.ui.mode));
        let muted = muted.get(at).copied().unwrap_or(false);
        let style = crate::view::graph::mute_style(muted, focused, look)
            .filter(|_| topology.nodes[at].role.mutable() && !mute.is_empty());
        if let Some(style) = style.filter(|_| !main_inner.is_empty()) {
            let x = main_inner.right() - 1;
            let y = main_inner.y + main_inner.height / 2;
            frame.buffer_mut().set_stringn(x, y, &mute, 1, style);
            placed.mute = Rect::new(x, y, 1, 1);
        }
        placed_keys(hits, &placed, on_graph);
    } else {
        let laid = graph.laid(main_inner);
        for (at, &area) in hits.nodes.iter().zip(laid.areas()) {
            at.set(area);
        }
        let placed = graph.draw(&laid, frame.buffer_mut());
        placed_keys(hits, &placed, on_graph);
        if glance.ui.mode == Mode::Navigate {
            for (at, area) in hits.rows.iter().zip(graph.numbers(&laid)) {
                at.set(area);
            }
        }
    }

    match areas.get(1) {
        Some(&area) => diagnostics_pane(frame, area, view),
        None => hits.log.set(Rect::default()),
    }

    let played = played(topology, keymap);
    let placed = Footer {
        mode: glance.ui.mode,
        instrument: Some(played.as_str()).filter(|played| !played.is_empty()),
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

    match glance.ui.overlay {
        Overlay::Menu => {
            let menu = scene_menu(frame, title_at, scenes, &glance.ui.menu, look);
            let shown = first(glance.ui.menu.cursor, pane().inner(menu).height);
            hits.menu_first.store(shown as u64, Ordering::Relaxed);
            hits.menu.set(menu);
        }
        _ => hits.menu.set(Rect::default()),
    }

    hits.help.set(Rect::default());
    match glance.ui.overlay {
        Overlay::Help => {
            let placed = super::help::overlay(frame, main, keymap, look, glance.ui.help.top);
            hits.help.set(placed.area);
            hits.help_rows
                .store(placed.view.rows as u64, Ordering::Relaxed);
            hits.help_lines
                .store(placed.view.lines as u64, Ordering::Relaxed);
            hits.key(Slot::HelpClose).set(placed.close);
            hits.key(Slot::HelpQuit).set(placed.quit);
        }
        Overlay::Asking => {
            let key = Style::new().fg(look.color.popup_key);
            let answers = Line::from(vec![
                Span::raw("quit? ("),
                Span::styled("y", key),
                Span::raw("/"),
                Span::styled("n", key),
                Span::raw(")"),
            ]);
            super::help::dim(frame, look);
            let text = popup(frame, " quit ", vec![answers.clone()], "", look);
            hits.key(Slot::Yes)
                .set(spans_at(text, &answers.spans, 1..2));
            hits.key(Slot::No).set(spans_at(text, &answers.spans, 3..4));
        }
        Overlay::None | Overlay::Menu => {}
    }
}

/// The voices the keyboard plays, by label.
fn played(topology: &Topology, keymap: &Keymap) -> String {
    let labels: Vec<&str> = (topology.nodes.iter())
        .filter(|node| crate::session::plays(keymap, node.role))
        .map(|node| node.label.as_str())
        .collect();
    labels.join(", ")
}

/// The focused node's titles and border words take clicks only while
/// their keys act on it.
fn placed_keys(hits: &Hits, placed: &Placed, on_graph: bool) {
    if !on_graph {
        return;
    }
    for monitor in Monitor::ALL {
        hits.key(Slot::title(monitor))
            .set(placed.titles[monitor as usize]);
    }
    hits.key(Slot::Enter).set(placed.left);
    hits.key(Slot::Zoom).set(placed.right);
    hits.key(Slot::Mute).set(placed.mute);
}

/// The focused node's bottom border words, each in full and as its key.
/// A word whose action has no key stays whole.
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
            let green = crate::view::look::shortcut(look.color.instrument);
            Some(both(keyed("instrument", key, green), key, green))
        }
        Mode::Instrument => keymap.stop.first().map(|&key| {
            let stop = Line::from(Span::styled(
                format!(" {} ", key.name()),
                crate::view::look::shortcut(look.color.navigate),
            ));
            [stop.clone(), stop]
        }),
    };
    Words {
        left: left.filter(|_| voice),
        right,
    }
}

/// The main pane's title, marked when there are scenes to switch to.
pub(super) fn scene_bar(scene: &str, switches: bool) -> Line<'static> {
    match switches {
        true => Line::from(format!("{scene} ▾")),
        false => Line::from(scene.to_string()),
    }
}

/// The scene menu, dropped from the title. Returns its area, borders
/// included.
pub(super) fn scene_menu(
    frame: &mut Frame,
    row: Rect,
    scenes: &[String],
    menu: &Menu,
    look: &Look,
) -> Rect {
    let widest = scenes.iter().map(|name| name.chars().count()).max();
    // the mark, a cell of padding, and both borders
    let width = u16::try_from(widest.unwrap_or(0) + 5).unwrap_or(u16::MAX);
    let height = u16::try_from(scenes.len() + 2).unwrap_or(u16::MAX);
    let left = row.x.saturating_sub(1);
    let area = Rect::new(left, row.bottom(), width, height).intersection(frame.area());
    let items = scenes.iter().enumerate().map(|(index, name)| {
        let (mark, style) = match menu.current == Some(index) {
            true => ("▸ ", Style::new().fg(look.color.navigate)),
            false => ("  ", Style::new()),
        };
        ListItem::new(format!("{mark}{name}")).style(style)
    });
    let list = List::new(items).block(pane()).highlight_style(
        Style::new()
            .fg(look.color.navigate)
            .add_modifier(Modifier::REVERSED),
    );
    // its own offset, so a click can tell which scene it landed on
    let rows = area.height.saturating_sub(2);
    let mut state = ListState::default()
        .with_selected(Some(menu.cursor))
        .with_offset(first(menu.cursor, rows));
    frame.render_widget(Clear, area);
    fill(frame, area, look);
    frame.render_stateful_widget(list, area, &mut state);
    area
}

/// Without a tap, a node's monitors draw silence.
pub(super) fn tinies<'a>(
    tap: Option<&'a Tap>,
    names: &'a Names,
    config: &TuiConfig,
    look: &Look,
    muted: bool,
) -> Tinies<'a> {
    let reading = tap.and_then(Tap::reading);
    let tuner = Tiny::Tuner {
        reading,
        name: reading.and_then(|r| names.name(r.note)),
        // the widget's own copies, so it names nothing of the crate
        tolerances: tuner::Tolerances {
            exact: config.monitor_tuner_tolerances.exact,
            near: config.monitor_tuner_tolerances.near,
            off: config.monitor_tuner_tolerances.off,
        },
        scale: tuner::Scale {
            span: config.monitor_tuner_scale.span,
            tick: config.monitor_tuner_scale.tick,
            fine: config.monitor_tuner_scale.fine,
            zoom: config.monitor_tuner_scale.zoom,
        },
        pill_inset: config.monitor_tuner_pill_inset,
        // muting changes what is heard, not what the tap reads: a muted
        // mic is the usual one to tune
        ink: Ink {
            exact: look.color.tuner_exact,
            near: look.color.tuner_near,
            off: look.color.tuner_off,
            none: look.color.tuner_none,
            grid: look.color.tuner_grid,
        },
    };
    let mut tinies = [tuner; 4];
    tinies[Monitor::Oscilloscope as usize] = Tiny::Scope {
        wave: tap.map_or(&[], |tap| &tap.wave),
        trace: match (muted, tap) {
            (true, _) => look.color.scope_muted,
            (false, Some(tap)) if tap.meter.level() > 0.0 => look.color.scope_active,
            (false, _) => look.color.scope_floor,
        },
        grid: look.color.scope_grid,
    };
    tinies[Monitor::Spectrograph as usize] = Tiny::Spectrum {
        amplitudes: tap.map_or(&[], |tap| tap.transform.amplitudes()),
        floor_db: config.spectrum_floor_db,
        bars: match muted {
            true => look.color.spectrum_muted,
            false => look.color.spectrum_active,
        },
        floor: match muted {
            true => look.color.spectrum_muted,
            false => look.color.spectrum_floor,
        },
    };
    // muted is one color, whatever the level
    let ink = |role: Color| if muted { look.color.gain_muted } else { role };
    let warn_db = config.monitor_gain_warn_db;
    tinies[Monitor::Gain as usize] = Tiny::Gain {
        level: tap.map_or(0.0, |tap| tap.meter.level()),
        clipped: tap.is_some_and(|tap| tap.clipped),
        quiet: ink(look.color.gain_floor),
        ink: ink(look.color.gain_active),
        warn: ink(look.color.gain_warn),
        warn_at: meter::scale(10f32.powf(warn_db / 20.0), config.meter_floor_db),
        clip: ink(look.color.gain_clip),
    };
    tinies
}

/// The first scene a menu `rows` tall shows, so `cursor` stays in view.
pub(super) fn first(cursor: usize, rows: u16) -> usize {
    (cursor + 1).saturating_sub(usize::from(rows))
}

/// What each node's box lists, and what its bottom border counts.
#[derive(Clone)]
pub(super) struct Boxes {
    pub(super) bodies: Vec<Vec<Row>>,
    /// empty but for a MIDI input with notes past its rows
    pub(super) overflows: Vec<String>,
    keyed: Option<Glance>,
    midi: Vec<Midi>,
}

/// One MIDI input's box: its devices over the notes it holds.
#[derive(Clone)]
struct Midi {
    node: usize,
    devices: Vec<Row>,
    /// note rows, at least one
    rows: usize,
    /// where its strip starts
    octave: i8,
    /// what the box shows, listed and lit; `None` until first drawn
    held: Option<(Held, u128)>,
}

impl Boxes {
    /// Rows fixed for the session, built once; inputs' wait for
    /// [`Boxes::key`] and [`Boxes::press`].
    pub(super) fn new(topology: &Topology) -> Self {
        let bodies = topology
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| match node.role {
                Role::Keyboard | Role::Midi => Vec::new(),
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
        let midi = topology
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.role == Role::Midi)
            .map(|(at, node)| Midi {
                node: at,
                devices: midi_rows(&[], 1),
                rows: 1,
                octave: node.octave,
                held: None,
            })
            .collect();
        Self {
            bodies,
            overflows: vec![String::new(); topology.nodes.len()],
            keyed: None,
            midi,
        }
    }

    /// Each MIDI input's opened `devices`, in the scene's order, at most
    /// `notes` rows each, over a note row per voice of the instrument it
    /// plays with the most, at most `notes` (`tui.midi.notes`).
    pub(super) fn listen(&mut self, topology: &Topology, devices: &[Vec<String>], notes: usize) {
        for (midi, devices) in self.midi.iter_mut().zip(devices) {
            midi.devices = midi_rows(devices, notes);
            midi.rows = topology.nodes[midi.node].voices.min(notes).max(1);
            midi.held = None;
        }
    }

    /// Rebuild each MIDI input's rows when what it holds has changed: its
    /// devices, its octave, its strip, then the notes it holds, named or,
    /// with `degrees`, as scale degrees.
    pub(super) fn press(&mut self, pressed: &Pressed, names: &Names, look: &Look, degrees: bool) {
        for (input, midi) in self.midi.iter_mut().enumerate() {
            let held = pressed.held(input);
            let down = pressed.down(input);
            if midi.held == Some((held, down)) {
                continue;
            }
            midi.held = Some((held, down));
            let mut body = midi.devices.clone();
            body.push(Row::pair("oct", midi.octave.to_string()));
            body.extend(super::strip::rows(down, midi.octave, look));
            body.extend(held_rows(&held, names, midi.rows, degrees));
            self.bodies[midi.node] = body;
            self.overflows[midi.node] = overflow(&held, midi.rows);
        }
    }

    /// Rebuild the keyboards' rows unless they show `glance` already.
    pub(super) fn key(
        &mut self,
        topology: &Topology,
        glance: &Glance,
        names: &Names,
        keymap: &Keymap,
        look: &Look,
        degrees: bool,
    ) {
        if self.keyed == Some(*glance) {
            return;
        }
        self.keyed = Some(*glance);
        for (i, node) in topology.nodes.iter().enumerate() {
            if node.role == Role::Keyboard {
                self.bodies[i] = keyboard_rows(glance, names, keymap, look, degrees);
            }
        }
    }
}

/// A MIDI input's devices, one per row; with none, a faint `-`. Past
/// `rows`, the last row counts the rest.
pub(super) fn midi_rows(devices: &[String], rows: usize) -> Vec<Row> {
    let faint = |key: String| Row {
        key,
        dim: true,
        ..Row::default()
    };
    let rows = rows.max(1);
    if devices.is_empty() {
        return vec![faint("-".to_string())];
    }
    if devices.len() <= rows {
        return devices.iter().map(Row::line).collect();
    }
    let shown = rows - 1;
    let mut out: Vec<Row> = devices[..shown].iter().map(Row::line).collect();
    out.push(faint(format!("+{} more", devices.len() - shown)));
    out
}

/// Held notes, newest first. Silent rows pad it so the box keeps its
/// height. The bottom row dims while every row holds a note and there is
/// more than one.
pub(super) fn held_rows(held: &Held, names: &Names, rows: usize, degrees: bool) -> Vec<Row> {
    let rows = rows.max(1);
    let shown = rows.min(held.len);
    let mut out = Vec::with_capacity(rows);
    for (i, &(_, note)) in held.notes[..shown].iter().enumerate() {
        let label = if i == 0 { "note" } else { "" };
        let named = match degrees {
            true => names
                .degree(note)
                .map_or_else(|| note.to_string(), str::to_string),
            false => name(names, note),
        };
        out.push(Row::pair(label, named));
    }
    if shown == 0 {
        out.push(Row::pair("note", "—"));
    }
    if let Some(bottom) = out.last_mut().filter(|_| shown == rows && rows > 1) {
        bottom.dim = true;
    }
    out.resize(rows, Row::default());
    out
}

fn name(names: &Names, note: u8) -> String {
    names
        .name(note)
        .map_or_else(|| note.to_string(), str::to_string)
}

/// What a held key shows, short enough for its cells: the note's scale
/// degree, or its name without the octave.
fn key_label(names: &Names, note: u8, degrees: bool) -> String {
    let label = match degrees {
        true => names.degree(note),
        false => names.letter(note),
    };
    label.map_or_else(|| note.to_string(), str::to_string)
}

/// The held notes past `rows`: `+n more`, or nothing.
pub(super) fn overflow(held: &Held, rows: usize) -> String {
    match held.total.saturating_sub(rows.max(1)) {
        0 => String::new(),
        more => format!("+{more} more"),
    }
}

/// Cells each key of the keyboard's layout takes across.
const PITCH: usize = 3;

/// The keyboard's rows: the gating, the octave, then its layout as help
/// draws it, each key in the shortcut color until held, when its note
/// shows in the instrument color: as a scale degree with `degrees`, else
/// its name without the octave.
pub(super) fn keyboard_rows(
    glance: &Glance,
    names: &Names,
    keymap: &Keymap,
    look: &Look,
    degrees: bool,
) -> Vec<Row> {
    let gate = match glance.gating {
        Gating::Held => "release",
        Gating::Fixed => "repeat",
    };
    let mut out = vec![
        Row::pair("gate", gate),
        Row::pair("oct", format!("{:+}", glance.octave.0)),
    ];
    let key = crate::view::look::shortcut(look.color.shortcut);
    let played = crate::view::look::shortcut(look.color.instrument);
    let held = &glance.held.notes[..glance.held.len];
    // a shifted key lights its plain key
    let note = |ch: char| {
        held.iter()
            .find(|&&(at, _)| at == ch || at.to_ascii_lowercase() == ch)
            .map(|&(_, note)| note)
    };
    for row in super::help::layout(keymap) {
        let last = row.iter().rposition(Option::is_some);
        let Some(last) = last else {
            continue;
        };
        let mut spans = Vec::new();
        for (i, &ch) in row[..=last].iter().enumerate() {
            let (text, style) = match ch {
                None => (String::new(), Style::new()),
                Some(ch) => match note(ch) {
                    Some(note) => (key_label(names, note, degrees), played),
                    None => (ch.to_string(), key),
                },
            };
            let wide = text.chars().count();
            spans.push(Span::styled(text, style));
            if i < last {
                spans.push(Span::raw(" ".repeat(PITCH.saturating_sub(wide).max(1))));
            }
        }
        out.push(Row::styled(Line::from(spans)));
    }
    out
}

/// A filter's cutoff, then resonance and gain when it has them.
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
    // its top border may be colored; the words keep the plain ink
    own_ink(&mut title.spans);
    // where ratatui centers the title between the corners
    let width = u16::try_from(title.width()).unwrap_or(u16::MAX);
    let between = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1);
    let start = Rect {
        x: between.x + between.width.saturating_sub(width) / 2,
        ..between
    };
    hits.key(Slot::DiagnosticsTitle)
        .set(super::spans_at(start, &title.spans, 0..title.spans.len()).intersection(between));
    // centered: the spectrum's axis labels sit on this row at either end
    let mut stats_block = pane().title(title.centered());
    let border = match glance.ui.mode {
        Mode::Instrument => Style::new().fg(look.color.instrument),
        Mode::Navigate => Style::new(),
    };
    stats_block = stats_block.border_style(border);
    let stats_inner = stats_block.inner(area);
    frame.render_widget(stats_block, area);

    // region order stacks them, not render order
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
    latency_rows(frame, latency_area, latency, scale, look);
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
    frame.render_widget(
        status(snap, requested, fps, midi, config, look),
        status_area,
    );

    frame.render_widget(
        Sparkline::default()
            // height is the level, color is whether that frame clipped:
            // one encoding, because clipping is a property of a loud frame
            .data(activity.history().map(|(level, clipped)| {
                let color = if clipped {
                    look.color.gain_clip
                } else {
                    look.color.gain_active
                };
                SparklineBar::from(level).style(Style::new().fg(color))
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
            .style(Style::new().bg(look.color.meter_inactive)),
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
            look,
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
            look,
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
    let over = Style::new().bg(look.color.meter_inactive);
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
/// `Spacing::Overlap(1)` shares the cell neighboring borders land on, and
/// `MergeStrategy::Exact` joins them. Every pane keeps all four sides, so
/// their outer edges are the frame. Paired so no pane forgets the strategy.
pub(super) fn pane() -> Block<'static> {
    Block::bordered().merge_borders(MergeStrategy::Exact)
}

/// Paints `area` in the theme's background, when it has one; a role with
/// its own background draws over it.
pub(super) fn fill(frame: &mut Frame, area: Rect, look: &Look) {
    if let Some(background) = look.color.background {
        frame
            .buffer_mut()
            .set_style(area, Style::new().bg(background));
    }
}

/// `lines` in a box over whatever is behind it. Returns where its text
/// starts.
pub(super) fn popup(
    frame: &mut Frame,
    title: &str,
    lines: Vec<Line>,
    bottom: &str,
    look: &Look,
) -> Rect {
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

    // without Clear the cells the text does not write would still show what
    // is underneath, since ratatui only diffs what a widget touches
    frame.render_widget(Clear, area);

    // Block::render paints its style across the whole area first, so one
    // style covers the fill, the border and the titles, and the text
    // inherits it
    let block = pane()
        .style(
            Style::new()
                .fg(look.color.popup_text)
                .bg(look.color.popup_background),
        )
        .border_style(Style::new().fg(look.color.popup_border))
        .padding(Padding::horizontal(1))
        .title(Line::from(title).style(Style::new().add_modifier(Modifier::BOLD)))
        .title_bottom(bottom);
    let text = block.inner(area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
    text
}
