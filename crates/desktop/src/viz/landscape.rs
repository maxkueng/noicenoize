//! Draws the last seconds of the spectrum as a landscape: each line is a
//! moment, born at the horizon and coming toward the viewer, and its hills
//! hide what lies behind them.

use super::Scene;
use super::style::{PANEL_BG, mix};
use eframe::egui::epaint::PathStroke;
use eframe::egui::{self, Align2, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use noicenoize_core::analysis::waterfall::ROW_SECS;
use noicenoize_core::analysis::{POINTS, Waterfall};

/// Rows between the horizon and the front edge.
const SPAN: usize = 90;
/// Rows drawn: those past the front edge still have hills in the picture.
const DRAWN: usize = SPAN * 29 / 20;
/// How far down the picture the horizon lies.
const HORIZON: f32 = 0.24;
/// Every this many rows make a line: more would only crowd the horizon.
const EVERY: usize = 2;
/// Every this many points of a row make one corner of its line.
const STEP: usize = 2;
/// The top of the hills is the loudest part of the sound, and this much of
/// the waterfall's scale below it lies flat: about 52 dB.
const RANGE: f32 = 0.5;

pub fn paint(waterfall: &Waterfall, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), scene: &Scene) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, PANEL_BG);
    let painter = ui.painter_at(rect.shrink(2.0));
    let (width, height) = (plot_x.1 - plot_x.0, rect.height());
    let center = (plot_x.0 + plot_x.1) / 2.0;
    let st = scene.style;

    // A row stays a line, or stays left out, all the way to the front.
    let skip = (waterfall.row_count() % EVERY as u64) as usize;
    let rows: Vec<(usize, Vec<f32>)> = waterfall
        .rows()
        .enumerate()
        .take(DRAWN)
        .skip(skip)
        .step_by(EVERY)
        .map(|(k, row)| (k, smoothed(row)))
        .collect();
    let top = loudest(&rows);
    let phase = waterfall.phase() as f32;

    // From the horizon to the front: the newest row first.
    for (k, row) in &rows {
        let age = (*k as f32 + phase) / SPAN as f32;
        // Far lines crowd at the horizon.
        let near = age.powf(1.6);
        let lies = rect.top() + height * (HORIZON + (1.0 - HORIZON) * near);
        let rise = height * (0.07 + 0.30 * near.min(1.3));
        // At the front edge a line is as wide as the spectrum above it, and
        // past it wider still: a line that stopped widening would seem to
        // slide sideways.
        let half = width / 2.0 * (0.45 + 0.55 * near);
        // A far line is short, and needs fewer corners.
        let every = if near < 0.25 { 2 } else { 1 };
        let line: Vec<Pos2> = (0..row.len())
            .step_by(every)
            .map(|i| {
                let across = i as f32 / (row.len() - 1) as f32 * 2.0 - 1.0;
                let up = ((row[i] - (top - RANGE)) / RANGE)
                    .clamp(0.0, 1.2)
                    .powf(1.35);
                pos2(center + across * half, lies - up * rise)
            })
            .collect();

        // What lies behind shows only above the line.
        let mut ground = Mesh::default();
        for (i, p) in line.iter().enumerate() {
            ground.colored_vertex(*p, PANEL_BG);
            ground.colored_vertex(pos2(p.x, lies), PANEL_BG);
            if i > 0 {
                let n = (i * 2) as u32;
                ground.add_triangle(n - 2, n - 1, n);
                ground.add_triangle(n - 1, n, n + 1);
            }
        }
        painter.add(Shape::mesh(ground));

        // Dim far away, and coming out of nothing at the horizon.
        let light = (0.16 + 0.84 * near.min(1.0).powf(0.8)) * (age / 0.05).min(1.0);
        let color = mix(st.tint, st.hot, 0.3 * near.min(1.0));
        let thick = 0.8 + 0.8 * near.min(1.0);
        if st.glow > 0.0 && near > 0.08 {
            let glow = color.gamma_multiply(0.07 * st.glow * light).additive();
            painter.line(line.clone(), Stroke::new(thick * 3.0, glow));
        }
        // Flat ground is dimmer than the hills that stand on it.
        let lit = move |_: Rect, at: Pos2| {
            let up = ((lies - at.y) / rise / 0.3).clamp(0.0, 1.0);
            mix(PANEL_BG, color, light * (0.4 + 0.6 * up))
        };
        painter.line(line, PathStroke::new_uv(thick, lit));
    }

    let font = st.label_font();
    let left = center - width / 2.0 * 0.45 - 8.0;
    let horizon = rect.top() + height * HORIZON;
    painter.text(
        pos2(left, horizon),
        Align2::RIGHT_CENTER,
        "now",
        font.clone(),
        st.label,
    );
    let ago = format!("-{:.0}s", SPAN as f64 * ROW_SECS);
    let corner = pos2(plot_x.0 - 6.0, rect.bottom() - 8.0);
    // The front lines run through here.
    let backing = painter.add(Shape::Noop);
    let text = painter.text(corner, Align2::RIGHT_BOTTOM, ago, font, st.label);
    let behind = Shape::rect_filled(text.expand(3.0), 4.0, PANEL_BG.gamma_multiply(0.8));
    painter.set(backing, behind);
}

/// A row with its raggedness evened out a little, at every [`STEP`]th point.
fn smoothed(row: &[f32]) -> Vec<f32> {
    const WEIGHTS: [f32; 7] = [1.0, 3.0, 5.0, 6.0, 5.0, 3.0, 1.0];
    (0..POINTS)
        .step_by(STEP)
        .map(|i| {
            let (mut sum, mut total) = (0.0, 0.0);
            for (n, w) in WEIGHTS.iter().enumerate() {
                if let Some(v) = (i + n).checked_sub(3).and_then(|j| row.get(j)) {
                    sum += v * w;
                    total += w;
                }
            }
            sum / total
        })
        .collect()
}

/// The loudest part of what is in the picture, on the waterfall's scale:
/// the highest point of the rows' average, so that it holds still while
/// single rows come and go.
fn loudest(rows: &[(usize, Vec<f32>)]) -> f32 {
    let points = rows.first().map_or(0, |r| r.1.len());
    (0..points)
        .map(|i| rows.iter().map(|r| r.1[i]).sum::<f32>() / rows.len() as f32)
        .fold(RANGE, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_evened_out_but_keeps_its_level() {
        let flat = smoothed(&[0.6; POINTS]);
        assert_eq!(flat.len(), POINTS / STEP);
        assert!(flat.iter().all(|v| (v - 0.6).abs() < 1e-6));
        // One point that stands out is spread over its neighbours.
        let mut row = [0.0; POINTS];
        row[100] = 1.0;
        let spike = smoothed(&row);
        assert!(spike[50] < 0.3 && spike[50] > spike[49] && spike[49] > 0.0);
        assert_eq!(spike[40], 0.0);
    }

    #[test]
    fn the_scale_follows_the_sound_but_not_into_silence() {
        let rows = |level: f32| vec![(0, vec![level; 8]), (2, vec![level; 8])];
        assert_eq!(loudest(&rows(0.8)), 0.8);
        assert_eq!(loudest(&rows(0.1)), RANGE);
        // One loud row among quiet ones does not set it.
        let mixed = vec![(0, vec![0.9; 8]), (2, vec![0.5; 8]), (4, vec![0.7; 8])];
        assert!((loudest(&mixed) - 0.7).abs() < 1e-6);
    }
}
