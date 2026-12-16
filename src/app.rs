use crate::audio::{self, Audio, Shared};
use crate::dsp::{Design, Params, db_to_gain};
use crate::export::{self, Format, Job};
use crate::viz::{DB_BOTTOM, F_MIN, POINTS, Style, Viz, VizInfo, noise_tint};
use eframe::egui::{self, Color32, Slider, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

const SLEEP_CHOICES: [(Option<u64>, &str); 8] = [
    (None, "Off"),
    (Some(15), "15 min"),
    (Some(30), "30 min"),
    (Some(60), "1 h"),
    (Some(120), "2 h"),
    (Some(240), "4 h"),
    (Some(480), "8 h"),
    (Some(600), "10 h"),
];

#[derive(Clone, Serialize, Deserialize)]
struct Preset {
    name: String,
    params: Params,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Look {
    follow_noise: bool,
    tint: [u8; 3],
    hot: [u8; 3],
    glow: f32,
    waterfall_gamma: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            follow_noise: true,
            tint: [225, 95, 45],
            hot: [255, 210, 120],
            glow: 1.0,
            waterfall_gamma: 1.3,
        }
    }
}

const PALETTES: [(&str, [u8; 3], [u8; 3]); 9] = [
    ("Ember", [225, 95, 45], [255, 210, 120]),
    ("Ocean", [25, 115, 200], [140, 230, 255]),
    ("Aurora", [35, 190, 135], [195, 150, 255]),
    ("Synthwave", [225, 55, 170], [80, 225, 255]),
    ("Forest", [70, 145, 70], [225, 230, 140]),
    ("Ice", [120, 165, 215], [240, 248, 255]),
    ("Amber", [200, 135, 35], [255, 232, 175]),
    ("Blood moon", [150, 15, 25], [255, 120, 70]),
    ("Graphite", [115, 115, 128], [240, 240, 245]),
];

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn swatch(ui: &mut egui::Ui, a: Color32, b: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(22.0, 12.0), egui::Sense::hover());
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.left_bottom(), a);
    m.colored_vertex(r.right_top(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(m));
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    look: Look,
    params: Params,
    preset_name: String,
    presets: Vec<Preset>,
    export_minutes: f64,
    export_rate: u32,
    export_format: Format,
    export_loop: bool,
    device: Option<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            params: Params::default(),
            preset_name: "Super Deep Red".into(),
            presets: Vec::new(),
            export_minutes: 60.0,
            export_rate: 48000,
            export_format: Format::Pcm24,
            export_loop: true,
            device: None,
            look: Look::default(),
        }
    }
}

fn state_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("noicenoize").join("state.json"))
}

fn builtin_presets() -> Vec<Preset> {
    let d = Params::default();
    let flat = Params {
        hp_on: false,
        lp_on: false,
        ..d
    };
    let p = |name: &str, params: Params| Preset {
        name: name.into(),
        params,
    };
    vec![
        p("White", Params { color: 0.0, ..flat }),
        p("Pink", Params { color: 1.0, ..flat }),
        p(
            "Brown",
            Params {
                color: 2.0,
                hp_on: true,
                hp_hz: 15.0,
                ..flat
            },
        ),
        p(
            "Deep Red",
            Params {
                color: 2.0,
                lp_on: true,
                lp_hz: 350.0,
                lp_order: 2,
                ..d
            },
        ),
        p("Super Deep Red", d),
        p(
            "Deep Red (YT 6h)",
            Params {
                color: 2.0,
                color_floor_hz: 28.0,
                hp_on: false,
                lp_on: true,
                lp_hz: 600.0,
                lp_order: 2,
                ..d
            },
        ),
        p(
            "Black",
            Params {
                color: 3.0,
                color_floor_hz: 20.0,
                lp_hz: 90.0,
                lp_order: 8,
                hp_hz: 22.0,
                hp_order: 4,
                ..d
            },
        ),
        p(
            "Blue",
            Params {
                color: -1.0,
                ..flat
            },
        ),
        p(
            "Violet",
            Params {
                color: -2.0,
                ..flat
            },
        ),
        p(
            "Grey-ish",
            Params {
                color: 1.0,
                low_shelf_db: 8.0,
                low_shelf_hz: 150.0,
                mid_db: -6.0,
                mid_hz: 3200.0,
                mid_q: 0.6,
                high_shelf_db: 4.0,
                high_shelf_hz: 9000.0,
                ..flat
            },
        ),
        p(
            "Ocean",
            Params {
                color: 1.7,
                lp_on: true,
                lp_hz: 900.0,
                lp_order: 2,
                waves_depth: 0.85,
                waves_period_s: 10.0,
                ..d
            },
        ),
        p(
            "Rain",
            Params {
                color: 0.8,
                hp_on: true,
                hp_hz: 150.0,
                hp_order: 2,
                lp_on: true,
                lp_hz: 9000.0,
                lp_order: 2,
                crackle_density: 600.0,
                crackle_level: 0.25,
                ..d
            },
        ),
        p(
            "Cabin",
            Params {
                color: 1.6,
                lp_on: true,
                lp_hz: 1400.0,
                lp_order: 2,
                low_shelf_db: 4.0,
                mid_db: 3.0,
                mid_hz: 420.0,
                mid_q: 1.2,
                drift_octaves: 0.15,
                drift_rate_hz: 0.05,
                ..d
            },
        ),
        p(
            "Fan",
            Params {
                color: 1.3,
                lp_on: true,
                lp_hz: 3000.0,
                lp_order: 1,
                mid_db: 6.0,
                mid_hz: 170.0,
                mid_q: 3.0,
                drift_octaves: 0.1,
                drift_rate_hz: 0.3,
                ..d
            },
        ),
    ]
}

pub fn color_name(alpha: f64) -> &'static str {
    match alpha {
        a if a < -1.5 => "violet",
        a if a < -0.5 => "blue",
        a if a < 0.5 => "white",
        a if a < 1.5 => "pink",
        a if a < 2.5 => "brown / red",
        _ => "black",
    }
}

pub struct NoiseApp {
    shared: Arc<Shared>,
    audio: Result<Audio, String>,
    device: Option<String>,
    devices: Vec<String>,
    device_menu_open: bool,
    device_note: Option<String>,
    focus: bool,
    screenshot: Option<(PathBuf, std::time::Instant, bool)>,
    look: Look,
    params: Params,
    published: Params,
    preset_name: String,
    builtins: Vec<Preset>,
    user_presets: Vec<Preset>,
    new_preset_name: String,
    viz: Viz,
    curve: Vec<f32>,
    curve_for: Option<Params>,
    sleep_choice: Option<u64>,
    export_minutes: f64,
    export_rate: u32,
    export_format: Format,
    export_loop: bool,
    export_path: String,
    export_job: Option<Arc<Job>>,
    export_msg: Option<Result<String, String>>,
}

impl NoiseApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        autoplay: bool,
        screenshot: Option<PathBuf>,
    ) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let saved: Saved = state_path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let shared = Shared::new(saved.params);
        let mut device = saved.device;
        let mut device_note = None;
        let mut audio = audio::start(shared.clone(), device.as_deref());
        if let (Err(e), Some(_)) = (&audio, &device) {
            device_note = Some(format!("{e}, using system default"));
            device = None;
            audio = audio::start(shared.clone(), None);
        }
        if let Err(e) = &audio {
            eprintln!("audio unavailable: {e}");
        }
        let mut app = Self {
            shared,
            audio,
            device,
            devices: audio::output_devices(),
            device_menu_open: false,
            device_note,
            focus: false,
            screenshot: screenshot.map(|p| (p, std::time::Instant::now(), false)),
            look: saved.look,
            params: saved.params,
            published: saved.params,
            preset_name: saved.preset_name,
            builtins: builtin_presets(),
            user_presets: saved.presets,
            new_preset_name: String::new(),
            viz: Viz::new(),
            curve: vec![DB_BOTTOM; POINTS],
            curve_for: None,
            sleep_choice: None,
            export_minutes: saved.export_minutes,
            export_rate: saved.export_rate,
            export_format: saved.export_format,
            export_loop: saved.export_loop,
            export_path: String::new(),
            export_job: None,
            export_msg: None,
        };
        if let Some(base) = app.preset_name.strip_suffix('*')
            && app
                .builtins
                .iter()
                .chain(&app.user_presets)
                .any(|pr| pr.name == base && pr.params.sounds_like(&app.params))
        {
            app.preset_name = base.to_string();
        }
        app.export_path = app.default_export_path();
        if autoplay {
            app.set_playing(true);
        }
        app
    }

    fn fs(&self) -> f64 {
        self.audio
            .as_ref()
            .map_or(48000.0, |a| a.sample_rate as f64)
    }

    fn f_max(&self) -> f64 {
        (self.fs() / 2.0).min(22000.0)
    }

    fn playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    fn set_playing(&mut self, on: bool) {
        self.shared.playing.store(on, Ordering::Relaxed);
        if !on {
            self.shared.set_sleep(None);
            self.sleep_choice = None;
        }
    }

    fn default_export_path(&self) -> String {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let music = home.join("Music");
        let dir = if music.is_dir() { music } else { home }.join("noicenoize");
        let slug: String = self
            .preset_name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug = if slug.trim_matches('-').is_empty() {
            "noise".into()
        } else {
            slug
        };
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        dir.join(format!(
            "{slug}-{}min-{ts}.wav",
            self.export_minutes.round() as u64
        ))
        .to_string_lossy()
        .into_owned()
    }

    fn save_state(&self) {
        let Some(path) = state_path() else { return };
        let saved = Saved {
            params: self.params,
            preset_name: self.preset_name.clone(),
            presets: self.user_presets.clone(),
            export_minutes: self.export_minutes,
            export_rate: self.export_rate,
            export_format: self.export_format,
            export_loop: self.export_loop,
            device: self.device.clone(),
            look: self.look,
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec_pretty(&saved) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }

    fn refresh_curve(&mut self) {
        if self.curve_for == Some(self.params) {
            return;
        }
        let fs = self.fs();
        let d = Design::new(&self.params, fs);
        let vol = db_to_gain(self.params.volume_db).powi(2);
        let ratio = (self.f_max() / F_MIN).ln();
        for (i, c) in self.curve.iter_mut().enumerate() {
            let f = F_MIN * (ratio * (i as f64 + 0.5) / POINTS as f64).exp();
            *c = (10.0 * (d.psd(f) * vol).max(1e-30).log10()) as f32;
        }
        self.curve_for = Some(self.params);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let playing = self.playing();
            let label = if playing { "⏹  Stop" } else { "▶  Play" };
            let btn =
                egui::Button::new(egui::RichText::new(label).size(16.0)).min_size(vec2(96.0, 30.0));
            if ui.add(btn).on_hover_text("Space").clicked() {
                self.set_playing(!playing);
            }
            let focus_label = if self.focus {
                "Show controls"
            } else {
                "Hide controls"
            };
            if ui.button(focus_label).on_hover_text("F").clicked() {
                self.focus = !self.focus;
            }
            ui.add_space(12.0);
            ui.label("Volume");
            ui.add(
                Slider::new(&mut self.params.volume_db, -40.0..=12.0)
                    .suffix(" dB")
                    .max_decimals(1),
            );
            ui.add_space(12.0);
            ui.label("Sleep");
            let current = SLEEP_CHOICES
                .iter()
                .find(|c| c.0 == self.sleep_choice)
                .map_or("Off", |c| c.1);
            let mut choice = self.sleep_choice;
            egui::ComboBox::from_id_salt("sleep")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (v, name) in SLEEP_CHOICES {
                        ui.selectable_value(&mut choice, v, name);
                    }
                });
            if choice != self.sleep_choice {
                self.sleep_choice = choice;
                self.shared.set_sleep(choice);
                if choice.is_some() {
                    self.shared.playing.store(true, Ordering::Relaxed);
                }
            }
            if let Some(ms) = self.shared.sleep_remaining_ms() {
                let s = ms / 1000;
                ui.label(format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
            } else if self.sleep_choice.is_some() {
                self.sleep_choice = None;
            }
        });
        ui.horizontal(|ui| {
            self.device_picker(ui);
            match &self.audio {
                Ok(a) => {
                    ui.weak(format!("{} Hz", a.sample_rate));
                }
                Err(e) => {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        format!("No audio: {e} (export still works)"),
                    );
                }
            }
            if let Some(n) = &self.device_note {
                ui.colored_label(Color32::from_rgb(230, 180, 90), n);
            }
        });
    }

    fn device_picker(&mut self, ui: &mut egui::Ui) {
        let current = match (&self.device, &self.audio) {
            (Some(d), _) => d.clone(),
            (None, Ok(a)) => format!("Default: {}", a.device),
            (None, Err(_)) => "System default".into(),
        };
        let mut choice = self.device.clone();
        let current = if current.chars().count() > 60 {
            format!("{}…", current.chars().take(59).collect::<String>())
        } else {
            current
        };
        ui.label("Output");
        let open = egui::ComboBox::from_id_salt("device")
            .selected_text(current)
            .width(320.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, "System default");
                for d in &self.devices {
                    ui.selectable_value(&mut choice, Some(d.clone()), d);
                }
            })
            .inner
            .is_some();
        if open && !self.device_menu_open {
            self.devices = audio::output_devices();
        }
        self.device_menu_open = open;
        if choice != self.device {
            self.switch_device(choice);
        }
    }

    fn switch_device(&mut self, device: Option<String>) {
        self.audio = Err("switching".into());
        self.audio = audio::start(self.shared.clone(), device.as_deref());
        self.device_note = None;
        self.device = device;
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.params;

        egui::CollapsingHeader::new("Presets")
            .default_open(true)
            .show(ui, |ui| {
                let mut load = None;
                ui.horizontal_wrapped(|ui| {
                    for pr in &self.builtins {
                        if ui
                            .selectable_label(
                                self.preset_name == pr.name && p.sounds_like(&pr.params),
                                &pr.name,
                            )
                            .clicked()
                        {
                            load = Some(pr.clone());
                        }
                    }
                });
                if !self.user_presets.is_empty() {
                    ui.separator();
                    let mut delete = None;
                    for (i, pr) in self.user_presets.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.small_button("✖").on_hover_text("Delete").clicked() {
                                delete = Some(i);
                            }
                            if ui
                                .selectable_label(self.preset_name == pr.name, &pr.name)
                                .clicked()
                            {
                                load = Some(pr.clone());
                            }
                        });
                    }
                    if let Some(i) = delete {
                        self.user_presets.remove(i);
                    }
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_preset_name)
                            .hint_text("name")
                            .desired_width(150.0),
                    );
                    let name = self.new_preset_name.trim().to_string();
                    if ui
                        .add_enabled(!name.is_empty(), egui::Button::new("Save preset"))
                        .clicked()
                    {
                        let preset = Preset {
                            name: name.clone(),
                            params: *p,
                        };
                        match self.user_presets.iter_mut().find(|x| x.name == name) {
                            Some(x) => *x = preset,
                            None => self.user_presets.push(preset),
                        }
                        self.preset_name = name;
                        self.new_preset_name.clear();
                    }
                });
                if let Some(pr) = load {
                    let vol = p.volume_db;
                    *p = Params {
                        volume_db: vol,
                        ..pr.params
                    };
                    self.preset_name = pr.name;
                }
            });

        egui::CollapsingHeader::new("Color").default_open(true).show(ui, |ui| {
            let cname = color_name(p.color);
            ui.add(Slider::new(&mut p.color, -2.0..=4.0).step_by(0.05).text(format!("slope · {}", cname)))
                .on_hover_text("Power ∝ 1/f^α. 0 white, 1 pink, 2 brown/red, >2 darker. Negative: blue/violet.");
            ui.weak(format!("{:+.1} dB/octave", -3.0103 * p.color));
            ui.add(Slider::new(&mut p.color_floor_hz, 1.0..=200.0).logarithmic(true).suffix(" Hz").max_decimals(1).text("slope starts at"))
                .on_hover_text("Below this frequency the spectrum is flat. Lower = more sub-bass rumble.");
        });

        egui::CollapsingHeader::new("Filters")
            .default_open(true)
            .show(ui, |ui| {
                filter_row(
                    ui,
                    "High-pass",
                    "hp",
                    &mut p.hp_on,
                    &mut p.hp_hz,
                    &mut p.hp_order,
                    10.0..=2000.0,
                );
                filter_row(
                    ui,
                    "Low-pass",
                    "lp",
                    &mut p.lp_on,
                    &mut p.lp_hz,
                    &mut p.lp_order,
                    30.0..=20000.0,
                );
            });

        egui::CollapsingHeader::new("EQ")
            .default_open(false)
            .show(ui, |ui| {
                ui.add(
                    Slider::new(&mut p.low_shelf_db, -18.0..=18.0)
                        .suffix(" dB")
                        .text("low shelf"),
                );
                ui.add(
                    Slider::new(&mut p.low_shelf_hz, 20.0..=1000.0)
                        .logarithmic(true)
                        .suffix(" Hz")
                        .max_decimals(0)
                        .text("low freq"),
                );
                ui.add(
                    Slider::new(&mut p.mid_db, -18.0..=18.0)
                        .suffix(" dB")
                        .text("mid peak"),
                );
                ui.add(
                    Slider::new(&mut p.mid_hz, 30.0..=12000.0)
                        .logarithmic(true)
                        .suffix(" Hz")
                        .max_decimals(0)
                        .text("mid freq"),
                );
                ui.add(
                    Slider::new(&mut p.mid_q, 0.2..=10.0)
                        .logarithmic(true)
                        .text("mid Q"),
                );
                ui.add(
                    Slider::new(&mut p.high_shelf_db, -18.0..=18.0)
                        .suffix(" dB")
                        .text("high shelf"),
                );
                ui.add(
                    Slider::new(&mut p.high_shelf_hz, 1000.0..=18000.0)
                        .logarithmic(true)
                        .suffix(" Hz")
                        .max_decimals(0)
                        .text("high freq"),
                );
                if ui.small_button("Flatten").clicked() {
                    p.low_shelf_db = 0.0;
                    p.mid_db = 0.0;
                    p.high_shelf_db = 0.0;
                }
            });

        egui::CollapsingHeader::new("Space & motion")
            .default_open(true)
            .show(ui, |ui| {
                ui.add(Slider::new(&mut p.width, 0.0..=1.0).text("stereo width"))
                    .on_hover_text("0 = mono, 1 = independent noise per ear");
                ui.add(Slider::new(&mut p.waves_depth, 0.0..=1.0).text("waves depth"))
                    .on_hover_text("Slow swells in level (and low-pass cutoff, if enabled)");
                ui.add_enabled(
                    p.waves_depth > 0.0,
                    Slider::new(&mut p.waves_period_s, 2.0..=40.0)
                        .suffix(" s")
                        .text("wave period"),
                );
                ui.add_enabled(
                    p.lp_on,
                    Slider::new(&mut p.drift_octaves, 0.0..=2.0)
                        .suffix(" oct")
                        .text("cutoff drift"),
                )
                .on_hover_text("Randomly wanders the low-pass cutoff");
                ui.add_enabled(
                    p.lp_on && p.drift_octaves > 0.0,
                    Slider::new(&mut p.drift_rate_hz, 0.01..=2.0)
                        .logarithmic(true)
                        .suffix(" Hz")
                        .text("drift speed"),
                );
                ui.add(
                    Slider::new(&mut p.crackle_density, 0.0..=3000.0)
                        .logarithmic(true)
                        .suffix(" /s")
                        .max_decimals(0)
                        .text("crackle"),
                )
                .on_hover_text("Random clicks: sparse = fire/vinyl, dense = rain");
                ui.add_enabled(
                    p.crackle_density > 0.0,
                    Slider::new(&mut p.crackle_level, 0.0..=1.0).text("crackle level"),
                );
            });

        egui::CollapsingHeader::new("Visuals")
            .default_open(false)
            .show(ui, |ui| self.visuals_ui(ui));

        egui::CollapsingHeader::new("Export WAV")
            .default_open(false)
            .show(ui, |ui| self.export_ui(ui));

        ui.add_space(8.0);
        if ui.button("Reset to Super Deep Red").clicked() {
            let vol = self.params.volume_db;
            self.params = Params {
                volume_db: vol,
                ..Params::default()
            };
            self.preset_name = "Super Deep Red".into();
        }
    }

    fn style(&self) -> Style {
        let l = &self.look;
        let base = if l.follow_noise {
            Style::from_tint(noise_tint(self.params.color))
        } else {
            Style {
                tint: rgb(l.tint),
                hot: rgb(l.hot),
                ..Style::from_tint(rgb(l.tint))
            }
        };
        Style {
            glow: l.glow,
            waterfall_gamma: l.waterfall_gamma,
            ..base
        }
    }

    fn visuals_ui(&mut self, ui: &mut egui::Ui) {
        let l = &mut self.look;
        ui.horizontal(|ui| {
            let auto = noise_tint(self.params.color);
            swatch(ui, auto, Style::from_tint(auto).hot);
            if ui
                .selectable_label(l.follow_noise, "Noise color")
                .on_hover_text("Follows the color slider")
                .clicked()
            {
                l.follow_noise = true;
            }
        });
        egui::Grid::new("palettes")
            .num_columns(3)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for (i, (name, tint, hot)) in PALETTES.iter().enumerate() {
                    ui.horizontal(|ui| {
                        swatch(ui, rgb(*tint), rgb(*hot));
                        let on = !l.follow_noise && l.tint == *tint && l.hot == *hot;
                        if ui.selectable_label(on, *name).clicked() {
                            l.follow_noise = false;
                            l.tint = *tint;
                            l.hot = *hot;
                        }
                    });
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("Custom");
            let a = egui::color_picker::color_edit_button_srgb(ui, &mut l.tint)
                .on_hover_text("Base color");
            let b = egui::color_picker::color_edit_button_srgb(ui, &mut l.hot)
                .on_hover_text("Highlight color");
            if a.changed() || b.changed() {
                l.follow_noise = false;
            }
        });
        ui.add(Slider::new(&mut l.glow, 0.0..=2.5).text("glow"));
        ui.add(
            Slider::new(&mut l.waterfall_gamma, 0.4..=3.0)
                .logarithmic(true)
                .text("waterfall contrast")
                .custom_formatter(|v, _| format!("{v:.2}")),
        );
        if ui.small_button("Reset visuals").clicked() {
            *l = Look::default();
        }
    }

    fn export_ui(&mut self, ui: &mut egui::Ui) {
        let running = self
            .export_job
            .as_ref()
            .is_some_and(|j| j.result.lock().unwrap().is_none());
        ui.add_enabled_ui(!running, |ui| {
            egui::Grid::new("export")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Length");
                    ui.add(
                        egui::DragValue::new(&mut self.export_minutes)
                            .range(0.1..=720.0)
                            .speed(1.0)
                            .suffix(" min"),
                    );
                    ui.end_row();
                    ui.label("Rate");
                    egui::ComboBox::from_id_salt("rate")
                        .selected_text(format!("{} Hz", self.export_rate))
                        .show_ui(ui, |ui| {
                            for r in [44100, 48000, 96000] {
                                ui.selectable_value(&mut self.export_rate, r, format!("{r} Hz"));
                            }
                        });
                    ui.end_row();
                    ui.label("Format");
                    egui::ComboBox::from_id_salt("fmt")
                        .selected_text(self.export_format.label())
                        .show_ui(ui, |ui| {
                            for f in Format::ALL {
                                ui.selectable_value(&mut self.export_format, f, f.label());
                            }
                        });
                    ui.end_row();
                });
            ui.checkbox(&mut self.export_loop, "Seamless loop (crossfaded ends)");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.export_path).desired_width(240.0));
                if ui
                    .small_button("⟳")
                    .on_hover_text("New file name")
                    .clicked()
                {
                    self.export_path = self.default_export_path();
                }
            });
            let bytes_per = match self.export_format {
                Format::Pcm16 => 2.0,
                Format::Pcm24 => 3.0,
                Format::Float32 => 4.0,
            };
            let mb = self.export_minutes * 60.0 * self.export_rate as f64 * 2.0 * bytes_per / 1e6;
            ui.weak(format!("≈ {mb:.0} MB"));
            if ui.button("Export").clicked() {
                if std::path::Path::new(&self.export_path).exists() {
                    self.export_path = self.default_export_path();
                }
                self.export_msg = None;
                self.export_job = Some(export::spawn(export::Request {
                    params: self.params,
                    sample_rate: self.export_rate,
                    seconds: self.export_minutes * 60.0,
                    format: self.export_format,
                    seamless_loop: self.export_loop,
                    path: PathBuf::from(&self.export_path),
                }));
            }
        });

        if let Some(job) = &self.export_job {
            if running {
                ui.horizontal(|ui| {
                    let f = job.progress.load(Ordering::Relaxed) as f32 / 1000.0;
                    ui.add(
                        egui::ProgressBar::new(f)
                            .show_percentage()
                            .desired_width(200.0),
                    );
                    if ui.small_button("Cancel").clicked() {
                        job.cancel.store(true, Ordering::Relaxed);
                    }
                });
            } else if let Some(r) = job.result.lock().unwrap().take() {
                self.export_msg = Some(r.map(|p| p.display().to_string()));
            }
        }
        if !running && self.export_job.is_some() && self.export_msg.is_some() {
            self.export_job = None;
            self.export_path = self.default_export_path();
        }
        match &self.export_msg {
            Some(Ok(p)) => {
                ui.label(format!("Wrote {p}"));
            }
            Some(Err(e)) => {
                ui.colored_label(Color32::LIGHT_RED, format!("Export failed: {e}"));
            }
            None => {}
        }
    }
}

fn filter_row(
    ui: &mut egui::Ui,
    name: &str,
    id: &str,
    on: &mut bool,
    hz: &mut f64,
    order: &mut u8,
    range: std::ops::RangeInclusive<f64>,
) {
    ui.horizontal(|ui| {
        ui.checkbox(on, name);
        ui.add_enabled_ui(*on, |ui| {
            egui::ComboBox::from_id_salt(id)
                .width(90.0)
                .selected_text(format!("{} dB/oct", *order as u32 * 6))
                .show_ui(ui, |ui| {
                    for o in [1u8, 2, 4, 8] {
                        ui.selectable_value(order, o, format!("{} dB/oct", o as u32 * 6));
                    }
                });
        });
    });
    ui.add_enabled(
        *on,
        Slider::new(hz, range)
            .logarithmic(true)
            .suffix(" Hz")
            .max_decimals(0)
            .text("cutoff"),
    );
}

impl eframe::App for NoiseApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_screenshot(&ctx);
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            let on = !self.playing();
            self.set_playing(on);
        }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.focus = !self.focus;
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        if !self.focus {
            egui::Panel::left("controls")
                .resizable(true)
                .default_size(340.0)
                .min_size(280.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
                });
        }

        if self.params != self.published {
            self.shared.publish(self.params);
            if !self.params.sounds_like(&self.published) {
                self.preset_name_drift();
            }
            self.published = self.params;
        }

        let fs = self.fs();
        let f_max = self.f_max();
        self.viz.update(&self.shared, fs, f_max);
        let style = self.style();
        self.refresh_curve();
        let info = VizInfo {
            curve: &self.curve,
            style,
            title: format!("{} · {}", self.preset_name, color_name(self.params.color)),
            f_max,
        };
        egui::CentralPanel::default_margins().show(ui, |ui| self.viz.show(ui, &info));

        let busy = self.playing() || self.viz.active() || self.export_job.is_some();
        ctx.request_repaint_after(if busy {
            Duration::from_millis(33)
        } else {
            Duration::from_millis(500)
        });
    }
}

impl NoiseApp {
    fn preset_name_drift(&mut self) {
        let matches = |pr: &Preset| pr.params.sounds_like(&self.params);
        let known = self
            .builtins
            .iter()
            .chain(&self.user_presets)
            .find(|pr| pr.name == self.preset_name);
        if known.is_some_and(|pr| !matches(pr)) && !self.preset_name.ends_with('*') {
            self.preset_name.push('*');
        }
    }
}

impl NoiseApp {
    /// NOICENOIZE_SCREENSHOT=out.png: let the visuals fill up, save the window, quit.
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some((path, started, requested)) = &mut self.screenshot else {
            return;
        };
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let [w, h] = img.size;
            let rgba: Vec<u8> = img
                .pixels
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            let saved = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
                .ok_or_else(|| "bad image size".to_string())
                .and_then(|im| im.save(&*path).map_err(|e| e.to_string()));
            match saved {
                Ok(()) => eprintln!("screenshot saved to {}", path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !*requested && started.elapsed() > Duration::from_secs(35) {
            *requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint();
    }
}

impl Drop for NoiseApp {
    fn drop(&mut self) {
        self.save_state();
    }
}
