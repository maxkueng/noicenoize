package com.maxkueng.noicenoize

import android.app.Application
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
// Not NoiseApplication: that would load the native library.
@Config(application = Application::class)
class NoiseStateTest {

    @Test
    fun parsesWhatTheNativeSideSends() {
        val state = NoiseState.parse(
            """
            {"playing":true,"sleep_remaining_ms":90000,"error":null,
             "preset_name":"Pink*","color_name":"pink","tint":[245,130,170],
             "params":{"color":1.0,"lp_on":false,"lp_hz":140.0,"lp_order":4},
             "presets":[{"name":"White","builtin":true,"current":false},
                        {"name":"Mine","builtin":false,"current":true}],
             "scale":{"f_min":10.0,"f_max":22000.0,"db_top":-20.0,"db_bottom":-160.0,"points":480,
                      "rows":300,"row_secs":0.1,"cloud":96,"cloud_span":1.15}}
            """,
        )!!
        assertEquals(true, state.playing)
        assertEquals(90000L, state.sleepRemainingMs)
        assertNull(state.error)
        assertEquals("Pink*", state.presetName)
        assertEquals(0xFFF582AA.toInt(), state.tint)
        assertEquals(140.0, state.number("lp_hz"), 0.0)
        assertEquals(4.0, state.number("lp_order"), 0.0)
        assertEquals(false, state.switch("lp_on"))
        assertEquals(NoiseState.Preset("Mine", builtin = false, current = true), state.presets[1])
        assertEquals(22000.0, state.scale.fMax, 0.0)
        assertEquals(3 * 480 + 4 + 96 * 96, state.scale.visualsLength)
        assertEquals(300 * 480, state.scale.waterfallLength)
    }

    @Test
    fun aFailedRequestParsesToNothing() {
        assertNull(NoiseState.parse("""{"failed":"the sound has no nope"}"""))
    }
}
