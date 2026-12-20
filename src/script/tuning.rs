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
    /// fixed by the tuning; none follows each note's key
    root: Option<u8>,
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

    /// The roots worth a row of Hz: the fixed one, or one per step, since
    /// roots a period apart give the same ratios.
    pub(super) fn roots(&self) -> Vec<u8> {
        match self.root {
            Some(root) => vec![root],
            // a temperament of more than 128 steps reaches only 128 notes
            None => (0..self.steps().min(128) as u8).collect(),
        }
    }

    /// Hz of `note` with ratio 1 on `root`, each MIDI note one step of the
    /// temperament. Scaled by the reference's own ratio, so the reference
    /// comes out exact.
    pub(super) fn hz(&self, note: u8, root: u8) -> f64 {
        self.hz * self.ratio(note, root) / self.ratio(self.reference, root)
    }

    fn steps(&self) -> usize {
        self.ratios.len() - 1
    }

    /// `note`'s ratio above `root`, periods included.
    fn ratio(&self, note: u8, root: u8) -> f64 {
        let steps = self.steps();
        let period = self.ratios[steps];
        let above = i32::from(note) - i32::from(root);
        // 128 notes over at least one step fit an i32
        let periods = above.div_euclid(steps as i32);
        let step = above.rem_euclid(steps as i32) as usize;
        period.powi(periods) * self.ratios[step]
    }
}
