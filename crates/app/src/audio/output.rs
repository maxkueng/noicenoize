//! The cpal output stream that plays the engine.

use super::Shared;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use noicenoize_dsp::Engine;
use std::sync::Arc;

/// A playing output stream. Dropping it stops the sound.
pub struct Audio {
    _stream: cpal::Stream,
    pub sample_rate: u32,
    pub device: String,
}

fn host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
        return host;
    }
    cpal::default_host()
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
    let mut engine = Engine::new(shared.params(), config.sample_rate as f64);
    let mut seen = 0u64;
    let mut stereo: Vec<f32> = Vec::with_capacity(16384);
    let on_error = {
        let shared = shared.clone();
        move |e: cpal::Error| {
            log::error!("audio stream error: {e}");
            // Everything else (a late buffer, say) the stream gets over by itself.
            if matches!(
                e.kind(),
                cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated
            ) {
                shared.mark_stream_lost();
            }
        }
    };

    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| {
                if let Some(p) = shared.params_since(&mut seen) {
                    engine.set_params(p);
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

                shared.record(&stereo);
            },
            on_error,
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
        let shared = super::Shared::new(noicenoize_dsp::Params::default());
        let a = super::start(shared.clone(), None).unwrap();
        eprintln!("default: {} @ {}", a.device, a.sample_rate);
        for d in &devs {
            let a = super::start(shared.clone(), Some(d)).unwrap();
            assert_eq!(&a.device, d);
        }
    }
}
