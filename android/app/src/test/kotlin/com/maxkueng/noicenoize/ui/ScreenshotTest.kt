package com.maxkueng.noicenoize.ui

import android.app.Application
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureRoboImage
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.ln
import kotlin.math.sin

/**
 * Draws the interface with made-up sound and saves it to `build/screenshots`.
 * This is how to look at the interface without a phone, and it fails if the
 * interface can't be shown at all.
 *
 * The application is a plain one: NoiseApplication would load the native
 * library, which there is none of here.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "$PHONE-$DENSITY", application = Application::class)
class ScreenshotTest {

    @get:Rule
    val compose = createComposeRule()

    @Test
    @Config(qualifiers = "$PHONE-night-$DENSITY")
    fun phoneDark() = capture("phone-dark")

    @Test
    fun phoneLight() = capture("phone-light")

    @Test
    @Config(qualifiers = "$PHONE-night-$DENSITY")
    fun savePresetDialog() = capture("save-preset") {
        compose.onNodeWithText("Save as…").performClick()
    }

    @Test
    @Config(qualifiers = "w892dp-h412dp-night-$DENSITY")
    fun landscape() = capture("landscape")

    private fun capture(name: String, before: () -> Unit = {}) {
        // The spectrum redraws forever, so the clock is stepped by hand.
        compose.mainClock.autoAdvance = false
        compose.setContent {
            NoiseTheme { NoiseScreen(Sample, NoActions, ::brownNoise) }
        }
        compose.mainClock.advanceTimeBy(500)
        before()
        compose.mainClock.advanceTimeBy(1000)
        compose.onRoot().captureRoboImage("build/screenshots/$name.png")
    }
}

private const val PHONE = "w412dp-h892dp"
private const val DENSITY = "420dpi"

private val Sample = NoiseState(
    playing = true,
    sleepRemainingMs = 29 * 60_000 + 41_000,
    presetName = "Super Deep Red",
    colorName = "brown / red",
    numbers = mapOf(
        "color" to 2.0, "color_floor_hz" to 8.0,
        "hp_hz" to 18.0, "hp_order" to 2.0, "lp_hz" to 140.0, "lp_order" to 4.0,
        "low_shelf_hz" to 120.0, "mid_hz" to 1000.0, "mid_q" to 0.7, "high_shelf_hz" to 6000.0,
        "width" to 1.0, "waves_period_s" to 9.0, "drift_rate_hz" to 0.1, "crackle_level" to 0.3,
        "volume_db" to -6.0,
    ),
    switches = mapOf("hp_on" to true, "lp_on" to true),
    presets = listOf(
        "White", "Pink", "Brown", "Deep Red", "Super Deep Red", "Black", "Blue", "Violet",
        "Ocean", "Rain", "Cabin", "Fan",
    ).map { NoiseState.Preset(it, builtin = true, current = it == "Super Deep Red") } +
        NoiseState.Preset("Night train", builtin = false, current = false),
)

private object NoActions : NoiseActions {
    override fun play(on: Boolean) {}
    override fun sleep(minutes: Long?) {}
    override fun set(key: String, value: Number) {}
    override fun set(key: String, on: Boolean) {}
    override fun loadPreset(name: String) {}
    override fun savePreset(name: String) {}
    override fun deletePreset(name: String) {}
    override fun reset() {}
}

/** Roughly what low-passed brown noise measures as. */
private fun brownNoise(out: FloatArray) {
    val points = out.size / 3
    for (i in 0 until points) {
        val hz = 10.0 * Math.pow(2000.0, i / (points - 1.0))
        val octavesOver = (ln(hz / 140.0) / ln(2.0)).coerceAtLeast(0.0)
        val design = (-48.0 - 6.0 * (ln(hz / 20.0) / ln(2.0)).coerceAtLeast(0.0) - 24.0 * octavesOver).toFloat()
        val wobble = (3.0 * sin(i * 0.9) * sin(i * 0.23)).toFloat()
        out[i] = design + wobble
        out[points + i] = design + 4f
        out[2 * points + i] = design
    }
}
