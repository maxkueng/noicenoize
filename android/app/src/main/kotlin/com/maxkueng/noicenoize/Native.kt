package com.maxkueng.noicenoize

import android.content.Context

/**
 * The native library: the sound, its settings and presets. It is the same
 * Rust code the desktop app runs on. See `crates/android/src/jni.rs`.
 *
 * Call everything from the main thread.
 */
object Native {
    init {
        System.loadLibrary("noicenoize_android")
    }

    /**
     * Call first, and once. [context] is the application's: the sound output
     * needs it to find its way around Android. Settings are kept in [filesDir].
     */
    @JvmStatic
    external fun start(context: Context, filesDir: String)

    /**
     * Carries out a request and returns the state of the app, both JSON:
     * see `crates/android/src/bridge.rs`. Opens the sound output if it is
     * closed.
     */
    @JvmStatic
    external fun call(request: String): String

    /**
     * Measures the sound for one frame of the visuals and writes the result
     * to [out]: see [VisualsSource.measure].
     */
    @JvmStatic
    external fun visuals(out: FloatArray)

    /** Writes the waterfall to [out]: see [VisualsSource.waterfall]. */
    @JvmStatic
    external fun waterfall(out: FloatArray)

    /** Sound is playing. False once the user stops it or the sleep timer runs out. */
    @JvmStatic
    external fun isPlaying(): Boolean

    /** Saves the settings now. */
    @JvmStatic
    external fun save()

    /** Saves the settings and closes the sound output. */
    @JvmStatic
    external fun close()
}
