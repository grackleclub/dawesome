use super::*;

/// `dawesome check`: everything known about a baked scene. Computes nothing:
/// every figure is already a field on [`Scene`] or its reports.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub path: PathBuf,
    /// Hz the scene was baked at
    pub rate: u32,
    pub bpm: f32,
    pub events: usize,
    pub seconds: f64,
    pub sequences: Vec<SequenceReport>,
    pub instruments: Vec<InstrumentReport>,
    /// on the summed output, in order
    pub effects: Vec<EffectReport>,
    /// about the scene as a whole: tuning, then build, then what it logged
    pub diagnostics: Vec<DiagnosticReport>,
    pub structure: Vec<NodeReport>,
    /// nothing at `warn` or above
    pub ok: bool,
    /// the least severe diagnostic the human format shows
    #[serde(skip, default = "info")]
    pub least: Severity,
}

/// `dawesome check` of several files: one report per file that loaded.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Checks {
    pub checks: Vec<Check>,
}

impl Pretty for Checks {
    fn pretty(&self, color: bool) -> String {
        let reports: Vec<String> = self
            .checks
            .iter()
            .map(|check| check.pretty(color))
            .collect();
        reports.join("\n")
    }
}

fn info() -> Severity {
    Severity::Info
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SequenceReport {
    pub division: f32,
    pub step_ms: f32,
    pub chain: usize,
    pub loops: usize,
    pub steps: usize,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct InstrumentReport {
    pub name: String,
    pub frames: usize,
    pub peak: f32,
    pub dc: f32,
    pub seam: f32,
    pub clamped: usize,
    pub envelope: EnvelopeReport,
    pub diagnostics: Vec<DiagnosticReport>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeReport {
    pub attack_samples: usize,
    pub decay_samples: usize,
    pub sustain_level: f32,
    pub release_samples: usize,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum EffectReport {
    Filter(FilterReport),
    Dsp(DspReport),
}

/// A Lua effect, by its file.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct DspReport {
    pub file: String,
    pub diagnostics: Vec<DiagnosticReport>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterReport {
    pub kind: String,
    pub cutoff: f64,
    pub resonance: Option<f64>,
    pub gain: Option<f64>,
    pub diagnostics: Vec<DiagnosticReport>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub severity: Severity,
    pub kind: String,
    pub message: String,
    /// `file:line` of the constructor that built the value it is about
    pub at: Option<String>,
    /// what the scene attached, in its order: `daw.log` fields
    pub fields: serde_json::Map<String, serde_json::Value>,
}

impl From<&Diagnostic> for DiagnosticReport {
    fn from(diagnostic: &Diagnostic) -> Self {
        Self {
            severity: diagnostic.severity(),
            kind: diagnostic.kind.category().label().to_string(),
            message: diagnostic.kind.to_string(),
            at: diagnostic.at.clone(),
            fields: diagnostic.fields.iter().cloned().collect(),
        }
    }
}

impl std::fmt::Display for DiagnosticReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        for (key, value) in &self.fields {
            write!(f, " {key}={value}")?;
        }
        match &self.at {
            Some(at) => write!(f, "  ({at}, {})", self.kind),
            None => write!(f, "  ({})", self.kind),
        }
    }
}

/// One table a constructor built: where it sits, which constructor, and
/// the `file:line` that called it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeReport {
    pub path: String,
    pub kind: String,
    pub at: String,
}

fn diagnostics(list: &[Diagnostic]) -> Vec<DiagnosticReport> {
    list.iter().map(DiagnosticReport::from).collect()
}

impl Check {
    pub fn new(path: &Path, scene: &Scene, rate: u32, least: Severity) -> Self {
        Self {
            path: path.to_path_buf(),
            rate,
            bpm: scene.bpm,
            events: scene.timeline.events.len(),
            seconds: scene.timeline.total_samples as f64 / rate as f64,
            sequences: scene
                .sequences
                .iter()
                .map(|sequence| SequenceReport {
                    division: sequence.division,
                    step_ms: sequence.step_ms,
                    chain: sequence.chain,
                    loops: sequence.loops,
                    steps: sequence.steps,
                })
                .collect(),
            instruments: scene
                .reports
                .iter()
                .map(|(name, report)| InstrumentReport {
                    name: name.clone(),
                    frames: report.frames,
                    peak: report.peak,
                    dc: report.dc,
                    seam: report.seam,
                    clamped: report.clamped,
                    envelope: EnvelopeReport {
                        attack_samples: report.attack,
                        decay_samples: report.decay,
                        sustain_level: report.sustain_level,
                        release_samples: report.release,
                    },
                    diagnostics: diagnostics(&report.diagnostics),
                })
                .collect(),
            effects: scene
                .effect_reports
                .iter()
                .map(|report| match report {
                    crate::spec::EffectReport::Filter(report) => {
                        EffectReport::Filter(FilterReport {
                            kind: report.kind.to_string(),
                            cutoff: report.cutoff,
                            resonance: report.resonance,
                            gain: report.gain,
                            diagnostics: diagnostics(&report.diagnostics),
                        })
                    }
                    crate::spec::EffectReport::Script(report) => EffectReport::Dsp(DspReport {
                        file: report.name.clone(),
                        diagnostics: diagnostics(&report.diagnostics),
                    }),
                })
                .collect(),
            diagnostics: scene
                .tuning_diagnostics
                .iter()
                .chain(&scene.diagnostics)
                .chain(&scene.logged)
                .map(DiagnosticReport::from)
                .collect(),
            structure: scene
                .structure
                .iter()
                .map(|node| NodeReport {
                    path: node.path.clone(),
                    kind: node.kind.clone(),
                    at: node.at.clone(),
                })
                .collect(),
            ok: scene.clean(),
            least,
        }
    }
}

impl Pretty for Check {
    fn pretty(&self, color: bool) -> String {
        let rate = self.rate;
        let ms = |samples: usize| format!("{:.1} ms", samples as f64 * 1000.0 / rate as f64);
        let mut out = String::new();

        if !self.sequences.is_empty() {
            out += &table::pairs(
                &format!("scene  ({})", self.path.display()),
                &[
                    ("bpm", format!("{:.0}", self.bpm)),
                    ("events", table::commas(self.events)),
                    ("length", format!("{:.1} s", self.seconds)),
                ],
                true,
                color,
            );
            out.push('\n');
        }

        for (i, sequence) in self.sequences.iter().enumerate() {
            let mut rows = vec![
                ("division", format!("{:.0}", sequence.division)),
                ("step", format!("{:.1} ms", sequence.step_ms)),
            ];
            if sequence.chain > 0 {
                rows.push((
                    "chain",
                    format!("{} × {}", table::commas(sequence.chain), sequence.loops),
                ));
            }
            rows.push(("steps", table::commas(sequence.steps)));
            out += &table::pairs(&format!("sequence play[{}]", i + 1), &rows, true, color);
            out.push('\n');
        }

        for report in &self.instruments {
            let name = &report.name;
            out += &table::pairs(
                &format!("instrument {name}  (rate {rate})"),
                &[
                    ("frames", table::commas(report.frames)),
                    ("peak", format!("{:.3}", report.peak)),
                    ("dc", format!("{:+.4}", report.dc)),
                    ("seam", format!("{:.4}", report.seam)),
                    ("clamped", table::commas(report.clamped)),
                ],
                true,
                color,
            );
            out.push('\n');

            let envelope = &report.envelope;
            out += &table::columns(
                "envelope",
                &["segment", "samples", "duration"],
                vec![
                    vec![
                        "attack".into(),
                        table::commas(envelope.attack_samples),
                        ms(envelope.attack_samples),
                    ],
                    vec![
                        "decay".into(),
                        table::commas(envelope.decay_samples),
                        ms(envelope.decay_samples),
                    ],
                    vec![
                        "sustain".into(),
                        "—".into(),
                        format!("{:.3}", envelope.sustain_level),
                    ],
                    vec![
                        "release".into(),
                        table::commas(envelope.release_samples),
                        ms(envelope.release_samples),
                    ],
                ],
                color,
            );

            for diagnostic in quiet(&report.diagnostics, self.least) {
                let _ = writeln!(
                    out,
                    "  {}  {name}: {diagnostic}",
                    diagnostic.severity.label()
                );
            }
            out.push('\n');
        }

        for effect in &self.effects {
            let (label, found) = match effect {
                EffectReport::Filter(report) => {
                    let mut rows = vec![
                        ("kind", report.kind.to_string()),
                        ("cutoff", format!("{} Hz", report.cutoff)),
                    ];
                    if let Some(resonance) = report.resonance {
                        rows.push(("resonance", format!("{resonance:.2}")));
                    }
                    if let Some(gain) = report.gain {
                        rows.push(("gain", format!("{gain:+.1} dB")));
                    }
                    out += &table::pairs("filter  (summed output)", &rows, true, color);
                    ("filter", &report.diagnostics)
                }
                EffectReport::Dsp(report) => {
                    let rows = [("file", report.file.clone())];
                    out += &table::pairs("dsp  (summed output)", &rows, true, color);
                    ("dsp", &report.diagnostics)
                }
            };
            for diagnostic in quiet(found, self.least) {
                let _ = writeln!(
                    out,
                    "  {}  {label}: {diagnostic}",
                    diagnostic.severity.label()
                );
            }
            out.push('\n');
        }

        let scene_wide: Vec<_> = quiet(&self.diagnostics, self.least).collect();
        for diagnostic in &scene_wide {
            let _ = writeln!(out, "  {}  {diagnostic}", diagnostic.severity.label());
        }
        if !scene_wide.is_empty() {
            out.push('\n');
        }

        // where every value came from: the path is what a reload will match on,
        // and the line is where to look when a value is wrong
        let rows = self
            .structure
            .iter()
            .map(|node| {
                let path = if node.path.is_empty() {
                    "(root)".to_string()
                } else {
                    node.path.clone()
                };
                vec![path, node.kind.clone(), node.at.clone()]
            })
            .collect();
        out += &table::columns("structure", &["path", "kind", "made at"], rows, color);
        out.push('\n');

        if self.ok {
            out += "  ok\n";
        }
        out
    }
}
