/// What a diagnostic is about. A check names the kind; deciding how serious
/// each kind is stays out of the checks, so a stricter policy later changes
/// one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiagnosticKind {
    /// a baked shape that will sound wrong: flattened, buzzing, off-center,
    /// or clicking
    Shape,
    /// a value outside the range the engine plays, used anyway or clamped
    Range,
    /// a field set where it has no effect
    Unused,
    /// what a scene passed to `synth.log` at this severity
    Log(Severity),
    /// a scene built in a way that is likely a mistake, such as a new
    /// instrument per note
    Build,
}

/// How serious a diagnostic or log event is: one scale for tracing,
/// diagnostics, and `synth.log`. Only [`DiagnosticKind::severity`] decides
/// a diagnostic's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Severity {
    Debug,
    Info,
    Warn,
    Error,
}

impl Severity {
    /// As it is printed, from any source: tracing's own name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }

    /// As it is written: in Lua, `settings.lua`, `--log-level`, and filters.
    pub fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// The OpenTelemetry `SeverityNumber`: the first of each level's range.
    pub fn otel(self) -> u8 {
        match self {
            Self::Debug => 5,
            Self::Info => 9,
            Self::Warn => 13,
            Self::Error => 17,
        }
    }
}

impl DiagnosticKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shape => "shape",
            Self::Range => "range",
            Self::Unused => "unused",
            Self::Log(_) => "log",
            Self::Build => "build",
        }
    }

    pub fn severity(self) -> Severity {
        match self {
            Self::Shape | Self::Range | Self::Unused | Self::Build => Severity::Warn,
            Self::Log(severity) => severity,
        }
    }
}

/// Something the loader noticed about a scene that does not stop it loading.
#[derive(Clone, Debug, PartialEq, miette::Diagnostic)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub message: String,
    /// `file:line` of the constructor that built the value it is about,
    /// filled in once the scene's structure is known
    pub at: Option<String>,
    /// what the scene attached, in its order: `synth.log` fields
    pub fields: Vec<(String, serde_json::Value)>,
}

impl Diagnostic {
    pub(crate) fn new(kind: DiagnosticKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            at: None,
            fields: Vec::new(),
        }
    }

    /// The message, then each field as `key=value`.
    pub fn text(&self) -> String {
        let mut text = self.message.clone();
        for (key, value) in &self.fields {
            text.push_str(&format!(" {key}={value}"));
        }
        text
    }

    pub fn severity(&self) -> Severity {
        self.kind.severity()
    }
}

impl std::error::Error for Diagnostic {}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.at {
            Some(at) => write!(f, "{}  ({at}, {})", self.text(), self.kind.label()),
            None => write!(f, "{}  ({})", self.text(), self.kind.label()),
        }
    }
}
