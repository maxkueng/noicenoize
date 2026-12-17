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
) {
    data class Preset(
        val name: String,
        /** Comes with the app, so it can't be deleted. */
        val builtin: Boolean,
        /** It is what is playing, unedited. */
        val current: Boolean,
    )

    /** The axes of the spectrum. Frequencies are spaced logarithmically. */
    data class Scale(
        val fMin: Double = 10.0,
        val fMax: Double = 20000.0,
        val dbTop: Float = -20f,
        val dbBottom: Float = -160f,
        val points: Int = 480,
    )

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
}
