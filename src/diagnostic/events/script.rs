//! One event per [`crate::script::ErrorKind`]: every scene load error is
//! an error.

use tracing::error;

use super::{Where, TARGET};
use crate::script::BufferOrigin;

pub(super) fn unknown_field(w: &Where, field: &str, expected: &[&str]) {
    error!(
        target: TARGET,
        kind = "unknown_field",
        field = field,
        expected = %expected.join(", "),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn missing_field(w: &Where) {
    error!(
        target: TARGET,
        kind = "missing_field",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn wrong_type(w: &Where, expected: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "wrong_type",
        expected = expected,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn out_of_range(w: &Where, value: f64, bound: &str) {
    error!(
        target: TARGET,
        kind = "out_of_range",
        value,
        bound = bound,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn wrong_kind(w: &Where, expected: &str, got: &str, at: &str) {
    error!(
        target: TARGET,
        kind = "wrong_kind",
        expected = expected,
        got = got,
        at = at,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn plain_table(w: &Where, expected: &str) {
    error!(
        target: TARGET,
        kind = "plain_table",
        expected = expected,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn not_a_table(w: &Where, expected: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "not_a_table",
        expected = expected,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn root_kind(w: &Where, got: &str, at: &str) {
    error!(
        target: TARGET,
        kind = "root_kind",
        got = got,
        at = at,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn file_kind(w: &Where, folder: &str, expected: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "file_kind",
        folder = folder,
        expected = expected,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn root_plain_table(w: &Where) {
    error!(
        target: TARGET,
        kind = "root_plain_table",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn not_a_list(w: &Where, key: &str) {
    error!(
        target: TARGET,
        kind = "not_a_list",
        key = key,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn effect(w: &Where, effect: &str, problem: &str) {
    error!(
        target: TARGET,
        kind = "effect",
        effect,
        problem,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn cycle(w: &Where) {
    error!(
        target: TARGET,
        kind = "cycle",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn convert(w: &Where, what: &str, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "convert",
        what = what,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn unknown_key(w: &Where, key: &str) {
    error!(
        target: TARGET,
        kind = "unknown_key",
        key = key,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn keyboards(w: &Where, count: usize) {
    error!(
        target: TARGET,
        kind = "keyboards",
        count,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn show_key(w: &Where, got: &str) {
    error!(
        target: TARGET,
        kind = "show_key",
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn show_monitor(w: &Where, got: &str) {
    error!(
        target: TARGET,
        kind = "show_monitor",
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn device_name(w: &Where) {
    error!(
        target: TARGET,
        kind = "device_name",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_stop_key(w: &Where) {
    error!(
        target: TARGET,
        kind = "no_stop_key",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_quit_key(w: &Where) {
    error!(
        target: TARGET,
        kind = "no_quit_key",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn key_bound_twice(w: &Where, key: &str, first: &str, second: &str) {
    error!(
        target: TARGET,
        kind = "key_bound_twice",
        key = key,
        first = first,
        second = second,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn key_conflict(w: &Where, what: &str, key: char, note: u8) {
    error!(
        target: TARGET,
        kind = "key_conflict",
        what = what,
        key = %key,
        note,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn note_key(w: &Where, key: &str) {
    error!(
        target: TARGET,
        kind = "note_key",
        key = key,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn note_range(w: &Where, key: &str, value: f64) {
    error!(
        target: TARGET,
        kind = "note_range",
        key = key,
        value,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn temperament_steps(w: &Where, count: usize) {
    error!(
        target: TARGET,
        kind = "temperament_steps",
        count,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn temperament_root(w: &Where, ratio: f64) {
    error!(
        target: TARGET,
        kind = "temperament_root",
        ratio,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn tuning_hz(w: &Where, note: u8, hz: f64) {
    error!(
        target: TARGET,
        kind = "tuning_hz",
        note,
        hz,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn frequency_depth(w: &Where, problem: &str) {
    error!(
        target: TARGET,
        kind = "frequency_depth",
        problem = problem,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn lfo_wave(w: &Where, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "lfo_wave",
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn waveform(w: &Where, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "waveform",
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn wave(w: &Where, index: usize, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "wave",
        index,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn slope_uncalled(w: &Where, index: usize) {
    error!(
        target: TARGET,
        kind = "slope_uncalled",
        index,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn slope_type(w: &Where, index: usize, got: &str) {
    error!(
        target: TARGET,
        kind = "slope_type",
        index,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn slope_not_finite(w: &Where, index: usize, value: f64, t: f64) {
    error!(
        target: TARGET,
        kind = "slope_not_finite",
        index,
        value,
        t,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn curve_uncalled(w: &Where, field: &str) {
    error!(
        target: TARGET,
        kind = "curve_uncalled",
        field = field,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn curve_type(w: &Where, field: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "curve_type",
        field = field,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn curve_not_finite(w: &Where, field: &str, value: f64, t: f64) {
    error!(
        target: TARGET,
        kind = "curve_not_finite",
        field = field,
        value,
        t,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn instrument(w: &Where, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "instrument",
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn freqs(w: &Where, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "freqs",
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_scene(w: &Where, name: &str, custom: &dyn std::fmt::Display, have: &[String]) {
    error!(
        target: TARGET,
        kind = "no_scene",
        name = name,
        custom = %custom,
        have = %have.join(", "),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn reserved_scene(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "reserved_scene",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_home_file(
    w: &Where,
    name: &str,
    looked: &[String],
    have: Option<&[String]>,
    error: Option<&str>,
) {
    let have = have.map(|have| have.join(", "));
    error!(
        target: TARGET,
        kind = "no_home_file",
        name = name,
        looked = %looked.join(", "),
        have = have.as_deref(),
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_file(w: &Where, folder: &str, name: &str, have: &[String], stock: Option<&str>) {
    error!(
        target: TARGET,
        kind = "no_file",
        folder = folder,
        name = name,
        have = %have.join(", "),
        stock,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn shadowed_file(w: &Where, shadowed: &str, value: &str, name: &str) {
    error!(
        target: TARGET,
        kind = "shadowed_file",
        shadowed = shadowed,
        value = value,
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn stock_missing(w: &Where, stock: &str, why: &str) {
    error!(
        target: TARGET,
        kind = "stock_missing",
        stock = stock,
        why = why,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn io(
    w: &Where,
    action: &str,
    path: &dyn std::fmt::Display,
    error: &dyn std::fmt::Display,
) {
    error!(
        target: TARGET,
        kind = "io",
        action = action,
        path = %path,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn return_not_a_table(w: &Where, got: &str) {
    error!(
        target: TARGET,
        kind = "return_not_a_table",
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn run(w: &Where, name: &str, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "run",
        name = name,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn dawesome_home_no_home(w: &Where) {
    error!(
        target: TARGET,
        kind = "dawesome_home_no_home",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn dawesome_home_relative(w: &Where, value: &str) {
    error!(
        target: TARGET,
        kind = "dawesome_home_relative",
        value = value,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn config_version(w: &Where, name: &str, version: &str) {
    error!(
        target: TARGET,
        kind = "config_version",
        name = name,
        version = version,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn config_newer(w: &Where, version: &str, running: &str) {
    error!(
        target: TARGET,
        kind = "config_newer",
        version = version,
        running = running,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn config_outdated(w: &Where, name: &str, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "config_outdated",
        name = name,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn config_order(w: &Where, low: &str, low_value: f64, high: &str, high_value: f64) {
    error!(
        target: TARGET,
        kind = "config_order",
        low = low,
        low_value,
        high = high,
        high_value,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn json(w: &Where, name: &str, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "json",
        name = name,
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn luarc(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "luarc",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn buffer_size(w: &Where, size: u32, max: u32, source: BufferOrigin) {
    error!(
        target: TARGET,
        kind = "buffer_size",
        size,
        max,
        source = source.name(),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn buffer_env(w: &Where, value: &str) {
    error!(
        target: TARGET,
        kind = "buffer_env",
        value,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn spectrum_size(w: &Where, size: usize) {
    error!(
        target: TARGET,
        kind = "spectrum_size",
        size,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn monitor_show(w: &Where, field: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "monitor_show",
        field = field,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn unknown_color(w: &Where, field: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "unknown_color",
        field = field,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn theme_color(w: &Where, theme: &str, key: &str, got: &str) {
    error!(
        target: TARGET,
        kind = "theme_color",
        theme = theme,
        key = key,
        got = got,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn unknown_level(w: &Where, level: &str, expected: &str) {
    error!(
        target: TARGET,
        kind = "unknown_level",
        level = level,
        expected = expected,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn not_callable(w: &Where, what: &str) {
    error!(
        target: TARGET,
        kind = "not_callable",
        what = what,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn module_name(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "module_name",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn undefined_variable(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "undefined_variable",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn assigning_global(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "assigning_global",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_built_in(w: &Where, name: &str) {
    error!(
        target: TARGET,
        kind = "no_built_in",
        name = name,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_module(w: &Where, name: &str, tried: &[String], stock: Option<&str>) {
    error!(
        target: TARGET,
        kind = "no_module",
        name = name,
        tried = %tried.join(", "),
        stock,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn spec(w: &Where, from: &str, to: &str, problem: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "spec",
        from = from,
        to = to,
        problem = %problem,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn lua(w: &Where, error: &dyn std::fmt::Display) {
    error!(
        target: TARGET,
        kind = "lua",
        error = %error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn runtime(w: &Where, raised: &str, traceback: &[String]) {
    error!(
        target: TARGET,
        kind = "runtime",
        raised = raised,
        traceback = %traceback.join(", "),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn fault(w: &Where, fault: &dyn std::fmt::Display, traceback: &[String]) {
    error!(
        target: TARGET,
        kind = "fault",
        fault = %fault,
        traceback = %traceback.join(", "),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}
