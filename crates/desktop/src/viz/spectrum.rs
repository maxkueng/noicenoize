//! Draws the measured spectrum over the one the settings are designed to give.

use super::style::{PANEL_BG, mix};
use super::{Scene, freq_x};
use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align, Align2, Color32, FontId, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use noicenoize_core::analysis::{DB_BOTTOM, DB_TOP, FREQ_TICKS, POINTS, Spectrum, freq_at};

/// Below this width the legend would run into the title.
const LEGEND_MIN_WIDTH: f32 = 380.0;

pub fn paint(spectrum: &Spectrum, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), scene: &Scene) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, PANEL_BG);
    let plot = Rect::from_min_max(
        pos2(plot_x.0, rect.top() + 12.0),
        pos2(plot_x.1, rect.bottom() - 24.0),
    );
    let x_of = |f: f64| freq_x(plot, f, scene.f_max);
    let y_of = |db: f32| {
        plot.top() + plot.height() * ((DB_TOP - db) / (DB_TOP - DB_BOTTOM)).clamp(0.0, 1.0)
    };
    let grid = Stroke::new(1.0, Color32::from_gray(30));
    let label = scene.style.label;
    let font = scene.style.label_font();

    for (f, t) in FREQ_TICKS {
        if f > scene.f_max {
            continue;
        }
        let x = x_of(f);
        painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], grid);
        painter.text(
            pos2(x, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            t,
            font.clone(),
            label,
        );
    }
    let mut db = DB_TOP;
    while db >= DB_BOTTOM {
        let y = y_of(db);
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], grid);
        painter.text(
            pos2(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{db:.0}"),
            font.clone(),
            label,
        );
        db -= 20.0;
    }

    let xs: Vec<f32> = (0..POINTS).map(|i| x_of(freq_at(i, scene.f_max))).collect();
    let st = scene.style;
    let tint = st.tint;

    let mut mesh = Mesh::default();
    for (i, (&x, &d)) in xs.iter().zip(spectrum.smooth()).enumerate() {
        let y = y_of(d);
        let depth = ((y - plot.top()) / plot.height()).clamp(0.0, 1.0);
        mesh.colored_vertex(pos2(x, y), tint.gamma_multiply(0.75 - 0.5 * depth));
        mesh.colored_vertex(pos2(x, plot.bottom()), tint.gamma_multiply(0.03));
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));

    let pts =
        |v: &[f32]| -> Vec<Pos2> { xs.iter().zip(v).map(|(&x, &d)| pos2(x, y_of(d))).collect() };
    let line = pts(spectrum.smooth());
    for (w, a) in [(10.0, 0.05), (6.0, 0.09), (3.0, 0.22)] {
        painter.line(
            line.clone(),
            Stroke::new(w, tint.gamma_multiply(a * st.glow).additive()),
        );
    }
    painter.line(line, Stroke::new(1.4, mix(tint, st.hot, 0.8)));

    painter.line(
        pts(spectrum.peak()),
        Stroke::new(1.0, Color32::from_white_alpha(40)),
    );
    painter.extend(Shape::dashed_line(
        &pts(spectrum.design()),
        Stroke::new(1.2, Color32::from_white_alpha(150)),
        6.0,
        4.0,
    ));

    let inset = (st.title_size * 0.3).round();
    let corner = pos2(plot.right() - inset, plot.top() + inset);
    // Filled in below, once the size of the text is known.
    let backing = painter.add(Shape::Noop);
    let title = painter.text(
        corner,
        Align2::RIGHT_TOP,
        scene.title,
        FontId::proportional(st.title_size),
        st.title,
    );
    let below = pos2(corner.x, title.bottom() + 1.0);
    match scene.caption {
        Some(caption) => {
            let mut job = LayoutJob::simple(
                caption.to_owned(),
                st.label_font(),
                mix(label, st.title, 0.4),
                plot.width() * 0.75,
            );
            job.halign = Align::RIGHT;
            let galley = painter.layout_job(job);
            // The curves can run through here; keep the words readable.
            let text = title.union(galley.rect.translate(below.to_vec2()));
            painter.set(
                backing,
                Shape::rect_filled(text.expand(inset), 6.0, PANEL_BG.gamma_multiply(0.8)),
            );
            painter.galley(below, galley, label);
        }
        None if plot.width() >= LEGEND_MIN_WIDTH => {
            painter.text(
                below,
                Align2::RIGHT_TOP,
                "glow: measured · faint: peaks · dashed: designed",
                font.clone(),
                label,
            );
        }
        None => {}
    }
    painter.text(
        pos2(rect.left() + 8.0, plot.bottom() + 4.0),
        Align2::LEFT_TOP,
        "dB/Hz",
        font,
        label,
    );
}
