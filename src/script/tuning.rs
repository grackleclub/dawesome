//! A scene's `tuning`: a temperament pinned to a reference, baked into Hz
//! for every MIDI note.

use super::error::PathSegment;
use super::{field, schema, Error};

/// A `daw.tuning`, read and checked.
pub(super) struct Tuning {
    /// root first, period last
    ratios: Vec<f64>,
    reference: u8,
    hz: f64,
    root: u8,
}

impl Tuning {
    pub(super) fn read(table: &mlua::Table) -> Result<Self, Error> {
        let within = |error: Error| error.within(PathSegment::Field(field::TUNING.to_string()));
        schema::TUNING.check(table, None)?;
        let temperament: mlua::Table = table.raw_get(field::TEMPERAMENT)?;
        schema::TEMPERAMENT
            .check(&temperament, None)
            .map_err(within)?;
        let ratios = schema::ratios(&temperament).map_err(within)?;
        let reference: mlua::Table = table.raw_get(field::REFERENCE)?;
        let at = super::structure::made_at(table)?;
        schema::REFERENCE
            .check(&reference, None)
            .map_err(|error| error.made_at(at.as_deref()))?;
        Ok(Self {
            ratios,
            reference: reference.raw_get(field::NOTE)?,
            hz: reference.raw_get(field::HZ)?,
            root: table.raw_get(field::ROOT)?,
        })
    }

    /// Hz of `note`, each MIDI note one tone of the temperament. Scaled by
    /// the reference's own ratio, so the reference comes out exact.
    pub(super) fn hz(&self, note: u8) -> f64 {
        self.hz * self.ratio(note) / self.ratio(self.reference)
    }

    /// `note`'s ratio above the root, periods included.
    fn ratio(&self, note: u8) -> f64 {
        let steps = self.ratios.len() - 1;
        let period = self.ratios[steps];
        let above = i32::from(note) - i32::from(self.root);
        // 128 notes over at least one tone fit an i32
        let periods = above.div_euclid(steps as i32);
        let step = above.rem_euclid(steps as i32) as usize;
        period.powi(periods) * self.ratios[step]
    }
}
