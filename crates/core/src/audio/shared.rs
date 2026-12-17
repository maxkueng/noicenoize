//! State shared between the interface and the audio thread.
//!
//! The audio thread never waits: it only ever `try_lock`s, and skips the
//! update (new parameters, scope samples) when the interface holds the lock.

use noicenoize_dsp::Params;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Frames of recent output kept for the visuals.
pub const SCOPE_LEN: usize = 16384;
/// The sleep timer fades out over its last minute.
const SLEEP_FADE_MS: u64 = 60_000;

/// Ring buffer of the most recent output, one per ear.
struct Scope {
    left: Vec<f32>,
    right: Vec<f32>,
    pos: usize,
}

pub struct Shared {
    params: Mutex<Params>,
    generation: AtomicU64,
    playing: AtomicBool,
    epoch: Instant,
    /// 0: no sleep timer. Otherwise milliseconds since `epoch`.
    sleep_end_ms: AtomicU64,
    scope: Mutex<Scope>,
    /// The output stream lost its device and has gone silent.
    stream_lost: AtomicBool,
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
                left: vec![0.0; SCOPE_LEN],
                right: vec![0.0; SCOPE_LEN],
                pos: 0,
            }),
            stream_lost: AtomicBool::new(false),
        })
    }

    pub fn params(&self) -> Params {
        *self.params.lock().unwrap()
    }

    /// Hands new parameters to the audio thread.
    pub fn publish(&self, p: Params) {
        *self.params.lock().unwrap() = p;
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// For the audio thread: the parameters, if they changed since `seen`.
    pub(super) fn params_since(&self, seen: &mut u64) -> Option<Params> {
        let generation = self.generation.load(Ordering::Acquire);
        if generation == *seen {
            return None;
        }
        let p = *self.params.try_lock().ok()?;
        *seen = generation;
        Some(p)
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub fn set_playing(&self, on: bool) {
        self.playing.store(on, Ordering::Relaxed);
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

    /// For the audio thread: the level to fade towards, 0 (silent) to 1.
    /// Stops playback when the sleep timer runs out.
    pub(super) fn gate_target(&self) -> f64 {
        if !self.playing() {
            return 0.0;
        }
        match self.sleep_remaining_ms() {
            None => 1.0,
            Some(0) => {
                self.set_playing(false);
                self.sleep_end_ms.store(0, Ordering::Relaxed);
                0.0
            }
            Some(rem) => (rem as f64 / SLEEP_FADE_MS as f64).min(1.0),
        }
    }

    /// For the output stream's error callback, when the stream can't go on.
    pub(super) fn mark_stream_lost(&self) {
        self.stream_lost.store(true, Ordering::Relaxed);
    }

    /// Whether the stream failed since the last call. It then needs reopening:
    /// systems close a stream when its device goes away, e.g. headphones.
    pub fn take_stream_lost(&self) -> bool {
        self.stream_lost.swap(false, Ordering::Relaxed)
    }

    /// For the audio thread: appends interleaved stereo output to the scope.
    pub(super) fn record(&self, stereo: &[f32]) {
        let Ok(mut sc) = self.scope.try_lock() else {
            return;
        };
        for s in stereo.as_chunks::<2>().0 {
            let p = sc.pos;
            sc.left[p] = s[0];
            sc.right[p] = s[1];
            sc.pos = (p + 1) % SCOPE_LEN;
        }
    }

    /// Copies the last [`SCOPE_LEN`] frames of output, oldest first.
    pub fn snapshot(&self, left: &mut [f32], right: &mut [f32]) {
        let sc = self.scope.lock().unwrap();
        for (ring, out) in [(&sc.left, left), (&sc.right, right)] {
            let (newer, older) = ring.split_at(sc.pos);
            out[..older.len()].copy_from_slice(older);
            out[older.len()..].copy_from_slice(newer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_is_oldest_first() {
        let shared = Shared::new(Params::default());
        let frames = SCOPE_LEN + 10;
        let stereo: Vec<f32> = (0..frames).flat_map(|i| [i as f32, -(i as f32)]).collect();
        shared.record(&stereo);
        let (mut l, mut r) = (vec![0.0; SCOPE_LEN], vec![0.0; SCOPE_LEN]);
        shared.snapshot(&mut l, &mut r);
        assert_eq!(l[0], 10.0);
        assert_eq!(l[SCOPE_LEN - 1], (frames - 1) as f32);
        assert_eq!(r[SCOPE_LEN - 1], -((frames - 1) as f32));
    }

    #[test]
    fn audio_thread_sees_each_change_once() {
        let shared = Shared::new(Params::default());
        let mut seen = 0;
        assert!(shared.params_since(&mut seen).is_some());
        assert!(shared.params_since(&mut seen).is_none());
        let louder = Params {
            volume_db: 0.0,
            ..Params::default()
        };
        shared.publish(louder);
        assert!(shared.params_since(&mut seen) == Some(louder));
    }
}
