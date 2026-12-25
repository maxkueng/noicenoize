//! The recent history of the spectrum.

use super::scale::POINTS;

/// How many rows are kept, and how much time each covers.
pub const ROWS: usize = 300;
pub const ROW_SECS: f64 = 0.1;
/// The dB/Hz range mapped onto the color scale.
const DB_LO: f32 = -130.0;
const DB_HI: f32 = -25.0;

/// The spectrum over the last [`ROWS`] × [`ROW_SECS`] seconds.
pub struct Waterfall {
    /// Ring of rows, each [`POINTS`] values from 0 to 1. `head` is the newest.
    rows: Vec<f32>,
    head: usize,
    /// Spectrum frames collected for the next row.
    acc: Vec<f32>,
    acc_frames: u32,
    acc_secs: f64,
    /// Rows added since the start.
    row_count: u64,
}

impl Default for Waterfall {
    fn default() -> Self {
        Self::new()
    }
}

impl Waterfall {
    pub fn new() -> Self {
        Self {
            rows: vec![0.0; POINTS * ROWS],
            head: 0,
            acc: vec![0.0; POINTS],
            acc_frames: 0,
            acc_secs: 0.0,
            row_count: 0,
        }
    }

    /// Adds a spectrum frame (dB/Hz) that covers `dt` seconds.
    pub fn push(&mut self, spectrum: &[f32], dt: f64) {
        for (acc, db) in self.acc.iter_mut().zip(spectrum) {
            *acc += db;
        }
        self.acc_frames += 1;

        self.acc_secs += dt;
        let mut pushed = false;
        while self.acc_secs >= ROW_SECS {
            pushed = true;
            self.acc_secs -= ROW_SECS;
            self.head = (self.head + ROWS - 1) % ROWS;
            self.row_count += 1;
            let row = &mut self.rows[self.head * POINTS..(self.head + 1) * POINTS];
            let n = self.acc_frames.max(1) as f32;
            for (px, acc) in row.iter_mut().zip(&self.acc) {
                *px = ((acc / n - DB_LO) / (DB_HI - DB_LO)).clamp(0.0, 1.0);
            }
        }
        if pushed {
            self.acc.fill(0.0);
            self.acc_frames = 0;
        }
    }

    /// How many rows have been added so far. The picture only changes when
    /// this does.
    pub fn row_count(&self) -> u64 {
        self.row_count
    }

    /// How far along the next row is, from 0 to 1: for a picture that moves
    /// between one row and the next.
    pub fn phase(&self) -> f64 {
        (self.acc_secs / ROW_SECS).clamp(0.0, 1.0)
    }

    /// The rows from newest to oldest, each [`POINTS`] values from 0 to 1.
    pub fn rows(&self) -> impl Iterator<Item = &[f32]> {
        (0..ROWS).map(move |k| {
            let r = (self.head + k) % ROWS;
            &self.rows[r * POINTS..(r + 1) * POINTS]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phase_runs_from_row_to_row() {
        let mut w = Waterfall::new();
        let frame = vec![-60.0; POINTS];
        assert_eq!((w.row_count(), w.phase()), (0, 0.0));
        // Four frames to a row.
        let dt = ROW_SECS / 4.0;
        w.push(&frame, dt);
        assert_eq!(w.row_count(), 0);
        assert!((w.phase() - 0.25).abs() < 1e-9);
        for _ in 0..3 {
            w.push(&frame, dt);
        }
        assert_eq!(w.row_count(), 1);
        assert!(w.phase() < 1e-9);
        // The newest row is first.
        w.push(&vec![-25.0; POINTS], ROW_SECS);
        let mut rows = w.rows();
        assert_eq!(rows.next().unwrap()[0], 1.0);
        assert!(rows.next().unwrap()[0] < 1.0);
    }
}
