//! The `external` functions of `Native.kt`.
//!
//! The [`Bridge`] lives in a static: it has to outlive the activity for the
//! sound to play on in the background. Kotlin calls from its main thread
//! (and the playback service does too), so the lock is never contended
//! for long.

use crate::bridge::{Bridge, VISUALS_LEN, WATERFALL_LEN};
use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JFloatArray, JObject, JString};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once};

struct Native {
    settings_file: Option<PathBuf>,
    /// Open from the first request until `Native.close()`.
    bridge: Option<Bridge>,
}

static NATIVE: Mutex<Native> = Mutex::new(Native {
    settings_file: None,
    bridge: None,
});

fn native() -> MutexGuard<'static, Native> {
    // A panic under the lock leaves nothing half-done worth giving up for.
    NATIVE.lock().unwrap_or_else(|e| e.into_inner())
}

impl Native {
    fn bridge(&mut self) -> &mut Bridge {
        self.bridge
            .get_or_insert_with(|| Bridge::open(self.settings_file.clone()))
    }
}

/// `Native.start(context, filesDir)`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_start<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
    files_dir: JString<'local>,
) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("noicenoize")
            .with_max_level(log::LevelFilter::Info),
    );
    env.with_env(|env| -> jni::errors::Result<()> {
        // The audio output looks the Java VM and the context up here, and
        // panics if they are missing. The context is the application's,
        // which lives as long as the process, so the reference is never
        // given back.
        static CONTEXT: Once = Once::new();
        let vm = env.get_java_vm()?.get_raw();
        let context = env.new_global_ref(&context)?.into_raw();
        // SAFETY: both pointers stay valid for the life of the process, and
        // `Once` keeps this to the single call that ndk_context allows.
        CONTEXT.call_once(|| unsafe {
            ndk_context::initialize_android_context(vm.cast(), context.cast());
        });

        let dir = PathBuf::from(files_dir.try_to_string(env)?);
        native().settings_file = Some(dir.join("state.json"));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.call(request)`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_call<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let request = request.try_to_string(env)?;
        let answer = native().bridge().call(&request);
        env.new_string(answer)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.visuals(out)`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_visuals<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    out: JFloatArray<'local>,
) {
    fill(env, out, VISUALS_LEN, Bridge::visuals)
}

/// `Native.waterfall(out)`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_waterfall<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    out: JFloatArray<'local>,
) {
    fill(env, out, WATERFALL_LEN, |bridge, values| {
        bridge.waterfall(values)
    })
}

/// Has `write` fill the first `len` values of `out`, if it is that long.
fn fill<'local>(
    mut env: EnvUnowned<'local>,
    out: JFloatArray<'local>,
    len: usize,
    write: impl FnOnce(&mut Bridge, &mut [f32]),
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        // Not `bridge()`: drawing a last frame must not reopen a closed session.
        if let Some(bridge) = native().bridge.as_mut()
            && out.len(env)? >= len
        {
            let mut values = vec![0.0f32; len];
            write(bridge, &mut values);
            out.set_region(env, 0, &values)?;
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.isPlaying()`. Doesn't open the session to find out.
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_isPlaying<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> bool {
    native().bridge.as_ref().is_some_and(Bridge::playing)
}

/// `Native.save()`
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_save<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    if let Some(bridge) = native().bridge.as_mut() {
        bridge.save();
    }
}

/// `Native.close()`: saves, and closes the sound output.
#[unsafe(no_mangle)]
extern "system" fn Java_com_maxkueng_noicenoize_Native_close<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    native().bridge = None;
}
