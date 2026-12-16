use crate::audio::{SCOPE_LEN, Shared};
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke,
    TextureHandle, TextureOptions, pos2, vec2,
};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;
use std::time::Instant;

pub const F_MIN: f64 = 10.0;
pub const DB_TOP: f32 = -20.0;
pub const DB_BOTTOM: f32 = -160.0;
pub const POINTS: usize = 480;
const WF_ROWS: usize = 300;
const WF_ROW_SECS: f64 = 0.1;
const WF_LO: f32 = -130.0;
const WF_HI: f32 = -25.0;
const GONIO_N: usize = 4096;
const CLOUD: usize = 96;
const CLOUD_SPAN: f32 = 1.15;
const CLOUD_FADE_SECS: f64 = 0.9;
const LEVEL_N: usize = 4096;

pub fn freq_at(i: usize, f_max: f64) -> f64 {
    F_MIN * ((f_max / F_MIN).ln() * (i as f64 + 0.5) / POINTS as f64).exp()
}

pub fn noise_tint(alpha: f64) -> Color32 {
    let stops: [(f64, [u8; 3]); 7] = [
        (-2.0, [150, 90, 230]),
        (-1.0, [80, 140, 255]),
        (0.0, [225, 225, 230]),
        (1.0, [245, 130, 170]),
        (2.0, [225, 95, 45]),
        (3.0, [210, 30, 30]),
        (4.0, [140, 15, 20]),
    ];
    let a = alpha.clamp(-2.0, 4.0);
    for w in stops.windows(2) {
        let ((a0, c0), (a1, c1)) = (w[0], w[1]);
        if a <= a1 {
            return mix(rgb(c0), rgb(c1), ((a - a0) / (a1 - a0)) as f32);
        }
    }
    rgb(stops[6].1)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub tint: Color32,
    pub hot: Color32,
    pub glow: f32,
    pub waterfall_gamma: f32,
}

impl Style {
    pub fn from_tint(tint: Color32) -> Self {
        Self {
            tint,
            hot: mix(tint, Color32::WHITE, 0.55),
            glow: 1.0,
            waterfall_gamma: 1.3,
        }
    }
}

/// Black → dim tint → tint → highlight → near white.
fn heat(v: f32, st: &Style) -> Color32 {
    let v = v.clamp(0.0, 1.0);
    let black = Color32::from_rgb(5, 5, 9);
    let dim = mix(black, st.tint, 0.3);
    match v {
        v if v < 0.35 => mix(black, dim, v / 0.35),
        v if v < 0.7 => mix(dim, st.tint, (v - 0.35) / 0.35),
        v if v < 0.9 => mix(st.tint, st.hot, (v - 0.7) / 0.2),
        v => mix(st.hot, mix(st.hot, Color32::WHITE, 0.7), (v - 0.9) / 0.1),
    }
}

pub struct VizInfo<'a> {
    pub curve: &'a [f32],
    pub style: Style,
    pub title: String,
    pub f_max: f64,
}

pub struct Viz {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    wpow: f32,
    buf: Vec<Complex<f32>>,
    l: Vec<f32>,
    r: Vec<f32>,
    psd: Vec<f32>,
    pub disp: Vec<f32>,
    inst: Vec<f32>,
    peak: Vec<f32>,
    wf: Vec<f32>,
    wf_acc: Vec<f32>,
    wf_frames: u32,
    wf_head: usize,
    wf_time: f64,
    wf_tex: Option<TextureHandle>,
    lvl: [f32; 2],
    corr: f32,
    gonio_gain: f32,
    cloud: Vec<f32>,
    cloud_peak: f32,
    cloud_tex: Option<TextureHandle>,
    last: Option<Instant>,
}

impl Viz {
    pub fn new() -> Self {
        let n = SCOPE_LEN;
        let window: Vec<f32> = (0..n)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
            .collect();
        let wpow = window.iter().map(|w| w * w).sum();
        Self {
            fft: FftPlanner::new().plan_fft_forward(n),
            window,
            wpow,
            buf: vec![Complex::default(); n],
            l: vec![0.0; n],
            r: vec![0.0; n],
            psd: vec![0.0; n / 2 + 1],
            disp: vec![DB_BOTTOM; POINTS],
            inst: vec![DB_BOTTOM; POINTS],
            peak: vec![DB_BOTTOM; POINTS],
            wf: vec![0.0; POINTS * WF_ROWS],
            wf_acc: vec![0.0; POINTS],
            wf_frames: 0,
            wf_head: 0,
            wf_time: 0.0,
            wf_tex: None,
            lvl: [0.0; 2],
            corr: 0.0,
            gonio_gain: 1.0,
            cloud: vec![0.0; CLOUD * CLOUD],
            cloud_peak: 1e-6,
            cloud_tex: None,
            last: None,
        }
    }

    pub fn active(&self) -> bool {
        self.disp.iter().any(|&d| d > DB_BOTTOM + 1.0) || self.lvl[0] > 1e-5
    }

    pub fn update(&mut self, shared: &Shared, fs: f64, f_max: f64) {
        let now = Instant::now();
        let dt = self
            .last
            .map_or(0.016, |t| (now - t).as_secs_f64())
            .clamp(0.0, 0.25);
        self.last = Some(now);

        {
            let sc = shared.scope.lock().unwrap();
            for (src, dst) in [(&sc.buf, &mut self.l), (&sc.buf_r, &mut self.r)] {
                let (a, b) = src.split_at(sc.pos);
                dst[..b.len()].copy_from_slice(b);
                dst[b.len()..].copy_from_slice(a);
            }
        }

        for ((c, &x), &w) in self.buf.iter_mut().zip(&self.l).zip(&self.window) {
            *c = Complex::new(x * w, 0.0);
        }
        self.fft.process(&mut self.buf);
        let scale = 2.0 / (fs as f32 * self.wpow);
        for (p, c) in self.psd.iter_mut().zip(&self.buf) {
            *p = c.norm_sqr() * scale;
        }

        let bin_hz = fs / SCOPE_LEN as f64;
        let half = 0.5 * (f_max / F_MIN).ln() / POINTS as f64;
        let k_disp = 1.0 - (-dt / 0.2).exp() as f32;
        let peak_fall = 6.0 * dt as f32;
        for i in 0..POINTS {
            let center = freq_at(i, f_max);
            let lo = ((center * (-half).exp()) / bin_hz).ceil() as usize;
            let hi = (((center * half.exp()) / bin_hz).floor() as usize).min(self.psd.len() - 1);
            let p = if hi >= lo {
                self.psd[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32
            } else {
                let x = center / bin_hz;
                let k = (x.floor() as usize).min(self.psd.len() - 2);
                let t = (x - k as f64) as f32;
                self.psd[k] * (1.0 - t) + self.psd[k + 1] * t
            };
            let db = (10.0 * p.max(1e-30).log10()).max(DB_BOTTOM);
            self.inst[i] = db;
            self.disp[i] += (db - self.disp[i]) * k_disp;
            self.peak[i] = db.max(self.peak[i] - peak_fall);
            self.wf_acc[i] += db;
        }
        self.wf_frames += 1;

        self.wf_time += dt;
        let mut pushed = false;
        while self.wf_time >= WF_ROW_SECS {
            pushed = true;
            self.wf_time -= WF_ROW_SECS;
            self.wf_head = (self.wf_head + WF_ROWS - 1) % WF_ROWS;
            let row = &mut self.wf[self.wf_head * POINTS..(self.wf_head + 1) * POINTS];
            let n = self.wf_frames.max(1) as f32;
            for (px, acc) in row.iter_mut().zip(&self.wf_acc) {
                *px = ((acc / n - WF_LO) / (WF_HI - WF_LO)).clamp(0.0, 1.0);
            }
        }
        if pushed {
            self.wf_acc.fill(0.0);
            self.wf_frames = 0;
        }

        let tail = SCOPE_LEN - LEVEL_N;
        let (mut sl, mut sr, mut slr) = (0.0f32, 0.0f32, 0.0f32);
        for (&a, &b) in self.l[tail..].iter().zip(&self.r[tail..]) {
            sl += a * a;
            sr += b * b;
            slr += a * b;
        }
        let k = 1.0 - (-dt / 0.15).exp() as f32;
        self.lvl[0] += ((sl / LEVEL_N as f32).sqrt() - self.lvl[0]) * k;
        self.lvl[1] += ((sr / LEVEL_N as f32).sqrt() - self.lvl[1]) * k;
        let c = if sl > 1e-12 && sr > 1e-12 {
            slr / (sl * sr).sqrt()
        } else {
            0.0
        };
        self.corr += (c - self.corr) * k;
        let rms = ((sl + sr) / (2 * LEVEL_N) as f32).sqrt();
        if rms > 1e-6 {
            let kg = 1.0 - (-dt / 1.5).exp() as f32;
            self.gonio_gain += (0.33 / rms - self.gonio_gain) * kg;
        }
        self.splat_cloud(dt);
    }

    /// Stereo field as a fading density map: each sample is a soft dot at
    /// (side, mid), so mono collapses to a vertical stripe and wide noise to a disc.
    fn splat_cloud(&mut self, dt: f64) {
        let fade = (-dt / CLOUD_FADE_SECS).exp() as f32;
        for v in &mut self.cloud {
            *v *= fade;
        }
        let w = dt as f32;
        let scale = CLOUD as f32 / (2.0 * CLOUD_SPAN);
        let start = SCOPE_LEN - GONIO_N;
        for i in (start..SCOPE_LEN).step_by(2) {
            let (l, r) = (self.l[i], self.r[i]);
            let side = (r - l) * std::f32::consts::FRAC_1_SQRT_2 * self.gonio_gain;
            let mid = (l + r) * std::f32::consts::FRAC_1_SQRT_2 * self.gonio_gain;
            let x = (side + CLOUD_SPAN) * scale - 0.5;
            let y = (CLOUD_SPAN - mid) * scale - 0.5;
            if !(x >= 0.0 && y >= 0.0 && x < (CLOUD - 1) as f32 && y < (CLOUD - 1) as f32) {
                continue;
            }
            let (x0, y0) = (x as usize, y as usize);
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let k = y0 * CLOUD + x0;
            self.cloud[k] += w * (1.0 - fx) * (1.0 - fy);
            self.cloud[k + 1] += w * fx * (1.0 - fy);
            self.cloud[k + CLOUD] += w * (1.0 - fx) * fy;
            self.cloud[k + CLOUD + 1] += w * fx * fy;
        }
    }

    fn paint_cloud(&mut self, ctx: &egui::Context, st: Style) {
        let tint = st.tint;
        let n = CLOUD;
        let mut blurred = vec![0.0f32; n * n];
        let mut tmp = vec![0.0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                let mut acc = 0.0;
                for d in -2i32..=2 {
                    let xx = (x as i32 + d).clamp(0, n as i32 - 1) as usize;
                    acc += self.cloud[y * n + xx] * [1.0, 4.0, 6.0, 4.0, 1.0][(d + 2) as usize];
                }
                tmp[y * n + x] = acc / 16.0;
            }
        }
        let mut peak = 0.0f32;
        for y in 0..n {
            for x in 0..n {
                let mut acc = 0.0;
                for d in -2i32..=2 {
                    let yy = (y as i32 + d).clamp(0, n as i32 - 1) as usize;
                    acc += tmp[yy * n + x] * [1.0, 4.0, 6.0, 4.0, 1.0][(d + 2) as usize];
                }
                let v = acc / 16.0;
                blurred[y * n + x] = v;
                peak = peak.max(v);
            }
        }
        self.cloud_peak += (peak.max(1e-6) - self.cloud_peak) * 0.05;

        let hot = st.hot;
        let mid = (n as f32 - 1.0) / 2.0;
        let pixels: Vec<Color32> = blurred
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let (x, y) = ((i % n) as f32 - mid, (i / n) as f32 - mid);
                let edge =
                    (1.0 - ((x * x + y * y).sqrt() / mid - 0.85).max(0.0) / 0.15).clamp(0.0, 1.0);
                let t = (v / self.cloud_peak).clamp(0.0, 1.0).powf(0.55) * edge;
                let c = mix(tint, hot, t * t);
                let a = (t * 0.9 * st.glow).min(1.0);
                Color32::from_rgba_premultiplied(
                    (c.r() as f32 * a) as u8,
                    (c.g() as f32 * a) as u8,
                    (c.b() as f32 * a) as u8,
                    0,
                )
            })
            .collect();
        let image = ColorImage::new([n, n], pixels);
        match &mut self.cloud_tex {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.cloud_tex = Some(ctx.load_texture("cloud", image, TextureOptions::LINEAR)),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, info: &VizInfo) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let side = (rect.width() * 0.28).clamp(200.0, 320.0);
        let gap = 8.0;
        let left = Rect::from_min_max(rect.min, pos2(rect.right() - side - gap, rect.bottom()));
        let right = Rect::from_min_max(pos2(rect.right() - side, rect.top()), rect.max);
        let spec_h = (left.height() * 0.56).round();
        let spec = Rect::from_min_size(left.min, vec2(left.width(), spec_h));
        let wf = Rect::from_min_max(pos2(left.left(), spec.bottom() + gap), left.max);

        let plot_x = (spec.left() + 44.0, spec.right() - 12.0);
        self.spectrum(ui, spec, plot_x, info);
        self.waterfall(ui, wf, plot_x, info);
        self.stereo(ui, right, info.style);
    }

    fn spectrum(&self, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), info: &VizInfo) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, Color32::from_rgb(11, 11, 14));
        let plot = Rect::from_min_max(
            pos2(plot_x.0, rect.top() + 12.0),
            pos2(plot_x.1, rect.bottom() - 24.0),
        );
        let ratio = (info.f_max / F_MIN).ln();
        let x_of = |f: f64| plot.left() + plot.width() * ((f / F_MIN).ln() / ratio) as f32;
        let y_of = |db: f32| {
            plot.top() + plot.height() * ((DB_TOP - db) / (DB_TOP - DB_BOTTOM)).clamp(0.0, 1.0)
        };
        let grid = Stroke::new(1.0, Color32::from_gray(30));
        let label = Color32::from_gray(110);
        let font = FontId::proportional(11.0);

        for (f, t) in FREQ_TICKS {
            if f > info.f_max {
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

        let xs: Vec<f32> = (0..POINTS).map(|i| x_of(freq_at(i, info.f_max))).collect();
        let st = info.style;
        let tint = st.tint;

        let mut mesh = Mesh::default();
        for (i, (&x, &d)) in xs.iter().zip(&self.disp).enumerate() {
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

        let pts = |v: &[f32]| -> Vec<Pos2> {
            xs.iter().zip(v).map(|(&x, &d)| pos2(x, y_of(d))).collect()
        };
        let line = pts(&self.disp);
        for (w, a) in [(10.0, 0.05), (6.0, 0.09), (3.0, 0.22)] {
            painter.line(
                line.clone(),
                Stroke::new(w, tint.gamma_multiply(a * st.glow).additive()),
            );
        }
        painter.line(line, Stroke::new(1.4, mix(tint, st.hot, 0.8)));

        painter.line(
            pts(&self.peak),
            Stroke::new(1.0, Color32::from_white_alpha(40)),
        );
        painter.extend(Shape::dashed_line(
            &pts(info.curve),
            Stroke::new(1.2, Color32::from_white_alpha(150)),
            6.0,
            4.0,
        ));

        painter.text(
            pos2(plot.right() - 4.0, plot.top() + 4.0),
            Align2::RIGHT_TOP,
            &info.title,
            FontId::proportional(15.0),
            Color32::from_gray(215),
        );
        painter.text(
            pos2(plot.right() - 4.0, plot.top() + 24.0),
            Align2::RIGHT_TOP,
            "glow: measured · faint: peaks · dashed: designed",
            font.clone(),
            label,
        );
        painter.text(
            pos2(rect.left() + 8.0, plot.bottom() + 4.0),
            Align2::LEFT_TOP,
            "dB/Hz",
            font,
            label,
        );
    }

    fn waterfall(&mut self, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), info: &VizInfo) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, Color32::from_rgb(11, 11, 14));
        let plot = Rect::from_min_max(
            pos2(plot_x.0, rect.top() + 8.0),
            pos2(plot_x.1, rect.bottom() - 8.0),
        );

        let st = info.style;
        let lut: Vec<Color32> = (0..256)
            .map(|i| heat((i as f32 / 255.0).powf(st.waterfall_gamma), &st))
            .collect();
        let mut pixels = Vec::with_capacity(POINTS * WF_ROWS);
        for k in 0..WF_ROWS {
            let r = (self.wf_head + k) % WF_ROWS;
            pixels.extend(
                self.wf[r * POINTS..(r + 1) * POINTS]
                    .iter()
                    .map(|&v| lut[(v * 255.0) as usize]),
            );
        }
        let image = ColorImage::new([POINTS, WF_ROWS], pixels);
        let tex = match &mut self.wf_tex {
            Some(t) => {
                t.set(image, TextureOptions::LINEAR);
                t
            }
            None => self.wf_tex.insert(ui.ctx().load_texture(
                "waterfall",
                image,
                TextureOptions::LINEAR,
            )),
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(tex.id(), plot, uv, Color32::WHITE);

        let ratio = (info.f_max / F_MIN).ln();
        let grid = Stroke::new(1.0, Color32::from_white_alpha(14));
        for (f, _) in FREQ_TICKS {
            if f <= info.f_max {
                let x = plot.left() + plot.width() * ((f / F_MIN).ln() / ratio) as f32;
                painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], grid);
            }
        }
        let label = Color32::from_gray(110);
        let font = FontId::proportional(11.0);
        let secs = WF_ROWS as f64 * WF_ROW_SECS;
        for (frac, t) in [
            (0.0, "now".to_string()),
            (0.5, format!("-{:.0}s", secs / 2.0)),
            (1.0, format!("-{secs:.0}s")),
        ] {
            let y = plot.top() + plot.height() * frac;
            let align = match frac {
                0.0 => Align2::RIGHT_TOP,
                1.0 => Align2::RIGHT_BOTTOM,
                _ => Align2::RIGHT_CENTER,
            };
            painter.text(pos2(plot.left() - 6.0, y), align, t, font.clone(), label);
        }
    }

    fn stereo(&mut self, ui: &egui::Ui, rect: Rect, st: Style) {
        self.paint_cloud(ui.ctx(), st);
        let tint = st.tint;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, Color32::from_rgb(11, 11, 14));
        let label = Color32::from_gray(110);
        let font = FontId::proportional(11.0);

        let meters_h = 96.0;
        let area = Rect::from_min_max(
            rect.min + vec2(10.0, 10.0),
            pos2(rect.right() - 10.0, rect.bottom() - meters_h),
        );
        let radius = (area.width().min(area.height()) * 0.5 - 6.0).max(10.0);
        let c = area.center();

        let level = ((self.lvl[0] + self.lvl[1]) * 0.5 * 6.0).min(1.0);
        let mut fan = Mesh::default();
        fan.colored_vertex(
            c,
            tint.gamma_multiply((0.10 + 0.25 * level) * st.glow)
                .additive(),
        );
        let seg = 64;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            fan.colored_vertex(
                c + vec2(a.cos(), a.sin()) * radius * 1.15,
                Color32::TRANSPARENT,
            );
            if i > 0 {
                fan.add_triangle(0, i as u32, i as u32 + 1);
            }
        }
        painter.add(Shape::mesh(fan));

        let guide = Stroke::new(1.0, Color32::from_white_alpha(18));
        painter.circle_stroke(c, radius, guide);
        painter.circle_stroke(c, radius * 0.5, guide);
        let d = radius * std::f32::consts::FRAC_1_SQRT_2;
        painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], guide);
        painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], guide);
        painter.line_segment([c + vec2(0.0, -radius), c + vec2(0.0, radius)], guide);
        painter.text(
            c + vec2(-d - 4.0, -d - 4.0),
            Align2::RIGHT_BOTTOM,
            "L",
            font.clone(),
            label,
        );
        painter.text(
            c + vec2(d + 4.0, -d - 4.0),
            Align2::LEFT_BOTTOM,
            "R",
            font.clone(),
            label,
        );
        painter.text(
            c + vec2(0.0, -radius - 2.0),
            Align2::CENTER_BOTTOM,
            "mono",
            font.clone(),
            label,
        );

        if let Some(tex) = &self.cloud_tex {
            let half = radius * CLOUD_SPAN;
            let r = Rect::from_center_size(c, vec2(half * 2.0, half * 2.0));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(tex.id(), r, uv, Color32::WHITE);
        }

        let mut y = rect.bottom() - meters_h + 8.0;
        let bar_l = rect.left() + 28.0;
        let bar_r = rect.right() - 58.0;
        for (name, v) in [("L", self.lvl[0]), ("R", self.lvl[1])] {
            let db = 20.0 * v.max(1e-6).log10();
            let t = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            let bar = Rect::from_min_max(pos2(bar_l, y), pos2(bar_r, y + 10.0));
            painter.rect_filled(bar, 3.0, Color32::from_gray(24));
            let mut m = Mesh::default();
            let fill =
                Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * t, bar.bottom()));
            let (c0, c1) = (tint.gamma_multiply(0.35), mix(tint, st.hot, 0.6 * t));
            m.colored_vertex(fill.left_top(), c0);
            m.colored_vertex(fill.left_bottom(), c0);
            m.colored_vertex(fill.right_top(), c1);
            m.colored_vertex(fill.right_bottom(), c1);
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            painter.add(Shape::mesh(m));
            painter.text(
                pos2(rect.left() + 12.0, bar.center().y),
                Align2::CENTER_CENTER,
                name,
                font.clone(),
                label,
            );
            let txt = if db < -59.0 {
                "  -∞".to_string()
            } else {
                format!("{db:5.1}")
            };
            painter.text(
                pos2(bar_r + 6.0, bar.center().y),
                Align2::LEFT_CENTER,
                txt,
                FontId::monospace(11.0),
                label,
            );
            y += 16.0;
        }

        y += 10.0;
        let bar = Rect::from_min_max(pos2(bar_l, y), pos2(bar_r, y + 8.0));
        painter.rect_filled(bar, 3.0, Color32::from_gray(24));
        painter.line_segment(
            [
                pos2(bar.center().x, bar.top() - 2.0),
                pos2(bar.center().x, bar.bottom() + 2.0),
            ],
            Stroke::new(1.0, Color32::from_gray(60)),
        );
        let x = bar.center().x + bar.width() * 0.5 * self.corr.clamp(-1.0, 1.0);
        painter.circle_filled(pos2(x, bar.center().y), 5.0, mix(tint, st.hot, 0.7));
        painter.text(
            pos2(rect.left() + 12.0, bar.center().y),
            Align2::CENTER_CENTER,
            "φ",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar_r + 6.0, bar.center().y),
            Align2::LEFT_CENTER,
            format!("{:+.2}", self.corr),
            FontId::monospace(11.0),
            label,
        );
        painter.text(
            pos2(bar.left(), bar.bottom() + 4.0),
            Align2::LEFT_TOP,
            "−1",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar.center().x, bar.bottom() + 4.0),
            Align2::CENTER_TOP,
            "wide",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar.right(), bar.bottom() + 4.0),
            Align2::RIGHT_TOP,
            "mono",
            font,
            label,
        );
    }
}

const FREQ_TICKS: [(f64, &str); 10] = [
    (20.0, "20"),
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1000.0, "1k"),
    (2000.0, "2k"),
    (5000.0, "5k"),
    (10000.0, "10k"),
    (20000.0, "20k"),
];
