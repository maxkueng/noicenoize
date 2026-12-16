use crate::dsp::{Engine, Params};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const SCOPE_LEN: usize = 16384;
const SLEEP_FADE_MS: u64 = 60_000;

pub struct Scope {
    pub buf: Vec<f32>,
    pub buf_r: Vec<f32>,
    pub pos: usize,
    pub rms: f32,
}

pub struct Shared {
    params: Mutex<Params>,
    generation: AtomicU64,
    pub playing: AtomicBool,
    epoch: Instant,
    sleep_end_ms: AtomicU64,
    pub scope: Mutex<Scope>,
}

impl Shared {
    pub fn new(params: Params) -> Arc<Self> {
        Arc::new(Self {
            params: Mutex::new(params),
            generation: AtomicU64::new(1),
            playing: AtomicBool::new(false),
            epoch: Instant::now(),
            sleep_end_ms: AtomicU64::new(0),
            scope: Mutex::new(Scope {
                buf: vec![0.0; SCOPE_LEN],
                buf_r: vec![0.0; SCOPE_LEN],
                pos: 0,
                rms: 0.0,
            }),
        })
    }

    pub fn publish(&self, p: Params) {
        *self.params.lock().unwrap() = p;
        self.generation.fetch_add(1, Ordering::Release);
    }

    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64 + 1
    }

    pub fn set_sleep(&self, minutes: Option<u64>) {
        let v = minutes.map_or(0, |m| self.now_ms() + m * 60_000);
        self.sleep_end_ms.store(v, Ordering::Relaxed);
    }

    pub fn sleep_remaining_ms(&self) -> Option<u64> {
        match self.sleep_end_ms.load(Ordering::Relaxed) {
            0 => None,
            end => Some(end.saturating_sub(self.now_ms())),
        }
    }

    fn gate_target(&self) -> f64 {
        if !self.playing.load(Ordering::Relaxed) {
            return 0.0;
        }
        match self.sleep_remaining_ms() {
            None => 1.0,
            Some(0) => {
                self.playing.store(false, Ordering::Relaxed);
                self.sleep_end_ms.store(0, Ordering::Relaxed);
                0.0
            }
            Some(rem) => (rem as f64 / SLEEP_FADE_MS as f64).min(1.0),
        }
    }
}

pub struct Audio {
    _stream: cpal::Stream,
    pub sample_rate: u32,
    pub device: String,
}

fn host() -> cpal::Host {
    cpal::host_from_id(cpal::HostId::PulseAudio).unwrap_or_else(|_| cpal::default_host())
}

fn device_name(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|d| d.name().to_string())
}

/// Output devices by display name, as the sound server describes them.
pub fn output_devices() -> Vec<String> {
    let mut names: Vec<String> = host()
        .output_devices()
        .map(|it| it.filter_map(|d| device_name(&d)).collect())
        .unwrap_or_default();
    names.dedup();
    names
}

/// `device: None` follows the system default output.
pub fn start(shared: Arc<Shared>, device: Option<&str>) -> Result<Audio, String> {
    let host = host();
    let device = match device {
        None => host
            .default_output_device()
            .ok_or("no audio output device")?,
        Some(want) => host
            .output_devices()
            .map_err(|e| e.to_string())?
            .find(|d| device_name(d).as_deref() == Some(want))
            .ok_or_else(|| format!("device \"{want}\" not found"))?,
    };
    let name = device_name(&device).unwrap_or_else(|| "default".into());
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config = supported.config();
    let sr = config.sample_rate;
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config, shared),
        SampleFormat::F64 => build::<f64>(&device, config, shared),
        SampleFormat::I16 => build::<i16>(&device, config, shared),
        SampleFormat::I32 => build::<i32>(&device, config, shared),
        SampleFormat::U16 => build::<u16>(&device, config, shared),
        SampleFormat::U8 => build::<u8>(&device, config, shared),
        f => return Err(format!("unsupported sample format {f:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Audio {
        _stream: stream,
        sample_rate: sr,
        device: name,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let params = *shared.params.lock().unwrap();
    let mut engine = Engine::new(params, config.sample_rate as f64);
    let mut seen = 0u64;
    let mut stereo: Vec<f32> = Vec::with_capacity(16384);

    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| {
                let generation = shared.generation.load(Ordering::Acquire);
                if generation != seen
                    && let Ok(p) = shared.params.try_lock()
                {
                    engine.set_params(*p);
                    seen = generation;
                }
                let gate = shared.gate_target();
                let frames = out.len() / channels;
                stereo.resize(frames * 2, 0.0);
                if gate == 0.0 && engine.gate() == 0.0 {
                    stereo.fill(0.0);
                } else {
                    engine.render(&mut stereo, gate);
                }

                for (o, s) in out
                    .chunks_exact_mut(channels)
                    .zip(stereo.as_chunks::<2>().0)
                {
                    match channels {
                        1 => o[0] = T::from_sample(0.5 * (s[0] + s[1])),
                        _ => {
                            o[0] = T::from_sample(s[0]);
                            o[1] = T::from_sample(s[1]);
                            for x in &mut o[2..] {
                                *x = T::from_sample(0.0f32);
                            }
                        }
                    }
                }

                if let Ok(mut sc) = shared.scope.try_lock() {
                    let mut acc = 0.0f32;
                    for s in stereo.as_chunks::<2>().0 {
                        let p = sc.pos;
                        sc.buf[p] = s[0];
                        sc.buf_r[p] = s[1];
                        sc.pos = (p + 1) % SCOPE_LEN;
                        acc += s[0] * s[0];
                    }
                    if frames > 0 {
                        sc.rms = (acc / frames as f32).sqrt();
                    }
                }
            },
            |e| eprintln!("audio stream error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "needs a sound server"]
    fn lists_and_opens_devices() {
        let devs = super::output_devices();
        eprintln!("{devs:#?}");
        let shared = super::Shared::new(crate::dsp::Params::default());
        let a = super::start(shared.clone(), None).unwrap();
        eprintln!("default: {} @ {}", a.device, a.sample_rate);
        for d in &devs {
            let a = super::start(shared.clone(), Some(d)).unwrap();
            assert_eq!(&a.device, d);
        }
    }
}
