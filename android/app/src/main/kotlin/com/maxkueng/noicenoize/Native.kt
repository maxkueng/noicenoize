package com.maxkueng.noicenoize

/** The native library, and the few things Kotlin asks it. See `crates/android/src/bridge.rs`. */
object Native {
    init {
        System.loadLibrary("noicenoize_android")
    }

    /** Makes sure the library is loaded. Loading happens when this object is first used. */
    fun load() {}

    /** Sound is playing. False once the user stops it or the sleep timer runs out. */
    @JvmStatic
    external fun isPlaying(): Boolean

    /** Stops playback, as the stop button in the app does. */
    @JvmStatic
    external fun stop()
}
