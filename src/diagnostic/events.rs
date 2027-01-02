//! Each diagnostic as one flat log event: its kind's own data as top-level
//! fields, beside `kind`, `message`, `file`, `line`, `col` and `help`.

use super::{Diagnostic, Source};
use crate::script::{ErrorKind, Frame};
use crate::spec::DiagnosticKind;

use super::Cli;

mod cli;
mod scene;
mod script;

/// Where every diagnostic event goes.
pub const TARGET: &str = "diagnostic";

/// What every diagnostic event carries besides its kind's own data.
pub(super) struct Where<'a> {
    message: &'a str,
    file: Option<&'a str>,
    line: Option<u32>,
    col: Option<u32>,
    help: Option<String>,
}

/// `d` as one event. A new kind without a function of its own does not
/// compile.
pub(crate) fn logged(d: &Diagnostic) {
    let place = d.place.as_ref();
    // the place is in file, line and col; a subject such as `filter` leads
    let subject = d
        .about
        .as_deref()
        .filter(|about| crate::script::At::parse(about).line.is_none());
    let message = match subject {
        Some(about) => format!("{about}: {}", d.message),
        None => d.message.clone(),
    };
    let w = &Where {
        message: &message,
        file: place.map(|p| p.file.as_str()),
        line: place.and_then(|p| p.line),
        col: place.and_then(super::Place::col),
        help: (!d.help.is_empty()).then(|| d.help.join("; ")),
    };
    match &d.source {
        Source::Script(kind) => script(w, kind),
        Source::Scene(kind) => scene(w, kind),
        Source::Cli(notice) => cli(w, notice),
        // logged by `home::events::stock_missing` where it happened
        Source::Fallback { .. } => {}
    }
}

fn script(w: &Where, kind: &ErrorKind) {
    match kind {
        ErrorKind::UnknownField { field, expected } => script::unknown_field(w, field, expected),
        ErrorKind::MissingField => script::missing_field(w),
        ErrorKind::WrongType { expected, got } => script::wrong_type(w, expected, got),
        ErrorKind::OutOfRange { value, bound } => script::out_of_range(w, *value, bound),
        ErrorKind::WrongKind { expected, got, at } => script::wrong_kind(w, expected, got, at),
        ErrorKind::PlainTable { expected } => script::plain_table(w, expected),
        ErrorKind::NotATable { expected, got } => script::not_a_table(w, expected, got),
        ErrorKind::RootKind { got, at } => script::root_kind(w, got, at),
        ErrorKind::RootPlainTable => script::root_plain_table(w),
        ErrorKind::FileKind {
            folder,
            expected,
            got,
        } => script::file_kind(w, folder, expected, got),
        ErrorKind::NotAList { key } => script::not_a_list(w, key),
        ErrorKind::Cycle => script::cycle(w),
        ErrorKind::Convert { what, source } => script::convert(w, what, source),
        ErrorKind::UnknownKey { key } => script::unknown_key(w, key),
        ErrorKind::Keyboards { count } => script::keyboards(w, *count),
        ErrorKind::ShowKey { got } => script::show_key(w, got),
        ErrorKind::ShowMonitor { got } => script::show_monitor(w, got),
        ErrorKind::DeviceName => script::device_name(w),
        ErrorKind::NoStopKey => script::no_stop_key(w),
        ErrorKind::NoQuitKey => script::no_quit_key(w),
        ErrorKind::KeyBoundTwice { key, first, second } => {
            script::key_bound_twice(w, key, first, second)
        }
        ErrorKind::KeyConflict { what, key, note } => script::key_conflict(w, what, *key, *note),
        ErrorKind::NoteKey { key } => script::note_key(w, key),
        ErrorKind::NoteRange { key, value } => script::note_range(w, key, *value),
        ErrorKind::TemperamentSteps { count } => script::temperament_steps(w, *count),
        ErrorKind::TemperamentRoot { ratio } => script::temperament_root(w, *ratio),
        ErrorKind::TuningHz { note, hz } => script::tuning_hz(w, *note, *hz),
        ErrorKind::FrequencyDepth { problem } => script::frequency_depth(w, problem),
        ErrorKind::LfoWave { source } => script::lfo_wave(w, source),
        ErrorKind::Waveform { source } => script::waveform(w, source),
        ErrorKind::Wave { index, source } => script::wave(w, *index, source),
        ErrorKind::SlopeUncalled { index } => script::slope_uncalled(w, *index),
        ErrorKind::SlopeType { index, got } => script::slope_type(w, *index, got),
        ErrorKind::SlopeNotFinite { index, value, t } => {
            script::slope_not_finite(w, *index, *value, *t)
        }
        ErrorKind::CurveUncalled { field } => script::curve_uncalled(w, field),
        ErrorKind::CurveType { field, got } => script::curve_type(w, field, got),
        ErrorKind::CurveNotFinite { field, value, t } => {
            script::curve_not_finite(w, field, *value, *t)
        }
        ErrorKind::Instrument(error) => script::instrument(w, error),
        ErrorKind::Freqs(error) => script::freqs(w, error),
        ErrorKind::NoScene { name, custom, have } => {
            script::no_scene(w, name, &custom.display(), have)
        }
        ErrorKind::ReservedScene { name } => script::reserved_scene(w, name),
        ErrorKind::NoHomeFile {
            name,
            looked,
            have,
            error,
        } => script::no_home_file(w, name, &shown(looked), have.as_deref(), error.as_deref()),
        ErrorKind::NoFile {
            kind,
            name,
            have,
            stock,
        } => script::no_file(w, kind, name, have, stock.as_deref()),
        ErrorKind::ShadowedFile { file, value, name } => {
            script::shadowed_file(w, file, value, name)
        }
        ErrorKind::StockMissing { file, why } => script::stock_missing(w, file, why),
        ErrorKind::Io {
            action,
            path,
            source,
        } => script::io(w, action, &path.display(), source),
        ErrorKind::ReturnNotATable { got } => script::return_not_a_table(w, got),
        ErrorKind::Run { name, source } => script::run(w, name, source),
        ErrorKind::DawesomeHomeNoHome => script::dawesome_home_no_home(w),
        ErrorKind::DawesomeHomeRelative { value } => script::dawesome_home_relative(w, value),
        ErrorKind::ConfigVersion { name, version } => script::config_version(w, name, version),
        ErrorKind::ConfigNewer { file, running } => script::config_newer(w, file, running),
        ErrorKind::ConfigOutdated { name, source } => script::config_outdated(w, name, source),
        ErrorKind::ConfigOrder {
            low,
            low_value,
            high,
            high_value,
        } => script::config_order(w, low, *low_value, high, *high_value),
        ErrorKind::Json { name, source } => script::json(w, name, source),
        ErrorKind::Luarc { name } => script::luarc(w, name),
        ErrorKind::BufferSize { size, max, origin } => script::buffer_size(w, *size, *max, *origin),
        ErrorKind::BufferEnv { value } => script::buffer_env(w, value),
        ErrorKind::SpectrumSize { size } => script::spectrum_size(w, *size),
        ErrorKind::MonitorShow { field, got } => script::monitor_show(w, field, got),
        ErrorKind::UnknownColor { field, got } => script::unknown_color(w, field, got),
        ErrorKind::ThemeColor { theme, key, got } => script::theme_color(w, theme, key, got),
        ErrorKind::UnknownLevel { level, expected } => script::unknown_level(w, level, expected),
        ErrorKind::NotCallable { what } => script::not_callable(w, what),
        ErrorKind::ModuleName { name } => script::module_name(w, name),
        ErrorKind::UndefinedVariable { name } => script::undefined_variable(w, name),
        ErrorKind::AssigningGlobal { name } => script::assigning_global(w, name),
        ErrorKind::NoBuiltIn { name } => script::no_built_in(w, name),
        ErrorKind::NoModule { name, tried, stock } => {
            script::no_module(w, name, &shown(tried), stock.as_deref())
        }
        ErrorKind::Spec { from, to, problem } => script::spec(w, from, to, problem),
        ErrorKind::Lua(error) => script::lua(w, error),
        ErrorKind::Runtime { message, traceback } => {
            script::runtime(w, message, &frames(traceback))
        }
        ErrorKind::Fault { fault, traceback } => script::fault(w, fault, &frames(traceback)),
    }
}

fn scene(w: &Where, kind: &DiagnosticKind) {
    match kind {
        DiagnosticKind::WaveClamped { wave, points } => scene::wave_clamped(w, *wave, *points),
        DiagnosticKind::Seam { wave, seam } => scene::seam(w, *wave, *seam),
        DiagnosticKind::DcOffset { wave, dc } => scene::dc_offset(w, *wave, *dc),
        DiagnosticKind::NoRisingZero { wave } => scene::no_rising_zero(w, *wave),
        DiagnosticKind::LowPeak { wave, peak } => scene::low_peak(w, *wave, *peak),
        DiagnosticKind::ReleaseZero => scene::release_zero(w),
        DiagnosticKind::CurveClamped { field, points } => scene::curve_clamped(w, field, *points),
        DiagnosticKind::LfoClamped { points } => scene::lfo_clamped(w, *points),
        DiagnosticKind::SlopeClamped { index, points } => scene::slope_clamped(w, *index, *points),
        DiagnosticKind::CutoffAbove {
            cutoff,
            ceiling,
            sample_rate,
        } => scene::cutoff_above(w, *cutoff, *ceiling, *sample_rate),
        DiagnosticKind::CutoffBelow { cutoff, floor } => scene::cutoff_below(w, *cutoff, *floor),
        DiagnosticKind::AboveNyquist {
            first,
            last,
            count,
            nyquist,
            sample_rate,
        } => scene::above_nyquist(w, *first, *last, *count, *nyquist, *sample_rate),
        DiagnosticKind::OneWaveform { field } => scene::one_waveform(w, field),
        DiagnosticKind::Instruments { built, most } => scene::instruments(w, *built, *most),
        DiagnosticKind::KeyboardUnconnected => scene::keyboard_unconnected(w),
        DiagnosticKind::MidiUnconnected => scene::midi_unconnected(w),
        DiagnosticKind::KeyTaken {
            key,
            written,
            default,
            left,
        } => scene::key_taken(w, key, written, default, left),
        // logged by `script::log` where the scene called it
        DiagnosticKind::Log { .. } => {}
    }
}

fn cli(w: &Where, notice: &Cli) {
    match notice {
        Cli::Command { error } => cli::command(w, error),
        Cli::Outdated { missing, since } => cli::outdated(w, *missing, since.as_deref()),
        Cli::FileKept { path } => cli::file_kept(w, path),
        Cli::FoldersKept => cli::folders_kept(w),
        Cli::NoToken { looked, per_hour } => cli::no_token(w, looked, *per_hour),
        Cli::TokenRejected => cli::token_rejected(w),
        Cli::SyncFailed { status } => cli::sync_failed(w, status),
        Cli::SyncNotRun { error } => cli::sync_not_run(w, error),
        Cli::PathNotRestored { why } => cli::path_not_restored(w, why),
        Cli::NotRemoved { folder, error } => cli::not_removed(w, folder, error),
        Cli::DoctorWarning { warning } => cli::doctor_warning(w, warning),
        Cli::LuarcUnreadable { path, error } => cli::luarc_unreadable(w, path, error),
        Cli::SettingDropped { key } => cli::setting_dropped(w, key),
        Cli::SettingsNotRewritten { reason, cause } => {
            cli::settings_not_rewritten(w, reason, cause)
        }
        Cli::SettingsRewritten { added } => cli::settings_rewritten(w, *added),
        Cli::Overruns { count, buffer } => cli::overruns(w, *count, *buffer),
        Cli::Stalls { count } => cli::stalls(w, *count),
        Cli::DeviceErrors { count } => cli::device_errors(w, *count),
        Cli::NotRealtime { stream } => cli::not_realtime(w, *stream),
        Cli::RealtimeDemoted { stream, count } => cli::realtime_demoted(w, *stream, *count),
        Cli::MidiNotFound { device } => cli::midi_not_found(w, device),
        Cli::MidiFailed { error } => cli::midi_failed(w, error),
        Cli::DeviceNotWritten { error } => cli::device_not_written(w, error),
        Cli::IndexNotRefreshed { error } => cli::index_not_refreshed(w, error),
        Cli::Unlogged { error } => cli::unlogged(w, error),
    }
}

/// `x` as the f64 its shortest decimal form reads as, so a log shows
/// 0.2, not the widened 0.20000000298023224.
fn short(x: f32) -> f64 {
    x.to_string().parse().unwrap_or(f64::from(x))
}

fn shown(paths: &[std::path::PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect()
}

fn frames(traceback: &[Frame]) -> Vec<String> {
    traceback
        .iter()
        .map(|frame| format!("{}: {}", frame.at, frame.function))
        .collect()
}

#[cfg(test)]
mod tests;
