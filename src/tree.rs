//! The signal graph of a scene and where each node sits on a grid.
//!
//! Pure data: no terminal, no session. The widget draws a [`Grid`], and the
//! session reads each tapped node's `stream` to find its samples.

use crate::spec::{Device, Instrument, Scene};

#[cfg(test)]
mod tests;

/// The columns of the tree, left to right.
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

/// What a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Keyboard,
    Midi,
    Mic,
    /// the scene's instrument at this index
    Instrument(usize),
    /// the audio input heard through the mix, muted into the sum
    Through,
    Sum,
    Filter,
    Output,
}

/// The four views of a tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Monitor {
    Oscilloscope,
    Spectrograph,
    Gain,
    Tuner,
}

/// A direction of travel on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    Left,
    Down,
    Up,
    Right,
}

/// A filter's settings, as the scene wrote them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Filter {
    /// the constructor's name, e.g. `lowpass`
    pub(crate) kind: &'static str,
    /// Hz
    pub(crate) cutoff: f64,
    /// 0 to 1; `None` on kinds without one
    pub(crate) resonance: Option<f64>,
    /// dB; `None` on kinds without gain
    pub(crate) gain: Option<f64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) column: Column,
    pub(crate) role: Role,
    pub(crate) label: String,
    /// the hardware a source reads, by the name it reports
    pub(crate) device: Option<String>,
    /// a filter's settings, as the scene wrote them
    pub(crate) filter: Option<Filter>,
    /// the monitors the scene's `show` names for it, indexed by
    /// `Monitor as usize`; `None` takes the settings' default
    pub(crate) show: Option<[bool; 4]>,
    /// index into `Sources`; `Some` means tapped
    pub(crate) stream: Option<usize>,
    /// the most notes any instrument a keyboard plays sounds at once; 0 on
    /// every other node
    pub(crate) voices: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) muted: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Topology {
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
}

/// Each tapped node's index into `Sources`.
pub(crate) struct Streams {
    pub(crate) output: usize,
    /// the audio input, tapped at `Through`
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
                .filter_map(|&i| scene.timeline.instruments.get(i))
                .map(Instrument::voice_count)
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
            nodes.push(midi);
        }
        let mic = audio_in.then(|| {
            nodes.push(node(Column::In, Role::Mic, "mic", None));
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
        let through = mic.map(|_| {
            nodes.push(node(Column::Voice, Role::Through, "through", streams.input));
            nodes.len() - 1
        });

        for (from, instruments) in sources {
            for i in instruments {
                edges.push(Edge {
                    from,
                    to: first_voice + i,
                    muted: false,
                });
            }
        }
        if let (Some(mic), Some(through)) = (mic, through) {
            edges.push(Edge {
                from: mic,
                to: through,
                muted: false,
            });
        }

        let sum = nodes.len();
        nodes.push(node(Column::Sum, Role::Sum, "Σ", None));
        for voice in first_voice..sum {
            let muted = Some(voice) == through;
            edges.push(Edge {
                from: voice,
                to: sum,
                muted,
            });
        }
        let mut last = sum;
        if let Some(report) = &scene.filter_report {
            // titled by its kind as words: `low shelf`
            let kind = report.kind.replace('_', " ");
            let mut filter = node(Column::Mix, Role::Filter, &kind, None);
            filter.filter = Some(Filter {
                kind: report.kind,
                cutoff: report.cutoff,
                resonance: report.resonance,
                gain: report.gain,
            });
            nodes.push(filter);
            edges.push(Edge {
                from: last,
                to: nodes.len() - 1,
                muted: false,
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
            muted: false,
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
    }
}

/// Where each node sits: its column, and a row from 0.
///
/// Row 0 holds the sum, filter, and output; each voice has a row of its own,
/// and a source sits on the row of the first voice it feeds.
#[derive(Clone)]
pub(crate) struct Grid {
    places: Vec<(Column, usize)>,
    /// the drawn line of each node
    lines: Vec<usize>,
    #[cfg(test)]
    total: usize,
    /// the voice node of each row, in row order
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
                        .min(),
                    _ => None,
                };
                (n.column, row.unwrap_or(0))
            })
            .collect();
        // a row is as tall as the sources stacked on it, and starts on the
        // line after the previous row's last
        let mut height = vec![1; voices.len().max(1)];
        let mut stacked = vec![0; voices.len().max(1)];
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
        let edges = t.edges.iter().map(|e| (e.from, e.to)).collect();
        Grid {
            places,
            lines,
            #[cfg(test)]
            total,
            voices,
            edges,
        }
    }

    #[cfg(test)]
    pub(crate) fn place(&self, node: usize) -> (Column, usize) {
        self.places[node]
    }

    /// The line a node is drawn on, unique within its column. Sources that
    /// share a voice row stack on successive lines in node order.
    pub(crate) fn line(&self, node: usize) -> usize {
        self.lines[node]
    }

    /// How many lines the tree is drawn on.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> usize {
        self.total
    }

    /// One row per voice, and at least the row the sum sits on.
    #[cfg(test)]
    pub(crate) fn rows(&self) -> usize {
        self.voices.len().max(1)
    }

    /// The voice behind a row's number key: 1 to 9.
    pub(crate) fn row_voice(&self, number: usize) -> Option<usize> {
        if !(1..=9).contains(&number) {
            return None;
        }
        self.voices.get(number - 1).copied()
    }

    /// Left and right follow an edge into the neighbouring column, up and
    /// down walk the column's drawn lines.
    pub(crate) fn step(&self, from: usize, dir: Dir) -> Option<usize> {
        let (column, row) = self.places[from];
        match dir {
            Dir::Up | Dir::Down => {
                let mut same: Vec<usize> = (0..self.places.len())
                    .filter(|&i| self.places[i].0 == column)
                    .collect();
                same.sort_by_key(|&i| self.lines[i]);
                let at = same.iter().position(|&i| i == from)?;
                match dir {
                    Dir::Up => at.checked_sub(1).map(|i| same[i]),
                    _ => same.get(at + 1).copied(),
                }
            }
            Dir::Left | Dir::Right => {
                let right = dir == Dir::Right;
                let occupied = |c: Column| self.places.iter().any(|p| p.0 == c);
                let at = Column::ALL.iter().position(|&c| c == column)?;
                let next = if right {
                    Column::ALL[at + 1..].iter().find(|&&c| occupied(c))
                } else {
                    Column::ALL[..at].iter().rev().find(|&&c| occupied(c))
                }?;
                self.edges
                    .iter()
                    .filter_map(|&(a, b)| match right {
                        true if a == from => Some(b),
                        false if b == from => Some(a),
                        _ => None,
                    })
                    .filter(|&i| self.places[i].0 == *next)
                    .min_by_key(|&i| (self.places[i].1.abs_diff(row), i))
            }
        }
    }

    /// The first voice the keyboard plays, if there is a keyboard.
    pub(crate) fn first_voice_of_keyboard(&self, t: &Topology) -> Option<usize> {
        let keys = t.nodes.iter().position(|n| n.role == Role::Keyboard)?;
        self.edges
            .iter()
            .filter(|&&(from, _)| from == keys)
            .map(|&(_, to)| to)
            .min_by_key(|&to| self.places[to].1)
    }
}
