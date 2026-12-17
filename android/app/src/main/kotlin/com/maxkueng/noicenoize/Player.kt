package com.maxkueng.noicenoize

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONObject

/**
 * The app's one sound, and what the interface knows about it.
 *
 * The sound belongs to the process, not to the activity: it plays on when
 * the interface is closed, with [PlaybackService] keeping the process alive.
 * When nothing plays and nothing shows, the sound output is closed.
 *
 * Only used on the main thread.
 */
object Player : NoiseActions, VisualsSource {

    /** As of the last request. Compose sees it change. */
    var state by mutableStateOf(NoiseState())
        private set

    private lateinit var context: Context
    private lateinit var ducking: Ducking
    private val preferences by lazy { context.getSharedPreferences("noicenoize", Context.MODE_PRIVATE) }
    private var quietenOthers = false
    private var interfaceShowing = false

    fun start(context: Context) {
        this.context = context.applicationContext
        Native.start(this.context, context.filesDir.path)
        ducking = Ducking(this.context)
        quietenOthers = preferences.getBoolean(QUIETEN_OTHERS, false)
    }

    /**
     * Brings [state] up to date. The native side does its housekeeping in
     * this too, so call it regularly while the sound output is open.
     */
    fun refresh() = request("state")

    fun interfaceShown() {
        interfaceShowing = true
        refresh()
    }

    fun interfaceHidden() {
        interfaceShowing = false
        Native.save()
        closeIfIdle()
    }

    /** For [PlaybackService], when it ends. */
    fun closeIfIdle() {
        if (!interfaceShowing && !Native.isPlaying()) Native.close()
    }

    override fun play(on: Boolean) = request("play") { put("on", on) }

    override fun sleep(minutes: Long?) = request("sleep") { put("minutes", minutes ?: JSONObject.NULL) }

    override fun set(key: String, value: Number) = request("set") { put("key", key).put("value", value) }

    override fun set(key: String, on: Boolean) = request("set") { put("key", key).put("value", on) }

    override fun loadPreset(name: String) = request("load_preset") { put("name", name) }

    override fun savePreset(name: String) = request("save_preset") { put("name", name) }

    override fun deletePreset(name: String) = request("delete_preset") { put("name", name) }

    override fun reset() = request("reset")

    override fun quietenOthers(on: Boolean) {
        quietenOthers = on
        preferences.edit().putBoolean(QUIETEN_OTHERS, on).apply()
        refresh()
        ducking.renew(on && state.playing)
    }

    override fun measure(out: FloatArray) = Native.visuals(out)

    override fun waterfall(out: FloatArray) = Native.waterfall(out)

    private fun request(op: String, fill: JSONObject.() -> Unit = {}) {
        val request = JSONObject().put("op", op).apply(fill)
        // A request that failed changes nothing, and the native side logs it.
        NoiseState.parse(Native.call(request.toString()))?.let {
            state = it.copy(quietenOthers = quietenOthers)
        }
        if (state.playing) PlaybackService.start(context)
        ducking.update(quietenOthers && state.playing)
    }

    private const val QUIETEN_OTHERS = "quieten_others"
}
