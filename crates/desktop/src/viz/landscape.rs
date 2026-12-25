//! Draws the last seconds of the spectrum as a landscape: each line is a
//! moment, born at the horizon and coming toward the viewer, and its hills
//! hide what lies behind them.

use super::Scene;
use super::style::{PANEL_BG, mix};
use eframe::egui::epaint::PathStroke;
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use noicenoize_core::analysis::{POINTS, Waterfall};

/// Rows between the horizon and the front edge.
const SPAN: usize = 90;
/// Rows drawn: those past the front edge still have hills in the picture,
/// until [`place`] has taken the highest of them below it.
const DRAWN: usize = SPAN * 5 / 3;
/// A row that nowhere rises above this, on the waterfall's scale, is silence.
const QUIET: f32 = 0.15;
/// The highest a line rises, in units of [`Place::rise`]: a little above
/// the loudest part of the sound, for single moments that stand out.
const TALLEST: f32 = 1.28;
/// How far down the picture the horizon lies.
const HORIZON: f32 = 0.24;
/// Every this many rows make a line: more would only crowd the horizon.
const EVERY: usize = 2;
/// Every this many points of a row make one corner of its line.
const STEP: usize = 2;
/// The top of the hills is the loudest part of the sound, and this much of
/// the waterfall's scale below it lies flat: about 52 dB.
const RANGE: f32 = 0.5;

/// Paints the landscape, its horizon below the top `clear` points of `rect`:
/// the title may be there. Returns whether hills are still on their way to
/// the front: then frames should keep coming, though the sound has stopped.
pub fn paint(waterfall: &Waterfall, ui: &egui::Ui, rect: Rect, scene: &Scene, clear: f32) -> bool {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, PANEL_BG);
    let painter = ui.painter_at(rect.shrink(2.0));
    let (width, height) = (rect.width(), rect.height());
    let center = rect.center().x;
    let st = scene.style;
    // The far hills rise a little above the horizon.
    let horizon_at = HORIZON.max(clear / height + place(0.0, 0.0).rise).min(0.5);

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
        let at = place(age, horizon_at);
        let near = at.near;
        let lies = rect.top() + height * at.lies;
        let rise = height * at.rise;
        let half = width / 2.0 * at.half;
        // Every line has the same corners all the way: with fewer of them
        // far away, a line changed shape where it got the rest.
        let line: Vec<Pos2> = (0..row.len())
            .map(|i| {
                let across = i as f32 / (row.len() - 1) as f32 * 2.0 - 1.0;
                let up = ((row[i] - (top - RANGE)) / RANGE).max(0.0).powf(1.35);
                let up = up.min(TALLEST);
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
        // The glow comes in gradually too; at the horizon it would only blur.
        let glowing = ((near - 0.04) / 0.1).clamp(0.0, 1.0);
        if st.glow > 0.0 && glowing > 0.0 {
            let glow = color
                .gamma_multiply(0.07 * st.glow * light * glowing)
                .additive();
            painter.line(line.clone(), Stroke::new(thick * 3.0, glow));
        }
        // Flat ground is dimmer than the hills that stand on it.
        let lit = move |_: Rect, at: Pos2| {
            let up = ((lies - at.y) / rise / 0.3).clamp(0.0, 1.0);
            mix(PANEL_BG, color, light * (0.4 + 0.6 * up))
        };
        painter.line(line, PathStroke::new_uv(thick, lit));
    }

    // The horizon, where the sound of this moment comes in: a bar of light
    // that the lines set out from. It says "now" without the word.
    let born = place(0.0, horizon_at);
    let horizon = rect.top() + height * born.lies;
    let reach = width / 2.0 * born.half;
    let bar = vec![
        pos2(center - reach, horizon),
        pos2(center, horizon),
        pos2(center + reach, horizon),
    ];
    // It thins out toward its ends.
    let tapered = move |color: Color32| {
        move |_: Rect, at: Pos2| {
            let from_end = (1.0 - ((at.x - center) / reach).abs()).clamp(0.0, 1.0);
            let t = (from_end / 0.25).min(1.0);
            color.gamma_multiply(t * t * (3.0 - 2.0 * t))
        }
    };
    for (wide, strength) in [(12.0, 0.03), (6.0, 0.06), (3.0, 0.14)] {
        let glow = st.tint.gamma_multiply(strength * st.glow).additive();
        painter.line(bar.clone(), PathStroke::new_uv(wide, tapered(glow)));
    }
    let core = mix(PANEL_BG, st.hot, 0.75);
    painter.line(bar, PathStroke::new_uv(1.3, tapered(core)));

    rows.iter().any(|r| sounds(&r.1))
}

/// Where a line is drawn.
struct Place {
    /// 0 at the horizon, 1 at the front edge, more past it.
    near: f32,
    /// Where it lies, down the picture: 1 is the bottom.
    lies: f32,
    /// How far its loudest part rises above that, in picture heights.
    rise: f32,
    /// Half its width: 1 is half the width of the picture.
    half: f32,
}

/// Where the line of a row goes that is `age` old: 0 is new, 1 has reached
/// the front edge. Far lines crowd at the horizon.
///
/// Nothing here may stop or be capped at the front edge or past it. A line
/// keeps moving through the picture until all of it has left, and whatever
/// stops growing on the way makes it seem to slide sideways or to drop.
fn place(age: f32, horizon: f32) -> Place {
    let near = age.powf(1.6);
    Place {
        near,
        lies: horizon + (1.0 - horizon) * near,
        rise: 0.07 + 0.30 * near,
        // Wide: the horizon fits in the picture, the front runs out of it
        // at both sides.
        half: 0.66 + 0.94 * near,
    }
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

/// The loudest part of the sound in the picture, on the waterfall's scale:
/// the highest point of the average of the rows that have sound in them.
///
/// The average, so that it holds still while single rows come and go. Only
/// the rows with sound, so that it also holds still while the picture fills
/// after a start and empties after a stop: counting the silent rows in, the
/// scale moved with every new row, and all the lines jumped with it.
fn loudest(rows: &[(usize, Vec<f32>)]) -> f32 {
    let sounding: Vec<&Vec<f32>> = rows.iter().map(|r| &r.1).filter(|r| sounds(r)).collect();
    let points = sounding.first().map_or(0, |r| r.len());
    (0..points)
        .map(|i| sounding.iter().map(|r| r[i]).sum::<f32>() / sounding.len() as f32)
        .fold(RANGE, f32::max)
}

/// Whether a row has more in it than silence.
fn sounds(row: &[f32]) -> bool {
    row.iter().any(|&v| v > QUIET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_moves_evenly_until_it_has_left_the_picture() {
        let last = DRAWN as f32 / SPAN as f32;
        // By the last row drawn, even the tallest hill is below the bottom.
        let end = place(last, HORIZON);
        assert!(end.lies - TALLEST * end.rise > 1.0);
        // The top of a tall hill and the end of a line: from one frame to
        // the next their speed never changes by more than a little.
        let step = 1.0 / (SPAN as f32 * 6.0);
        let track = |of: fn(&Place) -> f32| {
            let at = |n: usize| of(&place(0.05 + n as f32 * step, HORIZON));
            let frames = ((last - 0.05) / step) as usize;
            for n in 1..frames - 1 {
                let (before, after) = (at(n) - at(n - 1), at(n + 1) - at(n));
                assert!(
                    (after - before).abs() < 0.03 * before.abs().max(1e-4),
                    "speed jumps from {before} to {after} at age {}",
                    0.05 + n as f32 * step
                );
            }
        };
        track(|p| p.lies - TALLEST * p.rise);
        track(|p| p.half);
    }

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
        // While the picture fills or empties it is the same as when full.
        let mut filling = rows(0.8);
        filling.extend((2..60).map(|k| (k * 2, vec![0.0; 8])));
        assert_eq!(loudest(&filling), 0.8);
    }
}
