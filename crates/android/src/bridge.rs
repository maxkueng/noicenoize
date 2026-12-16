//! What the Kotlin side can ask the native side: the `external` functions of
//! `Native.kt`. Kotlin polls rather than being called back, which keeps
//! all of this free of JNI calls into Java.

use noicenoize_app::Remote;
use std::ffi::c_void;
use std::sync::Mutex;

static REMOTE: Mutex<Option<Remote>> = Mutex::new(None);

/// Call once the app runs.
pub fn connect(remote: Remote) {
    *REMOTE.lock().unwrap() = Some(remote);
}

/// Call when the app has ended. Kotlin then sees playback as stopped.
pub fn disconnect() {
    *REMOTE.lock().unwrap() = None;
}

/// `Native.isPlaying()`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_isPlaying(
    _env: *mut c_void,
    _class: *mut c_void,
) -> u8 {
    let remote = REMOTE.lock().unwrap();
    remote.as_ref().is_some_and(Remote::playing) as u8
}

/// `Native.stop()`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_stop(
    _env: *mut c_void,
    _class: *mut c_void,
) {
    if let Some(remote) = REMOTE.lock().unwrap().as_ref() {
        remote.stop();
    }
}
