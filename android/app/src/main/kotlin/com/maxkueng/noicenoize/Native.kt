package com.maxkueng.noicenoize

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

    /** Call first. Settings are kept in [filesDir]. */
    @JvmStatic
    external fun start(filesDir: String)

    /**
     * Carries out a request and returns the state of the app, both JSON:
     * see `crates/android/src/bridge.rs`. Opens the sound output if it is
     * closed.
     */
    @JvmStatic
    external fun call(request: String): String

    /**
     * Measures the sound for one frame of the spectrum and writes three
     * curves of [NoiseState.Scale.points] decibel values to [out]: what is
     * measured, its recent peaks, and what the settings are designed to give.
     */
    @JvmStatic
    external fun spectrum(out: FloatArray)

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
