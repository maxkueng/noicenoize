package com.maxkueng.noicenoize.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class DialTest {

    @Test
    fun endsOfTheSliderAreTheEndsOfTheRange() {
        for (dial in listOf(Dials.volume, Dials.lowPass, Dials.crackle, Dials.midQ)) {
            assertEquals(dial.key, dial.min, dial.value(0f), 1e-9)
            assertEquals(dial.key, dial.max, dial.value(1f), 1e-9)
            assertEquals(dial.key, 0f, dial.position(dial.min), 1e-6f)
            assertEquals(dial.key, 1f, dial.position(dial.max), 1e-6f)
        }
    }

    @Test
    fun aValueKeepsItsPlace() {
        for ((dial, value) in listOf(Dials.lowPass to 140.0, Dials.color to 2.0, Dials.crackle to 40.0)) {
            assertEquals(dial.key, value, dial.value(dial.position(value)), 1e-9)
        }
    }

    @Test
    fun frequenciesAreHalfwayByRatio() {
        // 30 Hz to 20 kHz: the middle of the slider is their geometric mean.
        assertEquals(775.0, Dials.lowPass.value(0.5f), 1.0)
    }

    @Test
    fun valuesSnapToTheStep() {
        assertEquals(-6.0, Dials.volume.value(Dials.volume.position(-6.2)), 1e-9)
        assertEquals("140 Hz", hertz(140.04))
        assertEquals("8.0 Hz", hertz(8.0))
        assertEquals("+3.5 dB", decibels(3.5))
    }
}
