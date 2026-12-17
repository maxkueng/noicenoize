//! What the interface can ask for, as JSON: a [`Request`] in, the [`State`]
//! of the app out. One exchange format keeps the JNI surface to a single
//! function, and all of this testable without a phone.

use noicenoize_core::Session;
use noicenoize_core::analysis::stereo::{CLOUD, CLOUD_SPAN};
use noicenoize_core::analysis::waterfall::{ROW_SECS, ROWS};
use noicenoize_core::analysis::{Analyzer, DB_BOTTOM, DB_TOP, F_MIN, POINTS};
use noicenoize_core::look;
use noicenoize_core::presets::{self, Preset};
use noicenoize_dsp::{Params, color_name};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Settings are saved once edits have paused for this long, so dragging a
/// slider is one write and not hundreds.
const SAVE_AFTER: Duration = Duration::from_millis(800);

/// What [`Bridge::visuals`] writes, in this order.
///
/// The spectrum: [`SPECTRUM_CURVES`] curves of [`POINTS`] decibel values,
/// evenly spaced on a logarithmic frequency axis. First what is measured,
/// then its recent peaks, then what the settings are designed to give.
pub const SPECTRUM_CURVES: usize = 3;
/// The stereo meters: level of the left ear and of the right (RMS, 0 to 1),
/// the correlation between them (+1 mono, 0 fully wide), and a count of the
/// waterfall's rows that changes whenever [`Bridge::waterfall`] has news.
pub const METERS: usize = 4;
/// The stereo cloud: [`CLOUD`] × [`CLOUD`] values of brightness, 0 to 1.
pub const VISUALS_LEN: usize = SPECTRUM_CURVES * POINTS + METERS + CLOUD * CLOUD;
/// What [`Bridge::waterfall`] writes: [`ROWS`] rows of [`POINTS`] values of
/// brightness, 0 to 1, newest row first.
pub const WATERFALL_LEN: usize = ROWS * POINTS;
/// The row count wraps here, to stay exact as an `f32`.
const ROW_COUNT_WRAP: u64 = 1 << 16;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    /// Nothing to do but report. Send this regularly: it is also what
    /// keeps the session ticking.
    State,
    Play {
        on: bool,
    },
    /// Minutes until playback fades out and stops. `null`: no timer.
    Sleep {
        minutes: Option<u64>,
    },
    /// Sets one field of the sound, by its name in [`Params`].
    Set {
        key: String,
        value: Value,
    },
    LoadPreset {
        name: String,
    },
    SavePreset {
        name: String,
    },
    DeletePreset {
        name: String,
    },
    /// Back to the sound the app came with.
    Reset,
}

#[derive(Serialize)]
struct State<'a> {
    playing: bool,
    sleep_remaining_ms: Option<u64>,
    /// Why there is no sound output, if there is none.
    error: Option<&'a str>,
    /// The preset playing. Ends in `*` once it has been edited.
    preset_name: &'a str,
    color_name: &'static str,
    /// The color that goes with the sound, as red, green and blue.
    tint: [u8; 3],
    params: &'a Params,
    presets: Vec<PresetEntry<'a>>,
    /// The axes and sizes of the visuals.
    scale: Scale,
}

#[derive(Serialize)]
struct PresetEntry<'a> {
    name: &'a str,
    /// Comes with the app, so it can't be deleted.
    builtin: bool,
    /// It is what is playing, unedited.
    current: bool,
}

#[derive(Serialize)]
struct Scale {
    f_min: f64,
    f_max: f64,
    db_top: f32,
    db_bottom: f32,
    /// Values along the frequency axis, of the spectrum and the waterfall.
    points: usize,
    /// The waterfall's rows, and the seconds each covers.
    rows: usize,
    row_secs: f64,
    /// The stereo cloud is `cloud` values square. Full scale, the circle the
    /// sound stays in, is `1 / cloud_span` of the way from centre to edge.
    cloud: usize,
    cloud_span: f32,
}

/// A session and what the interface needs around it.
pub struct Bridge {
    session: Session,
    analyzer: Analyzer,
    /// When the settings were last edited and not yet saved.
    edited: Option<Instant>,
}

impl Bridge {
    /// `settings_file: None` starts from the defaults and saves nothing.
    pub fn open(settings_file: Option<PathBuf>) -> Self {
        Self {
            session: Session::open(settings_file),
            analyzer: Analyzer::new(),
            edited: None,
        }
    }

    pub fn playing(&self) -> bool {
        self.session.playing()
    }

    /// Carries out a JSON [`Request`] and answers with the JSON [`State`],
    /// or with `{"failed": "why"}` for a request it can't make sense of.
    pub fn call(&mut self, request: &str) -> String {
        let answer = match serde_json::from_str::<Request>(request) {
            Ok(request) => self.handle(request),
            Err(e) => Err(e.to_string()),
        };
        match answer {
            Ok(()) => serde_json::to_string(&self.state()),
            Err(why) => {
                log::warn!("request {request} failed: {why}");
                serde_json::to_string(&serde_json::json!({ "failed": why }))
            }
        }
        .expect("the answers serialize")
    }

    fn handle(&mut self, request: Request) -> Result<(), String> {
        let session = &mut self.session;
        let edit = !matches!(request, Request::State);
        match request {
            Request::State => {}
            Request::Play { on } => session.set_playing(on),
            Request::Sleep { minutes } => session.set_sleep(minutes),
            Request::Set { key, value } => {
                session.settings.params = with_field(&session.settings.params, &key, value)?;
            }
            Request::LoadPreset { name } => {
                let preset = session.preset(&name).cloned();
                session.load_preset(&preset.ok_or(format!("no preset called {name}"))?);
            }
            Request::SavePreset { name } => session.save_preset(&name),
            Request::DeletePreset { name } => session.delete_preset(&name),
            Request::Reset => session.load_preset(&Preset {
                name: presets::DEFAULT_NAME.into(),
                params: Params::default(),
            }),
        }
        if edit {
            self.edited = Some(Instant::now());
        }
        let settled = self.edited.is_none_or(|t| t.elapsed() >= SAVE_AFTER);
        self.session.tick(settled);
        if settled {
            self.edited = None;
        }
        Ok(())
    }

    /// Saves the settings now. For when the interface goes away.
    pub fn save(&mut self) {
        self.session.tick(true);
        self.edited = None;
    }

    fn state<'a>(&'a self) -> State<'a> {
        let session = &self.session;
        let settings = &session.settings;
        let entries = |presets: &'a [Preset], builtin| {
            presets.iter().map(move |preset| PresetEntry {
                name: &preset.name,
                builtin,
                current: session.is_current(preset),
            })
        };
        State {
            playing: session.playing(),
            sleep_remaining_ms: session.sleep_remaining_ms(),
            error: session.audio().err(),
            preset_name: &settings.preset_name,
            color_name: color_name(settings.params.color),
            tint: look::noise_tint(settings.params.color),
            params: &settings.params,
            presets: entries(session.builtins(), true)
                .chain(entries(&settings.presets, false))
                .collect(),
            scale: Scale {
                f_min: F_MIN,
                f_max: self.analyzer.f_max(),
                db_top: DB_TOP,
                db_bottom: DB_BOTTOM,
                points: POINTS,
                rows: ROWS,
                row_secs: ROW_SECS,
                cloud: CLOUD,
                cloud_span: CLOUD_SPAN,
            },
        }
    }

    /// Measures the sound that is playing, for one frame of the visuals,
    /// and writes [`VISUALS_LEN`] values to `out`: see there for which.
    /// Does nothing if `out` is too short.
    pub fn visuals(&mut self, out: &mut [f32]) {
        let Some(out) = out.get_mut(..VISUALS_LEN) else {
            return;
        };
        let session = &self.session;
        self.analyzer.update(
            session.shared(),
            &session.settings.params,
            session.sample_rate(),
        );
        let analyzer = &mut self.analyzer;
        let (curves, rest) = out.split_at_mut(SPECTRUM_CURVES * POINTS);
        let (meters, cloud) = rest.split_at_mut(METERS);

        let spectrum = &analyzer.spectrum;
        let from = [spectrum.smooth(), spectrum.peak(), spectrum.design()];
        for (to, from) in curves.as_chunks_mut::<POINTS>().0.iter_mut().zip(from) {
            to.copy_from_slice(from);
        }
        let [left, right] = analyzer.stereo.level();
        let rows = analyzer.waterfall.row_count() % ROW_COUNT_WRAP;
        meters.copy_from_slice(&[left, right, analyzer.stereo.correlation(), rows as f32]);
        cloud.copy_from_slice(&analyzer.stereo.cloud_image());
    }

    /// Writes the waterfall, [`WATERFALL_LEN`] values, to `out`. It is as of
    /// the last [`Bridge::visuals`]. Does nothing if `out` is too short.
    pub fn waterfall(&self, out: &mut [f32]) {
        let Some(out) = out.get_mut(..WATERFALL_LEN) else {
            return;
        };
        let rows = self.analyzer.waterfall.rows();
        for (to, from) in out.as_chunks_mut::<POINTS>().0.iter_mut().zip(rows) {
            to.copy_from_slice(from);
        }
    }
}

/// `params` with the field called `key` set to `value`.
fn with_field(params: &Params, key: &str, value: Value) -> Result<Params, String> {
    let mut fields = serde_json::to_value(params).map_err(|e| e.to_string())?;
    let field = fields
        .get_mut(key)
        .ok_or(format!("the sound has no {key}"))?;
    *field = value;
    serde_json::from_value(fields).map_err(|e| format!("{key}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Works without a sound card: the session just has no output then.
    fn bridge() -> Bridge {
        Bridge::open(None)
    }

    fn call(bridge: &mut Bridge, request: &str) -> Value {
        serde_json::from_str(&bridge.call(request)).unwrap()
    }

    #[test]
    fn state_describes_the_default_sound() {
        let state = call(&mut bridge(), r#"{"op":"state"}"#);
        assert_eq!(state["playing"], false);
        assert_eq!(state["preset_name"], presets::DEFAULT_NAME);
        assert_eq!(state["params"]["lp_hz"], 140.0);
        assert_eq!(state["scale"]["points"], POINTS);
        let current: Vec<_> = (state["presets"].as_array().unwrap().iter())
            .filter(|p| p["current"] == true)
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(current, [presets::DEFAULT_NAME]);
    }

    #[test]
    fn setting_a_field_edits_the_sound() {
        let mut bridge = bridge();
        let state = call(&mut bridge, r#"{"op":"set","key":"lp_hz","value":300}"#);
        assert_eq!(state["params"]["lp_hz"], 300.0);
        assert_eq!(state["params"]["hp_hz"], 18.0);
        assert_eq!(state["preset_name"], format!("{}*", presets::DEFAULT_NAME));

        let state = call(&mut bridge, r#"{"op":"set","key":"lp_on","value":false}"#);
        assert_eq!(state["params"]["lp_on"], false);
    }

    #[test]
    fn bad_requests_fail_and_change_nothing() {
        let mut bridge = bridge();
        for request in [
            r#"{"op":"set","key":"nope","value":1}"#,
            r#"{"op":"set","key":"lp_hz","value":"loud"}"#,
            r#"{"op":"load_preset","name":"nope"}"#,
            r#"{"op":"dance"}"#,
            "not json",
        ] {
            let answer = call(&mut bridge, request);
            assert!(answer["failed"].is_string(), "{request}");
        }
        let state = call(&mut bridge, r#"{"op":"state"}"#);
        assert_eq!(state["preset_name"], presets::DEFAULT_NAME);
    }

    #[test]
    fn presets_can_be_loaded_saved_and_deleted() {
        let mut bridge = bridge();
        let state = call(&mut bridge, r#"{"op":"load_preset","name":"Pink"}"#);
        assert_eq!(state["preset_name"], "Pink");
        assert_eq!(state["color_name"], "pink");
        assert_eq!(state["tint"], serde_json::json!([245, 130, 170]));

        let state = call(&mut bridge, r#"{"op":"save_preset","name":" Mine "}"#);
        let mine = state["presets"].as_array().unwrap().last().unwrap();
        assert_eq!(mine["name"], "Mine");
        assert_eq!(mine["builtin"], false);
        assert_eq!(mine["current"], true);

        let state = call(&mut bridge, r#"{"op":"delete_preset","name":"Mine"}"#);
        let names = state["presets"].as_array().unwrap();
        assert!(names.iter().all(|p| p["name"] != "Mine"));

        let state = call(&mut bridge, r#"{"op":"reset"}"#);
        assert_eq!(state["preset_name"], presets::DEFAULT_NAME);
    }

    #[test]
    fn the_sleep_timer_starts_playback() {
        let mut bridge = bridge();
        let state = call(&mut bridge, r#"{"op":"sleep","minutes":15}"#);
        assert_eq!(state["playing"], true);
        assert!(state["sleep_remaining_ms"].as_u64().unwrap() > 14 * 60_000);

        let state = call(&mut bridge, r#"{"op":"play","on":false}"#);
        assert_eq!(state["playing"], false);
        assert!(state["sleep_remaining_ms"].is_null());
    }

    #[test]
    fn visuals_fill_their_buffers() {
        let mut bridge = bridge();
        let mut out = vec![f32::NAN; VISUALS_LEN];
        bridge.visuals(&mut out);
        assert!(out.iter().all(|v| v.is_finite()));
        // Nothing plays: the design curve is there, the meters are at rest.
        let design = &out[2 * POINTS..3 * POINTS];
        assert!(design.iter().any(|&db| db > DB_BOTTOM));
        assert_eq!(out[3 * POINTS..3 * POINTS + 3], [0.0, 0.0, 0.0]);

        let mut rows = vec![f32::NAN; WATERFALL_LEN];
        bridge.waterfall(&mut rows);
        assert!(rows.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn short_buffers_are_left_alone() {
        let mut bridge = bridge();
        let mut short = vec![f32::NAN; VISUALS_LEN - 1];
        bridge.visuals(&mut short);
        bridge.waterfall(&mut short);
        assert!(short.iter().all(|v| v.is_nan()));
    }
}
