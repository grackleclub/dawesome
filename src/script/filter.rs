//! The top-level `filter` field: a table from `lua/filter.lua`, read into
//! plain `Filter` data for the audio side, plus a report of what was
//! written for `check`.

use std::f32::consts::SQRT_2;

use crate::spec::{
    BakeConfig, CutoffMod, Diagnostic, DiagnosticKind, Filter, FilterReport, Kind, MAX_CUTOFF,
    MIN_CUTOFF, MIN_DAMPING,
};

use super::bake::{expect_only, lfo_clamped, spec_entry, spec_error, spec_table, FrequencyLfoSpec};
use super::SpecProblem;
use super::{field, Error};

const WHAT: &str = "filter";

pub(super) struct FilterSpec {
    /// all but `cutoff_mod`, which `bake` fills
    filter: Filter,
    cutoff_mod: Option<FrequencyLfoSpec>,
    name: &'static str,
    // as written in Lua, for the report
    cutoff: f64,
    resonance: Option<f64>,
    gain: Option<f64>,
}

impl FilterSpec {
    /// The filter as the audio side runs it, and what `check` shows about it.
    pub(super) fn bake(
        self,
        sample_rate: u32,
        bake: &BakeConfig,
    ) -> Result<(Filter, FilterReport), Error> {
        let mut report = self.report(sample_rate);
        let mut filter = self.filter;
        filter.glide = bake.cutoff_glide;
        if let Some(spec) = &self.cutoff_mod {
            let (lfo, unit, count) = spec.bake(bake.table_size)?;
            report.diagnostics.extend(lfo_clamped(count));
            filter.cutoff_mod = Some(CutoffMod { lfo, unit });
        }
        Ok((filter, report))
    }

    /// The sample rate decides where the cutoff clamps, so a cutoff that is
    /// fine at 96 kHz can warn at 48 kHz.
    fn report(&self, sample_rate: u32) -> FilterReport {
        // the f32's own decimal, so the report reads 23520, not 23520.0005
        let ratio = MAX_CUTOFF
            .to_string()
            .parse()
            .unwrap_or(f64::from(MAX_CUTOFF));
        let ceiling = ratio * f64::from(sample_rate);
        let floor = f64::from(MIN_CUTOFF);
        let cutoff = self.cutoff;
        let found = if cutoff > ceiling {
            Some(DiagnosticKind::CutoffAbove {
                cutoff,
                ceiling,
                sample_rate,
            })
        } else if cutoff < floor {
            Some(DiagnosticKind::CutoffBelow { cutoff, floor })
        } else {
            None
        };
        let diagnostics = found.into_iter().map(Diagnostic::new).collect();
        FilterReport {
            kind: self.name,
            cutoff: self.cutoff,
            resonance: self.resonance,
            gain: self.gain,
            diagnostics,
        }
    }
}

impl mlua::FromLua for FilterSpec {
    fn from_lua(value: mlua::Value, _: &mlua::Lua) -> mlua::Result<Self> {
        let table = spec_table(value, WHAT)?;
        let tag: String = spec_entry(&table, WHAT, field::KIND, "filter kind")?;
        let (kind, name, has_resonance, has_gain) = match tag.as_str() {
            "lowpass" => (Kind::Lowpass, "lowpass", true, false),
            "highpass" => (Kind::Highpass, "highpass", true, false),
            "bandpass" => (Kind::Bandpass, "bandpass", true, false),
            "notch" => (Kind::Notch, "notch", true, false),
            "bell" => (Kind::Bell, "bell", true, true),
            "low_shelf" => (Kind::LowShelf, "low_shelf", false, true),
            "high_shelf" => (Kind::HighShelf, "high_shelf", false, true),
            other => {
                return Err(invalid(SpecProblem::FilterKind {
                    kind: other.to_string(),
                }))
            }
        };

        let mut allowed = vec![field::KIND, field::CUTOFF, field::CUTOFF_MOD];
        if has_resonance {
            allowed.push(field::RESONANCE);
        }
        if has_gain {
            allowed.push(field::GAIN);
        }
        expect_only(&table, WHAT, &allowed)?;

        let cutoff: f64 = spec_entry(&table, WHAT, field::CUTOFF, "number")?;
        if !(cutoff > 0.0 && cutoff.is_finite()) {
            return Err(invalid(SpecProblem::Cutoff { hz: cutoff }));
        }

        let resonance = if has_resonance {
            let r: f64 = spec_entry(&table, WHAT, field::RESONANCE, "number")?;
            if !(0.0..=1.0).contains(&r) {
                return Err(invalid(SpecProblem::Resonance { value: r }));
            }
            Some(r)
        } else {
            None
        };

        // 0 is flat (Butterworth); 1 rings as hard as stays stable
        let damping = match resonance {
            Some(1.0) => MIN_DAMPING,
            Some(r) => SQRT_2 - r as f32 * (SQRT_2 - MIN_DAMPING),
            None => SQRT_2,
        };

        let gain = if has_gain {
            let db: f64 = spec_entry(&table, WHAT, field::GAIN, "number")?;
            if !db.is_finite() {
                return Err(invalid(SpecProblem::Gain { db }));
            }
            Some(db)
        } else {
            None
        };

        // the square root of the shelf amplitude, computed here because
        // the audio side has no `sqrt`
        let root = gain.map_or(1.0, |db| 10f64.powf(db / 80.0) as f32);

        Ok(Self {
            filter: Filter {
                kind,
                cutoff: cutoff as f32,
                damping,
                root,
                cutoff_mod: None,
                // both set by bake
                glide: std::time::Duration::ZERO,
            },
            // no wrapping: FrequencyLfoSpec names its own bad field
            cutoff_mod: table.get(field::CUTOFF_MOD)?,
            name,
            cutoff,
            resonance,
            gain,
        })
    }
}

fn invalid(problem: SpecProblem) -> mlua::Error {
    spec_error("table", WHAT, problem)
}
