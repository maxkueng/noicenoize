package com.maxkueng.noicenoize

import org.json.JSONObject

/** Everything the interface shows, as the native side reports it. */
data class NoiseState(
    val playing: Boolean = false,
    /** Time left on the sleep timer, if one is running. */
    val sleepRemainingMs: Long? = null,
    /** Why there is no sound output, if there is none. */
    val error: String? = null,
    /** The preset playing. Ends in `*` once it has been edited. */
    val presetName: String = "",
    /** Everyday name of the noise color: "pink", "brown / red", … */
    val colorName: String = "",
    /** The color that goes with the sound, as ARGB. */
    val tint: Int = 0xFFE15F2D.toInt(),
    /** The sound's numeric settings by name, e.g. `lp_hz`. */
    val numbers: Map<String, Double> = emptyMap(),
    /** The sound's on/off settings by name, e.g. `lp_on`. */
    val switches: Map<String, Boolean> = emptyMap(),
    val presets: List<Preset> = emptyList(),
    val scale: Scale = Scale(),
    /**
     * The user wants other apps turned down while the noise plays. This one
     * is Android's business, so the native side knows nothing of it.
     */
    val quietenOthers: Boolean = false,
) {
    data class Preset(
        val name: String,
        /** Comes with the app, so it can't be deleted. */
        val builtin: Boolean,
        /** It is what is playing, unedited. */
        val current: Boolean,
    )

    /** The axes and sizes of the visuals. Frequencies are spaced logarithmically. */
    data class Scale(
        val fMin: Double = 10.0,
        val fMax: Double = 20000.0,
        val dbTop: Float = -20f,
        val dbBottom: Float = -160f,
        /** Values along the frequency axis, of the spectrum and the waterfall. */
        val points: Int = 480,
        /** The waterfall's rows, and the seconds each covers. */
        val rows: Int = 300,
        val rowSecs: Double = 0.1,
        /**
         * The stereo cloud is [cloud] values square. Full scale, the circle
         * the sound stays in, is 1 / [cloudSpan] of the way from centre to edge.
         */
        val cloud: Int = 96,
        val cloudSpan: Float = 1.15f,
    ) {
        /** How many values [VisualsSource.measure] writes. */
        val visualsLength get() = SPECTRUM_CURVES * points + METERS + cloud * cloud

        /** How many values [VisualsSource.waterfall] writes. */
        val waterfallLength get() = rows * points

        companion object {
            const val SPECTRUM_CURVES = 3
            const val METERS = 4
        }
    }

    fun number(key: String): Double = numbers[key] ?: 0.0

    fun switch(key: String): Boolean = switches[key] ?: false

    companion object {
        /** Null for the answer to a request that failed. */
        fun parse(json: String): NoiseState? {
            val root = JSONObject(json)
            if (root.has("failed")) return null

            val numbers = mutableMapOf<String, Double>()
            val switches = mutableMapOf<String, Boolean>()
            val params = root.getJSONObject("params")
            for (key in params.keys()) {
                when (val value = params.get(key)) {
                    is Boolean -> switches[key] = value
                    is Number -> numbers[key] = value.toDouble()
                }
            }
            val presets = root.getJSONArray("presets").let { list ->
                List(list.length()) { i ->
                    val preset = list.getJSONObject(i)
                    Preset(
                        name = preset.getString("name"),
                        builtin = preset.getBoolean("builtin"),
                        current = preset.getBoolean("current"),
                    )
                }
            }
            val tint = root.getJSONArray("tint")
            val scale = root.getJSONObject("scale")
            return NoiseState(
                playing = root.getBoolean("playing"),
                sleepRemainingMs = if (root.isNull("sleep_remaining_ms")) null else root.getLong("sleep_remaining_ms"),
                error = if (root.isNull("error")) null else root.getString("error"),
                presetName = root.getString("preset_name"),
                colorName = root.getString("color_name"),
                tint = (0xFF shl 24) or (tint.getInt(0) shl 16) or (tint.getInt(1) shl 8) or tint.getInt(2),
                numbers = numbers,
                switches = switches,
                presets = presets,
                scale = Scale(
                    fMin = scale.getDouble("f_min"),
                    fMax = scale.getDouble("f_max"),
                    dbTop = scale.getDouble("db_top").toFloat(),
                    dbBottom = scale.getDouble("db_bottom").toFloat(),
                    points = scale.getInt("points"),
                    rows = scale.getInt("rows"),
                    rowSecs = scale.getDouble("row_secs"),
                    cloud = scale.getInt("cloud"),
                    cloudSpan = scale.getDouble("cloud_span").toFloat(),
                ),
            )
        }
    }
}

/** What the interface can do to the sound. [Player] is the real one. */
interface NoiseActions {
    fun play(on: Boolean)

    /** Starts playing, to fade out and stop after [minutes]. Null cancels the timer. */
    fun sleep(minutes: Long?)

    /** Sets one of [NoiseState.numbers]. */
    fun set(key: String, value: Number)

    /** Sets one of [NoiseState.switches]. */
    fun set(key: String, on: Boolean)

    fun loadPreset(name: String)

    /** Saves the current sound under [name]. */
    fun savePreset(name: String)

    fun deletePreset(name: String)

    /** Back to the sound the app came with. */
    fun reset()

    /** Sets [NoiseState.quietenOthers]. Turning it on also asks again, if another app has taken over since. */
    fun quietenOthers(on: Boolean)
}

/**
 * Where the visuals get what they show. [Player] is the real one. The
 * layouts are those of `crates/android/src/bridge.rs`.
 */
interface VisualsSource {
    /**
     * Measures the sound for one frame and writes [NoiseState.Scale.visualsLength]
     * values to [out]:
     * - the spectrum, three curves of [NoiseState.Scale.points] decibel
     *   values: what is measured, its recent peaks, and what the settings
     *   are designed to give;
     * - the level of the left ear and of the right (RMS, 0 to 1), the
     *   correlation between them (+1 mono, 0 fully wide), and a number that
     *   changes whenever [waterfall] has something new;
     * - the stereo cloud, [NoiseState.Scale.cloud] squared values of
     *   brightness from 0 to 1.
     */
    fun measure(out: FloatArray)

    /**
     * Writes the recent history of the spectrum to [out]:
     * [NoiseState.Scale.rows] rows of [NoiseState.Scale.points] values of
     * brightness from 0 to 1, newest row first.
     */
    fun waterfall(out: FloatArray)
}
