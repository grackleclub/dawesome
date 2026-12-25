//! A scene's signal graph and where each node sits on a grid. Pure data:
//! no terminal, no session.

use crate::spec::{Device, FilterReport, Scene};

#[cfg(test)]
mod tests;

/// The columns of the graph, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Column {
    In,
    Voice,
    Sum,
    Mix,
    Out,
}

impl Column {
    const ALL: [Column; 5] = [
        Column::In,
        Column::Voice,
        Column::Sum,
        Column::Mix,
        Column::Out,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Keyboard,
    Midi,
    /// `input.audio`: tapped, and its edge into the sum stays muted
    AudioIn,
    /// the scene's instrument at this index
    Instrument(usize),
    Sum,
    Filter,
    Output,
}

impl Role {
    /// Whether mute acts on it: a tapped node with a signal in and out.
    pub(crate) fn mutable(self) -> bool {
        matches!(self, Role::AudioIn | Role::Instrument(_) | Role::Output)
    }
}

/// The five views of a tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Monitor {
    Oscilloscope,
    Spectrum,
    Peak,
    PeakHistory,
    Tuner,
}

impl Monitor {
    /// In the order the shown flags index them.
    pub(crate) const COUNT: usize = crate::spec::MONITORS;
    pub(crate) const ALL: [Monitor; Monitor::COUNT] = [
        Monitor::Oscilloscope,
        Monitor::Spectrum,
        Monitor::Peak,
        Monitor::PeakHistory,
        Monitor::Tuner,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    Left,
    Down,
    Up,
    Right,
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) column: Column,
    pub(crate) role: Role,
    pub(crate) label: String,
    /// the hardware a source reads, by the name it reports
    pub(crate) device: Option<String>,
    pub(crate) filter: Option<FilterReport>,
    /// by `Monitor as usize`; `None` takes the settings' default
    pub(crate) show: Option<[bool; Monitor::COUNT]>,
    /// index into `Sources`; `Some` means tapped
    pub(crate) stream: Option<usize>,
    /// most notes an input's instruments sound at once; 0 elsewhere
    pub(crate) voices: usize,
    /// a MIDI input's octave, where its strip starts; 0 elsewhere
    pub(crate) octave: i8,
}

#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub(crate) from: usize,
    pub(crate) to: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Topology {
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
}

/// Each tapped node's index into `Sources`.
pub(crate) struct Streams {
    pub(crate) output: usize,
    /// tapped at `AudioIn`
    pub(crate) input: Option<usize>,
    /// one per instrument, in order
    pub(crate) pools: Vec<usize>,
}

impl Topology {
    /// Nodes run inputs, voices, sum, filter, output, in scene order.
    pub(crate) fn new(
        scene: &Scene,
        audio_in: bool,
        out_device: &str,
        streams: &Streams,
    ) -> Topology {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut sources = Vec::new();

        let keymap = &scene.keymap;
        if !keymap.instruments.is_empty() {
            let label = keymap.name.as_deref().unwrap_or("keyboard");
            sources.push((nodes.len(), keymap.instruments.clone()));
            let mut keyboard = node(Column::In, Role::Keyboard, label, None);
            keyboard.voices = keymap
                .instruments
                .iter()
                .filter_map(|&i| scene.voices.get(i).copied())
                .max()
                .unwrap_or(0);
            nodes.push(keyboard);
        }
        for input in &scene.midi {
            let label = match input.channel {
                Some(channel) => format!("midi ch{channel}"),
                None => "midi".to_string(),
            };
            let device = match &input.device {
                Device::Auto => "any port",
                Device::Named(name) => name,
            };
            sources.push((nodes.len(), input.instruments.clone()));
            let mut midi = node(Column::In, Role::Midi, &label, None);
            midi.device = Some(device.to_string());
            midi.octave = input.octave;
            midi.voices = input
                .instruments
                .iter()
                .filter_map(|&i| scene.voices.get(i).copied())
                .max()
                .unwrap_or(0);
            nodes.push(midi);
        }
        let audio = audio_in.then(|| {
            let stream = streams.input;
            nodes.push(node(Column::In, Role::AudioIn, "input.audio", stream));
            nodes.len() - 1
        });

        let first_voice = nodes.len();
        for (i, (label, _)) in scene.reports.iter().enumerate() {
            let stream = streams.pools.get(i).copied();
            let mut voice = node(Column::Voice, Role::Instrument(i), label, stream);
            voice.show = scene
                .show
                .iter()
                .find(|&&(at, _)| at == i)
                .map(|&(_, shown)| shown);
            nodes.push(voice);
        }

        for (from, instruments) in sources {
            for i in instruments {
                edges.push(Edge {
                    from,
                    to: first_voice + i,
                });
            }
        }

        let sum = nodes.len();
        nodes.push(node(Column::Sum, Role::Sum, "Σ", None));
        for from in (first_voice..sum).chain(audio) {
            edges.push(Edge { from, to: sum });
        }
        let mut last = sum;
        if let Some(report) = &scene.filter_report {
            // titled in words: `low shelf`
            let kind = report.kind.replace('_', " ");
            let mut filter = node(Column::Mix, Role::Filter, &kind, None);
            filter.filter = Some(report.clone());
            nodes.push(filter);
            edges.push(Edge {
                from: last,
                to: nodes.len() - 1,
            });
            last = nodes.len() - 1;
        }
        nodes.push(node(
            Column::Out,
            Role::Output,
            out_device,
            Some(streams.output),
        ));
        edges.push(Edge {
            from: last,
            to: nodes.len() - 1,
        });

        Topology { nodes, edges }
    }
}

fn node(column: Column, role: Role, label: &str, stream: Option<usize>) -> Node {
    Node {
        column,
        role,
        label: label.to_string(),
        device: None,
        filter: None,
        show: None,
        stream,
        voices: 0,
        octave: 0,
    }
}

/// Where each node sits. Row 0 holds the sum, filter and output; each
/// voice has a row, and a source sits on the first voice it feeds, or on
/// a row after the voices when it feeds none.
#[derive(Clone)]
pub(crate) struct Grid {
    places: Vec<(Column, usize)>,
    lines: Vec<usize>,
    /// lines each node covers: one for a source, its row's for any other
    spans: Vec<usize>,
    /// in row order
    voices: Vec<usize>,
    edges: Vec<(usize, usize)>,
}

impl Grid {
    pub(crate) fn new(t: &Topology) -> Grid {
        let voices: Vec<usize> = (0..t.nodes.len())
            .filter(|&i| t.nodes[i].column == Column::Voice)
            .collect();
        let places: Vec<(Column, usize)> = t
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let row = match n.column {
                    Column::Voice => voices.iter().position(|&v| v == i),
                    Column::In => t
                        .edges
                        .iter()
                        .filter(|e| e.from == i)
                        .filter_map(|e| voices.iter().position(|&v| v == e.to))
                        .min()
                        // one that feeds no voice has the row after them
                        .or(Some(voices.len().max(1))),
                    _ => None,
                };
                (n.column, row.unwrap_or(0))
            })
            .collect();
        let rows = places.iter().map(|&(_, row)| row + 1).max().unwrap_or(1);
        // a row is as tall as the sources stacked on it
        let mut height = vec![1; rows];
        let mut stacked = vec![0; rows];
        let mut offset = vec![0; places.len()];
        for (i, &(column, row)) in places.iter().enumerate() {
            if column == Column::In {
                offset[i] = stacked[row];
                stacked[row] += 1;
                height[row] = height[row].max(stacked[row]);
            }
        }
        let mut start = Vec::with_capacity(height.len());
        let mut total = 0;
        for h in &height {
            start.push(total);
            total += h;
        }
        let lines = places
            .iter()
            .enumerate()
            .map(|(i, &(_, row))| start[row] + offset[i])
            .collect();
        let spans = places
            .iter()
            .map(|&(column, row)| match column {
                Column::In => 1,
                _ => height[row],
            })
            .collect();
        let edges = t.edges.iter().map(|e| (e.from, e.to)).collect();
        Grid {
            places,
            lines,
            spans,
            voices,
            edges,
        }
    }

    /// Whether `node` is a source that feeds no voice, so nothing shares
    /// its lines.
    pub(crate) fn alone(&self, node: usize) -> bool {
        self.places[node] == (Column::In, self.voices.len().max(1))
    }

    /// How many lines `node` covers, from its own down.
    pub(crate) fn span(&self, node: usize) -> usize {
        self.spans[node]
    }

    /// Unique within its column: sources on one voice row stack in node
    /// order.
    pub(crate) fn line(&self, node: usize) -> usize {
        self.lines[node]
    }

    /// The node behind a line's number key, 1 to 9: the voice on that
    /// line, else the source.
    pub(crate) fn row(&self, number: usize) -> Option<usize> {
        if !(1..=9).contains(&number) {
            return None;
        }
        let on = |column: Column| {
            (0..self.places.len())
                .find(|&i| self.places[i].0 == column && self.lines[i] == number - 1)
        };
        on(Column::Voice).or_else(|| on(Column::In))
    }

    /// A line past `from` in another column: the nearest line, then the
    /// nearest column.
    fn beyond(&self, from: usize, down: bool) -> Option<usize> {
        let at = |i: usize| Column::ALL.iter().position(|&c| c == self.places[i].0);
        let (line, here) = (self.lines[from], at(from)?);
        (0..self.places.len())
            .filter(|&i| match down {
                true => self.lines[i] > line,
                false => self.lines[i] < line,
            })
            .filter_map(|i| Some((self.lines[i].abs_diff(line), at(i)?.abs_diff(here), i)))
            .min()
            .map(|(_, _, i)| i)
    }

    /// Left and right follow an edge. Up and down walk the column's lines,
    /// and past its end go to the nearest line of another column.
    pub(crate) fn step(&self, from: usize, dir: Dir) -> Option<usize> {
        let (column, row) = self.places[from];
        match dir {
            Dir::Up | Dir::Down => {
                let mut same: Vec<usize> = (0..self.places.len())
                    .filter(|&i| self.places[i].0 == column)
                    .collect();
                same.sort_by_key(|&i| self.lines[i]);
                let at = same.iter().position(|&i| i == from)?;
                let next = match dir {
                    Dir::Up => at.checked_sub(1).map(|i| same[i]),
                    _ => same.get(at + 1).copied(),
                };
                next.or_else(|| self.beyond(from, dir == Dir::Down))
            }
            Dir::Left | Dir::Right => {
                let right = dir == Dir::Right;
                let at = |c: Column| Column::ALL.iter().position(|&other| other == c);
                let here = at(column)?;
                // the nearest column first: an edge may pass over one
                self.edges
                    .iter()
                    .filter_map(|&(a, b)| match right {
                        true if a == from => Some(b),
                        false if b == from => Some(a),
                        _ => None,
                    })
                    .filter_map(|i| Some((at(self.places[i].0)?.abs_diff(here), i)))
                    .min_by_key(|&(far, i)| (far, self.places[i].1.abs_diff(row), i))
                    .map(|(_, i)| i)
            }
        }
    }
}
